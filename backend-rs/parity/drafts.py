"""B9/T10/H8. Compare the winning writes and read each writer's exact documents on both sides."""
import json
import re
import time
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from threading import Barrier

from account import instant, plain
from auth import compact, millis, trace
from content import UUID
from ledger import result, response_label, status
from replay import compare, first_diff, send


def payload(body):
    if "draft" in body:
        return body["draft"]
    return [{k:v for k,v in m.items() if k!="extra"} for m in body["members"]]


def check_reply(reply, expected, delta, cache=True):
    if status(reply)!=expected or reply[0] != expected:
        delta.append("expected "+str(expected)+" got "+response_label(reply))
    if cache and "no-store" not in reply[1]["cache-control"]:
        delta.append("missing no-store")


def view(row, detail):
    item = plain(row)
    data = dict(id=item["_id"],game=item["game"],revision=item["revision"],updated_at=item["updatedAt"])
    if "membersJson" in row:
        data.update(name=item["name"],members=json.loads(item["membersJson"]))
    else:
        data.update(title=item["title"])
        if detail:
            data["draft"] = json.loads(item["payloadJson"])
    return data


class Drafts:
    def __init__(self, auth, env, suite, off):
        self.auth, self.suite, self.off = auth, suite, off
        self.groups = suite["groups"]
        auth.fixture["drafts"] = {spec[1]:payload(suite["bodies"][k]) for k,spec in self.groups.items()}
        env.update(PARITY_SUITE="drafts")
        if off:
            env["PARITY_PANEL_OFF"] = "1"
            auth.fixture["panelOff"] = True
        self.raw = self.points = self.reads = 0
        self.passed = [0,0]
        self.notes = []
        self.panel_index = False

    def compare(self, pair, delta, dynamic=False):
        diff = compare(*pair,[])
        self.raw += not diff
        if dynamic:
            normalized = []
            for code,headers,body in pair:
                obj = json.loads(body) if body else {}
                data = obj.get("data")
                if isinstance(data,dict) and "updated_at" in data:
                    # Each id, revision and timestamp is separately tied to the stored row.
                    data.update(id="*",updated_at="*")
                normalized.append((code,headers,compact(obj)))
            diff = compare(*normalized,[])
        if diff != ["bytes"]:
            delta.extend(diff)

    def call(self, i, method, path, body=None, actor="parity", pause=None):
        headers = {}
        if actor:
            headers["Authorization"] = "Bearer "+self.auth.tokens[i][actor]["token"]
        if body is not None:
            headers["Content-Type"] = "application/json"
        return send(self.ports[i],method,path,headers,body,pause)

    def panel(self, caches):
        for n,(route,http,body) in enumerate(self.suite["panel"]):
            if self.off and n>=2:
                break
            method,path = self.suite["routes"][route]
            for cache in caches:
                cache.events.clear()
            replies = [self.call(i,method,path,compact(body) if body else None) for i in range(2)]
            delta = []
            for r,cache in zip(replies,caches):
                if self.off:
                    if (r[0],status(r))!=(200,404):
                        delta.append("disabled "+response_label(r))
                else:
                    check_reply(r,http,delta)
                    code = "battle_rules_unavailable" if http==503 else "invalid_battle_panel"
                    if result(r).get("error",{}).get("code")!=code:
                        delta.append("expected "+code)
                key = f"access-limit:user:parity:{method}:{path}".encode()
                if trace(cache.events) != ([] if self.off else [("increment",key,b"60")]):
                    delta.append("panel counter")
            self.compare(replies,delta)
            label = " / ".join(response_label(r) for r in replies)
            self.notes.append(route+" "+label)
            yield route,"H8",str(n),delta

    def indexes(self, states, delta):
        for kind,(_,table,index,_) in self.groups.items():
            wanted = {"_id_":["_id"]}
            if (self.panel_index if kind=="PANEL" else not self.off):
                wanted[index] = ["userId","accountId","slot"]
                if kind=="PRESET":
                    wanted["battle_preset_name"] = ["userId","accountId","game","name"]
            pair = [s[table]["indexes"] for s in states]
            if pair[0]!=pair[1]:
                delta.append(table+" index options")
            for indexes in pair:
                keys = {idx["name"]:[k for k,v in idx["key"] if v==1] for idx in indexes}
                if (keys!=wanted or any(idx["name"]!="_id_" and idx.get("unique") is not True
                                        for idx in indexes)):
                    delta.append(table+" index definition")

    def command(self, kind, step):
        body = deepcopy(self.suite["bodies"][kind])
        node = body.get("draft",body)
        if "name" in step:
            node["name" if kind=="PRESET" else "title"] = step["name"]
        if "rev" in step:
            body["revision"] = step["rev"]
        if step["case"]=="oversize":
            node["padding"] = "a"*1048576
        if step["case"]=="invalid":
            if kind=="PANEL":
                node["workspace"]["slots"] = [7,7]
            elif kind=="TEAM":
                node["operators"].pop()
            else:
                node["members"][0]["discs"] = "甲\n 甲"
        return body

    def request(self, i, step, body):
        method, race = step["method"], step.get("race")
        ident = self.ids[i].get(step.get("id"),step.get("id"))
        query = step.get("query","?account_id="+step["account"])
        actor = step.get("actor","parity")
        raw = step["raw"].encode() if "raw" in step else compact(body) if method in ("PUT","POST") else None

        def issue(target, pause=None):
            path = self.path+("/"+target if target else "")+query
            return self.call(i,method,path,raw,actor,pause)

        if race=="delete":
            # Hold the final byte of a valid CAS while DELETE commits.
            deleted = []
            def remove():
                deleted.append(self.call(i,"DELETE",self.path+"/"+ident+query))
            return [issue(ident,remove),*deleted]
        if not race:
            return [issue(ident)]
        start = Barrier(2)
        def concurrent(target):
            start.wait(timeout=5)
            return issue(target)
        with ThreadPoolExecutor(max_workers=2) as pool:
            tasks = [pool.submit(concurrent,target) for target in (ident,"seed1" if race=="rename" else ident)]
            return sorted((f.result() for f in tasks),key=lambda r:r[0])

    def storage(self, kind, step, i, replies, before, state, body, delta):
        _,table,_,limit = self.groups[kind]
        preset = kind=="PRESET"
        case, method = step["case"],step["method"]
        old = {r["_id"]:r for r in before[table]["rows"]}
        now = {r["_id"]:r for r in state[table]["rows"]}
        if any(before[t]["rows"]!=state[t]["rows"] for t in state if t!=table):
            delta.append("unrelated collection changed")
        expected = old.copy()
        ident = self.ids[i].get(step.get("id"),step.get("id"))

        def saved(reply):
            data = result(reply).get("data") or {}
            key = data.get("id","missing")
            if method=="POST":
                if not re.fullmatch(UUID,key) or key in old:
                    delta.append("new UUID")
                slot = step["slot"] % limit
                revision = 1
            else:
                targets = ("seed0","seed1") if case=="rename" else (ident,)
                if key not in targets or key not in old:
                    delta.append("wrong CAS target")
                    return
                slot = int(old[key]["slot"]["$numberInt"])
                revision = step["rev"]+1
            if key not in now:
                delta.append("missing saved row")
                return
            stamp = millis(data["updated_at"])
            if not self.start<=stamp<=time.time_ns()//1000000:
                delta.append("write clock")
            date = {"$date":{"$numberLong":str(stamp)}}
            row = dict(_id=key,userId="parity",accountId=step["account"],game="代号鸢",
                       slot={"$numberInt":str(slot)},revision={"$numberLong":str(revision)},updatedAt=date,
                       _class="com.lhs.share.hub.repository.entity.Battle"+("Preset" if preset else "Draft"))
            text = compact(payload(body)).decode()
            if preset:
                row.update(name=body["name"].strip(),membersJson=text)
            else:
                row.update(title=body["draft"]["title"],payloadJson=text,
                           createdAt=old[key]["createdAt"] if method=="PUT" else date)
            expected[key] = row
            detail = view(row,True)
            if method=="POST" and not preset:
                detail["updated_at"] = data["updated_at"]
            if data!=detail:
                delta.append("write response vs BSON")
        if step.get("race")=="delete" or method=="DELETE" and step["http"]==200:
            expected.pop(ident,None)
            if result(replies[-1]).get("data")!={"deleted":True}:
                delta.append("delete acknowledgement")
        elif method in ("POST","PUT") and step["http"]==200:
            saved(replies[0])
            if case=="rename" and not preset:
                saved(replies[1])
                if {result(r).get("data",{}).get("id") for r in replies}!={"seed0","seed1"}:
                    delta.append("two independent draft titles")
        diff = first_diff(expected,now)
        if diff:
            delta.append("BSON "+table+diff[1:])

    def read(self, kind, i, step, detail):
        path = self.path
        if detail:
            key = step.get("id") or step.get("save","missing")
            path += "/"+self.ids[i].get(key,key)
        return self.call(i,"GET",path+"?account_id="+step["account"])

    def verify_read(self, kind, i, step, detail, reply, state, delta):
        if self.off and kind=="PANEL":
            if (reply[0],status(reply))!=(200,404):
                delta.append("disabled read")
            return
        _,table,_,limit = self.groups[kind]
        rows = [r for r in state[table]["rows"] if r["userId"]=="parity" and r["accountId"]==step["account"]]
        if detail:
            key = step.get("id") or step.get("save","missing")
            ident = self.ids[i].get(key,key)
            expected = next((view(r,True) for r in rows if r["_id"]==ident),None)
        else:
            rows.sort(key=lambda r:plain(r["updatedAt"]["$date"]),reverse=True)
            field = "presets" if kind=="PRESET" else "drafts"
            expected = {"limit":limit,field:[view(r,False) for r in rows]}
        check_reply(reply,404 if expected is None else 200,delta)
        diff = first_diff(expected,result(reply).get("data"))
        if diff:
            delta.append("read vs BSON "+diff)

    def steps(self, kind):
        if self.off and kind=="PANEL":
            for method,ident in [("GET",None),("GET","seed0"),("POST",None),("PUT","seed0"),("DELETE","seed0")]:
                yield dict(case="disabled",method=method,id=ident,account="last",rev=1,http=404)
            return
        for spec in self.suite["steps"]:
            if spec.get("presetOnly") and kind!="PRESET" or self.off and spec["case"]!="first":
                continue
            step = {"account":"sample","http":200,**spec}
            if kind=="PRESET" and step["case"]=="duplicate":
                step.update(http=409)
                del step["save"]
            yield step

    def replay(self, ports, caches, mongo):
        self.ports = ports
        login = dict(routes=self.suite["routes"],steps=[dict(route="login",case=u,user=u,pair=u)
                                                     for u in self.suite["users"]])
        yield from self.auth.replay(login,ports,caches,None)
        self.raw = self.auth.raw
        before = mongo("drafts")
        initial = []
        self.indexes(before,initial)
        if before[0]!=before[1]:
            initial.append("initial BSON")
        yield from self.panel(caches)
        if mongo("drafts")!=before:
            initial.append("panel changed drafts")
        for kind,(self.path,table,_,_) in self.groups.items():
            self.ids = [{},{}]
            preset = kind=="PRESET"
            for step in self.steps(kind):
                case,method,race = step["case"],step["method"],step.get("race")
                route = kind+" "+method+(" /{id}" if step.get("id") else "")
                label = kind+"-"+case
                body = self.command(kind,step)
                delta,initial = initial,[]
                for cache in caches:
                    cache.events.clear()
                self.start = time.time_ns()//1000000
                replies = [self.request(i,step,body) for i in range(2)]
                if trace(caches[0].events)!=trace(caches[1].events):
                    delta.append("Redis order")
                first = [r[0] for r in replies]
                for r in first:
                    if case=="disabled":
                        if (r[0],status(r))!=(200,404):
                            delta.append("disabled "+response_label(r))
                    else:
                        check_reply(r,step["http"],delta,case!="anonymous")
                    if step["http"]==409:
                        entity = "battle_preset" if preset else "battle_draft"
                        reason = "name_conflict" if preset and "duplicate" in case else (
                            "revision_conflict" if case=="stale" else "limit")
                        if result(r).get("error",{}).get("code")!=entity+"_"+reason:
                            delta.append("expected "+reason)
                self.compare(first,delta,True)
                if race:
                    second = [r[1] for r in replies]
                    errors = []
                    for r in second:
                        check_reply(r,200 if race=="delete" or race=="rename" and not preset else 409,errors)
                        if r[0]==409:
                            code = ("battle_preset" if preset else "battle_draft")+(
                                "_revision_conflict" if race=="cas" else "_name_conflict" if preset else "_limit")
                            if result(r).get("error",{}).get("code")!=code:
                                errors.append("expected "+code)
                    self.compare(second,errors,True)
                    self.notes.append(label+" 并发第二响应 "+" / ".join(response_label(r) for r in second))
                    yield kind+" DELETE /{id}" if race=="delete" else route,"T10",case+"-second",errors
                if kind=="PANEL" and case=="last":
                    self.panel_index = True
                if "save" in step:
                    for ids,reply in zip(self.ids,first):
                        ids[step["save"]] = (result(reply).get("data") or {}).get("id","missing")
                details = [False] if preset else [False,True]
                local = [[self.read(kind,i,step,d) for i in range(2)] for d in details]
                states = mongo("swapDrafts")
                self.points += 1
                self.indexes(states,delta)
                for i in range(2):
                    self.storage(kind,step,i,replies[i],before[i],states[i],body,delta)
                    for d,pair in zip(details,local):
                        self.verify_read(kind,i,step,d,pair[i],states[i],delta)
                if case=="rollback":
                    self.notes.append(label+" 拒写后不变集合 "+" / ".join(
                        f"{sum(s[k]==old[k] for k in s)}/{len(s)}" for s,old in zip(states,before)))
                codes = " / ".join(response_label(r) for r in first)
                print(label,codes,delta or "OK",flush=True)
                self.notes.append(label+" "+codes)
                yield route,"B9/T10/H8",case,list(dict.fromkeys(delta))
                before = states[::-1]
                self.ids.reverse()
                for detail,originals in zip(details,local):
                    cross = [self.read(kind,i,step,detail) for i in range(2)]
                    self.reads += 1
                    for i,pair in enumerate(((originals[0],cross[1]),(cross[0],originals[1]))):
                        diff = []
                        self.compare(pair,diff)
                        self.passed[i] += not diff
                        yield kind+" GET"+(" /{id}" if detail else ""),["Kotlin→Rust","Rust→Kotlin"][i],case,diff
        if mongo("drafts")!=before:
            raise RuntimeError("final read changed drafts")

    def summary(self, rows):
        return [f"登录 2，核签 {self.auth.pairs} 对令牌，检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}。",
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                *self.notes]
