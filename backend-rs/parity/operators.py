"""B7/T7/S5/T8. Only the two marked business databases and private test volumes cross sides."""
import hashlib
import json
import re
import secrets
import time
import uuid

from catalog_images import replay_images
from account import digest, instant
from auth import compact, millis, trace
from content import Content, UUID, substitute
from inventory import ACCOUNTS, KEYS, LOG, REV, STOCK, hashed, owned, revision, stamp, wire
from isolation import ICON
from ledger import outcome, response_label, result, status
from media import MEDIA, Media, files, multipart
from replay import Confirmed, compare, first_diff, receipt_difference_80, send, upload_84, upload_difference_84

TABLES = dict(current="operator_current", records="operator_records", tags="operator_organization",
              corrections="operator_correction_records", audit="operator_v3_import_records",
              reviews="operator_scan_reviews", upgrade="operator_upgrade_transaction", reset="operator_reset_transactions",
              stars="star_state_current", slots="star_loadout_current", points="star_recovery_points",
              sync="star_inventory_syncs", receipt="star_completion", workspace="operator_reserve_workspaces",
              training="operator_training_receipts", campaign="operator_panel_contribution",
              submissions="operator_panel_contribution_submission", media="hub_media", key=KEYS, fence=ACCOUNTS)
GROUPS = [
    ("import patch upload", "current records"),
    ("organize", "tags"),
    ("upgradePreview upgrade undoUpgrade", "current stock log"),
    ("resetPreview reset undoPreview undoReset", "current stock log resets"),
    ("save wear rebuild", "stars slots points"),
    ("consume", "stars context stock log receipt"),
    ("sync local", "stars slots points status"),
    ("plan claim result dispatch finish", "training tool"),
    ("scan close", "current reviews"),
    ("config submit review", "overview mine queue"),
]
TIMES = {"updated_at", "created_at", "reviewed_at", "claimed_at", "received_at", "effective_at",
         "undone_at", "completed_at", "server_now", "expires_at", "imported_at"}
ACCOUNTS_FOR = {"upload":"upload", "consume":"bottles", "scan":"scan", "close":"scan", "sync":"sync", "local":"sync",
                **dict.fromkeys(("plan","claim","result","dispatch","finish"), "train")}


def difference_79(step, route, pair):
    targets = {
        "import": ("POST", "/v1/operator/import", "sample", {"id":"blocked"}),
        "organize": ("PUT", "/v1/operator/organization?account_id=$account", "blocked", {}),
        "upgrade": ("POST", "/v1/operator/upgrades/execute", "sample", {"key":"blocked"}),
        "reset": ("POST", "/v1/operator/resets/execute", "sample", {"key":"blocked"}),
        "claim": ("POST", "/open-api/operator/training-run/batches", "train",
                  {"body":{"execution_id":"00000000-0000-4000-8000-000000000030"}}),
        "scan": ("POST", "/open-api/operator/scan-import/commit", "scan", {"id":"blocked"}),
    }
    key = step["route"]
    if key not in targets or pair[0][1] != pair[1][1]:
        return False
    method, path, account, fixture = targets[key]
    if route != [method,path]:
        return False
    def error(code, message):
        return dict(error=dict(code=code, message=message, record_id=None, entry_id=None,
                               operator_id=None, field_path=None))
    kt = (200, dict(status_code=500, message="服务暂时不可用，请稍后再试"))
    rs = (503, error("service_unavailable","服务暂时不可用，请稍后重试"))
    if step != dict(route=key, account=account, case="rollback", failure=True, **fixture):
        return False
    elif key == "upgrade":
        kt = (409, error("inventory_state_stale","Inventory state has changed"))
    return [(r[0],result(r)) for r in pair] == [kt,rs]


