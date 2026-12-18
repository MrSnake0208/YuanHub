"""Local replay on two already restored, disposable replica-set copies.

Run snapshot once, run with --kotlin-jar, restore before every retry, then cleanup.
No raw HTTP, process output, identifiers or Mongo errors may enter reports.
"""
import argparse
import base64
import hashlib
from collections import Counter
from contextlib import contextmanager
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from decimal import Decimal
import json
from pathlib import Path
from http.client import HTTPException
import re
import secrets
import subprocess
import tempfile
import threading
import time
from urllib.parse import quote, urlencode
import uuid

from auth import claims, sign
from isolation import HERE, HOST, TARGET, Cache, clean_env, launch, prepare_jar, redis, stop
from replay import Confirmed, compare, first_diff, public_difference, send, variants
from run import reserve
from sse import Stream


class ReplayCache(Cache):
    """Keep owner identifiers out of Redis key names and redis-cli arguments."""

    def isolate(self, args):
        if (len(args) == 5 and args[0].upper() in (b"EVAL", b"EVALSHA")
                and args[3].startswith(b"access-limit:")):
            args[3] = b"access-limit:" + hashlib.sha256(self.prefix + args[3]).hexdigest().encode()
        if len(args) == 11 and args[2] == b"2" and hasattr(self, "diagnostic"):
            # Reuse the quota relay's exact limits, with only synthetic Redis keys.
            user, account = self.diagnostic
            for i in (3, 4):
                for a, b in ((b"diag:user:"+user+b":", b"diag:user:parity:"),
                             (b"diag:account:"+user+b":"+account+b":", b"diag:account:parity:sample:")):
                    if args[i].startswith(a):
                        args[i] = b + args[i][len(a):]
        super().isolate(args)


def mongo(root, prefix, action, digest=""):
    env = dict(clean_env(root), REPLAY_PREFIX=prefix, REPLAY_ACTION=action, REPLAY_DIGEST=digest)
    result = subprocess.run(["mongosh", "--quiet", "--norc",
        f"mongodb://{HOST}:27017/admin?directConnection=true&serverSelectionTimeoutMS=4000",
        "--file", HERE / "realdata.js"], env=env, capture_output=True, timeout=1800)
    if result.returncode:
        lines = re.findall(rb"realdata.js:(\d+)", result.stderr)
        missing = re.findall(rb"missing-stratum-([A-Za-z]+)", result.stderr)
        print("Mongo", action, "failed", [int(n) for n in lines[:4]], missing[:1], flush=True)
        raise RuntimeError()
    return json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("snapshot", "restore", "run", "write", "cleanup"))
    parser.add_argument("--prefix", required=True)
    parser.add_argument("--kotlin-jar", type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r"replay_[0-9a-f]{12}_", args.prefix):
        parser.error("expected a disposable replay prefix")
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        root = Path(tmp)
        if args.action not in ("run", "write"):
            print(mongo(root, args.prefix, args.action))
            return 0
        if not args.kotlin_jar or not args.kotlin_jar.is_file():
            parser.error("run/write requires --kotlin-jar")
        if args.action == "write":
            from realwrites import exercise
            return run(root, args.prefix, args.kotlin_jar, exercise)
        return run(root, args.prefix, args.kotlin_jar)


# Spring controller templates are trusted code. Never label a sample with a resolved URL.
PUBLIC = json.loads((HERE / "public.json").read_text())["routes"]
ADMIN = ("/v1/admin/", "/v1/operator/panel-contribution/admin/")
EXTRA_ADMIN = {"/v1/activity-calendar/rewards/{eventId}/edit",
               "/v1/activity-calendar/rewards/{eventId}/copy-sources/{sourceId}"}
STREAMS = {"/v1/notifications/events", "/v1/accounts/{accountId}/events"}


def public_cases(sample, key, routes):
    share = sample.get("share") or str(uuid.uuid4())
    for spec in PUBLIC:
        name = spec["id"]
        _, method, path, headers, body = next(variants(spec, share, key))
        if spec.get("write"):
            raise ValueError()
        if name in ("level-one", "article"):
            value = sample.get("level" if name == "level-one" else "article")
            if value:
                path = path.rsplit("/", 1)[0] + "/" + quote(value, safe="")
        # Resolve the most specific matching template; group static files by handler.
        matches = [r for r in routes if re.fullmatch(re.sub(r"\{[^}]+\}", "[^/]+", r),
                                                       path.split("?")[0])]
        template = max(matches, key=lambda r: len(r.split("{")[0]), default=spec["path"])
        if spec.get("file") and not matches:
            template = template.rsplit("/", 1)[0] + "/{file}"
        yield method + " " + template, name, path, headers, body


