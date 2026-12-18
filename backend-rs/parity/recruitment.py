"""B8/T8/S6. Only generated accounts and the two owned databases participate."""
from copy import deepcopy
import json
import re
import secrets
import time

from account import digest, instant
from auth import compact, millis, trace
from content import Content, UUID, substitute
from inventory import hashed
from ledger import outcome, response_label, result, status
from operators import java_uuid
from replay import Confirmed, compare, first_diff, recruitment_append_80, send

PROTOCOL = "yuanhub.recruitment.sync.v1"
EPOCH = instant(0)
TABLE = dict(account="sub_accounts", archive="recruitment_archives", events="recruitment_events",
             batches="recruitment_batches", requests="recruitment_requests",
             **{key:"recruitment_sync_"+key for key in ("pairs","bases","previews","receipts","results")},
             history="recruitment_sync_batches")
TIMES = {"createdAt":0, "updatedAt":0, "importedAt":0, "deletedAt":0, "committedAt":0,
         "expiresAt":600, "resultExpiresAt":86400, "undoExpiresAt":604800,
         "expires_at":600, "result_expires_at":86400, "undo_expires_at":604800, "exported_at":0}
PLAN = "before after local_total hub_total pending_counts groups normalized_document legacy_hints".split()


def uid(n):
    return f"00000000-0000-4000-8000-{n:012}"


def bound(*values):
    return java_uuid("\0".join(values).encode())


def command(value):
    # Jackson uses a byte generator for sorted import trees, a character writer for sync.
    raw = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",",":"))
    def escape(m):
        encoded = m[0].encode("utf-16-be").hex().upper()
        return "\\u"+encoded[:4]+"\\u"+encoded[4:]
    return re.sub(r"[^\u0000-\uffff]",escape,raw).encode()


def rows(state, name):
    return state[TABLE[name]]["rows"]


def by_request(state, name, body):
    return next((r for r in rows(state,name) if r["requestId"] == body["request_id"]), {})


def select(data, names):
    return {k:data[k] for k in names.split()}


def binding(state, body, export, catalog, legacy):
    pair = next(r for r in rows(state,"pairs") if r["_id"]==body["pair_id"])
    bases = [dict(id=r["_id"], pair_id=r["pairId"], object_type=r["objectType"], object_key=r["objectKey"],
                  local_key=r["localKey"], common_json=r["commonJson"], alias_only=r.get("aliasOnly",False),
                  local_tombstone=r.get("localTombstone"), hub_tombstone=r.get("hubTombstone"), deducted=r.get("deducted"))
             for r in rows(state,"bases") if r["pairId"]==pair["_id"]]
    bases.sort(key=lambda r:(r["object_type"],r["object_key"]))
    actions = [] if legacy else sorted("edit delete restore progress batch order conflict".split())
    revision = pair.get("confirmedRevision")
    remote = dict(export,exported_at=EPOCH)
    return compact([PROTOCOL,"parity","sample","link","如鸢",pair["archiveEpoch"],pair["_id"],pair["bindingEpoch"],
                    "local",body["replica_id"],int(pair["baseGeneration"]["$numberLong"]),
                    int(revision["$numberLong"]) if revision else None,pair.get("confirmedDigest"),
                    body["direction"],body["local_revision"],body["local_digest"],body["format"],
                    digest(compact(remote)),catalog,digest(compact(bases)),actions,[]])


def normalize(obj, ids, start, key=""):
    if key in TIMES and (isinstance(obj,str) or isinstance(obj,dict) and "$date" in obj):
        ms = millis(obj) if isinstance(obj,str) else int(obj["$date"]["$numberLong"])
        if start <= ms - TIMES[key]*1000 <= time.time_ns()//1000000:
            return "now" if isinstance(obj,str) else {"$date":{"$numberLong":"now"}}
    if isinstance(obj,dict):
        return {k:normalize(v,ids,start,"resultExpiresAt" if k=="expiresAt" and "baseDeltaJson" in obj else k)
                for k,v in obj.items()}
    if isinstance(obj,list):
        return [normalize(v,ids,start) for v in obj]
    if isinstance(obj,str):
        if key == "responseJson":
            return compact(normalize(json.loads(obj),ids,start)).decode()
        return ids.get(obj,obj)
    return obj