def difference_80(step, route, first, second):
    targets = {
        "import": ("/v1/operator/import", dict(account="sample", case="first", level=5,
                   change="current records", extraFence="D48")),
        "scan": ("/open-api/operator/scan-import/commit", dict(account="scan", case="first", item="accepted",
                 change="current corrections audit", extraFence="D48")),
        "upgrade": ("/v1/operator/upgrades/execute", dict(account="sample", case="execute", key="increase",
                    change="current corrections stock upgrade", extraFence="D49")),
    }
    key = step["route"]
    if key not in targets:
        return False
    path, fields = targets[key]
    if route != ["POST", path] or step != dict(route=key, race=200, **fields):
        return False
    kt, rs = second
    if kt[1] != rs[1] or rs[1] != first[1][1] or status(rs) != 200:
        return False
    data = result(rs).get("data")
    if not isinstance(data,dict):
        return False
    if key == "upgrade":
        return (re.fullmatch("upgrade_[0-9a-f]{32}", data.get("transaction_id",""))
                and kt[0] == 409 and result(kt) == dict(error=dict(code="inventory_state_stale",
                message="Inventory state has changed", record_id=None, entry_id=None, operator_id=None,
                field_path=None)) and result(rs) == result(first[1]))
    if key == "import" and [data.get(k) for k in ("accepted","duplicates","superseded")] != [0,1,0]:
        return False
    if key == "scan" and [item.get("status") for item in data.get("items",[])] != ["unchanged"]:
        return False
    return kt[0] == 200 and result(kt) == dict(status_code=500, message="服务暂时不可用，请稍后再试")


def key_bytes(key):
    return compact(["parity", "upload", 1735689600000, "如鸢", "fixture", 20002, key])


def java_uuid(data):
    return str(uuid.UUID(bytes=hashlib.md5(data).digest(), version=3))


def normalize(value, ids, start, key=""):
    if isinstance(value, list):
        return [normalize(v, ids, start) for v in value]
    if isinstance(value, dict):
        if set(value) == {"$date"}:
            offset = 1800000 if key == "expiresAt" else 0
            if start <= int(value["$date"]["$numberLong"]) - offset <= time.time_ns() // 1000000:
                return {"$date":{"$numberLong":"now+" + str(offset)}}
        return {k:normalize(v, ids, start, k) for k,v in value.items()}
    if isinstance(value, str):
        if key in TIMES and value.endswith("Z"):
            offset = 60000 if key == "expires_at" else 0
            if start <= millis(value) - offset <= time.time_ns() // 1000000:
                return "now+" + str(offset)
        if value in ids:
            return ids[value]
        if key in ("recordId","transactionId","record_id","transaction_id","requestIdentity","storagePath","_id"):
            for raw, label in ids.items():
                if raw in value:
                    value = value.replace(raw, label)
    return value


