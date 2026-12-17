"""B5/B6, T6 and S4. Exchange documents only. Preview caches stay with their issuer."""
import json
import re
import time

from auth import compact, millis, trace
from content import Content, UUID, substitute
from isolation import HERE
from replay import Confirmed, compare, first_diff, send

GROUPS = {
    "level_catalog level_catalog_revisions": "importLevel editLevel archive",
    "hub_ledger_plan": "createPlan editPlan deletePlan",
    "hub_ledger_purchases": "buy",
    "redeem_codes redeem_code_records": "createCode editCode mark undo",
    "activity_calendar_events activity_calendar_subscriptions activity_calendar_private_items":
        "preview commit classPreview classCommit subscribe private remove",
    "achievement_archives bond_archives bond_catalogs": "achPatch achPreview achConfirm yuanPatch bondPatch bondPreview bondConfirm",
    "stronghold_record": "save",
    "inventory_records": "year",
}
RANDOM = {"redeem_codes":"rc_", "redeem_code_records":"rcr_", "activity_calendar_private_items":"pci_",
          "activity_calendar_subscriptions":"acs_", "achievement_archives":"ach_"}
DATES = {"created_at", "updated_at", "occurred_at", "catalog_version", "generated_at",
         "state_updated_at", "progress_updated_at"}
TOKEN = re.compile(rb'"preview_token"\s*:\s*"([a-z0-9_-]+)"')


def result(reply):
    return json.loads(reply[2]) if reply[2] else {}


def status(reply):
    return reply[0] if reply[0] != 200 else result(reply).get("status_code")


def response_label(reply):
    code = result(reply).get("error", {}).get("code", "")
    suffix = " " + code if isinstance(code, str) and re.fullmatch("[a-z_]{1,48}", code) else ""
    return f"{reply[0]} ({status(reply)})" + suffix


def rollback_78(step, route, pair):
    targets = {
        "importLevel": ["POST", "/v1/admin/level-catalog/import/commit"],
        "buy": ["PUT", "/hub/ledger/purchases"],
        "mark": ["PUT", "/v1/redeem-codes/test/redemption?account_id=$account"],
        "subscribe": ["PUT", "/v1/activity-calendar/subscriptions/old"],
        "achPatch": ["PATCH", "/v1/achievements/records/test"],
        "bondPatch": ["PATCH", "/v1/bonds/battle/records/$battle"],
    }
    key = step["route"]
    if (step["case"] != "rollback" or not step.get("failure") or targets.get(key) != route
            or step.get("as", "parity") != "parity" or pair[0][1] != pair[1][1]):
        return False
    if key == "importLevel":
        if [r.get("id") for r in step["body"]] != ["lvl_block"]:
            return False
    elif step.get("account") != "blocked":
        return False
    kt = (200, dict(status_code=500, message="服务暂时不可用，请稍后再试"))
    rs = (503, dict(error=dict(code="service_unavailable", message="服务暂时不可用，请稍后重试")))
    if key in ("achPatch", "bondPatch"):
        kt = (500, dict(error=dict(code="internal_error", message="Unexpected server error")))
    if key == "buy":
        rs = (200, dict(status_code=503, message="服务暂时不可用，请稍后重试"))
    return [(r[0], result(r)) for r in pair] == [kt, rs]


def redeem_replay_84(step, route, first, second):
    if (route != ["PUT", "/v1/redeem-codes/test/redemption?account_id=$account"]
            or step != dict(route="mark", case="first", race=True,
                            change="redeem_code_records sub_accounts", read="codes")):
        return False
    conflict = dict(error=dict(code="redeem_code_conflict", message="记录正在被修改，请刷新后重试"))
    success = dict(status_code=200, data=dict(code_id="test", redeemed=True))
    return (second[0][0] == 409 and result(second[0]) == conflict and second[0][1] == second[1][1]
            and second[1] == first[1] and all(r[0] == 200 and result(r) == success for r in first))


