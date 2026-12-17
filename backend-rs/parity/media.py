"""B4/T5: exchange only the two local volumes and owned business documents."""
import base64
import hashlib
import json
import re
import secrets
import time
import uuid

from auth import compact, millis, trace
from content import Content, UUID, substitute
from isolation import HERE, ICON
from replay import Confirmed, compare, first_diff, send

GZIP = base64.b64decode("H4sIAAAAAAAC/8tIzcnJBwCGphA2BQAAAA==")
DIAG = "maayuan_diagnostic_"
DAY = 86400000
DATE_FIELDS = {"created_at", "updated_at", "handled_at", "at", "ticket_updated_at",
               "first_seen_at", "last_seen_at", "status_updated_at", "regressed_at"}
MEDIA = r"med_[a-f0-9]{16}"
# Fixed 16x16 black test image, after each encoder's quality-75 conversion.
JPEG_HASHES = {
    "5f55ee5102e6d4543820ea99d2f185504e937230f5c117290153a5197c0a16f3",
    "e419b4b7ad71cb0988780de345a284e90f23b9dfc4cd170751517559835d0fac",
}
ID_PATTERNS = {"feedback_tickets": "rpt_[a-f0-9]{16}", "messages": "rpm_[a-f0-9]{16}",
               "notifications": "ntf_[a-f0-9]{24}", "feedback_agent_reviews": "far_[a-f0-9]{32}",
               "feedback_workflow_events": "[a-f0-9]{24}", "admin_audit_logs": "[a-f0-9]{24}"}


def multipart(parts):
    body = bytearray()
    for field, name, mime, data in parts:
        body.extend((f'--parity\r\nContent-Disposition: form-data; name="{field}"; filename="{name}"\r\n'
                     f'Content-Type: {mime}\r\n\r\n').encode() + data + b"\r\n")
    return bytes(body + b"--parity--\r\n")


def stamp(value):
    return int(value["$date"]["$numberLong"])


def normalize(value, ids, start, key=""):
    now = time.time_ns() // 1000000 + 1000
    if isinstance(value, dict):
        if set(value) == {"$date"}:
            offsets = [30, 90] if key == "diagnosticExpiresAt" else [0]
            for days in offsets:
                if start <= stamp(value) - days * DAY <= now:
                    return {"$date": {"$numberLong": f"+{days}d"}}
        return {k: normalize(v, ids, start, k) for k, v in value.items()}
    if isinstance(value, list):
        return [normalize(v, ids, start, key) for v in value]
    if isinstance(value, str):
        if key in DATE_FIELDS and value.endswith("Z") and start <= millis(value) <= now:
            return "*"
        if key in ("storagePath", "url", "download_url", "message"):
            return re.sub(MEDIA + "|rpt_[a-f0-9]{16}", lambda m: ids.get(m[0], m[0]), value)
        return ids.get(value, value)
    return value


def check(reply, status, delta, raw=False):
    http, headers, body = reply
    if http != (status if status < 400 or raw else 200):
        delta.append(f"unexpected HTTP {http}")
    if raw:
        return None
    obj = json.loads(body) if body else {}
    if obj.get("status_code") != status:
        delta.append(f"unexpected code {obj.get('status_code')}")
    return obj.get("data")


def diagnostic_rejection(route, step, replies):
    status = {"anonymous": 401, "minute-limit": 429, "day-limit": 429, "quota-fault": 503}.get(step["case"])
    if (route != ["POST", "/open-api/maayuan/diagnostics", "upload"] or not status
            or step.get("as", "upload") != ("public" if status == 401 else "upload")):
        return False
    (ks, kh, kb), (rs, rh, rb) = replies
    extra = {"vary": ["accept-encoding", "access-control-request-headers",
                      "access-control-request-method", "origin"],
             "x-content-type-options": "nosniff", "x-frame-options": "DENY", "x-xss-protection": "0"}
    retry = kh["retry-after"]
    limit = 86400 if step["case"] == "day-limit" else 60
    return (ks == rs == status and kb == rb == b'{"error":"diagnostic_request_rejected"}'
            and kh["cache-control"] == ["no-store"]
            and (retry == "" if status != 429 else retry.isdigit() and 1 <= int(retry) <= limit)
            and all(kh[k] == ([] if k == "vary" else "") for k in extra)
            and rh == {**kh, **extra})