def player_path(route, row, mode="desktop", missing=False):
    account = row.get("account") or "absent"
    game = row.get("game") or "如鸢"
    fields = dict(accountId=account, userId=row["user"], mode=mode, operatorId=row.get("operator"),
                  planId=row.get("training"), operationId=row.get("operation"), version="1", index="0",
                  eventId=row.get("diagnostic" if "diagnostics" in route else "event"),
                  levelKey=row.get("level"), assetId=row.get("asset"), mediaId=row.get("attachment"))
    for prefix, key in (("/hub/ledger/plan/", "plan"), ("/v1/battle-drafts/", "draft"),
                        ("/v1/reports/", "ticket"), ("/v1/operator/panel-contribution/", "submission"),
                        ("/v1/activity-calendar/private-items/", "privateItem"),
                        ("/v1/activity-calendar/suggestions/", "suggestion"),
                        ("/v1/admin/feedback/", "feedback"), ("/v1/admin/help/", "article"),
                        ("/v1/admin/maayuan-diagnostics/", "issue")):
        if route.startswith(prefix):
            fields["id"] = row.get(key)
    # Never ask either server to reveal a real credential.
    if route.endswith("/first-sync"):
        fields["tokenId"] = row.get("token")
    path = re.sub(r"\{([^}]+)\}", lambda m: quote(str(fields.get(m[1]) or "absent"), safe=""), route)
    params = {}
    if route.startswith(("/v1/inventory/", "/v1/operator/", "/v1/star-", "/v1/accounts/share",
                         "/v1/battle-", "/v1/recruitment/", "/v1/activity-calendar/subscriptions",
                         "/v1/activity-calendar/private-items", "/v1/achievements/", "/v1/bonds/",
                         "/hub/ledger/", "/v1/stronghold", "/v1/year-review", "/v1/redeem-codes")):
        params["account_id"] = account
    if route.endswith(("/catalog", "/options", "/milestones", "/resets")) or route in (
            "/v1/activity-calendar", "/v1/redeem-codes", "/v1/admin/achievement-catalogs",
            "/v1/admin/redeem-codes", "/v1/admin/activity-calendar", "/v1/admin/recruitment-catalog",
            "/v1/admin/bonds/catalog/export", "/v1/admin/achievement-catalogs/export"):
        params["game"] = game
    if route == "/user/info":
        params["userId"] = row["user"]
    if route == "/user/search":
        params.update(userName="parity", page=1, size=10)
    if not missing and route in ("/v1/admin/feedback-access/users", "/v1/admin/recruitment-access/users"):
        params.update(q="parity", page=1, size=10)
    if not missing and route in ("/v1/admin/bonds/catalog/export", "/v1/admin/achievement-catalogs/export"):
        params["scope"] = "published"
    if route == "/hub/ledger/purchases":
        params["game"] = "daihao" if game == "代号鸢" else "ru"
    if route.endswith("/resets"):
        params["operator_id"] = fields["operatorId"] or "absent"
    if route == "/v1/year-review":
        params["year"] = 2026
    if route.endswith("/daily-tasks"):
        params["date"] = "2026-12-01"
    if route.endswith("/daily-status"):
        params["day"] = "2026-12-01"
    if route.endswith("/private-items"):
        params.update({"from":"2026-11-01", "to":"2026-12-02"})
    if route == "/v1/inventory/records":
        params.update(details="true", include_total="true")
    if route.endswith(("/acquired", "/mailbox-reserve/history")):
        params.update({"from":"2026-01-01T00:00:00Z", "to":"2026-12-03T00:00:00Z"})
    if route.endswith(("/acquired", "/acquired-summary")):
        params["entity_type"] = "item"
    if route.endswith("/acquired-summary"):
        params.update(from_date="2026-11-01", to_date="2026-12-02", timezone="Asia/Shanghai")
    return path + ("?" + urlencode(params) if params else "")


def request(port, label, path, headers, body):
    method, route = label.split(" ", 1)
    if route not in STREAMS:
        return send(port, method, path, headers, body)
    stream = Stream(port, path, headers["Authorization"].split()[1])
    try:
        fields = {k:stream.res.getheader(k) for k in
                  ("content-type", "cache-control", "x-accel-buffering", "content-encoding")}
        return stream.status, fields, stream.frames[0][1].encode() if stream.frames else stream.body
    finally:
        stream.res.close()
        stream.conn.close()


