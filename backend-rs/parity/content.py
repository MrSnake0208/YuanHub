"""B3/T4: compare each mutation and read the same persisted state through both servers."""
import json
import re
import secrets
import time
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier

from auth import compact, millis, trace
from isolation import ICON
from replay import Confirmed, compare, first_diff, send

HEX = "[a-f0-9]"
UUID = f"{HEX}{{8}}-{HEX}{{4}}-4{HEX}{{3}}-[89ab]{HEX}{{3}}-{HEX}{{12}}"
IDS = dict(demo=HEX + "{24}", post=HEX + "{24}", category=UUID, other=UUID,
           entry="chg_" + HEX + "{32}", picture="chg_" + HEX + "{32}",
           image="med_" + HEX + "{16}", notification="ntf_" + HEX + "{24}")
TIMES = {"created_at", "updated_at", "read_at", "deleted_at", "submitted_at", "rejected_at",
         "published_at", "withdrawn_at", "joined_at", "granted_at", "server_now", "snapshot_at",
         "starts_at", "reserved_until"}
RESERVED = (72 * 3600 - 60) * 1000
OFFSETS = {"startsAt": -60000, "reservedUntil": RESERVED, "starts_at": -60000, "reserved_until": RESERVED}


def expected(reply, step, delta):
    status, _, body = reply
    obj = json.loads(body) if body else {}
    code = obj.get("status_code")
    if status != step.get("http", 200) or status == 200 and code != step.get("code", 200):
        delta.append(f"unexpected {status}/{code}")
    data = obj.get("data")
    if "updated" in step and (data or {}).get("updated") != step["updated"]:
        delta.append("updated count")
    return data


def substitute(text, values):
    return re.sub(r"\$(\w+)", lambda m: values[m[1]], text)


def normalize(value, ids, start, key=""):
    if isinstance(value, dict):
        if set(value) == {"$date"}:
            stamp = int(value["$date"]["$numberLong"])
            if start <= stamp - OFFSETS.get(key, 0) <= time.time_ns() // 1000000 + 1000:
                return {"$date": {"$numberLong": "*"}}
        return {k: normalize(v, ids, start, k) for k, v in value.items()}
    if isinstance(value, list):
        return [normalize(v, ids, start, key) for v in value]
    if isinstance(value, str):
        if key in TIMES and value.endswith("Z") and start <= millis(value) - OFFSETS.get(key, 0) <= time.time_ns() // 1000000 + 1000:
            return "*"
        if key in ("storagePath", "url", "src"):
            return re.sub("med_[0-9a-f]{16}", lambda m: ids.get(m[0], m[0]), value)
        return ids.get(value, value)
    return value