class Operators:
    race = Content.race
    exchange = Media.exchange

    def __init__(self, auth, env, suite, root):
        self.auth, self.suite, self.routes = auth, suite, suite["routes"]
        self.tokens = {k:secrets.token_hex(24) for k in ("upload","train","sync","scan")}
        blocked = {s["route"]:s.get("body",{}) for s in suite["steps"] if s["case"] == "rollback"}
        auth.fixture.update(operator=True, grants={k:hashed(v.encode()) for k,v in self.tokens.items()},
                            blocked=hashed(key_bytes("blocked")), blockedScan=blocked["sync"]["scan_id"],
                            blockedTraining=blocked["claim"]["execution_id"])
        env.update(TZ="Asia/Shanghai", PARITY_SUITE="operator", YUANHUB_FEATURE_DATA_SYNC="true",
                   YUANHUB_FEATURE_SYNC_DOWNLOAD="true", YUANHUB_FEATURE_TASK_EXECUTION="true")
        self.start = time.time_ns() // 1000000
        self.raw = self.points = self.reads = self.identities = self.receipts = 0
        self.passed, self.notes, self.ids = [0,0], [], [{},{}]
        self.dirs = [root / side / "data" for side in ("kt","rs")]
        self.folder = root / "kt"
        self.folder.mkdir()
        inputs = [dict(key=json.loads(key_bytes(s["key"])), body=wire(suite["uploads"][s["dto"]],s.get("reverse")))
                  for s in suite["steps"] if s["route"] == "upload"]
        (self.folder / "identities.json").write_bytes(compact(inputs))
        self.jackson = None
        self.values = [dict(start=instant(self.start-3600000), end=instant(self.start+3600000),
                            past=instant(self.start-7200000), upgradeId="missing", resetId="missing",
                            run="missing", ticket="missing", execution="00000000-0000-4000-8000-000000000031",
                            scanId=suite["commands"]["sync"]["scan_id"],
                            submission=java_uuid(("parity:"+suite["commands"]["submit"]["request_id"]).encode()))
                       for _ in range(2)]

    def body(self, step, i):
        route, account = step["route"], step["account"]
        cmds, v = self.suite["commands"], self.values[i]
        if route == "upload":
            return wire(self.suite["uploads"][step["dto"]],step.get("reverse"))
        if route in ("import","scan"):
            scan = route == "scan"
            entry = dict(level=step.get("level",5))
            entry.update(dict(operator_id="unit",name="合成") if scan else dict(id="unit",elite=1,starLevel=1))
            at = v["end"] if step.get("future") else stamp(step.get("at",1))
            row = dict(account_id="local" if scan else account,record_id=step.get("id","first"),
                       record_type="operator_snapshot",game="如鸢",effective_at=at,
                       snapshot_scope=step.get("scope","listed" if scan or "at" in step else "full"),entries=[entry])
            doc = dict(format="myshare-operator-exchange",version=3 if scan else 2,exported_at=at,
                       producer=dict(platform="fixture",version="1"),records=[row])
            if scan:
                row.update(source_kind="scan")
                doc.update(accounts=[dict(id="local",name="合成",game_scope="如鸢")])
            return doc
        body = dict(cmds.get(route,{}))
        if route in ("save","rebuild"):
            inventory = []
            for name, level, *stage in step["stones"]:
                stone = dict(instance_id=name,kind="main",name="天府",quality="orange",level=level)
                if stage:
                    stone.update(breakthrough_stage=stage[0])
                inventory.append(stone)
            body.update(expected_generation=step.get("gen",0),expected_revision=step.get("rev",0),inventory=inventory,
                        plan_targets={},experience=dict(orange=1,purple=0,white=0),bag={})
            if route == "rebuild":
                body.update(reason="pre_ocr_rebuild")
        if route == "local":
            doc = dict(cmds["sync"],scan_id=step["id"],experience=dict(cmds["sync"]["experience"],orange=step.get("orange",1)))
            body.update(document=doc,game="如鸢",source_format="local-ocr",
                        expected_generation=step.get("gen",0),expected_revision=step.get("rev",0))
        if route == "consume" and step.get("reverse"):
            body["stars"] = list(reversed(body["stars"]))
        if route == "upgrade":
            body.update(cmds["upgradePreview"],expected_inventory_revision=0)
        if route == "undoReset":
            body.update(cmds["undoPreview"])
        if route in ("reset","upgrade","undoReset"):
            body["preview_token"] = v.get("preview","missing")
        body.update(step.get("body",{}))
        return json.loads(substitute(compact(body).decode(),v)) if body else None

    def request(self, port, side, route, step):
        method, path = self.routes[route]
        actor = step.get("as","parity") if method != "GET" else "parity"
        if path.startswith("/open-api"):
            token = self.tokens[step["account"]] if actor != "invalid" else "invalid"
        else:
            token = self.auth.tokens[side][actor]["token"]
        headers = {"Authorization":"Bearer "+token}
        if route == "image" and step["case"] == "replay":
            headers["Range"] = "bytes=0-7"
        payload = None
        if method != "GET":
            body = self.body(step,side)
            if "key" in step:
                headers["Idempotency-Key"] = step["key"]
            if route == "submit":
                headers["Content-Type"] = "multipart/form-data; boundary=parity"
                payload = multipart([("submission","sample.json","application/json",compact(body))] +
                                    [("images",k+".png","image/png",ICON) for k in body["image_kinds"]])
            elif body is not None:
                headers["Content-Type"] = "application/json"
                payload = compact(body)
        return send(port,method,substitute(path,dict(self.values[side],**step)),headers,payload)

    def capture(self, step, i, reply, delta):
        route, v, ids = step["route"], self.values[i], self.ids[i]
        if route == "dispatch" and reply[0] == 200:
            data = result(reply)
            ticket = data.get("ticket","")
            if not re.fullmatch(UUID+UUID, ticket) or reply[1]["cache-control"] != ["no-store"]:
                delta.append("dispatch ticket")
            else:
                v["ticket"] = ticket
                ids[ticket] = "ticket"
                ids[hashed(ticket.encode())] = "ticket-hash"
            return
        if route == "upgrade" and step["case"] == "rollback" and i == 0:
            data = outcome(reply,{"http":409},delta)
        else:
            expected = upload_84(step,self.routes[route])
            data = outcome(reply,dict(step,http=expected) if i and expected else step,delta)
        if route in ("upload","finish") and reply[2]:
            delta.append("expected empty body")
        if not isinstance(data,dict):
            return
        if route == "import" and [data.get(k) for k in ("accepted","duplicates","superseded")] != [
                1-step.get("duplicates",0),step.get("duplicates",0),step.get("superseded",0)]:
            delta.append("snapshot outcome")
        if "item" in step and [x["status"] for x in data.get("items",[])] != [step["item"]]:
            delta.append("scan outcome")
        if route in ("upgradePreview","resetPreview","undoPreview"):
            token = data.get("preview_token","")
            pattern = "upgrade_preview_[0-9a-f]{32}" if route == "upgradePreview" else "reset_preview_"+UUID
            if re.fullmatch(pattern,token):
                v["preview"] = token
                ids[token] = route + "-" + step["case"]
            else:
                delta.append("preview token")
        if route == "plan":
            run = (data.get("run") or {}).get("run_id","")
            if not re.fullmatch(UUID,run):
                delta.append("run id")
            else:
                v["run"] = run
                ids[run] = "run-"+step["case"]
        if route == "submit" and data.get("id") != v["submission"]:
            delta.append("submission UUID")

    def identities_for(self, step, states, delta):
        route = step["route"]
        if route == "upload":
            if self.jackson is None:
                self.jackson = iter((self.folder / "jackson.jsonl").read_bytes().splitlines())
            key, dto = key_bytes(step["key"]), compact(self.suite["uploads"][step["dto"]])
            if (next(self.jackson),next(self.jackson)) != (key,dto):
                delta.append("Jackson preimage")
            else:
                self.identities += 1
            self.notes.append(f"上传 {step['case']} 键与 DTO 原文 {len(key)} / {len(dto)} 字节")
            if "key" in step.get("change",""):
                row = dict(_id=hashed(key),hash=hashed(dto),accepted=step["http"]==204)
                if any(row not in s[KEYS]["rows"] for s in states):
                    delta.append("upload digest")
                else:
                    self.receipts += 1
        for i,state in enumerate(states):
            v = self.values[i]
            if step["case"] == "observation":
                entry = owned(state,TABLES["current"],"legacy")[0]["entries"]["unit"]
                stats = entry.get("combatStats",{})
                inputs = stats.get("observedInputs",{})
                oddities = dict(attack=dict(current=100),hp=dict(current=None),special=dict(current=1.5))
                stones = list(reversed(step["body"]["star_stones"]))
                full = dict(level=7,level_breakthrough_stage=0,elite=1,star_level=1,
                            huaji=dict(owned=True,stage=1,awakened=None),oddities=oddities,equipped_star_stones=stones)
                for key,raw in [("combatInputSignature",full),("odditiesSignature",oddities),
                                ("equippedStarStonesSignature",stones)]:
                    if (stats if raw is full else inputs).get(key) != hashed(compact(raw)):
                        delta.append("observation "+key)
                    if not i:
                        self.notes.append(f"{key} 原文 {len(compact(raw))} 字节")
            if route == "dispatch" and step["case"] == "first":
                raw = ("train:"+step["key"]).encode()
                execution = java_uuid(hashed(raw).encode())
                if not i:
                    self.notes.append(f"派发键原文 {len(raw)} 字节，票据 {len(v['ticket'].encode())} 字节，"
                                      "核对执行 UUID、SHA-256 与 1800 秒期限。")
                matches = [r for r in state[TABLES["training"]]["rows"] if r["_id"] == execution]
                run = state[TABLES["workspace"]]["rows"][0].get("trainingRun",{})
                batch = run.get("openBatch") or {}
                if (len(matches) != 1 or matches[0].get("ticketHash") != hashed(v["ticket"].encode())
                        or batch.get("executionId") != execution or matches[0].get("runId") != v["run"]
                        or int(matches[0]["expiresAt"]["$date"]["$numberLong"]) -
                           int(batch["claimedAt"]["$date"]["$numberLong"]) != 1800000):
                    delta.append("training ticket/UUID/expiry")
            expected = None
            body = self.body(step,i)
            if route in ("upgrade","reset") and step["case"] in ("execute","replay"):
                expected = ("sample|如鸢|unit|level|7|1|0|" if route == "upgrade" else "如鸢:") + body["preview_token"]
            if route == "consume" and step["case"] in ("debit","replay"):
                body["stars"] = sorted(body["stars"],key=lambda s:s["instance_id"])
                expected = compact(body).decode()
            if expected:
                table = TABLES["receipt" if route=="consume" else route]
                if [r["requestIdentity"].encode() for r in state[table]["rows"]] != [expected.encode()]:
                    delta.append("requestIdentity")
                if not i:
                    self.notes.append(f"{route} {step['case']} 身份原文 {len(expected.encode())} 字节")
            if route in ("scan","sync","local") and {"sync","audit"} & set(step.get("change","").split()):
                row = body["records"][0] if route=="scan" else body.get("document",body)
                table,k,field = ("audit","recordId","record_id") if route=="scan" else ("sync","scanId","scan_id")
                if [r["payload"].encode() for r in state[TABLES[table]]["rows"] if r[k]==row[field]] != [compact(row)]:
                    delta.append("payload bytes")
                if not i:
                    self.notes.append(f"{route} {step['case']} 原文 {len(compact(row))} 字节")

    def state(self, i, step, old, state, delta):
        a, ids, v = step["account"], self.ids[i], self.values[i]
        want = set(step.get("change","").split())
        if i and step.get("extraFence"):
            want.add("fence")
        changed = {TABLES[k] for k in want if k!="stock"}
        if "stock" in want:
            changed.update([STOCK,LOG,REV])
        actual = {k for k in state if state[k]["rows"] != old[k]["rows"]}
        for name in sorted(actual ^ changed):
            delta.append(("extra " if name in actual else "missing ")+name)
        if revision(state,a) != revision(old,a) + int("stock" in want):
            delta.append("inventory revision")
        if "balance" in step:
            count = owned(state,STOCK,a)[0]["entries"]["jiezhuping"]["count"]
            if count != {"$numberLong":str(step["balance"])}:
                delta.append("bottle balance")
            logs = owned(state,LOG,a)
            if step["balance"] == 1:
                receipts = owned(state,TABLES["receipt"],a)
                if (len(receipts)!=1 or len(logs)!=1 or logs[0]["recordType"]!="consumption_delta"
                        or logs[0].get("transactionId")!=receipts[0]["_id"]
                        or logs[0]["recordId"]!="completion:"+receipts[0]["_id"]+":item"
                        or logs[0]["entries"]!=[dict(id="jiezhuping",count={"$numberLong":"10"})]):
                    delta.append("linked consumption")
        for name in actual:
            before, rows = old[name]["rows"], state[name]["rows"]
            foreign = lambda docs: [r for r in docs if "accountId" in r and
                                    (r["accountId"]!=a or r.get("userId")!="parity")]
            if foreign(before) != foreign(rows):
                delta.append("foreign "+name)
            if name in (LOG,KEYS,TABLES["records"],TABLES["audit"],TABLES["receipt"],TABLES["sync"]):
                if len(rows)!=len(before)+1 or any(r not in rows for r in before):
                    delta.append("append "+name)
        prev, now = [owned(s,ACCOUNTS,a)[0] for s in (old,state)]
        if now != dict(prev,recruitmentFence={"$numberLong":str(int(prev["recruitmentFence"]["$numberLong"])+int("fence" in want))}):
            delta.append("fence")
        if "completed" in step:
            run = state[TABLES["workspace"]]["rows"][0].get("trainingRun",{})
            if [x["completedRuns"] for x in run.get("entries",[])] != [{"$numberInt":str(step["completed"])}]:
                delta.append("training total")
        if step["route"] == "claim" and step.get("race"):
            rows = owned(state,TABLES["training"],a)
            if len(rows)!=1 or rows[0]["_id"]!=v["execution"] or rows[0].get("runId")!=v["run"]:
                delta.append("claim identity")
        if "stages" in step:
            rows = owned(state,TABLES["stars"],a)
            if [x.get("breakthroughStage") for r in rows for x in r["inventory"]] != [
                    None if n is None else {"$numberInt":str(n)} for n in step["stages"]]:
                delta.append("breakthrough")
        if "worn" in step:
            if [x["slots"].get("main1") for r in owned(state,TABLES["slots"],a)
                    for x in r["loadouts"]] != [step["worn"]]:
                delta.append("worn")
        for table,k,pattern in [("upgrade","upgradeId","upgrade_[0-9a-f]{32}"),
                                ("reset","resetId","reset_[0-9]{13}_"+UUID),("receipt","completion","star_completion_"+UUID)]:
            for r in state[TABLES[table]]["rows"]:
                if re.fullmatch(pattern,r["_id"]):
                    v[k] = r["_id"]
                    ids[r["_id"]] = k
                else:
                    delta.append("transaction id "+k)
        for n,r in enumerate(state[TABLES["points"]]["rows"]):
            point = r["recoveryPointId"]
            if not re.fullmatch(UUID,point):
                delta.append("point ID")
            ids[point] = f"point-{n}"
        for r in owned(state,TABLES["stars"],"sync"):
            for x in r["inventory"]:
                if re.fullmatch(UUID,x["instanceId"]):
                    ids[x["instanceId"]] = "scan-"+str(r["generation"]["$numberLong"])
        disk = {"media/sample.png":ICON}
        for r in state[TABLES["submissions"]]["rows"]:
            media = r["mediaIds"]
            if r["createdAt"] != {"$date":{"$numberLong":str(v.get("submitted"))}}:
                delta.append("submission creation time")
            if r["_id"]!=v["submission"] or len(set(media))!=4 or len(media)!=4:
                delta.append("media references")
            for n,mid in enumerate(media):
                ids[mid] = "image-"+str(n)
        for r in state[TABLES["media"]]["rows"]:
            mid = r["_id"]
            if (not re.fullmatch(MEDIA,mid) or mid not in ids or not r["privateStorage"]
                    or r["storagePath"]!=mid+".png" or r["ownerUserId"]!="parity"):
                delta.append("media owner/path")
            disk["private-media/"+r["storagePath"]] = ICON
        if files(self.dirs[i]) != disk:
            delta.append("media bytes/residue")
        for name,table in state.items():
            for n,r in enumerate(table["rows"]):
                if isinstance(r["_id"],dict) and "$oid" in r["_id"]:
                    ids.setdefault(r["_id"]["$oid"],f"{name}-{n}")
        snap = normalize(state,ids,self.start)
        # Compare increments against each writer's actual starting value. Prior
        # D48/D49 increments travel with the account on every subsequent swap.
        for r in snap[ACCOUNTS]["rows"]:
            previous = owned(old,ACCOUNTS,r["accountId"])[0]
            count = int(r["recruitmentFence"]["$numberLong"])-int(previous["recruitmentFence"]["$numberLong"])
            if i and step.get("extraFence") and r["accountId"]==a:
                count -= 1
            r["recruitmentFence"] = {"$numberLong":str(count)}
        for table in snap.values():
            table["rows"].sort(key=lambda r:str(r["_id"]))
        return snap

    def compare(self, pair, delta, write=False):
        self.raw += not compare(*pair,[])
        if write or any(r[2] and b'"server_now"' in r[2] for r in pair):
            pair = [(s,h,compact(normalize(json.loads(b),self.ids[i] if write else {},self.start)) if b else b)
                    for i,(s,h,b) in enumerate(pair)]
        diff = compare(*pair,[])
        if diff != ["bytes"]:
            delta.extend(diff)

    def read(self, port, i, key, step):
        reply = self.request(port,i,key,step)
        delta = []
        if key == "image":
            partial = step["case"] == "replay"
            if reply[0]!=(206 if partial else 200) or reply[2]!=(ICON[:8] if partial else ICON):
                delta.append("image bytes")
        else:
            missing = key=="receipt" and step.get("balance")==11 or key=="status" and step["case"] in ("foreign","invalid","rollback")
            data = outcome(reply,{"http":404} if missing else {},delta)
            if key=="stars" and "stages" in step and [x.get("breakthrough_stage") for x in (data or {}).get("inventory",[])] != step["stages"]:
                delta.append("read breakthrough")
        return reply,delta

    def replay(self, ports, caches, mongo):
        login = dict(routes=self.routes,steps=[dict(route="login",case=u,user=u,pair=u) for u in self.suite["users"]])
        yield from self.auth.replay(login,ports,caches,None)
        self.raw = self.auth.raw
        before = mongo("operator")
        concurrent = {}
        pending = {}
        for spec in self.suite["steps"]:
            route, case = spec["route"], spec["case"]
            reads = next(keys.split() for routes,keys in GROUPS if route in routes.split())
            step = {"account":ACCOUNTS_FOR.get(route,"sample"), **spec}
            changes = step.get("change","").split()
            if (route in ("import","upload") and "records" in changes or route=="scan" and "current" in changes):
                step["extraFence"] = "D48"
            if route=="upgrade" and case=="execute":
                step["extraFence"] = "D49"
            label = route+"-"+case
            delta = []
            for cache in caches:
                cache.events.clear()
            if step.get("race"):
                def order(r):
                    data = result(r).get("data")
                    return (status(r), data.get("unchanged",0)+data.get("duplicates",0) if isinstance(data,dict) else 0)
                replies, other = zip(*(sorted(self.race(p,i,route,step),key=order) for i,p in enumerate(ports)))
                diff = []
                if any(status(r)!=step["race"] for r in other):
                    diff.append("race outcome")
                if route in ("import","scan"):
                    expected = {"duplicates":1} if route=="import" else {"item":"unchanged"}
                    check = []
                    self.capture(dict(step,**expected),1,other[1],check)
                    diff.extend(check)
                    self.notes.append(label+" Rust 并发重放 "+("不符" if check else str(expected)))
                if route in ("import","scan","upgrade"):
                    concurrent[route] = other[1]
                if route in ("claim","submit"):
                    for i,(a,b) in enumerate(zip(replies,other)):
                        first, second = result(a), result(b)
                        if route=="submit":
                            # The insert returns the process clock. The replay loads a BSON Date.
                            for reply in (first,second):
                                data = reply.get("data") or {}
                                if "created_at" in data:
                                    data["created_at"] = millis(data["created_at"])
                            self.values[i]["submitted"] = (first.get("data") or {}).get("created_at")
                        difference = first_diff(first,second)
                        if difference:
                            diff.append("concurrent replay "+difference)
                self.notes.append(label+" 并发第二响应 "+" / ".join(response_label(r) for r in other))
                race_diff = diff
            else:
                replies = [self.request(p,i,route,step) for i,p in enumerate(ports)]
            for i,r in enumerate(replies):
                self.capture(step,i,r,delta)
            if case=="replay" and route in concurrent:
                # After the swap Kotlin reads the record that Rust committed.
                original = concurrent.pop(route)
                if compare(replies[0],original,[]) not in ([],["bytes"]):
                    delta.append("Rust concurrent receipt differs from Kotlin replay")
            if trace(caches[0].events)!=trace(caches[1].events):
                delta.append("Redis order")
            if route in ("submit","review") or route=="config" and case=="close":
                reads.append("image")
            local = [[self.read(p,i,k,step) for i,p in enumerate(ports)] for k in reads]
            states = mongo("swapOperator")
            self.points += 1
            self.identities_for(step,states,delta)
            snapshots = [self.state(i,step,b,s,delta) for i,(b,s) in enumerate(zip(before,states))]
            for name in snapshots[0]:
                diff = first_diff(*(s[name] for s in snapshots))
                if diff:
                    delta.append("BSON "+name+diff[1:])
            http = []
            self.compare(replies,http,True)
            if upload_difference_84(step,self.routes[route],replies):
                delta.append(Confirmed("b D84 upload 422/409"))
            elif not delta and http and difference_79(step,self.routes[route],replies):
                delta.append(Confirmed("b D79 " + ", ".join(http)))
            else:
                delta.extend(http)
            if step.get("race"):
                known = False
                if not delta and race_diff == ["race outcome"]:
                    if route in ("reset", "sync", "consume"):
                        table = TABLES["receipt" if route == "consume" else route]
                        receipts = owned(states[1], table, step["account"])
                        known = receipt_difference_80(step, self.routes[route], replies, other, receipts)
                        if known:
                            concurrent[route] = other[1]
                    else:
                        known = difference_80(step,self.routes[route],replies,other)
                self.compare(other,race_diff,True)
                if known:
                    # Keep the failure blocking unless the next cross-store replay confirms the full result.
                    pending[route] = (race_diff, "D88 待用户确认" if route == "consume" and
                                      result(other[0])["error"]["code"] == "star_completion_concurrent_change"
                                      else "D80")
                yield route,"T7/T8",case+"-second",race_diff
            if case == "replay" and route in pending and not delta:
                previous, decision = pending.pop(route)
                previous[:] = [Confirmed("b " + decision + " " + ", ".join(previous))]
            if step.get("extraFence") and not delta:
                delta.append(Confirmed("b "+step["extraFence"]+" recruitmentFence +0/+1"))
            codes = " / ".join(response_label(r) for r in replies)
            if case=="rollback" or delta or "race" in step:
                self.notes.append(label+" "+codes)
            if case=="rollback":
                unchanged = [sum(s[k]["rows"]==b[k]["rows"] for k in s) for s,b in zip(states,before)]
                self.notes.append(f"{label} 不变集合 {unchanged[0]}/{len(states[0])}、{unchanged[1]}/{len(states[1])}")
            print(label,codes,list(dict.fromkeys(delta)) or "OK",flush=True)
            yield route,"B7/T7/S5/T8",case,list(dict.fromkeys(delta))
            before = states[::-1]
            self.exchange()
            self.ids.reverse()
            self.values.reverse()
            for k,originals in zip(reads,local):
                cross = [self.read(p,i,k,step) for i,p in enumerate(ports)]
                self.reads += 1
                for i,pair in enumerate(((originals[0],cross[1]),(cross[0],originals[1]))):
                    diff = pair[0][1]+pair[1][1]
                    self.compare([r[0] for r in pair],diff)
                    self.passed[i] += not diff
                    if diff:
                        print(label,k,i,diff,flush=True)
                    yield k,["Kotlin→Rust","Rust→Kotlin"][i],label,list(dict.fromkeys(diff))
            if route in ("upgradePreview","resetPreview","undoPreview"):
                # A local preview binds the exact transaction id and timestamps.
                # Restore the issuer's BSON after checking both cross-reads.
                if mongo("swapOperator") != before:
                    raise RuntimeError("preview read mutated business state")
                before = states
                self.exchange()
                self.ids.reverse()
                self.values.reverse()

        yield from replay_images(self, ports, mongo, operator=True)

    def summary(self, rows):
        return [f"登录 2，核签 {self.auth.pairs} 对令牌。检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}，"
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                f"上传键及 DTO 原文匹配 {self.identities} 对，双端新回执摘要匹配 {self.receipts} 对。",
                *self.notes,*[f"`{r}` "+"、".join(s["case"] for s in self.suite["steps"] if s["route"]==r)
                             for r in self.routes if any(s["route"]==r for s in self.suite["steps"])]]
