"""B1/H1/H5. Runtime route tables, owned indexes and a frozen business clock."""
import re
import uuid

from auth import millis
from isolation import TARGET, launch
from ledger import result, status
from replay import Confirmed, compare, send
from runtime import Runtime
from runtime_mongo import MongoRelay


def endpoints(method, path):
    # Keep framework resources, management and the deferred catalog groups out of application routes.
    if (path.startswith(("/swagger-ui", "/v3/api-docs", "/media/", "/avatar/", "/xinzhi/", "/portraits/"))
            or path == "/error" or "catalog" in path.split("/")
            or re.search(r"/[^/]*-catalogs?(?:/|$)",path)):
        return
    variants = [path.replace("{kind:S|P}",k) for k in ("S","P")] if "{kind:S|P}" in path else [path]
    for variant in variants:
        yield method,re.sub(r"\{[^{}]+\}","{}",variant)


def tables(root):
    spring = set()
    for line in (root/"kt/routes.spring").read_text().splitlines():
        spring.update(endpoints(*line.split(" ",1)))
    # Parse the locked Axum version's PathRouter only. Require a matching method table for every path.
    raw = (root/"rs/routes.axum").read_text().split(", fallback_router:",1)[0]
    paths = dict(re.findall(r'RouteId\((\d+)\): "([^"]+)"',raw))
    routers = dict(re.findall(r'RouteId\((\d+)\): MethodRouter\(MethodRouter \{ (.*?), fallback:',raw))
    if not paths or paths.keys()!=routers.keys() or not spring:
        raise ValueError(f"route table changed: Spring {len(spring)}, Axum {len(paths)}/{len(routers)}")
    rust = set()
    for key,path in paths.items():
        slots = re.findall(r"(\w+): (Route|None)\b", routers[key])
        if len(slots)!=9:
            raise ValueError("unrecognized Axum method slots")
        for method,slot in slots:
            if slot=="Route":
                rust.update(endpoints(method.upper(),path))
    return spring,rust