class Content:
    def __init__(self, auth, env, suite):
        self.auth = auth
        self.suite = suite
        self.routes = suite["routes"]
        self.start = time.time_ns() // 1000000
        campaign = "yuanhub-beta-local-parity"
        self.credential = secrets.token_hex(32)
        env.update(YUANHUB_CHANGELOG_DRAFT_TOKEN=self.credential, YUANHUB_BETA_LOCAL_TEST="true",
                   YUANHUB_BETA_CAMPAIGN_ID=campaign)
        auth.fixture.update(content=True, campaign=campaign, recent=self.start - 86400000)
        self.values = [dict(article="faq", version="0", campaign=campaign) for _ in range(2)]
        self.ids = [{}, {}]
        self.raw = self.checkpoints = 0
        self.passed = [0, 0]
        self.reads = 0
        self.indexes = {}

    def request(self, port, side, route, step):
        method, path, *spec = self.routes[route]
        actor = step.get("as") if method != "GET" else step.get("reader", spec[0] if spec else None)
        headers, body = {}, None
        values = {**self.values[side], **step}
        if actor:
            headers["Authorization"] = "Bearer " + self.auth.tokens[side][actor]["token"]
        if method != "GET":
            if step.get("credential"):
                headers["X-Release-Changelog"] = self.credential
            if "body" in step:
                body = substitute(compact(step["body"]).decode(), values).encode()
                headers["Content-Type"] = "application/json"
            if route == "image":
                headers["Content-Type"] = "multipart/form-data; boundary=content"
                body = (b'--content\r\nContent-Disposition: form-data; name="file"; filename="sample.png"\r\n'
                        b'Content-Type: image/png\r\n\r\n' + ICON + b'\r\n--content--\r\n')
        return send(port, method, substitute(path, values), headers, body)

    def race(self, port, side, route, step):
        start = Barrier(2)

        def update():
            start.wait(timeout=5)
            return self.request(port, side, route, step)

        with ThreadPoolExecutor(max_workers=2) as pool:
            tasks = [pool.submit(update) for _ in range(2)]
            return sorted((task.result() for task in tasks), key=lambda r: r[0])

    def capture(self, side, key, value, label, delta):
        if not value or not re.fullmatch(IDS[key], value) or value in self.ids[side]:
            delta.append("invalid ID " + key)
            value = "missing"
        self.values[side][key] = value
        self.ids[side][value] = label

    def state(self, side, step, state, before, data, delta):
        changes = set(step.get("change", "").split())
        ids = self.ids[side]
        for name, collection in state.items():
            rows = collection["rows"]
            old_rows = before[name]["rows"]
            if (rows != old_rows) != (name in changes):
                delta.append("unexpected state " + name)
            if any("expireAfterSeconds" in i for i in collection["indexes"]):
                delta.append("unexpected TTL " + name)
            if name in ("help_article_revisions", "admin_audit_logs") and name in changes:
                # Editing a legacy draft also backfills BASELINE. Removing an assigned
                # category audits both the affected article and the category itself.
                extra = name == "help_article_revisions" and step["case"] == "legacy" or (
                    name == "admin_audit_logs" and step["route"] == "remove")
                if rows[:len(old_rows)] != old_rows or len(rows) != len(old_rows) + 1 + int(extra):
                    delta.append("append " + name)
            if name == "help_article_revisions":
                for row in rows:
                    version = row["version"]["$numberLong"]
                    if row["_id"] != row["articleId"] + ":" + version:
                        delta.append("history ID")
                if step["case"] == "legacy" and (len(rows) < 2 or rows[-2]["action"] != "BASELINE"):
                    delta.append("history baseline")
            if name == "admin_audit_logs":
                for n, log in enumerate(rows):
                    ids[log["_id"]["$oid"]] = f"audit-{n}"
            if name == "hub_beta_enrollments":
                for row in rows:
                    if not re.fullmatch(UUID, row["_id"]):
                        delta.append("enrollment ID")
                    ids[row["_id"]] = "enrollment-" + row["userId"]
            if name == "notifications" and step["route"] == "join":
                granted = [r["_id"] for r in rows if r["refId"] == self.values[side]["campaign"]]
                self.capture(side, "notification", granted[0] if len(granted) == 1 else None, "grant", delta)
        if step["route"] in ("demo", "post") and changes and data:
            name, = changes
            rows = state[name]["rows"]
            if (len(rows) != len(before[name]["rows"]) + 1 or
                    rows[-1]["_id"] != {"$oid": data["id"]} or
                    step["route"] == "post" and rows[-1]["userId"] != step["as"] or
                    int(rows[-1]["createdAt"]["$date"]["$numberLong"]) != millis(data["created_at"])):
                delta.append("insert identity/time")
        if step["route"] in ("today", "nav") and changes and data:
            row = state[next(iter(changes))]["rows"][0]
            version = step["body"]["expected_version"] + 1
            if (row["version"] != {"$numberLong": str(version)} or data["version"] != version or
                    int(row["updatedAt"]["$date"]["$numberLong"]) != millis(data["updated_at"])):
                delta.append("CAS version/time")
        if "expected_version" in step.get("body", {}) and changes and data:
            for name in ("help_articles", "changelog_entries"):
                if name in changes:
                    version = step["body"]["expected_version"] + 1
                    row = next((r for r in state[name]["rows"] if r["_id"] == data["id"]), None)
                    if not row or data["version"] != version or row["version"] != {"$numberLong": str(version)}:
                        delta.append("version " + name)
        if step["route"] == "read" and changes and data:
            old = {row["_id"]: row for row in before["notifications"]["rows"]}
            for row in state["notifications"]["rows"]:
                previous = old[row["_id"]]
                if row["_id"] == data["id"]:
                    if int(row["readAt"]["$date"]["$numberLong"]) != millis(data["read_at"]):
                        delta.append("read time")
                    if step["case"] == "legacy-field" and side == 0:
                        previous = {k: v for k, v in previous.items() if k != "legacyMarker"}
                    previous = dict(previous, readAt=row["readAt"])
                if row != previous:
                    delta.append("unexpected notification fields")
        return normalize(state, ids, self.start)

    def replay(self, ports, caches, mongo):
        login = {"routes": self.routes, "steps": [
            dict(route="login", case=user, user=user, pair=user) for user in self.suite["users"]]}
        yield from self.auth.replay(login, ports, caches, None)
        self.raw = self.auth.raw
        before = mongo("content")
        for step in self.suite["steps"]:
            route = step["route"]
            label = route + "-" + step["case"]
            delta = []
            for cache in caches:
                cache.events.clear()
            if step.get("race"):
                # Identical contenders, one committed version and one 409 per server.
                replies, losers = zip(*(self.race(p, i, route, step) for i, p in enumerate(ports)))
                conflict = compare(*losers, [])
                self.raw += not conflict
                for loser in losers:
                    expected(loser, {"http": 409}, conflict)
                yield route, "T4", step["case"] + "-conflict", conflict
            else:
                replies = [self.request(p, i, route, step) for i, p in enumerate(ports)]
            if trace(caches[0].events) != trace(caches[1].events):
                delta.append("Redis order")
            self.raw += not compare(*replies, [])
            data = [expected(reply, step, delta) for reply in replies]
            if "capture" in step:
                for i, item in enumerate(data):
                    if isinstance(item, list):
                        item = next((c for c in item if c["name"] == step["body"]["name"]), None)
                    self.capture(i, step["capture"], (item or {}).get("id"), label, delta)

            reads = (self.routes[route][2] + " " + step.get("extra", "")).split()
            local = {r: [self.request(p, i, r, step) for i, p in enumerate(ports)] for r in reads}
            states = mongo("exchange")
            self.checkpoints += 1
            snapshots = [self.state(i, step, state, before[i], data[i], delta) for i, state in enumerate(states)]
            for name in snapshots[0]:
                indexes = [s[name]["indexes"] for s in snapshots]
                if indexes[0] != indexes[1] and name not in self.indexes:
                    print("index names", name, [[idx["name"] for idx in items] for items in indexes])
                if indexes[0] or indexes[1]:
                    self.indexes[name] = [idx["name"] for idx in indexes[0]]
                for field in ("rows", "indexes"):
                    if (route, step["case"], name, field) == ("read", "legacy-field", "notifications", "rows"):
                        # state() already checked both post-images against their own originals.
                        for kt, rs in zip(*(s[name][field] for s in snapshots)):
                            if (kt["_id"] == "seed_parity" and "legacyMarker" not in kt
                                    and rs == dict(kt, legacyMarker="keep")):
                                delta.append(Confirmed("b D09 BSON notifications.seed_parity.legacyMarker"))
                                del rs["legacyMarker"]
                    diff = first_diff(*(s[name][field] for s in snapshots))
                    if diff:
                        delta.append(f"BSON {name}.{field}" + diff[1:])
            normalized = [(status, headers, compact(normalize(json.loads(body), self.ids[i], self.start)) if body else body)
                          for i, (status, headers, body) in enumerate(replies)]
            delta.extend(compare(*normalized, []))
            print(label, delta or "OK", flush=True)
            yield route, "B3/T4", step["case"], list(dict.fromkeys(delta))

            before = states[::-1]
            self.values.reverse()
            self.ids.reverse()
            for r in reads:
                cross = [self.request(p, i, r, step) for i, p in enumerate(ports)]
                self.reads += 1
                for i, pair in enumerate(((local[r][0], cross[1]), (cross[0], local[r][1]))):
                    delta = compare(*pair, [])
                    self.raw += not delta
                    expected(pair[i], {"http": 404 if r == "publicHelp" and step.get("missing") else 200}, delta)
                    self.passed[i] += not delta
                    if delta:
                        print(label, r, i, delta, flush=True)
                    yield r, ["Kotlin→Rust", "Rust→Kotlin"][i], label, delta

    def summary(self, rows):
        return [f"登录 {len(self.suite['users'])}，核签 {self.auth.pairs} 对令牌。写场景及存储检查点 {self.checkpoints}。"
                f"原始 HTTP 一致 {self.raw}/{len(rows)}。Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，"
                f"Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                "Kotlin 索引（逐次比对两端名称、有序键、唯一性和 TTL）" +
                "，".join(f"{k} [{', '.join(v)}]" for k, v in self.indexes.items()),
                *[f"`{r}` " + "、".join(s["case"] + (" ×2 并发" if s.get("race") else "")
                                      for s in self.suite["steps"] if s["route"] == r)
                  for r, cfg in self.routes.items() if cfg[0] != "GET" and r != "login"]]
