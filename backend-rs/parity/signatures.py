"""S2/S7. Keep raw vectors, credentials, ciphertexts and proofs in memory only."""
import base64
import hashlib
import hmac
import json
import secrets
import subprocess

from auth import address, compact, encode, millis
from isolation import HERE, clean_env
from replay import Confirmed, compare, send


def sha(data):
    return hashlib.sha256(data).hexdigest()


def invoke(command, data, cwd, env=None):
    proc = subprocess.run(command, input=compact(data)+b"\n", capture_output=True, timeout=240,
                          cwd=cwd, env=env, start_new_session=True)
    lines = [s[7:] for s in proc.stdout.splitlines() if s.startswith(b"PARITY ")]
    if proc.returncode or len(lines) != 1:
        # Do not forward the streams, which may include test credentials.
        errors = [s.split(b":")[0][:96] for s in proc.stderr.splitlines()
                  if b"error" in s.lower() or b"Exception" in s or b"panicked" in s]
        raise RuntimeError(f"{command[0]} vector process {proc.returncode}: {errors[:4]}")
    return json.loads(lines[0])


def canonical(values):
    return "".join(f"{k}={str(v).lower()}\n" for k,v in sorted(values.items())).encode()


class Signatures:
    def __init__(self, auth, env, suite, root, java):
        self.root, self.java, self.suite = root, [*java[:-1], HERE/"ParitySignatures.java"], suite
        self.session = auth.tokens[0]["aged"]
        self.jwt = auth.key
        self.metadata = env["YUANHUB_RELEASE_METADATA_TOKEN"] = secrets.token_hex(32)
        env.update(suite["features"])
        self.legacy = auth.fixture["signatures"] = secrets.token_hex(16)
        self.aes = env["YUANHUB_OPENAPI_STORAGE_KEY"]
        self.notes = []
        self.docs = suite["documents"]
        for row in self.docs:
            row.update(published_at="2023-12-01T00:00:00Z",sha256=sha(row["text"].encode()))
        self.package = compact(dict(site="parity",contact=address("parity"),approved=True,
                                    required_at="2025-01-01T00:00:00Z",documents=self.docs))
        env["YUANHUB_DOCUMENTS_SHA256"] = sha(self.package)
        for side in ("kt","rs"):
            folder = root/side/"shared/documents"
            folder.mkdir(parents=True)
            (folder/(sha(self.package)+".json")).write_bytes(self.package)

    def check(self, name, results):
        results = list(results)
        bad = [str(i+1) for i,v in enumerate(results) if not v]
        note = f"{name} {len(results)-len(bad)}/{len(results)}"
        print(note, "failed "+",".join(bad) if bad else "", flush=True)
        self.notes.append(note)
        if bad:
            self.errors.append(name+" #"+",".join(bad))

    def vectors(self, env):
        self.errors = []
        t, p = self.docs[2], self.docs[1]
        actor = ["actor","parity",self.session["id"],self.session["issued"]]
        sign = lambda fields: encode(hmac.digest(self.jwt,compact(["yuanhub-choice-v1","parity",fields]),"sha256"))
        self.actor = sign(actor)
        self.state = lambda n:["state","parity:parity",n,1,dict(sorted(p["purposes"].items())),"next"]
        self.version = lambda n:'"'+sign(self.state(n))+'"'
        self.proof = lambda stage,at:[stage,self.actor,t["id"],t["sha256"],t["summary"],
                                      p["id"],p["sha256"],p["summary"],at]
        self.decision = ["decision","parity","parity-confirm-01"]
        self.intent = lambda notice:["intent",self.actor,self.version(0),"confirm",True,True,notice]
        self.sign = sign
        at = 1709251200
        fields = [actor,self.state(0),self.state(1),self.proof("notice",at),self.proof("display",at),
                  self.decision,self.intent(dict(terms="v2",privacy="p1",receipt="sample")),
                  ["intent",self.actor,self.version(1),"withdraw",None,None,None]]
        tokens = [dict(token=v["token"],owner=v["owner"],plain=self.legacy+v["suffix"]) for v in self.suite["tokens"]]
        data = dict(id=secrets.token_hex(12),key=secrets.token_hex(32),aes=self.aes,tokens=tokens,
                    tc3=self.suite["tc3"],cos=self.suite["cos"],choice=fields)
        java = invoke(self.java,data,self.root,clean_env(self.root))
        for item,kt in zip(tokens,java["tokens"],strict=True):
            item["sealed"] = kt["sealed"]
        rust = invoke(["cargo","test","--offline","-p","yuanhub-server","--lib","parity_signatures",
                       "--","--ignored","--nocapture"],dict(data,jwt=self.jwt.decode(),package=self.package.decode()),HERE.parent)
        for item,rs in zip(tokens,rust["tokens"],strict=True):
            item["sealed"] = rs["sealed"]
        read = invoke(self.java,dict(aes=self.aes,tokens=tokens),self.root,clean_env(self.root))
        sets = list(zip(tokens,java["tokens"],rust["tokens"],read["tokens"],strict=True))
        self.check("token SHA-256",(k["hash"] == r["hash"] == "sha256:"+sha(t["plain"].encode()) for t,k,r,_ in sets))
        self.check("AES same IV",(k["sealed"] == r["same"] and len(base64.b64decode(k["sealed"])) ==
                   28+len(t["plain"].encode()) for t,k,r,_ in sets))
        self.check("AES Kotlin → Rust",(r["plain"] == t["plain"] for t,_,r,_ in sets))
        self.check("AES Rust → Kotlin",(back["plain"] == t["plain"] for t,_,_,back in sets))
        self.check("AES rejection",(r["reject"] and back["reject"] for _,_,r,back in sets))
        self.check("Rust legacy",(r["legacy"] == t["plain"] for t,_,r,_ in sets))
        tc3 = list(zip(java["tc3"],rust["tc3"],strict=True))
        for i,content in enumerate(("application/json","application/json; charset=utf-8")):
            self.check("TC3 "+content,(k[i] == r[i] for k,r in tc3))
        self.defaults = [k[1] == r[0] for k,r in tc3]
        self.notes.append(f"TC3 两端默认请求头签名一致 {sum(self.defaults)}/{len(tc3)}")
        self.check("COS window",(all(f"{k}={c['start']};{c['end']}&" in s for s in (kt,rs)
                   for k in ("q-key-time","q-sign-time")) for c,kt,rs in zip(data["cos"],java["cos"],rust["cos"],strict=True)))
        self.check("COS authorization",(kt == rs for kt,rs in zip(java["cos"],rust["cos"],strict=True)))
        choices = list(zip(fields,java["choice"],rust["choice"],strict=True))
        self.prefix = {f[0]:base64.b64decode(raw).rsplit(b",",1)[0] for f,raw,_ in choices
                       if f[0] in ("notice","display")}
        self.check("choice preimage",(kt == rs[0] for _,kt,rs in choices))
        self.check("choice HMAC",(encode(hmac.digest(self.jwt,base64.b64decode(kt),"sha256")) == rs[1]
                                  for _,kt,rs in choices))

        self.expected_count = len(choices)
        env["PARITY_SUITE"] = "signatures"
        env["PARITY_CHOICE_CHECKS"] = json.dumps([[f,rs[1]] for f,_,rs in choices])

    def get(self, path, headers=None):
        return [send(p,"GET",path,headers or {}) for p in self.ports]

    def documents(self):
        index = self.get("/v1/public/documents")
        versions, html, texts = [], [], []
        for row in self.docs:
            path = "/documents/"+row["kind"]+"/versions/"+row["id"]
            pair = self.get("/v1/public"+path)
            if pair[0] != pair[1]:
                print("version", row["id"],compare(*pair,[]))
            versions.append(pair[0] == pair[1] and pair[0][0] == 200)
            data = [json.loads(r[2])["data"] for r in pair]
            texts.append(all(v["text"].encode() == row["text"].encode() and
                             v["version"]["sha256"] == sha(v["text"].encode()) for v in data))
            page = self.get(path)
            if page[0] != page[1]:
                print("html",row["id"],compare(*page,[]))
            html.append(page[0] == page[1] and page[0][0] == 200 and
                        sha(page[0][2]) == sha(page[1][2]) and "default-src 'none'" in page[0][1]["content-security-policy"])
        self.check("HTML + SHA-256",html)
        self.check("text + SHA-256",texts)
        if index[0] != index[1]:
            print("index", compare(*index,[]))
        self.check("metadata",[index[0] == index[1] and index[0][0]==200,*versions])
        public = self.get("/v1/public/config")
        info = self.get("/version",{"X-Release-Metadata":self.metadata})
        releases = [json.loads(r[2])["data"] for r in info]
        self.check("package SHA-256",[all(d["documents_sha256"] == sha(self.package) for d in releases)])
        config = [d["feature_config"] for d in releases]
        self.check("feature JSON",[public[0] == public[1],compact(config[0]) == compact(config[1]) and
                                   all(compact(c) in r[2] for c,r in zip(config,info))])
        inputs = canonical(self.suite["features"])
        features = []
        for reply,c in zip(public,config):
            pub = json.loads(reply[2])["data"]
            full = {k:v["value"] for k,v in c["items"].items()}
            features.append([(canonical(pub["features"]),pub["revision"],"p-"),
                             (canonical(full),c["full_revision"],"f-"),(inputs,c["input_fingerprint"],"sha256:")])
        self.check("feature preimage + SHA-256",(a == b and a[1] == a[2]+sha(a[0]) for a,b in zip(*features)))

    def choices(self, mongo):
        headers = {"Authorization":"Bearer "+self.session["token"]}
        legacy = self.get("/user/open-api/tokens/legacy/secret",headers)
        if legacy[0] != legacy[1] or legacy[0][0]!=200:
            print("legacy", [r[0] for r in legacy],compare(*legacy,[]))
        self.check("legacy HTTP",[legacy[0] == legacy[1] and legacy[0][0]==200 and
                                  json.loads(legacy[0][2]).get("data") == {"token":self.legacy}])
        before = self.get("/user/choices",headers)
        self.check("state",[before[0] == before[1] and json.loads(before[0][2])["data"]["version"] == self.version(0)])
        headers["Content-Type"] = "application/json"
        def post(path, bodies):
            return [send(p,"POST","/user/"+path,headers,compact(body)) for p,body in zip(self.ports,bodies)]
        proof = None
        for stage,route,field in [("notice","start","challenge"),("display","display","receipt")]:
            replies = post("notice/"+route,proof[::-1] if proof else [{},{}])
            proof = [json.loads(r[2])["data"] for r in replies]
            def valid(v):
                at,tag = v[field].split(".")
                raw = self.prefix[stage]+b","+str(int(at)).encode()+b"]]"
                return (v["terms"],v["privacy"]) == ("v2","p1") and tag == encode(hmac.digest(self.jwt,raw,"sha256"))
            self.check(stage,[valid(v) and reply[0] == 200 and reply[1] == replies[0][1]
                              and reply[2] == compact(dict(status_code=200,data={"terms":"v2","privacy":"p1",field:v[field]}))
                              for v,reply in zip(proof,replies)])
            self.notes.append(f"{stage} HTTP 原文一致 {int(replies[0] == replies[1])}/1")
        headers["If-Match"] = self.version(0)
        commands = [dict(action="confirm",request_id=self.decision[2],adult=True,accept_terms=True,notice=v)
                    for v in reversed(proof)]
        responses = post("choices/decisions",commands)
        states = mongo("swapChoices")
        checks = []
        for response,command,state in zip(responses,commands,states):
            event, = state["yuanhub_choice_events"]["rows"]
            choice, = state["yuanhub_choices"]["rows"]
            data = json.loads(response[2])["data"]
            checks.append(event["_id"] == self.sign(self.decision) and event["requestDigest"] ==
                self.sign(self.intent(command["notice"])) and event["termsDigest"] == self.docs[2]["sha256"]
                and event["privacyDigest"] == self.docs[1]["sha256"] and data["version"] == self.version(1)
                and data["accepted"] and choice["revision"] == {"$numberLong":"1"}
                and millis(data["changed_at"]) == int(event["at"]["$date"]["$numberLong"]))
        self.check("decision + evidence",checks)
        reads = self.get("/user/choices",headers)
        replay = post("choices/decisions",commands[::-1])
        self.check("cross-read + replay",[reads[i] == replay[i] == responses[1-i] for i in range(2)])

    def replay(self, ports, caches, mongo):
        self.ports = ports
        count = int((self.root/"kt/choices.count").read_text())
        if count != self.expected_count:
            self.errors.append("Kotlin sign count")
        self.notes.append(f"ConsentService.sign 与 Policy.sign 一致 {count}/{self.expected_count}")
        yield "vectors","S2/S7","offline",self.errors
        for i,same in enumerate(self.defaults):
            yield "TC3","S7",f"default-{i+1}",[] if same else [Confirmed("D05")]
        for name,call in [("documents",self.documents),("choices",lambda:self.choices(mongo))]:
            self.errors = []
            call()
            yield name,"S2/S7",name,self.errors

    def summary(self, rows):
        return self.notes