def normalize(raw, route, start, end):
    obj = json.loads(raw, parse_float=Decimal, parse_int=Decimal)
    if not isinstance(obj, dict):
        return obj
    data = obj.get("data", obj)
    if not isinstance(data, dict):
        return obj
    clocks = []
    if route in ("/v1/beta/status", "/v1/beta/me", "/v1/operator/panel-contribution/window"):
        clocks.append((data, "server_now"))
    if route in ("/v1/beta/me", "/v1/admin/beta"):
        clocks.append((data.get("campaign"), "server_now"))
    if route == "/v1/operator/panel-contribution":
        clocks.append((data.get("window"), "server_now"))
    if route == "/v1/year-review":
        clocks.append((data, "generated_at"))
    if route.endswith("/export"):
        clocks.append((data, "exported_at"))
    for parent, field in clocks:
        stamp = parent.get(field) if isinstance(parent, dict) else None
        if not isinstance(stamp, str):
            continue
        if not start - .001 <= datetime.fromisoformat(stamp.replace("Z", "+00:00")).timestamp() <= end:
            continue
        if field == "exported_at" and route in ("/v1/inventory/export", "/v1/operator/export"):
            export = None
            for record in data["records"]:
                parts = record["record_id"].split(":", 3)
                if len(parts) != 4 or parts[:2] != ["myshare", "export"]:
                    raise ValueError()
                value = uuid.UUID(parts[2])
                expected = value.hex if route == "/v1/operator/export" else str(value)
                if value.version != 4 or expected != parts[2] or export not in (None, expected):
                    raise ValueError()
                export = expected
                record["record_id"] = "myshare:export:*:" + parts[3]
                if route == "/v1/inventory/export" and record["effective_at"] == stamp:
                    record["effective_at"] = "*"
        parent[field] = "*"
    return obj


def classify(label, name, pair, start, end, maintenance_window):
    route = label.split(" ", 1)[1]
    delta = compare(*pair, [])
    if not delta:
        return []
    if name and (known := public_difference(name, "base", pair, delta)):
        return [Confirmed(known)]
    kt, rs = pair
    if (route == "/user/operator-match/connections/{id}/secret"
            and (kt[0],rs[0]) == (200,404) and kt[1] == rs[1]
            and json.loads(kt[2]) == dict(status_code=500,message="服务暂时不可用，请稍后再试")
            and json.loads(rs[2]) == dict(error=dict(code="connection_not_found",message="连接不存在"))):
        return [Confirmed("D76")]
    beta = dict(error=dict(code="beta_access_required",message="请先报名本轮内测，名额已满时可登记候补。"))
    if (route == "/v1/accounts/{accountId}/events" and kt[0] == 500 and rs[0] in (403,404)
            and kt[2] == b"" and rs[1]["content-type"] == "application/json"
            and all(r[1]["cache-control"] == "no-store" and not r[1]["x-accel-buffering"] for r in pair)
            and json.loads(rs[2]) == (beta if rs[0] == 403 else
                                      dict(error=dict(code="account_not_found", message="Account not found")))):
        return [Confirmed("D81")]
    if (route == "/v1/recruitment/sync/batches" and (kt[0],rs[0]) == (500,403)
            and kt[1] == rs[1] and kt[1]["cache-control"] == ["no-store"]
            and json.loads(kt[2]) == dict(error=dict(code="recruitment_internal_error",
                                                     message="保存失败，请稍后重试；草稿可以保留"))
            and json.loads(rs[2]) == beta):
        return [Confirmed("D87")]
    if (route in ("/open-api/operator-match/accounts", "/open-api/operator-match/accounts/{accountId}/roster")
            and (kt[0],rs[0]) == (200,401) and kt[1] == rs[1]
            and json.loads(kt[2]) == dict(status_code=500,message="服务暂时不可用，请稍后再试")
            and json.loads(rs[2]) == dict(error=dict(code="unauthorized",message="作业匹配连接码无效或已停止"))):
        return [Confirmed("D76")]
    # As in ledger.py, JSON numbers compare by value. Keep strict wire equality
    # for non-JSON and for resources whose ETag depends on serialized bytes.
    if (delta[0] == "bytes" and "non-JSON" not in delta and not kt[1].get("etag")
            and (kt[1].get("content-type") or "").startswith("application/json")):
        left, right = (normalize(r[2], route, start, end) for r in pair)
        path = first_diff(left, right)
        if (route == "/v1/admin/beta" and path == "$.data.last_maintenance_at"
                and maintenance_window and kt[0] == rs[0] == 200
                and right["data"]["last_maintenance_at"] is None
                and left["data"]["last_maintenance_error"] is None
                and isinstance(left["data"]["last_maintenance_at"], str)):
            stamp = datetime.fromisoformat(left["data"]["last_maintenance_at"].replace("Z", "+00:00"))
            left["data"]["last_maintenance_at"] = None
            if maintenance_window[0] <= stamp.timestamp() <= maintenance_window[1] and not first_diff(left,right):
                return [Confirmed("D83")]
        return ["JSON " + path] if path else []
    return delta