class Matrix(Runtime):
    sides = ("kt","rs","kt-peer")

    def prepare(self):
        self.commands[1] = [TARGET/"release/parity-matrix"]
        if not self.commands[1][0].is_file():
            raise RuntimeError("build --features parity-clock and copy to parity-matrix")
        del self.auth.fixture["runtime"]
        self.auth.fixture["matrix"] = True
        sid = str(uuid.uuid4())
        old = self.auth.fixture["sessions"][0]
        oid = "1234567890abcdef12345678"
        self.auth.fixture["sessions"].append(dict(old,_id=sid,user=oid))
        for tokens in self.auth.tokens:
            tokens["old"] = self.auth.pair(oid,sid,old["current"])
        self.env.pop("YUANHUB_JAR")
        self.env.pop("YUANHUB_BETA_LOCAL_TEST")
        self.env.pop("YUANHUB_BETA_CAMPAIGN_ID")
        self.env.update(PARITY_SUITE="matrix",YUANHUB_FEATURE_PRESET="full",TZ="Asia/Shanghai")
        for side in self.sides:
            (self.root/side).mkdir()
        self.freeze("2024-12-31T15:59:59.999Z")
        for _ in range(2):
            self.proxies.append(MongoRelay())
        self.release()

    def freeze(self, instant):
        for side in self.sides:
            (self.root/side/"instant").write_text(instant)

    def start(self,sockets,caches,reserve,ready):
        self.reserve,self.ready = reserve,ready
        self.admin = []
        for i,side in enumerate(self.sides[:2]):
            self.launch_service(side,i,sockets[i],caches[i],self.proxies[i])
        ready(self.root,self.children,self.admin)

    def launch_service(self, side, binary, sock, cache, proxy):
        management = self.reserve()
        port,admin = sock.getsockname()[1],management.getsockname()[1]
        sock.close()
        management.close()
        self.admin.append(admin)
        self.children[side] = launch(self.root,side,self.commands[binary],self.run,cache,self.env,port,
                                     runtime=(proxy,admin))
        return port

    def get(self,path,actor="aged"):
        return [send(port,"GET",path,{"Authorization":"Bearer "+self.auth.tokens[i][actor]["token"]})
                for i,port in enumerate(self.ports)]

    def legacy(self,caches,mongo):
        paths = [
            ("string-id","/user/info?userId=parity","aged"),
            ("object-id","/user/info?userId=1234567890abcdef12345678","aged"),
            ("role-i32-empty","/v1/admin/roles/users","aged"),
            ("no-role","/v1/admin/access/me","old"),
            ("empty-role","/v1/admin/access/me","shared"),
            ("old-choice","/user/choices","shared"),
            ("no-choice","/user/choices","aged"),
            ("session-no-previous","/v1/accounts","aged"),
            ("beta-default","/v1/beta/me","aged"),
        ]
        for case,path,actor in paths:
            pair = self.get(path,actor)
            diff = compare(*pair,["/data/server_now","/data/campaign/server_now"])
            if diff==["bytes"]:
                diff = []
            for reply in pair:
                data = result(reply).get("data")
                if case=="empty-role":
                    if status(reply)!=409 or result(reply).get("error",{}).get("code")!="account_confirmation_required":
                        diff.append("old choice guard")
                elif status(reply)!=200 or not data:
                    diff.append("expected successful read")
                elif case=="no-role" and (data["roles"] or data["permissions"]):
                    diff.append("unexpected permissions")
                elif case=="object-id" and (data["id"]!="1234567890abcdef12345678" or data["fans_count"]!=0):
                    diff.append("old profile")
            self.notes.append(f"B1 {case} {[status(r) for r in pair]} {diff}")
            yield case,"B1","legacy",diff

        # Force Kotlin's lazy indexes before starting a new Rust process against the same owned DBs.
        def warm(port):
            return status(send(port,"POST","/user/registration/start",{}))
        started = warm(self.ports[0])
        before = mongo("matrixIndexes")
        self.notes.append("B1 original names "+str({k:[x["name"] for x in v] for k,v in before.items()}))
        peer = self.launch_service("kt-peer",1,self.reserve(),caches[0],self.proxies[0])
        try:
            self.ready(self.root,self.children,[self.admin[-1]])
        except RuntimeError:
            if self.children["kt-peer"].poll() is None:
                raise
            yield "indexes","B1","Kotlin to Rust",["peer startup failed"]
            return
        read = send(peer,"GET","/user/choices",{"Authorization":"Bearer "+self.auth.tokens[0]["aged"]["token"]})
        retry = warm(peer)
        after = mongo("matrixIndexes")
        changed = [k for k,v in before.items() if after[k]!=v]
        ttl = all(any(index["key"]==[["expires",1]] and index.get("expireAfterSeconds")==0 for index in before[k])
                  for k in ("login_session","yuanhub_registration"))
        counts = {k:len(v) for k,v in before.items()}
        self.notes.append(f"B1 Kotlin indexes {counts}, changed {changed}, TTL {ttl}, warm {[started,status(read),retry]}")
        unique = any(x["key"]==[["email",1]] and x.get("unique") is True and not x.get("sparse")
                     and "partialFilterExpression" not in x for x in before["maa_user"])
        ok = unique and ttl and not changed and started==status(read)==retry==200
        yield "indexes","B1","Kotlin to Rust",[] if ok else ["indexes changed or missing"]

    def routes(self):
        spring,rust = tables(self.root)
        union = spring | rust
        self.notes.append(f"H1 Kotlin {len(spring)}, Rust {len(rust)}, shared {len(spring & rust)}, "
                          f"panel {'off' if self.env.get('PARITY_PANEL_OFF') else 'on'}")
        for method,path in sorted(union):
            key = method+" "+path
            present = [side for side,table in (("kt",spring),("rs",rust)) if (method,path) in table]
            yield key,"H1","registered",[] if len(present)==2 else [present[0]+" only"]
            sample = path.replace("{}","parity-missing")
            # A literal path can also match a sibling's variable path.
            allowed = {m for m,template in union if re.fullmatch(re.escape(template).replace(r"\{\}","[^/]+"),sample)}
            wrong = next(m for m in ("PATCH","DELETE","PUT","POST","GET") if m not in allowed)
            for variant,verb in (("anonymous",method),("wrong",wrong)):
                self.interrupt()
                pair = [send(port,verb,sample,{}) for port in self.ports]
                codes = [r[0] for r in pair]
                if verb=="POST" and path in ("/v1/operator/share/view","/v1/star/share/view"):
                    self.notes.append(f"H1 {key} {variant} HTTP {codes}, business {[status(r) for r in pair]}, "
                                      f"private {[r[1]['cache-control']==['no-store','private'] for r in pair]}")
                diff = [] if codes[0]==codes[1] else [f"{verb} {codes[0]}/{codes[1]}"]
                if (variant=="anonymous" and verb=="GET" and path in (
                        "/open-api/operator-match/accounts", "/open-api/operator-match/accounts/{}/roster")
                        and codes==[200,401] and pair[0][1]==pair[1][1]
                        and result(pair[0])==dict(status_code=500,message="服务暂时不可用，请稍后再试")
                        and result(pair[1])==dict(error=dict(code="unauthorized",message="作业匹配连接码无效或已停止"))):
                    diff = [Confirmed("b D76 GET 200(500)/401 unauthorized")]
                yield key,"H1",variant,diff

    def periods(self):
        year = "/v1/year-review?account_id=sample&year="
        for instant,y,end,coins in [("2024-12-31T15:59:59.999Z",2024,"2024-12-31",100),
                                    ("2024-12-31T15:59:59.999Z",2025,None,None),
                                    ("2024-12-31T16:00:00Z",2025,"2025-01-01",101),
                                    ("2024-12-31T16:00:00Z",2024,"2024-12-31",100)]:
            self.freeze(instant)
            pair = self.get(year+str(y))
            diff = compare(*pair,[])
            if diff==["bytes"]:
                diff = []
            for reply in pair:
                data = result(reply).get("data") or {}
                if end is None:
                    ok = status(reply)==400
                else:
                    ok = (status(reply)==200 and data.get("through_date")==end
                          and millis(data["generated_at"])==millis(instant)
                          and data["inventory"]["data"]["baijinbi"]==coins and data["records"]["data"]["total"]==1)
                if not ok:
                    diff.append("period")
            self.notes.append(f"H5 {instant} {y} {[status(r) for r in pair]} {diff}")
            yield "year","H5",f"{instant} {y}",diff
        for instant,amount in [("2024-12-31T20:59:59.999Z",None),("2024-12-31T21:00:00Z",90)]:
            self.freeze(instant)
            pair = self.get("/v1/inventory/mailbox-reserve/daily-status?account_id=sample&day=2025-01-01")
            diff = compare(*pair,[])
            if diff==["bytes"]:
                diff = []
            if any(status(r)!=200 or result(r)["data"].get("monthly_coins")!=amount for r in pair):
                diff.append("business day")
            self.notes.append(f"H5 {instant} mail {[status(r) for r in pair]} {diff}")
            yield "mail","H5",instant,diff

        baseline = self.get(year+"2025")
        for affected,spec in self.cfg["partitions"].items():
            for proxy in self.proxies:
                proxy.read_hits = 0
                proxy.read_fault = tuple(s.encode() for s in spec)
            try:
                pair = self.get(year+"2025")
            finally:
                for proxy in self.proxies:
                    proxy.read_fault = None
            hits = [proxy.read_hits for proxy in self.proxies]
            diff = compare(*pair,[])
            if diff==["bytes"]:
                diff = []
            for base,reply in zip(baseline,pair):
                expected = result(base).get("data") or {}
                for section in affected.split():
                    if expected.get(section,{}).get("status")!="ready":
                        diff.append("baseline "+section)
                    expected[section] = dict(status="unavailable",data=None,error_code=section+"_unavailable")
                if status(reply)!=200 or result(reply).get("data")!=expected:
                    diff.append("partition")
            if not all(hits):
                diff.append("no injection")
            self.notes.append(f"H5 {affected} hits {hits} {diff}")
            yield affected,"H5","read failure",diff
        restored = self.get(year+"2025")
        yield "year","H5","recovery",[] if baseline==restored and all(status(r)==200 for r in restored) else ["recovery"]

    def replay(self,ports,caches,mongo):
        self.ports = ports
        yield from self.legacy(caches,mongo)
        yield from self.routes()
        yield from self.periods()

    def summary(self,rows):
        for group in ("B1","H1","H5"):
            for variant in (("registered","anonymous","wrong") if group=="H1" else ("all",)):
                checks = [r for r in rows if r[1]==group and (variant=="all" or r[2]==variant)]
                self.notes.append(f"{group} {variant} {sum(not r[-1] for r in checks)}/{len(checks)}")
        return self.notes