def files(root):
    out = {}
    for folder in ("media", "private-media"):
        directory = root / folder
        if directory.is_symlink():
            raise RuntimeError("unsafe media root")
        for path in directory.glob("*"):
            if path.is_symlink() or not path.is_file():
                raise RuntimeError("unexpected media entry")
            out[folder + "/" + path.name] = path.read_bytes()
    return out


class Media:
    race = Content.race

    def __init__(self, auth, env, suite, root):
        self.auth, self.suite = auth, suite
        self.routes = suite["routes"]
        diagnostics = json.loads((HERE / "diagnostics.json").read_text())
        self.manifest = diagnostics["manifest"]
        for group in (json.loads((HERE / "feedback.json").read_text()), diagnostics):
            self.routes.update(group["routes"])
            suite["steps"].extend(group["steps"])
        env.update(PARITY_SUITE="media")
        self.dirs = [root / side / "data" for side in ("kt", "rs")]
        self.jpeg = root / "kt/fixture.jpg"
        for directory in self.dirs:
            directory.parent.mkdir(exist_ok=True)
            (directory.parent / "fixture.gz").write_bytes(GZIP)
        self.tokens = dict(upload=secrets.token_hex(16), integration="yhi_" + secrets.token_urlsafe(32))
        self.blocked = str(uuid.uuid4())
        auth.fixture.update(media=True, blocked=self.blocked,
                            uploadHash=hashlib.sha256(self.tokens["upload"].encode()).hexdigest(),
                            reviewHash=hashlib.sha256(self.tokens["integration"].encode()).hexdigest())
        values = dict(run=str(uuid.uuid4()), event=str(uuid.uuid4()), ticket="missing",
                      issue=hashlib.sha1(b"identity_unresolved|node:sample").hexdigest()[:24],
                      revision="missing", updated="2025-01-01T00:00:00Z", message="missing", score=0.875)
        self.values = [values.copy(), values.copy()]
        self.ids = [{}, {}]
        self.start = time.time_ns() // 1000000
        self.raw = self.reads = self.points = self.volumes = 0
        self.passed = [0, 0]
        self.notes = []

    def diagnostic_digest(self, side):
        manifest = substitute(compact(self.manifest).decode(),self.values[side]).encode()
        parts = [b"parity",b"sample",b"multipart",manifest,self.inputs["jpg"][2]]
        return hashlib.sha256(b"".join(len(p).to_bytes(8,"big")+p for p in parts)).hexdigest()

    def request(self, port, side, route, step):
        method, path, actor = self.routes[route]
        actor = step.get("as", actor)
        headers, body = {}, None
        if actor != "public":
            token = self.tokens[actor] if actor in self.tokens else self.auth.tokens[side][actor]["token"]
            headers["Authorization"] = "Bearer " + token
        values = dict(self.values[side], query=step.get("query", ""), queue=step.get("key") or "PENDING")
        key = step.get("key")
        values.update(file=values.get(key + "File", "sample.png") if key else "sample.png",
                      asset=values.get(key, "missing"))
        if "revision" in step:
            values["revision"] = step["revision"]
        if step.get("status") == 206:
            headers["Range"] = "bytes=0-7"
        if route in ("upload", "submit"):
            headers["Content-Type"] = "multipart/form-data; boundary=parity"
            if route == "upload":
                body = multipart([("file", *self.inputs[step["file"]])])
            else:
                if step["case"] == "receipt-rollback":
                    values["event"] = self.blocked
                manifest = substitute(compact(self.manifest).decode(), values).encode()
                if step["case"] == "wrong-roi":
                    manifest = manifest.replace(b'[0,0,16,16]', b'[0,0,15,16]')
                body = multipart([("manifest", "manifest.json", "application/json", manifest),
                                  ("files", *self.inputs["jpg"])])
        elif "body" in step:
            headers["Content-Type"] = "application/json"
            body = substitute(compact(step["body"]).decode(), values).encode()
        return send(port, method, substitute(path, values), headers, body)

    def write_response(self, i, reply, step, delta):
        route = step["route"]
        http, headers, body = reply
        obj = json.loads(body) if body else {}
        raw = "http" in step or route in ("submit", "intents")
        data = check(reply, step.get("http", step.get("code", 200)), delta, raw)
        if "result" in step and obj.get("status") != step["result"]:
            delta.append("receipt " + str(obj.get("status")))
        if route == "submit" and http == 200 and obj.get("event_id") != self.values[i]["event"]:
            delta.append("receipt event")
        if http == 429 and not 1 <= int(headers["retry-after"] or 0) <= 60:
            delta.append("quota TTL")
        if route == "upload" and "save" in step:
            key = step["save"]
            aid = (data or {}).get("id", "missing")
            self.values[i][key] = aid
            self.values[i][key + "File"] = aid + "." + step["file"]
            self.ids[i][aid] = key
        if route == "grant" and data:
            self.values[i]["revision"] = data["revision"]
        if route == "create" and data:
            self.values[i]["ticket"] = data["id"]
        if route in ("create", "append", "assign") and data:
            self.values[i].update(updated=data["updated_at"], message=data["messages"][-1]["id"])
        return obj

    def storage(self, i, step, before, state, delta):
        ids, values = self.ids[i], self.values[i]
        changes = step.get("change", "").split()
        for name, table in state.items():
            old, rows = before[name]["rows"], table["rows"]
            if name == "integration_tokens":
                # Authorized integration GETs also touch lastUsedAt.
                for items in (old, rows):
                    if len(items) != 1 or items[0]["ownerUserId"] != "parity":
                        delta.append("integration owner")
                if ({k:v for k,v in old[0].items() if k != "lastUsedAt"} !=
                        {k:v for k,v in rows[0].items() if k != "lastUsedAt"} or
                        name in changes and old == rows):
                    delta.append("integration change")
            elif (old != rows) != (name in changes):
                delta.append("unexpected change " + name)
            if name in ("admin_audit_logs", "feedback_workflow_events", "feedback_agent_reviews"):
                if rows[:len(old)] != old or len(rows) != len(old) + int(name in changes):
                    delta.append("append " + name)
            if name == "feedback_workflow_events" and "event" in step:
                if not rows or rows[-1]["action"] != step["event"] or rows[-1]["ticketId"] != values["ticket"]:
                    delta.append("workflow event")
            if name == "feedback_access_grants" and rows:
                if not re.fullmatch(UUID, values["revision"]) or rows[0]["revision"] != values["revision"]:
                    delta.append("grant revision")
                ids[rows[0]["revision"]] = "grant"
            if name not in ID_PATTERNS:
                continue
            for n, row in enumerate(rows):
                key = row["_id"]
                if name in ("admin_audit_logs", "feedback_workflow_events"):
                    key = key["$oid"]
                if not re.fullmatch(ID_PATTERNS[name], key):
                    delta.append("ID " + name)
                ids[key] = f"{name}-{n}"
                if name == "feedback_tickets":
                    if key != values["ticket"] or len(rows) != 1 or row["reporterUserId"] != "second":
                        delta.append("ticket owner/count")
                    for j, message in enumerate(row["messages"]):
                        mid = message["_id"]
                        if not re.fullmatch(ID_PATTERNS["messages"], mid):
                            delta.append("message ID")
                        ids[mid] = f"message-{j}"
                    first = row["messages"][0]
                    if ([a["_id"] for a in first["images"]] != [values["photo"]] or
                            [a["_id"] for a in first["files"]] != [values["log"]]):
                        delta.append("attachment references")
                    if step["route"] == "status" and name in changes and (
                            row["status"] != step["body"]["status"] or row.get("handlerUserId") != "agent"):
                        delta.append("handler/status")
        events = state[DIAG + "events"]["rows"]
        if step.get("result", "").startswith("accepted"):
            if not events or events[-1]["_id"] != values["event"]:
                delta.append("missing diagnostic")
            else:
                e = events[-1]
                values["manifest"] = e["manifestAssetId"]
                if e["images"]:
                    values["image"] = e["images"][0]["assetId"]
                issues = state[DIAG + "issues"]["rows"]
                if (len(e["images"]) != int(step["result"] == "accepted") or e["signatures"] != [values["issue"]]
                        or issues[0]["_id"] != {"$oid": values["issue"]}
                        or issues[0]["eventCount"] != {"$numberLong": str(len(events))}
                        or issues[0]["status"] != "NEW" or e["trace"][0]["score"] not in
                        ("0.875", {"$numberDecimal":"0.875"}) or
                        [r["_id"] for r in state[DIAG + "receipts"]["rows"]] != [r["_id"] for r in events]):
                    delta.append("diagnostic references/count/score")
        if step.get("fixture") == "decimalLog" and events[0]["trace"][0]["score"] != {"$numberDecimal":"0.625"}:
            delta.append("Decimal128")
        if step["route"] == "update" and DIAG + "issues" in changes:
            issue, = state[DIAG + "issues"]["rows"]
            if issue["status"] != step["body"]["status"] or issue["statusUpdatedBy"] != "parity":
                delta.append("diagnostic status")
        if step["route"] == "upload" and "save" in step:
            row = state["hub_media"]["rows"][-1]
            if len(state["hub_media"]["rows"]) != len(before["hub_media"]["rows"]) + 1 or row["_id"] != values[step["save"]]:
                delta.append("upload ID/count")
        if "admin_audit_logs" in changes:
            audit = state["admin_audit_logs"]["rows"][-1]
            if (audit["action"] != ("FEEDBACK_ACCESS_UPDATED" if step["route"] == "grant" else "FEEDBACK_ACCESS_DELETED")
                    or audit["actorUserId"] != "parity" or audit["targetUserId"] != "agent"):
                delta.append("grant audit")
        return self.volume(i, state, events, delta)

    def volume(self, i, state, events, delta):
        disk = files(self.dirs[i])
        ids, values = self.ids[i], self.values[i]
        expected = {"media/sample.png": ICON}
        logical = {}
        for a in state["hub_media"]["rows"]:
            aid, path = a["_id"], a["storagePath"]
            if not re.fullmatch(MEDIA, aid) or a.get("storageBackend") is not None:
                raise RuntimeError("invalid local media")
            ext = {"image/png":"png", "image/jpeg":"jpg", "text/plain":"log",
                   "application/json":"json", "application/gzip":"log.gz"}[a["mime"]]
            diag = a.get("diagnosticEventId")
            private = a["privateStorage"]
            prefix = "diagnostic-" if diag else "" if private else "/media/"
            if path != prefix + aid + "." + ext:
                raise RuntimeError("invalid storage path")
            location = "private-media/" + path if private else path[1:]
            data = disk.get(location, b"")
            if not data or a["size"] != {"$numberLong":str(len(data))}:
                delta.append("missing file/size")
            if diag:
                event = next(e for e in events if e["_id"] == diag)
                offset = 90 if ext == "json" else 30
                if (stamp(a["diagnosticExpiresAt"]) - stamp(event["createdAt"]) != offset * DAY or
                        not private or a["ownerUserId"] != event["userId"]):
                    delta.append("diagnostic retention/owner")
                ids[aid] = f"asset-{events.index(event)}-{ext}"
                if ext == "jpg":
                    if (not data.startswith(b"\xff\xd8") or not data.endswith(b"\xff\xd9") or
                            aid != event["images"][0]["assetId"]):
                        delta.append("JPEG")
                    if len(events) == 1 and state[DIAG+"storage"]["rows"][0]["bytes"] != {"$numberLong":str(len(data))}:
                        delta.append("budget")
                if ext == "json" and (json.loads(data)["event_id"] != diag or aid != event["manifestAssetId"]):
                    delta.append("manifest reference")
                if ext == "log.gz" and (data != GZIP or aid != event["log"]["assetId"]):
                    delta.append("gzip reference")
                expected[location] = data
            else:
                expected[location] = self.inputs[ext][2]
                if private and (a.get("feedbackTicketId") != (values["ticket"] if state["feedback_tickets"]["rows"] else None)
                                or not a["feedbackUpload"] or a["ownerUserId"] != "second"):
                    delta.append("feedback binding")
            logical[location.replace(aid, ids.get(aid, aid))] = data
        if expected != disk:
            delta.append("file bytes/residue")
        return logical

    def exchange(self):
        left, right = self.dirs
        for name in ("media", "private-media"):
            for root in self.dirs:
                (root / name).mkdir(exist_ok=True)
            tmp = left / (name + ".swap")
            (left / name).rename(tmp)
            (right / name).rename(left / name)
            tmp.rename(right / name)

    def read(self, port, i, item):
        target, key, status = (item + "::").split(":")[:3]
        route, _, actor = target.partition("@")
        status = int(status or 200)
        actor = actor or self.routes[route][2]
        reply = self.request(port, i, route, {"as":actor, "key":key, "status":status})
        delta = []
        binary = route in ("static", "attachment", "download", "evidence")
        data = check(reply, status, delta, (binary and not (route == "static" and status == 404)) or route == "log")
        if binary and status in (200, 206):
            if route == "static" and not key:
                expected = ICON
            else:
                aid = self.values[i].get(key, "missing")
                paths = [v for k,v in files(self.dirs[i]).items() if aid in k]
                expected = paths[0] if len(paths) == 1 else None
            if expected is None or reply[2] != (expected[:8] if status == 206 else expected):
                delta.append("download bytes")
        if route == "manage" and status == 200:
            if not data or data.get("reporter_email", "absent") != ("second@example.com" if actor == "parity" else None):
                delta.append("email visibility")
        elif route == "ticket" and data and ("parking" in data or "reporter_email" in data):
            delta.append("private workflow")
        if route == "event" and (not data or data["trace"][0]["score"] != self.values[i]["score"]
                                 or data["manifest"]["trace"][0]["score"] != 0.875):
            delta.append("score")
        if route == "external" and (not data or data.get("reporter_email") != "second@example.com"):
            delta.append("integration email")
        if route == "analysis" and (not data or data["stale"] != self.review_stale or data["confidence"] != 0.875):
            delta.append("review version")
        if route == "limited" and data and ("trace" in data["manifest"] or "trace" in data or "log" in data):
            delta.append("evidence visibility")
        return reply, delta

    def replay(self, ports, caches, mongo):
        self.inputs = {"png":("test.png","image/png",ICON), "jpg":("test.jpg","image/jpeg",self.jpeg.read_bytes()),
                       "log":("test.log","text/plain",b"hello"), "bad":("bad.png","image/png",b"bad"),
                       "gzip":("log.gz","application/gzip",GZIP)}
        login = dict(routes=self.routes, steps=[dict(route="login",case=u,user=u,pair=u) for u in self.suite["users"]])
        yield from self.auth.replay(login, ports, caches, None)
        self.raw = self.auth.raw
        self.review_stale = False
        receipt_hashes = [{},{}]
        before = mongo("media")
        for step in self.suite["steps"]:
            route, case = step["route"], step["case"]
            label = route + "-" + case
            if case == "with-reply":
                self.review_stale = True
            if "fixture" in step:
                if step["fixture"] == "decimalLog":
                    for root, values in zip(self.dirs, self.values):
                        values["score"] = 0.625
                        (root / "private-media/diagnostic-med_0000000000000001.log.gz").write_bytes(GZIP)
                else:
                    event = str(uuid.uuid4())
                    for values in self.values:
                        values["event"] = event
                        values["score"] = 0.875
                before = mongo(step["fixture"])
            prior_files = [files(root) for root in self.dirs]
            for cache in caches:
                cache.events.clear()
            if step.get("race"):
                # Both business errors and success use HTTP 200. Select by business code.
                pairs = [sorted(self.race(p, i, route, step), key=lambda r: json.loads(r[2]).get("status_code", 999))
                         for i,p in enumerate(ports)]
                replies, losers = zip(*pairs)
                diff = compare(*losers, [])
                self.raw += not diff
                for loser in losers:
                    code = json.loads(loser[2]).get("status_code")
                    fallback = json.loads(loser[2]) == dict(status_code=500, message="服务暂时不可用，请稍后再试")
                    if loser[0] != 200 or (code not in (400,409) and not fallback):
                        diff.append(f"claim conflict {loser[0]}/{code}")
                self.notes.append("抢绑失败业务码 " + "/".join(str(json.loads(r[2]).get("status_code")) for r in losers))
                print(label, "race", diff or "OK", flush=True)
                yield route, "T5", "claim-conflict", diff
            else:
                replies = [self.request(p,i,route,step) for i,p in enumerate(ports)]
            delta = []
            self.raw += not compare(*replies, [])
            objects = [self.write_response(i, reply, step, delta) for i,reply in enumerate(replies)]
            traces = [trace(c.events) for c in caches]
            if traces[0] != traces[1]:
                delta.append("Redis order")
            if route in ("submit", "intents"):
                for events in traces:
                    charged = [(k.split(b":")[1], int(n)) for _,k,n in events if k.startswith(b"diag:")]
                    expect = [] if case == "anonymous" else [(b"user",1)]
                    if step.get("packet"):
                        expect.append((b"account",len(self.inputs["jpg"][2])))
                    if charged != expect:
                        delta.append("quota charges")
            reads = step["read"].split()
            if step.get("result", "").startswith("accepted"):
                receipt_hashes[1][self.values[1]["event"]] = self.diagnostic_digest(1)
                # Resolve the new references before
                # either service reads the writer's files, including the no-image case.
                for i,state in enumerate(mongo("media")):
                    for event in state[DIAG+"events"]["rows"]:
                        if event["_id"] == self.values[i]["event"]:
                            self.values[i]["manifest"] = event["manifestAssetId"]
                            if event["images"]:
                                self.values[i]["image"] = event["images"][0]["assetId"]
            original = [[self.read(p,i,item) for i,p in enumerate(ports)] for item in reads]
            states = mongo("swapMedia")
            self.points += 1
            volumes = [self.storage(i, step, before[i], s, delta) for i,s in enumerate(states)]
            originals = [files(root) for root in self.dirs]
            for old,new in zip(prior_files, originals):
                if not old.items() <= new.items() or (old != new) != ("save" in step or step.get("result","").startswith("accepted")):
                    delta.append("unexpected volume change")
            if volumes[0] != volumes[1]:
                for name in volumes[0].keys() | volumes[1].keys():
                    blobs = [v.get(name,b"") for v in volumes]
                    if blobs[0] != blobs[1]:
                        hashes = {hashlib.sha256(b).hexdigest() for b in blobs}
                        if (name == "private-media/diagnostic-asset-0-jpg.jpg" and hashes == JPEG_HASHES
                                and all(len(b) == 631 for b in blobs)):
                            delta.append(Confirmed("b D22 JPEG bytes"))
                        else:
                            delta.append("file " + name)
                        if case == "accepted":
                            self.notes.append("诊断 JPEG 长度与 SHA-256 " + " / ".join(
                                f"{len(b)} {hashlib.sha256(b).hexdigest()}" for b in blobs))
            else:
                self.volumes += 1
            snapshots = [normalize(s,self.ids[i],self.start) for i,s in enumerate(states)]
            # Track each Rust digest across every swap. A Kotlin receipt must stay hashless.
            for i,snapshot in enumerate(snapshots):
                rows = snapshot[DIAG+"receipts"]["rows"]
                actual = {row["_id"]:row["requestHash"] for row in rows if "requestHash" in row}
                if actual!=receipt_hashes[i]:
                    delta.append("diagnostic receipt digest")
                elif actual:
                    delta.append(Confirmed("b D84 requestHash"))
                    for row in rows:
                        row.pop("requestHash",None)
            receipt_hashes.reverse()
            # saveIfUnchanged materializes these optional nulls. A subsequent exchange
            # can carry the same difference in either direction until the next update.
            tickets = [s["feedback_tickets"]["rows"] for s in snapshots]
            if all(len(rows) == 1 for rows in tickets):
                for left,right in (tickets,tickets[::-1]):
                    a,b = left[0],right[0]
                    fields = a.keys() - b.keys()
                    if (fields and fields <= {"adminReply","closedAt","handlerUserId","handledAt"}
                            and all(a[k] is None for k in fields) and a == {**b, **dict.fromkeys(fields)}
                            and a.get("workArea") == "MAAYUAN" and a["status"] == "OPEN"):
                        delta.append(Confirmed("b D26 null/absent " + "/".join(sorted(fields))))
                        for k in fields:
                            del a[k]
            for name in snapshots[0]:
                diff = first_diff(*(s[name] for s in snapshots))
                if diff:
                    delta.append("BSON " + name + diff[1:])
            normalized = [(r[0], r[1], compact(normalize(objects[i],self.ids[i],self.start))) for i,r in enumerate(replies)]
            if route == "submit" and diagnostic_rejection(self.routes[route], step, replies):
                delta.append(Confirmed("b D77 diagnostic rejection headers"))
            else:
                delta.extend(compare(*normalized, []))
            if "vary" in delta:
                for key in ("vary", "x-content-type-options", "x-frame-options", "x-xss-protection"):
                    self.notes.append(label + " " + key + " " + " / ".join(str(r[1][key]) or "缺省" for r in replies))
            if case == "minute-limit":
                self.notes.append("Retry-After 秒 " + "/".join(r[1]["retry-after"] for r in replies))
            print(label, delta or "OK", flush=True)
            yield route, "B4/T5/X3", case, list(dict.fromkeys(delta))
            before = states[::-1]
            self.ids.reverse()
            self.values.reverse()
            self.exchange()
            if [files(root) for root in self.dirs] != originals[::-1]:
                raise RuntimeError("volume exchange")
            for item, local in zip(reads,original,strict=True):
                cross = [self.read(p,i,item) for i,p in enumerate(ports)]
                self.reads += 1
                for i, pair in enumerate(((local[0],cross[1]),(cross[0],local[1]))):
                    diff = compare(pair[0][0],pair[1][0],[])
                    self.raw += not diff
                    diff.extend(pair[0][1] + pair[1][1])
                    self.passed[i] += not diff
                    if diff:
                        print(label, item, i, diff, flush=True)
                    yield re.split("[@:]",item)[0], ["Kotlin→Rust","Rust→Kotlin"][i], label+" "+item, list(dict.fromkeys(diff))

    def summary(self, rows):
        return [f"登录 {len(self.suite['users'])}，核签 {self.auth.pairs} 对令牌。检查点 {self.points}，"
                f"原始 HTTP 一致 {self.raw}/{len(rows)}，Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，"
                f"Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。文件名归一后整卷字节一致 {self.volumes}/{self.points}。",
                *self.notes, *[f"`{r}` " + "、".join(s["case"] for s in self.suite["steps"] if s["route"] == r)
                  for r in self.routes if any(s["route"] == r for s in self.suite["steps"])]]