class Recruitment:
    race = Content.race

    def __init__(self, auth, env, suite, legacy):
        self.auth, self.suite, self.routes, self.legacy = auth, suite, suite["routes"], legacy
        self.tokens = {k:secrets.token_hex(24) for k in ("link","limited")}
        auth.fixture.update(recruitment=True, grants={k:hashed(v.encode()) for k,v in self.tokens.items()})
        env.update(PARITY_SUITE="recruitment", TZ="Asia/Shanghai", YUANHUB_FEATURE_DATA_SYNC="true",
                   YUANHUB_FEATURE_SYNC_DOWNLOAD="true")
        if legacy:
            env.update(PARITY_LEGACY="1")
        self.start = time.time_ns()//1000000
        self.raw = self.points = self.reads = self.docs = 0
        self.passed, self.exact = [0,0], [0,0]
        self.values, self.ids = [{},{}], [{},{}]
        self.notes = []
        self.append_payloads = [[], []]

    def body(self, step, side):
        route, v = step["route"], self.values[side]
        key = uid(step.get("key",0))
        if route == "importPreview":
            doc = deepcopy(self.suite["records" if step.get("records") else "snapshot"])
            if step.get("invalid"):
                doc["events"][0]["pull_span"] = -1
            body = dict(account_id="backup", document=doc,
                        options=dict(state_strategy="keep_current",confirm_count_change=True))
        elif route == "importCommit":
            source = v[step["use"]]
            body = dict(source["body"], **select(source,"preview_token document_hash"),
                        expected_revision=source["target_revision"], request_id=key)
        elif route in ("pair","preview"):
            doc = deepcopy(self.suite["snapshot"])
            down = step.get("download",False)
            if down:
                doc.update(pools=[],events=[])
            if step.get("edit"):
                doc["events"][0]["note"] = "修订"
                doc["pools"][0]["progress"] = 1
            raw = compact(doc).decode()
            body = dict(protocol=PROTOCOL, request_id=key, expected_account_id="sample", game="如鸢",
                        local_archive_id="local", replica_id=uid(101 if down else 100),
                        local_revision=10 if step.get("edit") else 9, local_digest=digest(raw.encode()),
                        format=doc["schema"], document=raw+(" " if step.get("tamper") else ""), legacy_payload=None,
                        pair_id=None,binding_epoch=None,direction=None,selection_ids=[],preview_id=None)
            if route == "preview":
                body.update(select(v["pair"],"pair_id binding_epoch"),direction="download" if down else "upload")
                if "select" in step:
                    plan = v[step["select"]]
                    choices = ("apply","use_hub" if down else "use_local")
                    body.update(preview_id=plan["preview_id"],selection_ids=[
                        o["option_id"] for g in plan["groups"] for o in g["options"] if o["action"] in choices])
        elif route == "page":
            body = dict(protocol=PROTOCOL, **select(v[step["use"]],"pair_id binding_epoch preview_id"),page=0)
        elif route == "commit":
            plan = v[step["use"]]
            body = dict(protocol=PROTOCOL,request_id=key,**select(plan,"pair_id binding_epoch preview_id plan_hash"),
                        expected_base_generation=plan["base_generation"], expected_hub_revision=plan["hub_revision"],
                        **select(plan,"local_revision local_digest"))
        elif route == "ack":
            body = dict(protocol=PROTOCOL,**select(v["pending"],"request_id pair_id binding_epoch result_id result_digest"),
                        outcome="applied",applied_local_revision=10)
        else:
            batch = v["upload"]
            body = dict(protocol=PROTOCOL,account_id="sample",game="如鸢",request_id=key,
                        sync_batch_id=batch["sync_batch_id"], expected_hub_revision=batch["hub_revision"],
                        preview_id=None,plan_hash=None)
            if route == "undo":
                body.update(select(v["reverse"],"preview_id plan_hash"))
        body.update(step.get("body",{}))
        return body

    def request(self, port, side, route, step):
        method, path = self.routes[route]
        if path.startswith("/open-api"):
            token = self.tokens[step.get("as","link")]
        else:
            token = self.auth.tokens[side][step.get("as","parity")]["token"]
        headers = {"Authorization":"Bearer "+token}
        payload = None
        if method == "POST":
            body = self.body(step,side)
            # Reverse the wire order and leave optional SyncInput fields absent.
            payload = compact({k:v for k,v in reversed(body.items()) if v is not None or k=="applied_local_revision"})
            if step.get("duplicate"):
                payload = b'{"protocol":"duplicate",'+payload[1:]
            if route == "importCommit" and step["case"] in ("append", "append-replay"):
                self.append_payloads[side].append(digest(payload))
            headers["Content-Type"] = "application/json"
        return send(port,method,substitute(path,step),headers,payload)

    def compare(self, pair, delta, write=False, export=False):
        self.raw += not compare(*pair,[])
        if write:
            pair = [(s,h,compact(normalize(json.loads(b), self.ids[i], self.start)) if b else b)
                    for i,(s,h,b) in enumerate(pair)]
        elif export:
            normalized = []
            for s,h,b in pair:
                obj = json.loads(b)
                if s==200 and "data" in obj:
                    data = obj["data"]
                    data["exported_at"] = normalize(data["exported_at"],{},self.start,"exported_at")
                normalized.append((s,h,compact(obj)))
            pair = normalized
        diff = compare(*pair,[])
        if diff != ["bytes"]:
            delta.extend(diff)

    def capture(self, step, i, reply, delta):
        data = outcome(reply,step,delta)
        if not isinstance(data,dict):
            return
        route = step["route"]
        if "save" in step:
            self.values[i][step["save"]] = dict(data,body=self.body(step,i))
        if route=="importCommit":
            saved = self.values[i][step["use"]]
            if data!=saved.setdefault("receipt",data):
                delta.append("import replay")
        if route in ("preview","undoPreview","importPreview"):
            if data.get("can_commit") != (route != "preview" or "select" in step):
                delta.append("can_commit")
        if "generation" in step and data.get("base_generation") != step["generation"]:
            delta.append("base generation")
        if route == "commit":
            expected = "COMMITTED" if step["use"]!="selected" else (
                "ACKNOWLEDGED" if step["case"]=="after-ack" else "WAITING_LOCAL")
            if data.get("status") != expected:
                delta.append("receipt status")
        if route in ("ack","undo") and data.get("status") != ("UNDONE" if route=="undo" else step.get("status","ACKNOWLEDGED")):
            delta.append("final status")
        if route == "page" and data != {k:v for k,v in self.values[i][step["use"]].items() if k!="body"}:
            delta.append("frozen plan")
        for field in ("preview_token","pair_id","preview_id","sync_batch_id","result_id","undo_batch_id"):
            value = data.get(field)
            if value and value not in self.ids[i]:
                if not re.fullmatch(("recruitment_preview_" if field=="preview_token" else "")+UUID,value):
                    delta.append("invalid "+field)
                self.ids[i][value] = field+"-"+str(self.points)

    def state(self, step, i, before, state, delta):
        changes = set(step.get("change","").split())
        account = step["account"]
        for name in TABLE:
            old, new = rows(before,name), rows(state,name)
            if (old != new) != (name in changes):
                delta.append(("extra " if old!=new else "missing ")+name)
            if name in ("requests","pairs","previews","history","receipts"):
                if not {r["_id"] for r in old} <= {r["_id"] for r in new}:
                    delta.append("removed "+name)
            for r in new:
                if "userId" in r and (r["userId"]!="parity" or r.get("accountId")!=account) and r not in old:
                    delta.append("foreign "+name)
        old = next(r for r in rows(before,"account") if r["_id"]==account)
        n = int(old["recruitmentFence"]["$numberLong"]) + int("account" in changes)
        if dict(old,recruitmentFence={"$numberLong":str(n)}) not in rows(state,"account"):
            delta.append("write fence")
        if "archive" in changes:
            revision = step.get("revision",2 if self.legacy else 3)
            if [r["archiveRevision"] for r in rows(state,"archive") if r["accountId"]==account] != [{"$numberLong":str(revision)}]:
                delta.append("archive revision")
        for r in rows(state,"events"):
            if r["accountId"]=="backup":
                value = r.get("importBatchId","")
                if not re.fullmatch("import_"+UUID,value):
                    delta.append("import id")
                self.ids[i].setdefault(value,"import-"+r["eventId"])
        if "history" in changes:
            event = next((r for r in rows(state,"events") if r["accountId"]=="sample"),{})
            if step["route"]=="undo" and self.legacy:
                if event.get("deletedRevision") != {"$numberLong":"2"}:
                    delta.append("legacy tombstone")
            elif event.get("note") != ("修订" if step["case"]=="edit" else self.suite["snapshot"]["events"][0]["note"]):
                delta.append("event restoration")
        for r in rows(state,"bases"):
            if (r["_id"]!=bound(r["pairId"],r["objectType"],r["objectKey"]) or "_class" in r
                    or compact(json.loads(r["commonJson"]))!=r["commonJson"].encode()):
                delta.append("baseline bytes")
        for r in rows(state,"results"):
            if r["document"].encode()!=compact(json.loads(r["document"])) or r["baseDeltaJson"].encode()!=compact(json.loads(r["baseDeltaJson"])):
                delta.append("candidate bytes")
        if "generation" in step:
            pair = self.values[i]["pair"]["pair_id"]
            if not any(r["_id"]==pair and r["baseGeneration"]=={"$numberLong":str(step["generation"])}
                       and "pendingRequestId" not in r for r in rows(state,"pairs")):
                delta.append("pair generation")
        snapshot = normalize(state,self.ids[i],self.start)
        for table in snapshot.values():
            table["rows"].sort(key=lambda r:r["_id"])
        return snapshot

    def identities(self, step, i, reply, state, local, delta):
        data = result(reply).get("data")
        if not data or step.get("http",200)!=200:
            return
        route = step["route"]
        body = self.body(step,i)
        label = route+"-"+step["case"]
        ids = self.ids[i]

        def verify(kind, raw, actual):
            if digest(raw)!=actual:
                delta.append("S6 "+kind)
            elif not i:
                self.notes.append(f"{label} {kind} {len(raw)} 字节")
            return actual

        if route == "importPreview":
            verify("document",command(body["document"]),data["document_hash"])
            return
        if route == "page":
            return
        table = {"pair":"pairs","preview":"previews","commit":"receipts","ack":"receipts",
                 "undoPreview":"previews","undo":"history","importCommit":"requests"}[route]
        row = by_request(state,table,body)
        field = "ackHash" if route=="ack" else "requestHash"
        raw = command(["recruitment_import",body]) if route=="importCommit" else compact(body)
        value = verify(field,raw,row.get(field))
        if value and any(k in body and body[k] for k in ("preview_id","preview_token","result_id")):
            ids.setdefault(value,label+"-"+field)
        if route=="importCommit" and (data["archive_revision"]!=body["expected_revision"]+1
                or data["event_ids"]!=[r["event_id"] for r in body["document"]["events"]]):
            delta.append("import receipt revision/events")
        if route=="pair":
            epoch = verify("epoch",compact(["sample",instant(1735689600000)]),row.get("archiveEpoch"))
            if not epoch or data["binding_epoch"]!=bound(epoch,body["replica_id"],body["local_archive_id"]):
                delta.append("binding")
        if route in ("preview","undoPreview"):
            frozen = row.get("frozenInput")
            if frozen!=body.get("document",""):
                delta.append("frozen input")
            if route=="preview":
                verify("snapshot",body["document"].encode(),data["local_digest"])
            stored = row.get("responseJson","{}")
            plan = json.loads(stored)
            if compact(plan)!=stored.encode() or plan!={k:v for k,v in data.items() if k not in ("page","page_count")}:
                delta.append("responseJson")
            if route=="undoPreview":
                batch = next(r for r in rows(state,"history") if r["_id"]==body["sync_batch_id"])
                proof = ["parity","sample","如鸢",batch["_id"],batch["afterDigest"],data["hub_revision"],data["groups"]]
                verify("undo plan",compact(proof),data["plan_hash"])
            else:
                remote = result(local["export"][i][0])["data"]
                verify("binding",binding(state,body,remote,data["catalog_revision"],self.legacy),data["input_hash"])
                plan_bytes = compact({k:plan[k] for k in PLAN})
                if not i:
                    self.notes.append(f"{label} SyncPlan {len(plan_bytes)} 字节")
                if not step.get("select"):
                    verify("plan",compact([data["input_hash"],json.loads(plan_bytes),None,None]),data["plan_hash"])
                return plan_bytes
        if route=="commit":
            if row.get("planHash")!=body["plan_hash"] or row.get("_id")!=data["sync_batch_id"]:
                delta.append("receipt identity")
            if data.get("status")=="WAITING_LOCAL":
                candidate = by_request(state,"results",body)
                verify("candidate",candidate.get("document","").encode(),row.get("resultDigest"))
                if candidate.get("_id")!=data["result_id"] or candidate.get("expiresAt")!=row.get("resultExpiresAt"):
                    delta.append("result binding")
        if "history" in step.get("change",""):
            batch = by_request(state,"history",body)
            if batch.get("requestHash")!=value or batch.get("planHash")!=body["plan_hash"]:
                delta.append("history identity")
            if ("beforeJson" in batch)==self.legacy:
                delta.append("history generation")
            if "beforeJson" in batch and compact(json.loads(batch["beforeJson"]))!=batch["beforeJson"].encode():
                delta.append("history bytes")
            backup = result(local["export"][i][0]).get("data")
            if not backup:
                delta.append("export missing")
            else:
                backup["exported_at"] = EPOCH
                after = verify("after",compact(backup),batch.get("afterDigest"))
                if after:
                    ids[after] = label+"-after"
            if step["case"]=="first" and route=="commit":
                before = dict(schema="yuanhub.recruitment.v1",exported_at=EPOCH,source_account=dict(account_id="sample"),
                              game="如鸢",archive_revision=0,baseline=0,current_pool_id=None,pools=[],
                              temporary_agents=[],events=[],batches=[])
                verify("before",compact(before),batch.get("beforeDigest"))
            else:
                prior = [r for r in rows(state,"history") if r["afterRevision"]==batch["beforeRevision"]]
                if len(prior)!=1 or prior[0]["afterDigest"]!=batch["beforeDigest"]:
                    delta.append("history chain")
        if route=="ack" and (rows(state,"results") or row.get("status")!=step.get("status","ACKNOWLEDGED")):
            delta.append("candidate retirement")

    def read(self, port, side, key, step, state=None):
        v = self.values[side]
        args = dict(account=step["account"])
        if key in ("receipt","document"):
            args.update(v.get("pending",v.get("upload",{})))
        if key=="page":
            args.update(route=key, use=step["save"])
        reply = self.request(port,side,key,args)
        delta = []
        if key=="document" and reply[0]==200:
            if v.get("acked"):
                delta.append("candidate still available")
            if digest(reply[2])!=args["result_digest"]:
                delta.append("candidate HTTP digest")
            if state is not None and reply[2]!=by_request(state,"results",args).get("document","").encode():
                delta.append("candidate HTTP bytes")
        else:
            expected = 410 if key=="document" and v.get("acked") else 200
            data = outcome(reply,{"http":expected},delta)
            if key=="page" and data!={k:x for k,x in v[step["save"]].items() if k!="body"}:
                delta.append("page replay")
            if key=="receipt" and data:
                if data["status"]!=v.get("acked",args["status"]):
                    delta.append("receipt status")
            if key=="history" and data:
                for r in data["items"]:
                    if set(r)&{"connection_id","token","before_json"}:
                        delta.append("private history fields")
                if step["route"]=="undo" and step["case"]=="first" and data["items"][0]["status"]!="undone":
                    delta.append("undo history")
        return reply, delta

    def check_append(self, step, side, old, state, reply, delta):
        body = self.body(step, side)
        payloads = self.append_payloads[side]
        if len(payloads) != 2 or payloads[0] != payloads[1]:
            delta.append("different concurrent append requests")
        for table, field, expected in (
                ("requests", "requestId", body["request_id"]),
                ("events", "eventId", body["document"]["events"][0]["event_id"]),
                ("batches", "batchId", body["document"]["batches"][0]["batch_id"])):
            previous, current = rows(old, table), rows(state, table)
            matched = [r for r in current if r.get(field) == expected]
            if (len(current) != len(previous)+1 or len(matched) != 1
                    or any(r.get(field) == expected for r in previous)
                    or matched[0].get("userId") != "parity" or matched[0].get("accountId") != "backup"):
                delta.append("append single write " + table)
        receipt = by_request(state, "requests", body)
        data = result(reply).get("data") or {}
        if (receipt.get("archiveRevision") != {"$numberLong":"2"}
                or receipt.get("eventIds") != data.get("event_ids")
                or any(receipt.get(k) is not None for k in ("agentId","poolId","batchId"))):
            delta.append("append stored receipt")

    def replay(self, ports, caches, mongo):
        login = dict(routes=self.routes,steps=[dict(route="login",case=u,user=u,pair=u) for u in self.suite["users"]])
        yield from self.auth.replay(login,ports,caches,None)
        self.raw = self.auth.raw
        before = mongo("recruitment")
        pending_append = None
        groups = ["pairing","legacy","reverse"] if self.legacy else ["imports","pairing","merge","reverse","download"]
        for group in groups:
            for spec in self.suite[group]:
                step = dict(spec,account="backup" if group=="imports" else "sample")
                route, case = step["route"],step["case"]
                label = route+"-"+case
                if step.get("align"):
                    # UUIDs and wall times enter the binding. After both cross-reads,
                    # use one of the two verified snapshots as the next common input.
                    side = 0 if step["align"]=="Kt" else 1
                    current = mongo("same"+step["align"])
                    if current!=before:
                        raise RuntimeError("unexpected read mutation")
                    before = [current[side]]*2
                    self.values[1-side] = deepcopy(self.values[side])
                    self.ids[1-side] = self.ids[side].copy()
                if step.get("old"):
                    before = mongo("oldRecruitment")
                if step.get("reject") and mongo("reject"+step["reject"])!=before:
                    raise RuntimeError("validator changed business state")
                delta = []
                for cache in caches:
                    cache.events.clear()
                if step.get("race"):
                    replies, other = zip(*(self.race(p,i,route,step) for i,p in enumerate(ports)))
                else:
                    replies = [self.request(p,i,route,step) for i,p in enumerate(ports)]
                if trace(caches[0].events)!=trace(caches[1].events):
                    delta.append("Redis order")
                for i,r in enumerate(replies):
                    self.capture(step,i,r,delta)
                    if route=="ack" and status(r)==200:
                        self.values[i]["acked"] = result(r)["data"]["status"]
                    if step.get("save")=="pending":
                        self.values[i].pop("acked",None)
                if step.get("race"):
                    diff = []
                    for a,b in zip(replies,other):
                        if route=="importCommit" and (status(b)!=200 or a!=b):
                            diff.append("expected identical committed import receipt")
                        if status(b)==200 and result(a)!=result(b) or status(b) not in (200,409):
                            diff.append("race outcome")
                    self.compare(other,diff,True)
                    self.notes.append(label+" 并发第二响应 "+" / ".join(response_label(r) for r in other))
                    race_diff = diff
                    yield route,"T8",case+"-second",race_diff
                keys = ["archive","export"]
                if group=="imports":
                    keys.extend(["events","batches"])
                else:
                    keys.append("history")
                    if route=="preview" and "save" in step and all(step["save"] in v for v in self.values):
                        keys.append("page")
                    if all("upload" in v for v in self.values):
                        keys.append("receipt")
                    if all("pending" in v for v in self.values):
                        keys.append("document")
                local = {key:[self.read(p,i,key,step) for i,p in enumerate(ports)] for key in keys}
                if step.get("reject"):
                    recovered = mongo("recoverRecruitment")
                    if recovered!=before:
                        delta.append("rollback changed state")
                    self.notes.append(label+" 回滚不变集合 "+" / ".join(
                        f"{sum(s[k]==old[k] for k in s)}/{len(s)}" for s,old in zip(recovered,before)))
                states = mongo("swapRecruitment")
                self.points += 1
                plans = [self.identities(step,i,r,s,local,delta) for i,(r,s) in enumerate(zip(replies,states))]
                if plans[0]!=plans[1]:
                    delta.append("S6 plan bytes")
                snapshots = [self.state(step,i,b,s,delta) for i,(b,s) in enumerate(zip(before,states))]
                for k in snapshots[0]:
                    diff = first_diff(*(s[k] for s in snapshots))
                    if diff:
                        delta.append("BSON "+k+diff[1:])
                self.compare(replies,delta,True)
                if route == "importCommit" and case == "append" and step.get("race"):
                    for i, reply in enumerate(replies):
                        self.check_append(step,i,before[i],states[i],reply,delta)
                codes = " / ".join(response_label(r) for r in replies)
                self.notes.append(label+" "+codes)
                print(label,codes,list(dict.fromkeys(delta)) or "OK",flush=True)
                yield route,"B8/T8/S6",case,list(dict.fromkeys(delta))
                before = states[::-1]
                self.values.reverse()
                self.ids.reverse()
                cross_ok = True
                for key, originals in local.items():
                    cross = [self.read(p,i,key,step,before[i]) for i,p in enumerate(ports)]
                    self.reads += 1
                    for i,pair in enumerate(((originals[0],cross[1]),(cross[0],originals[1]))):
                        diff = pair[0][1]+pair[1][1]
                        self.exact[i] += pair[0][0]==pair[1][0]
                        self.compare([r[0] for r in pair],diff,export=key=="export")
                        if key=="document" and pair[0][0][0]==200:
                            if pair[0][0][2]!=pair[1][0][2]:
                                diff.append("raw document")
                            self.docs += not diff
                        self.passed[i] += not diff
                        if diff:
                            cross_ok = False
                            print(label,key,i,diff,flush=True)
                        yield key,["Kotlin→Rust","Rust→Kotlin"][i],label,list(dict.fromkeys(diff))
                # Keep the original blocking row until the next request replays the
                # other store's exact document, with no changes to any collection.
                if pending_append is not None:
                    previous, original = pending_append
                    pending_append = None
                    if (step == dict(route="importCommit", case="append-replay", account="backup",
                                     use="append", key=2) and not delta and cross_ok
                            and all(len(a)==len(b)==3 and a[2]==b[0] for a,b in
                                    zip(self.append_payloads, reversed(self.append_payloads)))
                            and all(a[:2]==b[:2] and not first_diff(result(a),result(b))
                                    for a,b in zip(replies,reversed(original)))):
                        previous[:] = [Confirmed("b D80 recruitment_revision_conflict / committed receipt")]
                if (step.get("race") and route == "importCommit" and not delta and cross_ok
                        and race_diff == ["expected identical committed import receipt",
                                          "HTTP 409/200", "bytes", "JSON $.error"]
                        and recruitment_append_80(step,self.routes[route],replies,other)):
                    pending_append = race_diff, replies
                if ((route=="importPreview" and "save" in step)
                        or (route=="importCommit" and case in ("stale","rollback"))):
                    # Import previews live in the issuer's process.
                    if mongo("swapRecruitment")!=before:
                        raise RuntimeError("import read changed state")
                    before = states
                    self.values.reverse()
                    self.ids.reverse()

    def summary(self, rows):
        return [f"登录 2，核签 {self.auth.pairs} 对令牌，检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}。",
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}，"
                f"原始 HTTP 一致 {self.exact[0]}、{self.exact[1]}。候选原文字节和摘要通过 {self.docs} 对。",*self.notes]
