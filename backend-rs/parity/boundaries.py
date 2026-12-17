"""T1–T10. Two processes per implementation, one owned data set per side."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import secrets
import time
import uuid

from auth import address, compact
from drafts import payload
from inventory import Inventory, hashed, key_bytes, wire
from isolation import HERE, ICON
from ledger import result, response_label
from media import Media, GZIP
from operators import Operators, difference_80
from redis import ttl, value
from replay import Confirmed, boundary_84, send
from runtime import Runtime
from runtime_mongo import MongoRelay
from transactions import parallel


def suite(name):
    return json.loads((HERE / (name+".json")).read_text())


def code(reply):
    return result(reply).get("status_code", reply[0]) if reply[0] == 200 else reply[0]


def label(reply):
    if reply[0] == 200 and "status_code" not in result(reply):
        return "200 "+result(reply).get("status","")
    if isinstance(result(reply).get("error"),str):
        return str(reply[0])+" (error)"
    return response_label(reply)


class Boundaries(Runtime):
    def __init__(self, auth, env, cfg, root, run, commands, children, share, interrupt):
        super().__init__(auth,env,cfg,root,run,commands,children,share,interrupt)
        del auth.fixture["runtime"]
        env.pop("YUANHUB_JAR")
        self.ops = Operators(auth,env,suite("operator"),root)
        self.media = Media(auth,env,suite("media"),root)
        self.inventory = self.suite = suite("inventory")
        self.drafts = suite("drafts")
        self.content = suite("content")
        self.media.tokens["other"] = secrets.token_hex(16)
        auth.fixture.update(boundaries=True,campaign=cfg["campaign"],
                            otherHash=hashlib.sha256(self.media.tokens["other"].encode()).hexdigest(),
                            grants={k:hashed(self.ops.tokens[k].encode()) for k in ("train","upload")},
                            payloads={self.drafts["groups"][k][1]:payload(self.drafts["bodies"][k])
                                      for k in ("TEAM","PANEL")})
        env["PARITY_SUITE"] = "boundaries"

    def prepare(self):
        peer = self.root/"kt-peer"
        peer.mkdir()
        (peer/"fixture.gz").write_bytes(GZIP)
        for _ in range(2):
            self.proxies.append(MongoRelay())
        self.release()

    def start(self, sockets, caches, reserve, ready):
        self.launch_pair(sockets,caches,reserve)
        ready(self.root,self.children,self.admin)
        self.media.inputs = {"jpg":("test.jpg","image/jpeg",self.media.jpeg.read_bytes()),
                             "png":("test.png","image/png",ICON),"log":("test.log","text/plain",b"hello")}

    def release(self):
        super().release()
        for proxy in self.proxies:
            proxy.forward.set()

    def http(self, i, port, path, body=None, actor="parity", method="POST", match=None, token=None, key=None):
        headers = {}
        if actor:
            headers["Authorization"] = "Bearer "+(token or self.auth.tokens[i][actor]["token"])
        if body is not None:
            headers["Content-Type"] = "application/json"
        if match:
            headers["If-Match"] = match
        if key:
            headers["Idempotency-Key"] = key
        return send(port,method,path,headers,compact(body) if body is not None else None)

    def setup(self, i, name, phase):
        port = self.ports[i]
        def prepare(path, *args, **kwargs):
            reply = self.http(i,port,path,*args,**kwargs)
            if code(reply) != 200:
                raise ValueError(path.split("/")[2]+" "+label(reply))
            return result(reply).get("data")
        def request(path, body=None, other=None, **kwargs):
            return lambda p,alt=False:self.http(i,p,path,other if alt else body,**kwargs)
        if name == "register":
            user = "bound"+phase
            start = prepare("/user/registration/start",actor=None)
            proof = prepare("/user/registration/display",dict(flow=start["flow"],notice=start["notice"]),actor=None)
            confirmation = dict(flow=start["flow"],notice=proof,generation=0,adult=True,accept_terms=True,
                                request_id="parity-delivery-"+phase)
            cache = self.caches[i]
            previous = set(cache.keys)
            prepare("/user/sendRegistrationToken",dict(email=address(user),confirmation=confirmation),actor=None)
            def received():
                return next((v for k in cache.keys.copy()-previous if k.startswith(b"email-code:REGISTER:")
                             and (v:=value(cache,k))),None)
            if not self.wait(received,4):
                raise ValueError("no synthetic delivery")
            confirmation.update(generation=1,request_id="parity-register-"+phase)
            body = dict(user_name=user,email=address(user),password=self.auth.password,
                        registration_token=received()[2:].decode(),confirmation=confirmation)
            self.lookup[i] = start["lookup"]
            self.wrong_password[i] = request("/user/register",dict(body,password="x"+self.auth.password[1:-1]+"!"),actor=None)
            return request("/user/register",body,dict(body,user_name=user+"x"),actor=None)
        if name == "choice":
            version = prepare("/user/choices",actor="second",method="GET")["version"]
            notice = prepare("/user/notice/start",{},actor="second")
            proof = prepare("/user/notice/display",notice,actor="second")
            rid = "parity-confirm-"+phase
            body = dict(action="confirm",request_id=rid,adult=True,accept_terms=True,notice=proof)
            pair = self.auth.tokens[i]["second"]
            digest = self.auth.choice_digest
            actor = digest("actor","second",pair["id"],pair["issued"])
            self.expected[i][name] = [1,1,digest("decision","second",rid),
                digest("intent",actor,version,"confirm",True,True,proof)]
            return request("/user/choices/decisions",body,dict(action="withdraw",request_id=rid),
                           actor="second",match=version)
        if name == "beta":
            return request("/v1/beta/join",dict(campaign_id=self.cfg["campaign"],rules_version="v1",
                           accepted_terms=True,accept_waitlist=True,intent_tags=[]),actor="third")
        if name == "account":
            return request("/v1/accounts",dict(name="新档案"))
        if name == "share":
            prefix = "/user/share-revocation/"
            choices = prepare(prefix+"verify",dict(password=self.auth.password),actor="aged")
            selection = next(r["selection"] for r in choices if r["name"]=="sample")
            proof = prepare(prefix+"prepare",dict(selection=selection),actor="aged")
            self.receipt[i] = proof["request"]
            return request(prefix+"confirm",dict(intent="revoke_all"),actor="aged",match='"'+proof["confirmation"]+'"')
        if name == "nav":
            return request("/v1/nav/preferences/desktop",dict(schema_version=1,expected_version=0,
                           hidden_items=["star","operator"]),method="PUT")
        if name == "help":
            body = next(s["body"] for s in self.content["steps"] if s["route"]=="save" and s["case"]=="legacy")
            return request("/v1/admin/help/articles/guide/draft",body,method="PUT")
        if name == "approve":
            path = "/v1/admin/changelog"
            body = next(s["body"] for s in self.content["steps"] if s["route"]=="entry" and s["case"]=="create")
            entry = prepare(path,body,actor="second")
            path += "/"+entry["id"]
            prepare(path+"/submit",dict(expected_version=0),actor="second")
            return request(path+"/approve",dict(expected_version=1))
        if name == "attach":
            ids = []
            for ext in ("png","log"):
                reply = self.media.request(port,i,"upload",dict(file=ext,query="?feedback=true",**{"as":"second"}))
                ids.append(result(reply)["data"]["id"])
            return request("/v1/reports",dict(type="BUG",category="UI",title="附件",content="复现",media_ids=ids),
                           actor="second")
        if name == "diagnosis":
            self.expected[i][name] = [1,1,1,self.media.values[i]["event"]]
            def diagnostic(p,alt=False):
                if not alt:
                    return self.media.request(p,i,"submit",dict(case="accepted"))
                old = self.media.values[i]["run"]
                try:
                    self.media.values[i]["run"] = str(uuid.uuid4())
                    return self.media.request(p,i,"submit",dict(case="changed"))
                finally:
                    self.media.values[i]["run"] = old
            return diagnostic
        if name == "calendar":
            return request("/v1/activity-calendar/subscriptions/old",
                           dict(account_id="sample",expected_version=None,subscribed=True),method="PUT")
        if name == "redeem":
            return request("/v1/redeem-codes/test/redemption?account_id=sample",method="PUT")
        if name == "inventory":
            def doc(key):
                return Inventory.body(self,dict(account="sample",route="import",doc=key))
            return request("/v1/inventory/import",doc("increment"),doc("other"))
        if name == "mail":
            commands = self.inventory["commands"]
            prepare("/v1/inventory/mailbox-reserve?account_id=mail",commands["save"],method="PUT")
            body = commands["partial"]
            return request("/v1/inventory/mailbox-reserve/claim?account_id=mail",body,
                           dict(body,selection=dict(white_coin_mail_counts=[0,1],fu_chuan_mail_count=1)))
        if name == "star":
            save = next(s for s in self.ops.suite["steps"] if s["case"]=="targets" and s["route"]=="save")
            reply = self.ops.request(port,i,"save",save)
            if code(reply)!=200:
                raise ValueError(label(reply))
            body = self.ops.suite["commands"]["consume"]
            return request("/v1/star-state/completions",body,dict(body,expected_star_revision=2))
        if name == "operator":
            def doc(level):
                return self.ops.body(dict(route="import",account="sample",level=level),i)
            return request("/v1/operator/import",doc(5),doc(6))
        if name == "training":
            plan = prepare("/v1/operator/training-run?account_id=train",self.ops.suite["commands"]["plan"],method="PUT")
            run = self.ops.values[i]["run"] = plan["run"]["run_id"]
            body = self.ops.body(dict(route="claim",account="train"),i)
            self.expected[i][name] = [1,body["execution_id"],run]
            return request("/open-api/operator/training-run/batches",body,dict(body,runs=1),token=self.ops.tokens["train"])
        if name == "upload":
            dto = self.inventory["uploads"]
            self.expected[i][name] = [1,1,8,1,True,hashed(key_bytes("one")),hashed(compact(dto["first"]))]
            return request("/open-api/v2/inventory/upload",wire(dto["first"],False),wire(dto["reward"],False),
                           token=self.ops.tokens["upload"],key="one")
        group = name.upper()
        return request(self.drafts["groups"][group][0]+"?account_id=last",self.drafts["bodies"][group])

    def exercise(self,i,name,phase,target):
        call = self.setup(i,name,phase)
        proxy = self.proxies[i]
        main,peer = self.ports[i],self.peers[i]
        if phase=="lost":
            proxy.arm(target)
            try:
                replies = [call(main)]
            finally:
                proxy.armed = False
            hit = (proxy.kind,proxy.lost)
        else:
            replies = parallel(lambda:call(main),lambda:call(peer))
            replies.sort(key=lambda r:(code(r), (result(r).get("data") or {}).get("duplicates",0)
                         if name in ("inventory","operator") else result(r).get("status")=="duplicate"))
            hit = None
        return call,replies,hit

    def verify(self,i,name,run):
        call,replies,hit = run
        replay = call(self.peers[i])
        all_replies = replies+[replay]
        labels = [label(r) for r in all_replies]
        issues = []
        expected_kind = "write" if name in ("account","nav","team","panel") else "commit"
        if hit and hit != (expected_kind, 2):
            issues.append("ack missing")
        if name in ("choice","register","mail","inventory","operator","training","star","upload"):
            changed = call(self.ports[i],True)
            labels.append("changed "+label(changed))
            if code(changed)!=409 or (name=="upload" and changed[2]):
                issues.append("changed")
        if name=="register":
            wrong = self.wrong_password[i](self.peers[i])
            labels.append("password "+label(wrong))
            if code(wrong)!=409:
                issues.append("password")
            query = self.http(i,self.peers[i],"/user/registration/result",dict(lookup=self.lookup[i]),actor=None)
            if result(query).get("data",{}).get("status")!="completed":
                issues.append("lookup")
        if name=="share":
            query = self.http(i,self.peers[i],"/user/share-revocation/receipt",dict(request=self.receipt[i]),actor="aged")
            if code(query)!=200 or result(query).get("data",{}).get("status")!="completed":
                issues.append("receipt")
        if name in ("inventory","operator") and code(replay)==200:
            data = result(replay)["data"]
            if (data.get("accepted"),data.get("duplicates"))!=(0,1) or any(
                    code(r)==200 and result(r)["data"].get("duplicates")!=n for n,r in enumerate(replies)):
                issues.append("duplicates")
        if name=="diagnosis":
            event = self.media.values[i]["event"]
            if any(r[0]!=200 or result(r)!=dict(status="duplicate" if n else "accepted",event_id=event)
                   for n,r in enumerate(all_replies)):
                issues.append("diagnostic receipt")
        if name=="beta" and any(result(r).get("data",{}).get("enrollment_status")!="ACTIVE"
                                for r in all_replies if code(r)==200):
            issues.append("slot")
        if name in ("register","choice","star","training","mail","share","redeem"):
            if any(result(r)!=result(replay) for r in replies if code(r)==code(replay)==200):
                issues.append("receipt differs")
        if name=="choice" and code(replay)==200:
            data = result(replay)["data"]
            if not data.get("accepted") or not data.get("adult") or data.get("revision")!=1:
                issues.append("choice")
        if name=="mail" and code(replay)==200 and result(replay)["data"].get("version")!=2:
            issues.append("reserve")
        if name=="training" and code(replay)==200:
            data = result(replay)["data"]
            if data.get("execution_id")!=self.expected[i][name][1] or data.get("runs")!=2:
                issues.append("execution")
        if name=="upload" and any(r[2] for r in all_replies):
            issues.append("upload body")
        wanted = 204 if name=="upload" else 200
        rejected = ("account","nav","help","approve","calendar","team","panel")
        expected_replay = 409 if name in rejected else 400 if name=="attach" else wanted
        if code(replay)!=expected_replay:
            issues.append("replay")
        if not hit and name in ("register","choice","beta","share","diagnosis","redeem","inventory","mail","star",
                                 "operator","training","upload") and code(replies[1])!=wanted:
            issues.append("second")
        if not hit and name in rejected and code(replies[1])!=409:
            issues.append("CAS or limit")
        if not hit and name=="attach" and code(replies[1]) not in (400,500):
            issues.append("attachment already bound")
        if not hit and code(replies[0])!=wanted:
            issues.append("winner")
        return labels,issues

    def reservation(self, mongo):
        # This insert is outside the business transaction and survives a failed response.
        dto = self.inventory["uploads"]["reward"]
        receipt = [hashed(key_bytes("reserved")),hashed(compact(dto)),False]
        def attempt(i,port,doc):
            reply = self.http(i,port,"/open-api/v2/inventory/upload",wire(doc,False),
                              token=self.ops.tokens["upload"],key="reserved")
            return reply[0] if not reply[2] else None
        first = []
        for i,proxy in enumerate(self.proxies):
            proxy.arm("open_api_upload_receipts")
            try:
                first.append(attempt(i,self.ports[i],dto))
            finally:
                proxy.armed = False
        before = mongo("boundaryState")
        retry = [attempt(i,port,dto) for i,port in enumerate(self.peers)]
        changed = [attempt(i,port,self.inventory["uploads"]["first"]) for i,port in enumerate(self.ports)]
        after = mongo("boundaryState")
        hits = [(p.kind,p.lost) for p in self.proxies]
        clean = all(s["reserved"]==receipt and s["revoke"]==[1,1,8] for s in before+after)
        self.notes.append(f"reservation {hits}, first {first}, replay {retry}, changed {changed}, unchanged {clean}")
        issues = []
        if not clean or hits!=[("write",2)]*2:
            issues.append("reservation storage/ack")
        if first!=[422,422] or retry!=[422,422]:
            issues.append("reservation failure")
        if not issues and changed==[422,409]:
            return [Confirmed("b D84")]
        if changed!=[409,409]:
            issues.append("changed")
        return issues

    def cross_read(self, mongo, phase, runs):
        # Read the exact same documents on both services, then restore them and verify no backfill.
        flow, receipt = "yuanhub_registration", "maayuan_diagnostic_receipts"
        values = self.media.values[0]
        event = values["event"]
        digest = self.media.diagnostic_digest(1)
        duplicate = dict(status="duplicate",event_id=event)
        conflict = dict(error="Diagnostic event conflict")

        def diagnostics(i, hashed_row):
            call = runs["diagnosis"][i][0]
            requests = [call(self.peers[i],True),
                        self.media.request(self.peers[i],i,"submit",{"case":"foreign","as":"other"})]
            expected = (409,conflict) if hashed_row and i==1 else (200,duplicate)
            return [(r[0],result(r))==expected for r in requests], [r[0] for r in requests]

        native = [diagnostics(i,i==1) for i in range(2)]
        original = mongo("swapReceipts")
        checks = []
        for i,port in enumerate(self.peers):
            writer = 1-i
            lookup = self.http(i,port,"/user/registration/result",dict(lookup=self.lookup[writer]),actor=None)
            repeat = runs["register"][writer][0](port)
            ok = (code(lookup)==200 and result(lookup).get("data")=={"status":"completed"}
                  and label(repeat)=="409 (409) choice_changed")
            same = runs["diagnosis"][i][0](port)
            changed, statuses = diagnostics(i,writer==1)
            self.notes.append(f"{phase} writer {('kt','rs')[writer]} lookup/retry {label(lookup)}, {label(repeat)}. "
                              f"diagnosis changed/foreign native {native[writer][1]}, peer same {label(same)}, "
                              f"changed/foreign {statuses}")
            checks.append((ok,same[0]==200 and result(same)==duplicate,changed))
        exchanged = mongo("swapReceipts")
        for writer,source in enumerate(original):
            ok,same,changed = checks[1-writer]
            side = ("kt","rs")[writer]
            for table,field,group in [(flow,"submission","B1"),(receipt,"requestHash","T5")]:
                rows = source[table]["rows"]
                valid = len(rows)==1 and rows==exchanged[1-writer][table]["rows"]
                if writer:
                    valid = valid and isinstance(rows[0].get(field),str) and bool(rows[0][field])
                else:
                    valid = valid and field not in rows[0]
                if table==flow:
                    valid = valid and ok and rows[0].get("submitted") is True
                else:
                    valid = (valid and rows[0]["_id"]==event and (not writer or rows[0][field]==digest)
                             and same and all(changed) and all(native[writer][0]))
                yield field,group,phase+"-"+side,[] if valid else ["BSON or replay"]

    def revoke(self,i):
        main,peer = self.ports[i],self.peers[i]
        issue = self.http(i,main,"/user/open-api/token",dict(account_id="upload",scopes=["inventory:write"],remark="合成"))
        if code(issue)!=200:
            return ["issue "+label(issue)]
        data = result(issue)["data"]
        def upload():
            return self.http(i,main,"/open-api/v2/inventory/upload",wire(self.inventory["uploads"]["reward"],False),
                             token=data["token"],key="held")
        proxy = self.proxies[i]
        proxy.arm("inventory_records",hold=True)
        with ThreadPoolExecutor(1) as pool:
            task = pool.submit(upload)
            try:
                if not proxy.at_commit.wait(5):
                    return ["gate missed "+label(task.result())]
                revoke = self.http(i,peer,"/user/open-api/tokens/"+data["token_id"],method="DELETE",match=data["version"])
                before = task.done()
            finally:
                proxy.armed = False
                proxy.forward.set()
            return [code(revoke),before,code(task.result()),code(upload())]

    def replay(self,ports,caches,mongo):
        login = dict(routes={"login":["POST","/user/login"]},
                     steps=[dict(route="login",case=u,user=u,pair=u) for u in ("parity","second","third")])
        yield from self.auth.replay(login,ports,caches,None)
        for phase in ("lost","race"):
            mongo("boundaryStart" if phase=="lost" else "boundaryReset")
            mongo("beta")
            self.lookup,self.receipt,self.wrong_password = {},{},{}
            event = str(uuid.uuid4())
            for v in self.media.values:
                v["event"] = event
            expected = dict(register=[1,1,1,1],beta=[1,1,100,1],account=[1],share=[1,1,0],nav=[1,1],
                help=[1,2,1],approve=[1,1],attach=[1,2],calendar=[1],redeem=[1],inventory=[1,1,2,3],mail=[1,1,90,3,2,1],
                star=[1,1,1,1,True],operator=[1,5],team=[100,1],panel=[100,1])
            self.expected = [expected.copy(),expected.copy()]
            runs = {}
            for name,(group,target) in self.cfg["targets"].items():
                if name=="diagnosis" and phase=="race":
                    minute = b"diag:user:parity:minute"
                    # Wait for the synthetic user's real quota window. Never reset a counter.
                    remaining = max((ttl(c,minute) for c in caches if minute in c.keys),default=0)
                    if remaining > 60000:
                        raise RuntimeError("unexpected quota TTL")
                    if remaining > 0:
                        time.sleep(remaining/1000+.05)
                    self.interrupt()
                self.interrupt()
                try:
                    runs[name] = [self.exercise(i,name,phase,target) for i in range(2)]
                except (KeyError,TypeError,ValueError,StopIteration) as e:
                    detail = type(e).__name__
                    print(phase,name,"setup",detail,flush=True)
                    self.notes.append(f"{phase} {name} setup {detail}")
                    yield name,group,phase,["setup"]
                    continue
                print(phase,name,[(hit,[label(r) for r in rs]) for _,rs,hit in runs[name]],flush=True)
            before = mongo("boundaryState")
            checks = {name:[self.verify(i,name,r) for i,r in enumerate(pair)] for name,pair in runs.items()}
            after = mongo("boundaryState")
            for name,pair in runs.items():
                issues,notes = [],[]
                for i,(labels,errors) in enumerate(checks[name]):
                    state = before[i][name]
                    initial = [1,0,99,0] if name=="beta" and phase=="lost" else self.expected[i][name]
                    if state!=initial or after[i][name]!=self.expected[i][name]:
                        errors.append("storage")
                    safe = [n if not isinstance(n,str) else "id" for n in state]
                    if state!=after[i][name]:
                        safe += ["→"]+[n if not isinstance(n,str) else "id" for n in after[i][name]]
                    notes.append(f"{pair[i][2]} {labels} {safe} {errors}")
                    issues.extend(errors)
                if checks[name][0][0]!=checks[name][1][0]:
                    issues.append("responses")
                if boundary_84(phase,name,checks[name]):
                    issues = [Confirmed("b D84")]
                if name=="operator" and phase=="race" and issues==["second","responses"]:
                    first,second = zip(*(r[1] for r in pair))
                    step = dict(route="import",case="first",account="sample",level=5,race=200,
                                change="current records",extraFence="D48")
                    if difference_80(step,self.ops.routes["import"],first,second):
                        issues = [Confirmed("b D80")]
                line = f"{phase} {name} "+" / ".join(notes)
                self.notes.append(line)
                print(line,flush=True)
                yield name,self.cfg["targets"][name][0],phase,list(dict.fromkeys(issues))
            if "diagnosis" in runs and "register" in runs:
                yield from self.cross_read(mongo, phase, runs)
        yield "upload","T9","reservation",self.reservation(mongo)
        timing = [self.revoke(i) for i in range(2)]
        state = [s["revoke"] for s in mongo("boundaryState")]
        self.notes.append(f"held commit revoke / already completed / upload / retry {timing}, state {state}")
        yield "revoke","T9","held",[] if timing==[[200,False,204,401]]*2 and state==[[2,2,10]]*2 else ["timing/state"]

    def summary(self,rows):
        return [f"检查点 {len(rows)}，一致 {sum(not row[-1] for row in rows)}，含三对登录。"
                "每端依次为应答丢弃位置与次数、首次/并发第二次/跨进程重放/异文、写后状态及失败项。",*self.notes]