def outcome(reply, step, delta):
    http = step.get("http", 200)
    if step.get("failure"):
        if status(reply) not in (500, 503):
            delta.append("expected storage failure")
    elif reply[0] != http or http == 200 and status(reply) != step.get("code", 200):
        delta.append(f"unexpected {reply[0]}/{status(reply)}")
    return result(reply).get("data")


def normalized(obj, ids, start, key=""):
    if isinstance(obj, list):
        return [normalized(x, ids, start, key) for x in obj]
    if isinstance(obj, dict):
        if set(obj) == {"$date"} and start <= int(obj["$date"]["$numberLong"]) <= time.time_ns() // 1000000:
            return {"$date":{"$numberLong":"now"}}
        return {k:normalized(v, ids, start, k) for k,v in obj.items()}
    if isinstance(obj, str):
        if key in DATES and obj.endswith("Z") and start <= millis(obj) <= time.time_ns() // 1000000:
            return "now"
        if key == "message" and obj.startswith("方案不存在: "):
            plan = obj.removeprefix("方案不存在: ")
            return "方案不存在: " + ids.get(plan, plan)
        return ids.get(obj, obj)
    if key in ("id", "content_id") and isinstance(obj, int):
        return ids.get(str(obj), obj)
    return obj


class Ledger:
    race = Content.race

    def __init__(self, auth, env, suite, root):
        self.auth, self.suite = auth, suite
        other = json.loads((HERE / "progress.json").read_text())
        for k in ("routes", "documents"):
            suite[k].update(other[k])
        suite["steps"].extend(other["steps"])
        self.routes = suite["routes"]
        env.update(TZ="Asia/Shanghai")
        auth.fixture.update(ledger=True)
        rules = json.loads((root / "BOOT-INF/classes/bond/battle-bonds.json").read_text())
        battle = next(e["bond_id"] for e in rules["entries"] if "如鸢" in e.get("games", ["如鸢"]))
        self.values = [dict(battle=battle, plan="missing", private="missing", suffix="") for _ in range(2)]
        self.ids, self.issued = [{}, {}], [{}, {}]
        self.raw = self.points = self.reads = 0
        self.start = time.time_ns() // 1000000
        self.passed, self.notes = [0, 0], []

    def request(self, port, side, route, step):
        method, path = self.routes[route]
        values = dict(self.values[side], account="sample")
        values.update(step)
        actor = step.get("as", "parity")
        headers = {"Authorization":"Bearer " + self.auth.tokens[side][actor]["token"]}
        owner = values["account"]
        bond = dict(account_id=owner, expected_revision=0, catalog_version="test", triggered=True)
        body = {
            "buy":dict(account_id=owner, game="ru", content_id=4294967297, quota_key="test"),
            "achPatch":dict(account_id=owner, expected_revision=0),
            "bondPatch":bond, "yuanPatch":bond,
            "save":dict(schema_version=1, expected_revision=0, levels={"广陵":{"商行":1}}, active={"广陵":"商行"}),
        }.get(route, {})
        if isinstance(step.get("body"), dict):
            body.update(step["body"])
        if "doc" in step:
            key = step["doc"]
            doc = self.suite["documents"][key]
            if key in ("event", "class"):
                body["json"] = compact(doc).decode() + (" " if step.get("alter") else "")
            else:
                body.update(account_id=owner, strategy="use_file",
                            document=dict(reversed(doc.items())) if step.get("alter") else doc)
            if "use" in step:
                issued = self.issued[1-side if step.get("peer") else side].get(key, {})
                body["preview_token"] = issued.get("preview_token", "missing")
                if key in ("achievement", "bond"):
                    body.update(expected_revision=issued.get("expected_revision", 0),
                                catalog_version=issued.get("catalog_version", "missing"))
        payload = None
        if body or "body" in step:
            if isinstance(step.get("body"), list):
                body = step["body"]
            payload = substitute(compact(body).decode(), values).encode()
            headers["Content-Type"] = "application/json"
        return send(port, method, substitute(path, values), headers, payload)

    def capture(self, i, step, reply, data, delta):
        if step["route"] in ("createPlan", "private") and data:
            key = "plan" if step["route"] == "createPlan" else "private"
            self.values[i][key] = data["id"]
        if "issue" not in step:
            return
        key = step["issue"]
        data = data or {}
        raw = TOKEN.findall(reply[2])
        personal = key in ("achievement", "bond")
        pattern = key + "_preview_" + UUID if personal else "[0-9a-f]{64}"
        token = data.get("preview_token", "")
        if not re.fullmatch(pattern, token) or raw != [token.encode()]:
            delta.append("S4 token bytes")
        elif personal:
            self.ids[i][token] = key + "-token"
            if data.get("affected") != step.get("affected", 1):
                delta.append("preview affected")
        elif data.get("ready") != 1:
            delta.append("preview ready")
        self.issued[i][key] = data

    def state(self, i, step, before, state, delta, successes):
        ids = self.ids[i]
        route = step["route"]
        names = next(k.split() for k,v in GROUPS.items() if route in v.split())
        changes = step.get("change", "").split()
        for name, table in state.items():
            old, rows = before[name]["rows"], table["rows"]
            if (old != rows) != (name in changes):
                delta.append("change " + name)
            if name == "sub_accounts":
                expected = []
                for account in old:
                    if name in changes and account["_id"] == step.get("account", "sample"):
                        count = int(account["recruitmentFence"]["$numberLong"]) + successes
                        account = dict(account, recruitmentFence={"$numberLong":str(count)})
                    expected.append(account)
                if expected != rows:
                    delta.append("account fence")
            if name == "bond_catalogs" and name in changes:
                fence = int(old[0]["writeFence"]["$numberLong"]) + successes
                if rows != [dict(old[0], writeFence={"$numberLong":str(fence)})]:
                    delta.append("bond fence")
                continue
            if name not in names:
                continue
            for n,row in enumerate(rows):
                rid = row["_id"]
                if isinstance(rid, dict) and "$oid" in rid:
                    if rid["$oid"] != "1234567890abcdef12345678":
                        ids.setdefault(rid["$oid"], f"{name}-{n}")
                elif name in RANDOM and rid not in ("test", "ach_old"):
                    if not re.fullmatch(RANDOM[name]+UUID, rid):
                        delta.append("ID " + name)
                    ids.setdefault(rid, f"{name}-{n}")
                if name == "hub_ledger_plan" and row.get("customPackages"):
                    embedded = row["customPackages"][0].get("_id")
                    if (not embedded or embedded != row["cartItems"][0]["contentId"]
                            or embedded != row["updatedAt"]["$date"]):
                        delta.append("embedded ID")
                    else:
                        ids[embedded["$numberLong"]] = "custom"
                if name == "stronghold_record" and "expected_revision" in row["payloadJson"]:
                    delta.append("stored expected revision")
            if name in changes and name in ("achievement_archives", "bond_archives", "stronghold_record"):
                owner = step.get("account", "sample")
                previous = next((r for r in old if r["accountId"] == owner), {})
                row = next((r for r in rows if r["accountId"] == owner), {})
                key = "revision" if name == "stronghold_record" else "version"
                default = 0 if key == "revision" else -1
                version = int(previous.get(key, {}).get("$numberLong", default))
                if row.get(key) != {"$numberLong":str(version+1)} or row.get("userId") != "parity":
                    delta.append("owner/version " + name)
            if step.get("race") and name in changes and len(rows) != len(old) + 1:
                delta.append("first write count " + name)
        return normalized({k:state[k] for k in [*names, "sub_accounts"]}, ids, self.start)

    def compare(self, pair, delta, ids=None):
        self.raw += not compare(*pair, [])
        replies = []
        for i,r in enumerate(pair):
            obj = result(r)
            if ids is not None:
                obj = normalized(obj, ids[i], self.start)
            elif isinstance(obj.get("data"), dict) and "generated_at" in obj["data"]:
                # Only the year-review clock changes while reading the same documents.
                stamp = obj["data"]["generated_at"]
                obj["data"]["generated_at"] = normalized(stamp, {}, self.start, "generated_at")
            replies.append((r[0], r[1], compact(obj)))
        # JSON compares numeric values. Canonical EJSON above also preserves BSON types.
        diff = compare(*replies, [])
        if diff != ["bytes"]:
            delta.extend(diff)

    def read(self, port, i, route, step):
        args = {k:v for k,v in step.items() if k in ("account", "year")}
        reply = self.request(port, i, route, args)
        delta = []
        missing = route == "subscription" and step.get("failure")
        data = outcome(reply, {"http":404} if missing else {}, delta)
        if route == "bond" and step["case"] in ("own", "legacy") and data:
            if data["summary"]["triggered_count"] != 1 or data["battle_summary"]["triggered_count"] != 1:
                delta.append("bond summary")
        if route == "ach" and step["route"] in ("bondConfirm", "yuanPatch") and data:
            expected = 1 if step["route"] == "bondConfirm" else 0
            if data["linked_metrics"][0]["value"] != expected:
                delta.append("linked achievement")
        if route == "ach" and step["case"] in ("legacy", "own") and step["route"] != "bondConfirm":
            rows = (data or {}).get("records", [])
            progress = 1.25 if step["case"] == "legacy" else 9007199254740991
            if len(rows) != 1 or rows[0].get("completed_on") != "2024-02-29" or rows[0].get("progress") != progress:
                delta.append("archive precision/date")
        if route == "events":
            events = {x["id"]:x for x in (data or {}).get("items", [])}
            if events.get("old", {}).get("start_date") != "2024-01-01":
                delta.append("legacy local date")
            if step["route"] == "commit" and step["case"] == "peer":
                imported = next((v for k,v in events.items() if k.startswith("evt_import_")), {})
                if (imported.get("start_at") != "2024-12-30T20:00:00Z"
                        or imported.get("end_at") != "2024-12-31T19:59:00Z"):
                    delta.append("Tokyo offset")
        if route == "year" and data:
            inv = data["inventory"]
            if step["case"] == "partition":
                if inv["status"] != "unavailable" or data["records"]["status"] != "ready":
                    delta.append("partition isolation")
            else:
                prior = step["year"] == "2024"
                if ((inv.get("data") or {}).get("baijinbi") != (9007199254740991 if prior else 0)
                        or (data["records"].get("data") or {}).get("months") != [1]+[0]*10+[int(prior)]):
                    delta.append("Shanghai year bounds")
        if route == "events" and step["case"] == "first":
            level = next((x for x in (data or {}).get("items", []) if x.get("source_type") == "LEVEL"), {})
            if level.get("start_at") != "2024-12-30T21:00:00Z" or level.get("end_at") != "2024-12-31T20:59:00Z":
                delta.append("05:00 Shanghai")
        if route == "items" and step["case"] in ("monthly","leap","series"):
            expected = ["2023-12-31","2024-01-31","2024-02-29"]
            count = {"monthly":3,"leap":2,"series":0}[step["case"]]
            if [x["date"] for x in (data or {}).get("items", [])] != expected[:count]:
                delta.append("monthly dates")
        return reply, delta

    def replay(self, ports, caches, mongo):
        login = dict(routes=self.routes, steps=[dict(route="login",case=u,user=u,pair=u) for u in self.suite["users"]])
        yield from self.auth.replay(login, ports, caches, None)
        self.raw = self.auth.raw
        before = mongo("ledger")
        for step in self.suite["steps"]:
            route, case = step["route"], step["case"]
            label = route + "-" + case
            delta = []
            for cache in caches:
                cache.events.clear()
            successes = [1,1]
            replayed = False
            if step.get("race"):
                contenders = [sorted(self.race(p,i,route,step), key=status) for i,p in enumerate(ports)]
                replies, other = zip(*contenders)
                race_diff = []
                self.compare(other, race_diff, self.ids)
                for i,r in enumerate(other):
                    if status(r) not in ([200,409] if route in ("buy","mark","importLevel") else [409]):
                        race_diff.append(f"race {r[0]}/{status(r)}")
                    successes[i] += int(status(r) == 200)
                replayed = redeem_replay_84(step, self.routes[route], replies, other)
                if replayed:
                    # A read after a write conflict returns the original result without a second fence.
                    successes[1] = 1
                self.notes.append(f"{label} 并发第二响应 " + " / ".join(response_label(r) for r in other))
            else:
                replies = [self.request(p,i,route,step) for i,p in enumerate(ports)]
            traces = []
            for cache, values in zip(caches, self.values):
                events = trace(cache.events)
                if route in ("editPlan", "deletePlan"):
                    # AccessLimit uses the actual URI, including the writer's ObjectId.
                    suffix = b"/hub/ledger/plan/" + values["plan"].encode()
                    events = [(op, k.removesuffix(suffix) + b"/hub/ledger/plan/{id}" if k.endswith(suffix) else k, n)
                              for op,k,n in events]
                traces.append(events)
            if traces[0] != traces[1]:
                delta.append("Redis order")
            for i,r in enumerate(replies):
                data = outcome(r, step, delta)
                self.capture(i, step, r, data, delta)
            if "issue" in step:
                tokens = [TOKEN.findall(r[2]) for r in replies]
                same = tokens[0] == tokens[1]
                if same != (step["issue"] in ("event","class")):
                    delta.append("S4 token equality")
                self.notes.append(f"{label} 令牌字节 " + "/".join(str(len(t[0]) if t else 0) for t in tokens)
                                  + (" 相同" if same else " 不同"))
            if step.get("failure") or "use" in step or step.get("http") == 409:
                self.notes.append(label + " " + " / ".join(response_label(r) for r in replies))
            reads = step.get("read","").split()
            local = [[self.read(p,i,key,step) for i,p in enumerate(ports)] for key in reads]
            states = mongo("swapLedger")
            self.points += 1
            if step.get("failure"):
                unchanged = [sum(s[k]["rows"] == before[i][k]["rows"] for k in s) for i,s in enumerate(states)]
                self.notes.append(f"{label} 回滚不变集合数 {unchanged[0]}/{len(states[0])}、{unchanged[1]}/{len(states[1])}")
            snapshots = [self.state(i,step,before[i],s,delta,successes[i]) for i,s in enumerate(states)]
            for name in snapshots[0]:
                diff = first_diff(*(s[name] for s in snapshots))
                if diff:
                    delta.append("BSON " + name + diff[1:])
            http = []
            self.compare(replies, http, self.ids)
            if http and not delta and rollback_78(step, self.routes[route], replies):
                delta.append(Confirmed("b D78 " + ", ".join(http)))
            else:
                delta.extend(http)
            if step.get("race"):
                if replayed and not delta:
                    records = [s["redeem_code_records"]["rows"] for s in states]
                    if all(len(rows) == 1 and rows[0]["userId"] == "parity" and rows[0]["accountId"] == "sample"
                           and rows[0]["codeId"] == "test" and rows[0]["game"] == "如鸢" for rows in records):
                        race_diff = [Confirmed("b D84 redeem_code_conflict 409/200, one record and fence")]
                print(label, "race", race_diff or "OK", flush=True)
                yield route, "T6", case+"-second", race_diff
            print(label, [status(r) for r in replies], delta or "OK", flush=True)
            yield route, "S4" if "doc" in step else "B5/B6/H5", case, list(dict.fromkeys(delta))
            before = states[::-1]
            self.ids.reverse()
            self.values.reverse()
            for key, originals in zip(reads,local,strict=True):
                cross = [self.read(p,i,key,step) for i,p in enumerate(ports)]
                self.reads += 1
                for i, pair in enumerate(((originals[0],cross[1]),(cross[0],originals[1]))):
                    diff = pair[0][1] + pair[1][1]
                    self.compare([r[0] for r in pair], diff)
                    self.passed[i] += not diff
                    if diff:
                        print(label, key, i, diff, flush=True)
                    yield key, ["Kotlin→Rust","Rust→Kotlin"][i], label, list(dict.fromkeys(diff))

    def summary(self, rows):
        return [f"登录 {len(self.suite['users'])}，核签 {self.auth.pairs} 对令牌。检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}，"
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                *self.notes, *[f"`{r}` " + "、".join(s["case"] for s in self.suite["steps"] if s["route"] == r)
                  for r in self.routes if any(s["route"] == r for s in self.suite["steps"])]]