# JSON keys may themselves be user-controlled. Never print an unrecognised path component.
SAFE_KEYS = set("""data status_code error code message items list records entries id account_id game
    total count length created_at updated_at generated_at server_now exported_at effective_at
    version revision account accounts catalog_version record_id operator_id timestamp result
    permissions scopes roles name status title description enabled summary current start end
    content found page page_size value type events level time stages targets materials rewards
    settings campaigns packages operators groups history inventory_revision details config
    server_time expires_at next_cursor body source category annotations payload task date
    draft published published_at published_by restored_from battle display_name campaign window
    achievement_targets original accepted_snapshot current_event is_hidden hidden rewards operator_ids
    linked_metric target catalog snapshot schedule history result expected expected_count drops
    last_maintenance_at last_maintenance_error allocation_revision config_version timeline spends cost_per
    small_pity_win_rate average_gold_pulls up_gold_count known_total_pulls most_obtained_gold_agents
    most_non_up_gold_agents most_permanent_gold_agents pool_summaries pools""".split())


def safe_delta(delta):
    return tuple(re.sub(r"\.[a-zA-Z_][a-zA-Z_0-9]*", lambda m: m[0] if m[0][1:] in SAFE_KEYS else ".*", d)
                 if d.startswith("JSON ") else d for d in delta)


def business(reply):
    if reply[0] == 200 and (reply[1].get("content-type") or "").startswith("application/json"):
        doc = json.loads(reply[2])
        if isinstance(doc, dict) and isinstance(doc.get("status_code"), int):
            return doc["status_code"]
    return reply[0]


def replay(ports, routes, sample, env, maintenance_window):
    counts, differences, success, totals = Counter(), Counter(), Counter(), Counter()
    shared_errors = Counter()
    lock = threading.Lock()

    def check(label, name, path, headers, body):
        start = time.time()
        pair = [request(p, label, path, headers, body) for p in ports]
        delta = classify(label, name, pair, start, time.time(), maintenance_window)
        status = tuple(map(business, pair))
        if not delta:
            category = "equal"
        elif isinstance(delta[0], Confirmed):
            category = "b"
        elif 200 <= status[0] < 300 and 500 <= status[1] < 600:
            category = "a"
        else:
            category = "c"
        with lock:
            counts[category] += 1
            totals[label] += 1
            if all(200 <= n < 300 for n in status):
                success[label] += 1
            if status[0] == status[1] and status[0] >= 500:
                shared_errors[label] += 1
            if delta:
                key = (category, label, status, safe_delta(delta))
                differences[key] += 1
                if differences[key] == 1:
                    print("diff", *key, flush=True)

    public = set()
    for case in public_cases(sample, env["YUANHUB_CATALOG_READ_KEY"], routes):
        check(*case)
        public.add(case[0].split(" ", 1)[1])
    admin = {r for r in routes if r.startswith(ADMIN) or r in EXTRA_ADMIN}
    external = {r for r in routes - public if r.startswith("/open-api/")}
    for route in sorted(external):
        check("GET "+route, None, re.sub(r"\{[^}]+\}", "absent", route), {}, None)
    player = (routes - public - external - admin) | {"/user/info", "/v1/redeem-codes"}
    print("routes", len(routes), "public",len(public), "external",len(external),
          "player",len(player), "admin",len(admin), flush=True)
    def visit(row):
        token = sign(env["SHARE_JWT_SECRET"].encode(), claims(row["user"], row["sid"], row["issued"], row["issued"]))
        auth = {"Authorization":"Bearer "+token}
        for route in sorted(player | (admin if row["admin"] else set())):
            for mode in (("desktop", "mobile") if "{mode}" in route else ("desktop",)):
                check("GET "+route, None, player_path(route, row, mode), auth, None)
            if route in ("/v1/admin/achievement-catalogs/export", "/v1/admin/bonds/catalog/export",
                         "/v1/admin/recruitment-access/users"):
                check("GET "+route, None, player_path(route, row, missing=True), auth, None)
    with ThreadPoolExecutor(max_workers=6) as pool:
        for i, _ in enumerate(pool.map(visit, sample["rows"]), 1):
            if i % 25 == 0:
                with lock:
                    print("sample", i, counts, flush=True)
    print("no success", sorted(totals.keys()-success.keys()))
    print("both 5xx",shared_errors)
    for route in ("accounts", "inventory/current", "operator/current", "star-state/current",
                  "recruitment/archive", "notifications", "battle-drafts", "admin/maayuan-diagnostics/issues"):
        print("success", route, success["GET /v1/"+route])
    for key, n in differences.items():
        print(n, *key)
    print("total",len(totals),sum(totals.values()),counts, "successful",sum(success.values()),flush=True)
    if (success["GET /user/choices"] != len(sample["rows"]) or not success["GET /v1/inventory/current"]
            or not success["GET /v1/operator/current"] or not success["GET /v1/recruitment/archive"]):
        raise RuntimeError()
    return int(bool(counts["c"] or counts["a"]))


