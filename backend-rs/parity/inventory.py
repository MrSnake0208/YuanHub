"""B7/T7/S5. Only inventory-facing state crosses the boundary."""
import json
import re
import secrets
import time

from catalog_images import replay_images
from account import digest, instant
from auth import compact, millis, trace
from content import Content, UUID, substitute
from ledger import outcome, response_label, result, status
from replay import Confirmed, compare, first_diff, send, upload_84, upload_difference_84

LOG = "inventory_records"
STOCK = "inventory_current"
REV = "inventory_revision"
TRASH = "inventory_deleted_records"
HISTORY = "mailbox_reserve_history"
DELIVERY = "mailbox_deliveries"
KEYS = "open_api_upload_receipts"
ACCOUNTS = "sub_accounts"
CHANGES = {"stock": [LOG, STOCK, REV], "log": [LOG], "rev": [REV], "trash": [TRASH],
           "fence": [ACCOUNTS], "reserve": [ACCOUNTS, HISTORY], "delivery": [DELIVERY], "key": [KEYS]}
TIMES = {"received_at", "effective_at", "completed_at", "updated_at"}


def key_bytes(key):
    return compact(["parity", "upload", 1735689600000, "如鸢", "fixture", 10002, key])


def hashed(data):
    return "sha256:" + digest(data)


def wire(value, reverse):
    if isinstance(value, list):
        return [wire(v, reverse) for v in value]
    if isinstance(value, dict):
        keys = reversed(value) if reverse else value
        return {k:wire(value[k], reverse) for k in keys if value[k] is not None}
    return value


def stamp(second):
    return instant(1735689600000 + second * 1000) if isinstance(second, int) else second


def normalized(value, start, key=""):
    if isinstance(value, list):
        return [normalized(v, start) for v in value]
    if isinstance(value, dict):
        if set(value) == {"$date"} and start <= int(value["$date"]["$numberLong"]) <= time.time_ns() // 1000000:
            return {"$date":{"$numberLong":"now"}}
        return {k:normalized(v, start, k) for k,v in value.items()}
    if key in TIMES and isinstance(value, str) and start <= millis(value) <= time.time_ns() // 1000000:
        return "now"
    return value


def owned(state, table, account):
    return [r for r in state[table]["rows"] if r.get("accountId") == account and r.get("userId") == "parity"]


def revision(state, account):
    return int(next((r["revision"]["$numberLong"] for r in owned(state, REV, account)), 0))


def record_ids(rows):
    return {r["recordId"] for r in rows}


