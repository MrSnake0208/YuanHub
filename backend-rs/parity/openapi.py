"""T9/H7. Keep random credentials in memory, including during cross-store reads."""
import base64
import json
import re
import time

from account import digest, match_rejection
from auth import compact, millis
from content import UUID, substitute
from inventory import hashed, wire
from isolation import HERE
from ledger import outcome, result
from replay import Confirmed, send, upload_84, upload_difference_84
from transactions import Transactions, parallel


class OpenApi(Transactions):
    tables = dict(accounts="sub_accounts", tokens="open_api_token", match="operator_match_connection",
                  keys="open_api_upload_receipts", stock="inventory_current", log="inventory_records",
                  revision="inventory_revision", operators="operator_current", records="operator_records",
                  stars="star_state_current", slots="star_loadout_current")

    def __init__(self,auth,env,suite,root):
        super().__init__(auth,env,suite)
        auth.fixture.update(openapi=True)
        env.update(YUANHUB_FEATURE_DATA_SYNC="true", YUANHUB_FEATURE_SYNC_DOWNLOAD="true")
        self.docs = {name:json.loads((HERE/(name+".json")).read_text())["uploads"]
                     for name in ("inventory","operator")}
        registry = root / "BOOT-INF/classes/yuanhub/feature-settings.tsv"
        rows = [line.split("\t") for line in registry.read_text().splitlines()[1:] if not line.startswith("#")]
        self.release = "f-"+digest("".join(f"{r[0]}={env.get(r[1],r[3])}\n" for r in sorted(rows)).encode())
        self.fences = [0,0]
        self.receipts = [{},{}]

    def request(self,i,writer,route,step,pause=None):
        v = self.values[writer]
        method,path = self.routes[route]
        body = step.get("body")
        headers = {}
        if route in ("matched","roster"):
            token = v[step.get("bearer","match")]
        elif route in self.docs or route == "preview":
            token = v["token"]
            if step.get("digest"):
                token = hashed(token.encode())
            if route == "preview":
                at = "2025-01-01T00:00:01Z"
                record = dict(account_id="local",record_id="sample",record_type="operator_snapshot",game="如鸢",
                              effective_at=at,snapshot_scope="listed",source_kind="scan",
                              entries=[dict(level=5,operator_id="unit",name="合成")])
                body = dict(format="myshare-operator-exchange",version=3,exported_at=at,
                            producer=dict(platform="fixture",version="1"),records=[record],
                            accounts=[dict(id="local",name="合成",game_scope="如鸢")])
            else:
                body = wire(self.docs[route][step["dto"]],step.get("reverse"))
                headers["Idempotency-Key"] = step["key"]
        else:
            token = self.auth.tokens[i][step.get("as","parity")]["token"]
        headers["Authorization"] = "Bearer "+token
        if route in ("disable","reduce"):
            headers["If-Match"] = v[step.get("version","version")]
        if body is not None:
            headers["Content-Type"] = "application/json"
        return send(self.ports[i],method,substitute(path,{**v,**step}),headers,
                    compact(body) if body is not None else None,pause)

    def write(self,i,step):
        route = step["route"]
        def call(pause=None):
            return self.request(i,i,route,step,pause)
        if step.get("race"):
            if i and upload_84(step, self.routes[route], second=True) == 204:
                def timed():
                    start = time.monotonic()
                    reply = call()
                    return reply, start, time.monotonic()
                first, second = sorted(parallel(timed, timed), key=lambda item: item[0][0])
                # Rust waits 10 + 30 + 60 ms for a pending reservation. The subsequent
                # two-way retry must still return 204 once the winning transaction commits.
                elapsed = second[2] - second[1]
                self.pending = (first[0][0] == 204 and second[0][0] == 422
                                and elapsed >= .1 and second[2] < first[2])
                self.notes.append(f"{route} Rust 并发第二响应 {second[0][0]}，耗时 {elapsed*1000:.1f} ms，"
                                  f"先于首笔成功响应 {second[2] < first[2]}。")
                return [first[0], second[0]]
            return sorted(parallel(call,call),key=lambda r:r[0])
        if step.get("second") == "disable" or step["case"] == "rotate":
            stopped = []
            reply = call(lambda:stopped.append(self.request(i,i,step["second"],{})))
            return [reply,*stopped]
        if step.get("second") == "stop":
            return parallel(call,lambda:self.request(i,i,"stop",{"as":"second"}))
        return [call()]

    def token_identity(self,i,row,data,delta):
        v,ids = self.values[i],self.ids[i]
        if "token" in data:
            v.update(id=data["token_id"],token=data["token"])
            if (not re.fullmatch(UUID,v["id"]) or not re.fullmatch("[a-f0-9]{32}",v["token"])
                    or len(base64.b64decode(row["encryptedSecret"],validate=True)) != 60
                    or millis(data["created_at"]) != int(row["createTime"]["$date"]["$numberLong"])):
                delta.append("token format/time")
            ids.update({v["id"]:"id",v["token"]:"secret",row["encryptedSecret"]:"cipher",row["token"]:"digest"})
        else:
            v["old"] = v["version"]
            if data.get("token_hint") != v["token"][-4:]:
                delta.append("hint")
            ids[v["token"][-4:]] = "hint"
        generation = 1 if "token" in data else 2
        codes = [10002,20002,20004] if generation == 1 else [10002]
        scope = [{"$numberInt":str(c)} for c in codes]
        fields = ["parity","upload",v["id"],"如鸢","1735689600000","null",str(codes),str(codes),
                  "null",str(generation),"confirmed-v1","null" if generation == 1 else "1",self.release,"true","false",
                  "[20001, 20007, 50001, 50002, 30003, 30004, 30005, 50003, 50004]"]
        raw = ", ".join(f"{len(f.encode('utf-16-le'))//2}:{f}" for f in fields).encode()
        v["version"] = data["version"]
        if (v["version"] != '"'+hashed(raw)+'"' or row["_id"] != v["id"] or row["userId"] != "parity"
                or row["token"] != hashed(v["token"].encode()) or row["accountId"] != "upload"
                or row["scope"] != scope or row["grantedScopes"] != scope
                or row.get("presetRevision") != (None if generation == 1 else {"$numberInt":"1"})
                or row["authorizationVersion"] != {"$numberLong":str(generation)}):
            delta.append("token/version preimage")
        ids[v["version"]] = "version-"+str(generation)
        if not i:
            self.notes.append(f"授权代次 {generation}，令牌原文 32 字节，版本原文 {len(raw)} 字节。")

    def check(self,i,step,replies,before,state,delta):
        route,case = step["route"],step["case"]
        v,ids = self.values[i],self.ids[i]
        data = result(replies[0]).get("data")
        if route in ("issue","reduce") and data:
            self.token_identity(i,state["open_api_token"]["rows"][0],data,delta)
        if route == "connect":
            if "match" in step.get("change",""):
                if "match" in v:
                    v["retired"] = v["match"]
                v.update(connection=data["connection_id"],match=data["token"])
                if (not re.fullmatch(UUID,v["connection"]) or not re.fullmatch("ymatch_[a-f0-9]{32}",v["match"])
                        or v["match"] in ids or v["connection"] in ids):
                    delta.append("match rotation")
                ids.update({v["connection"]:"connection-"+case,v["match"]:"match-"+case})
            rows = state["operator_match_connection"]["rows"]
            if (len(rows)!=1 or rows[0]["publicId"] != v["connection"] or rows[0]["token"] != v["match"]
                    or rows[0]["_id"] != "operator-match:parity" or rows[0]["userId"] != "parity"
                    or data != dict(connection_id=v["connection"],token=v["match"])
                    or step.get("race") and replies[0] != replies[1]):
                delta.append("retained connection")
        if route == "stop":
            v["retired"] = v["match"]
        if "keys" in step.get("change",""):
            code = 10002 if route=="inventory" else 20002
            key = compact(["parity","upload",1735689600000,"如鸢",v["id"],code,step["key"]])
            dto = compact(self.docs[route][step["dto"]])
            identity = hashed(key)
            ids[identity] = route+"-"+step["key"]
            self.receipts[i][identity] = dict(_id=identity,hash=hashed(dto),accepted=step["http"]==204)
            if not i:
                self.notes.append(f"{route} {case} 键原文 {len(key)}，DTO {len(dto)} 字节。")
        receipts = state[self.tables["keys"]]["rows"]
        if receipts != list(self.receipts[i].values()):
            delta.append("receipt key/hash/accepted")
        for name in ("inventory_records","operator_records"):
            rows = state[name]["rows"]
            for r in rows:
                if r["userId"]!="parity" or r["accountId"]!="upload":
                    delta.append("record ownership")
                if name=="inventory_records" and r.get("sourceConnectionId")!=v["id"]:
                    delta.append("source connection")
                ids[r["_id"]["$oid"]] = name+"-"+r["recordId"]
            if len(rows)>1:
                delta.append("duplicate "+name)
        if route=="operator" and case=="claim":
            expected = [dict(r,loadoutFence={"$numberLong":"1"}) if r["accountId"]=="upload" else r
                        for r in before["star_state_current"]["rows"]]
            if state["star_state_current"]["rows"] != expected:
                delta.append("loadout fence")
        if route=="issue" and data:
            self.fences[i] += 1
        if i and route=="operator" and case=="claim":
            self.fences[i] += 1
        account = state["sub_accounts"]["rows"][0]
        expected = dict(before["sub_accounts"]["rows"][0],recruitmentFence={"$numberLong":str(self.fences[i])})
        if account != expected or account["userId"]!="parity" or account["accountId"]!="upload":
            delta.append("account fence")
        if state["sub_accounts"]["rows"][1:] != before["sub_accounts"]["rows"][1:]:
            delta.append("foreign account")

    def check_response(self,i,step,n,reply,delta):
        route = step.get("second",step["route"]) if n else step["route"]
        if route in self.docs:
            expected = upload_84(step,self.routes[route],n) if i else None
            if n and expected == 204 and self.pending:
                expected = 422
            if reply[2] or (reply[0] not in (204,422) if n and not i else reply[0] != (expected or step["http"])):
                delta.append("upload status/body")
        elif not n or step["case"]!="rebuild":
            data = outcome(reply,{} if n else step,delta)
            if route=="preview" and step["case"]=="projection":
                if (not data or set(data)!=set("format version accepted partial review rejected unchanged items".split())
                        or len(data["items"])!=1 or data["accepted"]!=1):
                    delta.append("scan projection")
                else:
                    item = data["items"][0]
                    allowed = set("account_id operator_id record_id status changes warnings blocking_errors stale target_revision revision observed_status".split())
                    if set(item)-allowed or item.get("account_id")!="upload" or item.get("operator_id")!="unit":
                        delta.append("scan item projection")

    def reads_for(self,step):
        self.step = step
        if step["route"] in ("connect","stop"):
            if step["route"]=="stop":
                return ["connections","matched@retired"]
            reads = ["connections","copy","matched","roster@upload","roster@stale"]
            return reads + (["matched@retired"] if step["case"] in ("rebuild","rotate") else [])
        reads = ["tokens","current","records"]
        if step["case"]!="invalid":
            reads.append("secret")
        if step["route"] in self.docs:
            reads.append(step["route"]+"@retry")
            if step["case"] not in ("in-flight","revoked"):
                reads.append("firstSync")
        return reads

    def read(self,i,writer,read,state,delta):
        route,_,param = read.partition("@")
        v = self.values[writer]
        step = self.step if param=="retry" else {}
        if route=="roster":
            step = dict(account=param)
        if param=="retired":
            step = dict(bearer="retired")
        reply = self.request(i,writer,route,step)
        if param=="retry":
            self.check_response(i,step,0,reply,delta)
            return reply
        if param=="retired":
            if reply[0] not in (200,401) or result(reply).get("data") is not None:
                delta.append("retired connection accepted")
            return reply
        exists = bool(state["open_api_token"]["rows"])
        data = outcome(reply,{"http":404} if route=="secret" and not exists else {},delta)
        if route=="secret" and exists and data != dict(token=v["token"]):
            delta.append("secret mismatch")
        if route=="current":
            items = {k:v["count"] for row in data or [] if row["entity_type"]=="item" for k,v in row["entries"].items()}
            if items != ({"fixture_x":8} if state["inventory_records"]["rows"] else {}):
                delta.append("stock read")
        if route=="firstSync" and data:
            synced = bool(state["inventory_records"]["rows"])
            if (set(data)!=set("connection_id account_id synced record_id received_at data_type".split())
                    or data["connection_id"]!=v["id"] or data["synced"]!=synced
                    or data["record_id"]!=("first" if synced else None)):
                delta.append("sync projection")
        if route=="tokens" and (len(data or [])!=int(exists) or exists and
                (data[0]["version"]!=v["version"] or data[0]["token_hint"]!=v["token"][-4:] or "token" in data[0])):
            delta.append("token list")
        if route=="copy" and data != dict(connection_id=v["connection"],token=v["match"]):
            delta.append("match secret")
        if route=="matched" and data != dict(connection_id=v["connection"],accounts=[
                dict(id=a,name=a,game="如鸢") for a in ("upload","stale")]):
            delta.append("account projection")
        if route=="roster":
            entry = ((data or {}).get("operators") or {}).get("unit",{})
            slots = dict(main1="测试星",main2=None,main3=None,support1=None,support2=None,support3=None)
            if (not data or set(data)!=set("connection_id account updated_at operators version".split())
                    or data["account"]!=dict(id=param,name=param,game="如鸢") or data["connection_id"]!=v["connection"]
                    or set(entry)!=set("owned level elite stars panel discs main_stars assist_stars disc_loadouts star_slots".split())
                    or set(entry["panel"])-set("status attack hp reason assumed_fields".split())
                    or entry["star_slots"]!=(slots if param=="upload" else None)
                    or entry["main_stars"]!=(["测试星"] if param=="upload" else [])):
                delta.append("roster projection")
        return reply

    def changes(self,i,step):
        expected = super().changes(i,step)
        if i and step["route"]=="operator" and step["case"]=="claim":
            expected.add("accounts")
        return expected

    def snapshot(self,i,state):
        snap = super().snapshot(i,state)
        # The cumulative value is checked before removing the D48 increment.
        snap["sub_accounts"]["rows"][0]["recruitmentFence"] = {"$numberLong":str(self.fences[0])}
        return snap

    def compare_write(self,step,n,pair,issues):
        if n and step["case"]=="rebuild":
            if match_rejection("stop",step,"second",pair):
                issues.append(Confirmed("b D76 foreign stop 500/404"))
                return
            if any(r[0]!=404 for r in pair):
                issues.append("foreign stop")
        if upload_difference_84(step,self.routes[step["route"]],pair,n):
            issues.append(Confirmed(f"b D84 upload 422/{pair[1][0]}"))
            return
        super().compare_write(step,n,pair,issues)
        if not n and not issues and step["route"]=="operator" and step["case"]=="claim":
            issues.append(Confirmed("b D48 recruitmentFence +0/+1"))

    def check_pair(self,read,step,pair,delta):
        if read==step["route"]+"@retry" and upload_difference_84(step,self.routes[step["route"]],pair):
            delta.append(Confirmed("b D84 upload replay 422/409"))
        elif read=="matched@retired" and match_rejection("matched",step,None,pair):
            delta.append(Confirmed("b D76 stopped match 500/401"))
        else:
            if read=="matched@retired" and any(r[0]!=401 for r in pair):
                delta.append("unexpected stopped match response")
            super().check_pair(read,step,pair,delta)