def diagnostics(pipe, counts):
    with pipe:
        for line in pipe:
            if b"ERROR" in line or b"Exception:" in line or b"maintenance failed" in line.lower():
                counts["errors"] += 1
            elif b"WARN" in line:
                counts["warnings"] += 1


def wait_ready(child, port):
    deadline = time.monotonic() + 180
    while child.poll() is None and time.monotonic() < deadline:
        try:
            code, _, raw = send(port, "GET", "/actuator/health/readiness", {})
            if code == 200 and json.loads(raw).get("status") == "UP":
                return
        except (OSError, HTTPException):
            pass
        time.sleep(.2)
    raise RuntimeError()


@contextmanager
def services(root, prefix, commands, env):
    children, caches, ports, monitors, logs = [], [], [], [], {}
    number = secrets.token_hex(12)
    if any(redis(n,"DBSIZE") for n in (12,11)):
        raise RuntimeError()
    started = time.time()
    try:
        for side, cmd, db in zip(("kt","rs"), commands, (12,11)):
            print("launch",side, flush=True)
            cache = ReplayCache(number,db)
            caches.append(cache)
            with reserve() as sock:
                port = sock.getsockname()[1]
            child = launch(root, side, cmd, number, cache, env, port, replay_prefix=prefix)
            children.append(child)
            ports.append(port)
            logs[side] = Counter()
            monitor = threading.Thread(target=diagnostics, args=(child.stdout, logs[side]), daemon=True)
            monitor.start()
            monitors.append(monitor)
            wait_ready(child, port)
            if side == "kt":
                ready_at = time.time()
            print("ready",side,logs[side],flush=True)
        print("startup diagnostics",logs,flush=True)
        if any(c["errors"] for c in logs.values()):
            raise RuntimeError()
        yield ports, caches, (started, ready_at)
    finally:
        for child in children:
            stop(child)
        for monitor in monitors:
            monitor.join()
        sizes = [c.cleanup() for c in caches]
        print("stopped",len(children),"Redis",sizes,"diagnostics",logs,flush=True)
        if any(sizes) or any(c.rejected for c in caches):
            raise RuntimeError()


def run(root, prefix, jar, exercise=None):
    if not mongo(root, prefix, "preflight"):
        raise RuntimeError()
    env = dict(PARITY_SUITE="realdata", SHARE_JWT_SECRET=secrets.token_hex(48),
               YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    commands = [prepare_jar(root, jar), [TARGET / "release/yuanhub-server"]]
    if exercise:
        return exercise(root, prefix, commands, env, services, mongo, business)
    with services(root, prefix, commands, env) as (ports, _, (started, ready_at)):
        maintenance = mongo(root,prefix,"maintenance")
        print("maintenance",maintenance,flush=True)
        routes = {r[4:] for r in (root/"kt/routes.spring").read_text().splitlines() if r.startswith("GET ")}
        if not STREAMS <= routes:
            raise ValueError()
        sample = mongo(root,prefix,"sample")
        print("sample",sample["strata"],flush=True)
        beta = maintenance["hub"]["changes"].get("hub_beta_campaign")
        window = None
        if (maintenance["betaRevision"] and beta and beta[:5] == [1,1,0,0,1]
                and set(beta[5]) == {"allocationRevision", "updatedAt"}):
            window = started, ready_at
        return replay(ports,routes,sample,env,window)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        import traceback
        print("interrupted", type(error).__name__,
              [frame.lineno for frame in traceback.extract_tb(error.__traceback__)])
        raise SystemExit(2) from None