class Inventory:
    race = Content.race

    def __init__(self, auth, env, suite, root):
        self.auth, self.suite, self.routes = auth, suite, suite["routes"]
        self.token = secrets.token_hex(24)
        auth.fixture.update(inventory=True, uploadHash=digest(self.token.encode()), blocked=hashed(key_bytes("blocked")))
        env.update(TZ="Asia/Shanghai", PARITY_SUITE="inventory", YUANHUB_FEATURE_DATA_SYNC="true")
        self.start = time.time_ns() // 1000000
        self.raw = self.reads = self.points = self.identities = self.receipts = 0
        self.read_bytes = [0, 0]
        self.notes, self.passed = [], [0, 0]
        self.folder = root / "kt"
        self.folder.mkdir()
        inputs = [dict(key=json.loads(key_bytes(s["key"])), body=self.body(s))
                  for s in suite["steps"] if s["route"] == "upload"]
        (self.folder / "identities.json").write_bytes(compact(inputs))
        self.jackson = None

    def body(self, step):
        if "dto" in step:
            return wire(self.suite["uploads"][step["dto"]], step.get("reverse"))
        if "doc" in step:
            records = []
            for name in step["doc"].split():
                rid, at, scope, entries = self.suite["records"][name]
                record = dict(account_id=step["account"], record_id=rid, effective_at=stamp(at),
                              record_type="reward_delta" if scope == "reward" else "stock_snapshot",
                              entity_type="item", entries=[dict(id=k, count=n, name="同名") for k,n in entries.items()])
                if scope != "reward":
                    record["snapshot_scope"] = scope
                if step.get("reverse"):
                    record["entries"].reverse()
                records.append(record)
            doc = dict(format="myshare-inventory-exchange", version=2, exported_at=stamp(0),
                       producer=dict(platform="fixture"), records=records)
            if step["route"] == "annotate":
                return dict(document=doc, expected_inventory_revision=step["version"])
            return doc
        if "command" in step or "body" in step:
            return dict(self.suite["commands"].get(step.get("command"), {}), **step.get("body", {}))

    def request(self, port, side, route, step):
        method, path = self.routes[route]
        body = self.body(step) if method != "GET" else None
        if route == "upload":
            token = self.token if "as" not in step else "invalid"
            headers = {"Idempotency-Key":step["key"]}
        else:
            actor = step.get("as", "parity") if method != "GET" else "parity"
            token = self.auth.tokens[side][actor]["token"]
            headers = {}
        headers["Authorization"] = "Bearer " + token
        if body is not None:
            headers["Content-Type"] = "application/json"
        return send(port, method, substitute(path, step), headers, None if body is None else compact(body))

    def check_identity(self, step, states, delta):
        route, account = step["route"], step["account"]
        if route == "upload":
            if self.jackson is None:
                self.jackson = iter((self.folder / "jackson.jsonl").read_bytes().splitlines())
            key = key_bytes(step["key"])
            dto = compact(self.suite["uploads"][step["dto"]])
            if (next(self.jackson), next(self.jackson)) != (key, dto):
                delta.append("S5 Jackson preimage")
            else:
                self.identities += 1
            self.notes.append(f"上传 {step['case']} 身份 / DTO 原文 {len(key)} / {len(dto)} 字节")
            if "key" in step.get("change", ""):
                expected = {"_id":hashed(key), "hash":hashed(dto), "accepted":step["http"] == 204}
                if any(expected not in s[KEYS]["rows"] for s in states):
                    delta.append("S5 receipt digest")
                else:
                    self.receipts += 1
                if expected["accepted"] and any(not any(
                    r["recordId"] == self.body(step)["records"][0]["record_id"] and r.get("sourceConnectionId") == "fixture"
                    for r in owned(s, LOG, account)) for s in states):
                    delta.append("upload binding")
        if route == "draw" and step["case"] == "use":
            expected = compact(self.suite["commands"]["draw"])
            for s in states:
                actual = [r.get("resourceRequestIdentity","").encode() for r in owned(s, LOG, account)
                          if r["recordId"] == "yuanhub:draw:use"]
                if actual != [expected]:
                    delta.append("S5 draw identity")
            self.notes.append(f"资源命令原文 {len(expected)} 字节")
        if route == "claim" and "stock" in step.get("change", ""):
            body = self.body(step)
            rid = f"yuanhub:mail:{body['expected_version']}:{body['operation_id']}"
            if "selection" in body:
                sel = body["selection"]
                raw = (",".join(map(str, sel["white_coin_mail_counts"])) + ":" + str(sel["fu_chuan_mail_count"])).encode()
                rid += ":" + digest(raw)[:32]
                self.notes.append(f"选领规范原文 {len(raw)} 字节，SHA-256 前 16 字节，回执 {len(rid.encode())} 字节")
            for s in states:
                record = next((x for x in owned(s, LOG, account) if x["recordId"] == rid), {})
                history = next((x for x in owned(s, HISTORY, account) if x.get("recordId") == rid), {})
                if not record or record.get("effectiveAt") != history.get("effectiveAt"):
                    delta.append("S5 claim identity/time")

    def state(self, step, old, state, delta):
        a = step["account"]
        change = step.get("change", "").split()
        changed = {table for k in change for table in CHANGES[k]}
        for table, data in state.items():
            if (data["rows"] != old[table]["rows"]) != (table in changed):
                delta.append("change " + table)
            if table == KEYS:
                if (len(data["rows"]) != len(old[table]["rows"]) + int(table in changed)
                        or any(r not in data["rows"] for r in old[table]["rows"])):
                    delta.append("receipt overwrite")
            else:
                for source in (old, state):
                    if len(owned(source, table, a)) != sum(r.get("accountId") == a for r in source[table]["rows"]):
                        delta.append("owner " + table)
                if ([r for r in data["rows"] if r.get("accountId") != a] !=
                        [r for r in old[table]["rows"] if r.get("accountId") != a]):
                    delta.append("foreign " + table)
        if revision(state, a) != revision(old, a) + int(REV in changed):
            delta.append("revision")
        prior, current = (owned(s, ACCOUNTS, a)[0].copy() for s in (old, state))
        if "reserve" in change:
            prior.pop("mailboxReserve", None)
            current.pop("mailboxReserve", None)
        if "fence" in change:
            prior["recruitmentFence"] = {"$numberLong":str(int(prior["recruitmentFence"]["$numberLong"]) + 1)}
        if prior != current:
            delta.append("account fence")
        if "stock" in step:
            stocks = [r for r in owned(state, STOCK, a) if r["entityType"] == "item"]
            stock = stocks[0] if len(stocks) == 1 else {}
            if {k:int(v.get("count", {}).get("$numberLong", 0)) for k,v in stock.get("entries", {}).items()} != step["stock"]:
                delta.append("stock count")
            if "baseline" in step:
                actual = [stock.get("fullBaselineAt"), stock.get("entries", {}).get("fixture_y", {}).get("listedBaselineAt")]
                if actual != [{"$date":{"$numberLong":str(millis(stamp(t)))}} for t in step["baseline"]]:
                    delta.append("baseline")
        if "doc" in step and LOG in changed:
            doc = self.body(step)
            ids = {r["record_id"] for r in doc.get("document", doc)["records"]}
            if record_ids(owned(state, LOG, a)) != record_ids(owned(old, LOG, a)) | ids:
                delta.append("record IDs")
        if step["case"] == "debit" and len(owned(state, LOG, a)) != len(owned(old, LOG, a)) + 1:
            delta.append("consumption count")
        if TRASH in changed:
            active, deleted = (old, state) if step["route"] == "delete" else (state, old)
            records = [r for r in owned(active, LOG, a) if r["recordId"] == step["id"]]
            backups = [r["record"] for r in owned(deleted, TRASH, a) if r["recordId"] == step["id"]]
            if (len(records) != 1 or len(backups) != 1 or records[0]["_id"] != backups[0]["_id"]
                    or step["id"] in record_ids(owned(deleted, LOG, a))):
                delta.append("backup identity")
        if a == "late":
            days = {(r["day"], r["type"]):r["state"] for r in owned(state, DELIVERY, a)}
            version = int(owned(state, ACCOUNTS, a)[0]["mailboxReserve"]["version"]["$numberLong"])
            if days != {(d,t):"claimed" if version == 5 or (version == 4 and d.endswith("02") and t == "coins")
                        else "pending" for d in ["2025-02-02","2025-02-03"] for t in ["coins","tickets"]}:
                delta.append("monthly deliveries")
        snapshot = normalized(state, self.start)
        for name in (LOG, TRASH, HISTORY, DELIVERY):
            for row in snapshot[name]["rows"]:
                rid = row.get("_id", {}).get("$oid", "")
                if not re.fullmatch("[0-9a-f]{24}", rid):
                    delta.append("ObjectId " + name)
                elif not rid.startswith("00000000"):
                    row["_id"]["$oid"] = "generated"
                if name == TRASH and "_id" in row["record"]:
                    if not re.fullmatch("[0-9a-f]{24}", row["record"]["_id"].get("$oid","")):
                        delta.append("backup ObjectId")
                    row["record"]["_id"]["$oid"] = "generated"
                if name == LOG and row["accountId"] == "bottles" and row["recordType"] == "consumption_delta":
                    tx = row.get("transactionId","")
                    if (not re.fullmatch("star_completion_" + UUID, tx) or row["recordId"] != "completion:"+tx+":item"
                            or row["entries"] != [{"id":"jiezhuping","count":{"$numberLong":"10"}}]):
                        delta.append("consumption identity")
                    row.update(transactionId="completion", recordId="completion:item")
        # A delete + rebuild may move a document. Only collections are unordered.
        for table in snapshot.values():
            table["rows"].sort(key=lambda r: (r.get("accountId",""), r.get("recordId",""),
                                r.get("day",""), r.get("type",""), str(r.get("version","")), str(r["_id"])))
        return snapshot

    def read(self, port, side, key, step):
        reply = self.request(port, side, key, step)
        diff = []
        data = outcome(reply, {}, diff)
        if key == "current" and data is not None:
            values = {r["entity_type"]:{k:v["count"] for k,v in r["entries"].items()} for r in data}
            if "stock" in step and values.get("item") != step["stock"]:
                diff.append("current")
            if step["account"] == "sample" and values.get("agent") != {"fixture_x":77}:
                diff.append("entity isolation")
        if key == "gains" and "gains" in step and (data or {}).get("acquired") != step["gains"]:
            diff.append("reward totals")
        if key == "firstSync" and data:
            if data["record_id"] != (None if step["case"] == "foreign" else "first"):
                diff.append("first sync")
        if key == "daily" and data:
            if data["monthly_coins"] != 90 or data["monthly_claimed"] != (step["case"] in ("monthly-late","monthly-retry","remaining")):
                diff.append("daily claim")
        if key == "records" and data:
            rows = data["items"]
            if len(rows) != data["total"] or len({r["record_id"] for r in rows}) != len(rows):
                diff.append("record count")
            if step["account"] == "linked":
                pair = {r["record_id"]:r.get("paired_record_id") for r in rows}
                if pair.get("upgrade:upgrade_one:item") != "upgrade:upgrade_one:undo:item":
                    diff.append("undo pair")
        if key == "mail" and "mail" in step and data:
            if [data["version"], [m["count"] for m in data["white_coin_mails"]], data["fu_chuan_mail_count"]] != step["mail"]:
                diff.append("reserve slots")
        if key == "history" and data:
            rows = data["entries"]
            if step["account"] == "late" and [r["effective_at"] for r in rows if r["kind"] == "accrual"] != [
                    "2025-02-01T21:00:00Z","2025-02-02T21:00:00Z"]:
                diff.append("Shanghai 05:00")
            if step["account"] == "mail" and any(r["claim_deleted"] for r in rows) != (step["case"] in ("claim","deleted") and step["route"] != "restore"):
                diff.append("deleted receipt")
        return reply, diff

    def compare(self, pair, delta, write=False):
        self.raw += not compare(*pair, [])
        if write:
            pair = [(s,h,compact(normalized(json.loads(b),self.start)) if b else b) for s,h,b in pair]
        diff = compare(*pair, [])
        if diff != ["bytes"]:
            delta.extend(diff)

    def replay(self, ports, caches, mongo):
        users = self.suite["users"]
        login = dict(routes=self.routes, steps=[dict(route="login",case=u,user=u,pair=u) for u in users])
        yield from self.auth.replay(login, ports, caches, None)
        self.raw = self.auth.raw
        before = mongo("inventory")
        self.notes.append("删除备份索引数 " + " / ".join(str(len(s[TRASH]["indexes"])) for s in before))
        for spec in self.suite["steps"]:
            step = {"account":"sample", **spec}
            route, case, account = step["route"], step["case"], step["account"]
            label = route + "-" + case
            delta = []
            for cache in caches:
                cache.events.clear()
            if step.get("race"):
                def order(r):
                    return (status(r), (result(r).get("data") or {}).get("duplicates",0))
                replies, seconds = zip(*(sorted(self.race(p,i,route,step), key=order) for i,p in enumerate(ports)))
                diff = []
                for r in seconds:
                    data = outcome(r, {}, diff)
                    if route == "import" and (not data or data["duplicates"] != 1 or data["accepted"] != 0):
                        diff.append("race duplicate")
                self.compare(seconds, diff, True)
                self.notes.append(label + " 并发第二响应 " + " / ".join(response_label(r) for r in seconds))
                yield route, "T7", case+"-second", diff
            else:
                replies = [self.request(p,i,route,step) for i,p in enumerate(ports)]
            if trace(caches[0].events) != trace(caches[1].events):
                delta.append("Redis order")
            expected = upload_84(step,self.routes[route])
            for i,r in enumerate(replies):
                data = outcome(r, dict(step,http=expected) if i and expected else step, delta)
                if "doc" in step and step.get("http",200) == 200 and route != "preview":
                    fields = ("accepted","duplicates","history_only","superseded")
                    if [(data or {}).get(k) for k in fields] != step.get("receipt",[1,0,0,0]):
                        delta.append("import receipt")
                if route == "preview" and (not data or not data["can_confirm"] or data["expected_inventory_revision"] != 4):
                    delta.append("preview baseline")
                if route == "upload" and r[2]:
                    delta.append("upload body")
            if upload_difference_84(step,self.routes[route],replies):
                delta.append(Confirmed("b D84 upload 422/409"))
            else:
                self.compare(replies, delta, True)
            keys = ["current","records","gains"]
            if account in ("mail","late","legacy"):
                keys += ["mail","history"]
            if account == "late":
                keys.append("daily")
            if account == "draw":
                keys.append("balances")
            if account == "upload":
                keys.append("firstSync")
            if account == "sample":
                keys.append("summary")
            local = [[self.read(p,i,k,step) for i,p in enumerate(ports)] for k in keys]
            states = mongo("swapInventory")
            self.points += 1
            self.check_identity(step, states, delta)
            snapshots = [self.state(step,b,s,delta) for b,s in zip(before, states)]
            for name in snapshots[0]:
                diff = first_diff(*(s[name] for s in snapshots))
                if diff:
                    delta.append("BSON " + name + diff[1:])
            if case.endswith("rollback") or delta or step.get("race"):
                self.notes.append(label + " " + " / ".join(response_label(r) for r in replies))
            if case.endswith("rollback"):
                unchanged = [sum(s[k]["rows"] == b[k]["rows"] for k in s) for s,b in zip(states,before)]
                self.notes.append(f"{label} 不变集合 {unchanged[0]}/8、{unchanged[1]}/8")
            print(label, [status(r) for r in replies], delta or "OK", flush=True)
            yield route, "B7/T7/S5", case, list(dict.fromkeys(delta))
            before = states[::-1]
            for key, originals in zip(keys,local):
                cross = [self.read(p,i,key,step) for i,p in enumerate(ports)]
                self.reads += 1
                for i, pair in enumerate(((originals[0],cross[1]),(cross[0],originals[1]))):
                    diff = pair[0][1] + pair[1][1]
                    self.read_bytes[i] += pair[0][0] == pair[1][0]
                    self.compare([r[0] for r in pair], diff)
                    self.passed[i] += not diff
                    if diff:
                        print(label, key, i, diff, flush=True)
                    yield key, ["Kotlin→Rust","Rust→Kotlin"][i], label, list(dict.fromkeys(diff))

        yield from replay_images(self, ports, mongo, operator=False)

    def summary(self, rows):
        return [f"登录 2，核签 {self.auth.pairs} 对令牌。检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}，"
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                f"双向回读原始 HTTP 一致 {self.read_bytes[0]}/{self.reads}、{self.read_bytes[1]}/{self.reads}。"
                f"上传键和 DTO 原文匹配 {self.identities} 对，双端新增回执摘要匹配 {self.receipts} 对。",
                *self.notes, *[f"`{r}` " + "、".join(s["case"] for s in self.suite["steps"] if s["route"] == r)
                for r in self.routes if any(s["route"] == r for s in self.suite["steps"])]]
