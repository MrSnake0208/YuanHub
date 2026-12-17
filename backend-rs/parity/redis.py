"""X1. Synthetic users only. Never include codes, credentials or request bodies in reports."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha1, sha256
from io import BytesIO
import json
import re
import secrets
import socket
import subprocess
from threading import Barrier
import time
import uuid

from auth import address, compact
from isolation import (CONSUME, DIGEST, HERE, LUA, QUOTA_DIGEST, REMOVE, REMOVE_KEY, RESOURCES,
                       frame, request, response, version_keys)
from media import Media, diagnostic_rejection
from replay import Confirmed, compare, send
from signatures import invoke

LOGIN = b"access-limit:ip:127.0.0.1:POST:/user/login"
SHARE = b"access-limit:ip:127.0.0.1:share-view:operator"
MINUTE = b"diag:user:parity:minute"
CONSUME_SHA = sha1(CONSUME).hexdigest().encode()
REMOVE_SHA = sha1(REMOVE).hexdigest().encode()


def mail_key(prefix, user):
    return prefix + b":" + sha256(address(user).encode()).hexdigest().encode()


def value(cache, key):
    raw = cache.probe(key, b"GET")
    return None if raw == b"$-1\r\n" else raw.split(b"\r\n")[1]


def ttl(cache, key):
    return int(cache.probe(key,b"PTTL")[1:])


def versions(cache):
    raw = cache.probe(version_keys()[-1], b"HGETALL")
    if raw == b"*0\r\n":
        return {}
    items = iter(request(BytesIO(raw)))
    return {k.decode(): int(v) for k,v in zip(items,items)}


class Redis:
    def __init__(self, auth, env, suite, root, interrupt):
        self.auth, self.routes, self.cfg, self.interrupt = auth, suite["routes"], suite, interrupt
        self.media = Media(auth, env, dict(routes={},steps=[]), root)
        env["PARITY_SUITE"] = "redis"
        self.metadata = env["YUANHUB_RELEASE_METADATA_TOKEN"] = secrets.token_hex(32)
        self.tol = suite["ttlToleranceMs"]
        self.notes, self.rows = [], []
        self.raw = self.http = self.same = 0
        vectors = invoke(["cargo","test","--offline","-p","yuanhub-server","--lib","parity_redis_vectors",
                          "--","--nocapture"],{},HERE.parent)
        self.midnight = vectors["midnight"]
        if [h.encode() for h in vectors["hashes"]] != [DIGEST,CONSUME_SHA,QUOTA_DIGEST,REMOVE_SHA]:
            raise RuntimeError("Rust Lua digest mismatch")
        self.names = {}
        for path in (RESOURCES / "redis-lua").glob("*.lua"):
            src = subprocess.check_output(["git","show","HEAD:backend/src/main/resources/redis-lua/"+path.name],cwd=HERE)
            digest = sha1(src).hexdigest().encode()
            if (LUA.get(digest) != src or src != (root/"BOOT-INF/classes/redis-lua"/path.name).read_bytes()):
                raise RuntimeError("Lua source or bootJar mismatch")
            self.names[digest] = path.stem
        if self.names.keys() != LUA.keys():
            raise RuntimeError("incomplete Lua inventory")

    def wait(self, predicate, timeout=5):
        end = time.monotonic() + timeout
        while not predicate():
            self.interrupt()
            if time.monotonic() >= end:
                raise TimeoutError("expected Redis state not reached")
            time.sleep(.05)

    def record(self, group, case, delta, detail=""):
        self.interrupt()
        self.rows.append((group,"X1",case,delta))
        line = f"{group} {case} {detail} " + (", ".join(delta) or "OK")
        print(line, flush=True)
        self.notes.append(line)

    def check(self, case, ok, detail=""):
        self.record("Redis",case,[] if ok else ["unexpected"],detail)

    def pair(self, route, case, replies, expected, retry=None, expected_data=None):
        self.http += 1
        delta = compare(*replies,[])
        self.raw += not delta
        codes, retries = [], []
        for status, headers, body in replies:
            data = json.loads(body) if body else {}
            code = (status, data.get("status_code"))
            codes.append("/".join(str(n) for n in code if n is not None))
            if code != expected or expected_data is not None and data.get("data") != expected_data:
                delta.append("unexpected result")
            seconds = headers["retry-after"]
            if retry is not None:
                retries.append(int(seconds or 0))
                if not seconds.isdigit() or abs(int(seconds)-retry)>1 or int(seconds)<1:
                    delta.append("unexpected retry")
            elif seconds:
                delta.append("unexpected retry")
        # A second can tick between calls. Only normalize diagnostic retries
        # when each HTTP header equals its own integer Lua result and key TTL.
        if route == "submit" and retries:
            day = time.strftime("%Y-%m-%d",time.gmtime()).encode()
            key = {"minute-limit":MINUTE,"day-limit":b"diag:user:parity:"+day}.get(
                case,b"diag:account:parity:sample:"+day+b":images")
            valid = all(c.lua[-1] == (QUOTA_DIGEST,b"EVALSHA",b":%d"%n)
                        and abs(ttl(c,key)-1000*n)<=1000 for c,n in zip(self.caches,retries))
            if not valid or abs(retries[0]-retries[1])>1:
                delta.append("retry vs Lua/PTTL")
            elif "retry-after" in delta:
                delta.remove("retry-after")
                replies = [(s,{**h,"retry-after":str(retries[0])},b) for s,h,b in replies]
        if (case == "minute-limit" and diagnostic_rejection(self.media.routes["submit"],dict(case=case),replies)
                and all(d in ("vary","x-content-type-options","x-frame-options","x-xss-protection") for d in delta)):
            delta = [Confirmed("b D77")]
        if case in ("day-limit","quota-fault") and delta:
            self.notes.append(case+" 头 "+str([(k,replies[0][1][k],replies[1][1][k]) for k in delta
                                                if k in ("vary","x-content-type-options","x-frame-options","x-xss-protection")]))
        self.same += not delta
        self.record(route,case,delta," ".join(codes) + (" retry="+str(retries) if retries else ""))
        return replies

    def call(self, route, case, expected=(200,200), body=None, headers=None, **kwargs):
        method, path = self.routes[route]
        replies = []
        for i,port in enumerate(self.ports):
            fields = dict(headers or {})
            if route == "clients":
                fields["Authorization"] = "Bearer " + self.auth.tokens[i]["parity"]["token"]
            obj = body[i] if isinstance(body,list) else body
            if obj is not None:
                fields["Content-Type"] = "application/json"
            replies.append(send(port,method,path,fields,compact(obj) if obj is not None else None))
        return self.pair(route,case,replies,expected,**kwargs)

    def state(self, case, key, expected, seconds=None):
        times = [ttl(c,key) for c in self.caches]
        kind = b"+none\r\n" if expected is None else b"+string\r\n"
        ok = all(c.probe(key,b"TYPE") == kind and value(c,key) == (
            None if expected is None else str(expected).encode()) for c in self.caches)
        # The JVM runs fixed-time samples during startup, before both services
        # become ready. Compare their lifetimes at creation, not startup latency.
        adjusted = [t + round(1000*(time.monotonic()-c.created[key]))
                    if t>0 and key in c.created else t for t,c in zip(times,self.caches)]
        ok &= abs(adjusted[0]-adjusted[1]) <= self.tol
        ok &= all(t == -2 if expected is None else t>0 and (
            seconds is None or abs(t-seconds*1000)<=self.tol) for t in adjusted)
        self.check(case, ok, f"value={expected} PTTL={times}")

    def set_counter(self, key, n):
        for c in self.caches:
            if c.probe(key,b"SET",str(n).encode(),b"KEEPTTL") != b"+OK\r\n":
                raise RuntimeError("fixture counter")

    def expire(self, *keys):
        for c in self.caches:
            for key in keys:
                if c.probe(key,b"PEXPIRE",b"100") != b":1\r\n":
                    raise RuntimeError("fixture expiry")
        self.wait(lambda: all(ttl(c,k)==-2 for k in keys for c in self.caches))

    def windows(self):
        invalid = dict(email="invalid",password=self.auth.password)
        self.state("first",LOGIN,1,60)
        self.state("clear-login",mail_key(b"auth-attempt:login","parity"),None)
        before = [ttl(c,LOGIN) for c in self.caches]
        time.sleep(.25)
        n = self.cfg["burst"]
        results = []
        for port,c in zip(self.ports,self.caches):
            gate = Barrier(n)
            def hit(_):
                gate.wait(timeout=5)
                return send(port,*self.routes["login"],{"Content-Type":"application/json"},compact(invalid))
            start = len(c.lua)
            with ThreadPoolExecutor(max_workers=n) as pool:
                results.append(list(pool.map(hit,range(n))))
            counts = sorted(int(raw[1:]) for digest,_,raw in c.lua[start:] if digest==DIGEST)
            self.check("atomic-"+str(c.number),counts==list(range(2,n+2)))
        for i,pair in enumerate(zip(*results)):
            self.pair("login","burst-"+str(i),pair,(200,400))
        self.state("burst",LOGIN,n+1)
        self.check("no-extension",all(ttl(c,LOGIN)<t-150 for c,t in zip(self.caches,before)))
        self.set_counter(LOGIN,239)
        self.call("login","boundary",(200,400),invalid)
        self.call("login","limit",(429,429),invalid,retry=60)
        self.state("over-limit",LOGIN,241)
        self.set_counter(LOGIN,2**63-1)
        self.call("login","overflow",(200,500),invalid)
        self.state("overflow",LOGIN,2**63-1)
        self.expire(LOGIN)
        self.call("login","next-window",(200,400),invalid)
        self.state("new-window",LOGIN,1,60)

    def codes(self):
        user = "second"
        email = address(user)
        delivery = mail_key(b"auth-attempt:delivery:RESET_PASSWORD",user)
        key = mail_key(b"email-code:RESET_PASSWORD",user)
        attempts = mail_key(b"auth-attempt:code",user)
        def issue(case):
            self.call("issue",case,body=dict(email=email))
            self.wait(lambda: all(key in c.keys and value(c,key) for c in self.caches))
            values = [value(c,key) for c in self.caches]
            valid = all(re.fullmatch(rb"5:[A-Z0-9]{6}",v) and c.probe(key,b"TYPE")==b"+string\r\n"
                        and abs(ttl(c,key)-600000)<=self.tol for c,v in zip(self.caches,values))
            self.check(case+"-format",valid)
            self.state(case+"-delivery",delivery,1,60)
            return [v[2:] for v in values]

        def reset(case, codes, expected=(200,401), **kwargs):
            self.call("reset",case,expected,[dict(email=email,active_code=v.decode().lower(),
                      password=self.auth.password) for v in codes],**kwargs)

        codes = issue("generate")
        self.call("issue","reserved",body=dict(email=email))
        self.check("no-replacement",all(value(c,key)==b"5:"+v for c,v in zip(self.caches,codes)))
        wrong = [b"AAAAAA" if v != b"AAAAAA" else b"BBBBBB" for v in codes]
        before = [ttl(c,key) for c in self.caches]
        time.sleep(.25)
        reset("wrong",wrong)
        self.check("decrement-keep-ttl",all(value(c,key)==b"4:"+v and 0<ttl(c,key)<t-150
                   for c,v,t in zip(self.caches,codes,before)))
        self.fault(b"EVALSHA",key,"error",lambda:reset("consume-fault",codes,(200,500)))
        self.check("fault-preserves-code",all(value(c,key)==b"4:"+v for c,v in zip(self.caches,codes)))
        reset("consume",codes,(200,200))
        self.state("consumed",key,None)
        reset("reuse",codes)
        self.expire(delivery)
        codes = issue("expiry")
        self.expire(key,delivery)
        reset("expired",codes)
        codes = issue("limited")
        for i in range(5):
            wrong = [b"AAAAAA" if v != b"AAAAAA" else b"BBBBBB" for v in codes]
            reset("wrong-"+str(i+1),wrong)
            self.check("remaining-"+str(4-i),all(value(c,key)==(
                str(4-i).encode()+b":"+v if i<4 else None) for c,v in zip(self.caches,codes)))
        reset("exhausted",codes)
        self.state("attempt-count",attempts,11)
        self.set_counter(attempts,15)
        reset("sixteenth",codes)
        reset("seventeenth",codes,(429,429),retry=max(1,ttl(self.caches[0],attempts)//1000))
        self.state("attempt-limit",attempts,17)
        self.expire(attempts)
        reset("attempt-next-window",codes)
        self.state("attempt-renew",attempts,1,120)
        self.call("issue","unknown",body=dict(email=address("absent")))
        self.state("unknown-reservation",mail_key(b"auth-attempt:delivery:RESET_PASSWORD","absent"),1,60)
        self.state("issue-count",LOGIN[:-5]+b"password/reset_request",5)
        self.state("verify-count",LOGIN[:-5]+b"password/reset",14)
        self.check("unknown-no-code",all(mail_key(b"email-code:RESET_PASSWORD","absent") not in c.keys for c in self.caches))

    def submit(self, case, status, retry=None, packet=False):
        event = str(uuid.uuid4())
        replies = []
        for i,port in enumerate(self.ports):
            self.media.values[i]["event"] = event
            replies.append(self.media.request(port,i,"submit" if packet or status!=409 else "intents",
                                               dict(case=case,body={})))
        self.pair("submit",case,replies,(status,None),retry)

    def quotas(self):
        day = time.strftime("%Y-%m-%d",time.gmtime()).encode()
        daily = b"diag:user:parity:"+day
        packets = b"diag:account:parity:sample:"+day+b":packets"
        images = packets[:-7]+b"images"
        size = len(self.media.inputs["jpg"][2])
        for c in self.caches:
            c.missing.add(QUOTA_DIGEST)
        self.submit("accepted",200,packet=True)
        self.state("minute",MINUTE,1,60)
        remaining = 86400-int(time.time())%86400
        self.state("day",daily,1,remaining)
        self.state("packets",packets,1,remaining)
        self.state("bytes",images,size,remaining)
        self.set_counter(packets,29)
        self.set_counter(images,20971520-size)
        self.submit("packet-boundary",200,packet=True)
        self.submit("packet-limit",429,remaining,True)
        self.state("packet-full",packets,30)
        self.state("images-full",images,20971520)
        self.set_counter(packets,1)
        self.submit("image-limit",429,remaining,True)
        self.state("no-partial-charge",packets,1)
        self.submit("fifth",409)
        self.submit("sixth",409)
        self.submit("minute-limit",429,60)
        self.state("minute-rejected",daily,6)
        self.expire(MINUTE)
        self.set_counter(daily,99)
        self.submit("day-boundary",409)
        self.state("new-minute",MINUTE,1,60)
        self.state("day-full",daily,100)
        self.submit("day-limit",429,86400-int(time.time())%86400)
        self.state("day-rejected",MINUTE,1)
        self.expire(daily,packets,images)
        self.submit("day-renewal",200,packet=True)
        self.state("minute-retained",MINUTE,2)
        self.state("day-renewed",daily,1,86400-int(time.time())%86400)
        self.state("packets-renewed",packets,1)
        self.state("bytes-renewed",images,size)

    def fault(self, cmd, key, mode, run):
        for c in self.caches:
            c.fault = (cmd,key,mode)
            c.injected.clear()
        try:
            start = time.monotonic()
            run()
            elapsed = time.monotonic()-start
            self.check(mode+"-"+cmd.decode(),all(cmd in c.injected for c in self.caches)
                       and (mode!="timeout" or elapsed>=.9),f"{elapsed:.3f}s")
        finally:
            for c in self.caches:
                c.fault = None

    def failures(self):
        invalid = dict(email="invalid",password=self.auth.password)
        self.fault(b"EVALSHA",MINUTE,"error",lambda:self.submit("quota-fault",503))
        self.state("quota-fault",MINUTE,2)
        self.fault(b"EVALSHA",SHARE,"error",lambda:self.call("share","unavailable",(503,503),dict(code="sample")))
        self.fault(b"EVALSHA",LOGIN,"timeout",lambda:self.call("login","timeout",(200,500),invalid))
        time.sleep(1.6)
        self.state("timeout-no-write",LOGIN,1)
        self.call("login","recovered",(200,400),invalid)
        self.state("recovered",LOGIN,2)

    def clients(self, case, expected, authorized=True):
        headers = {"X-Release-Metadata":self.metadata} if authorized else {}
        data = [dict(date=k[-8:].decode(),versions=expected if k==version_keys()[-1] else {})
                for k in version_keys()] if authorized else None
        replies = self.call("clients",case,headers=headers,expected_data=data)
        if not authorized:
            self.check("no-metadata",all(json.loads(r[2]).get("data") is None for r in replies))

    def flush(self):
        key = version_keys()[-1]
        self.wait(lambda: all(b"HINCRBY" in c.injected and set(c.injected)&{b"EXPIRE",b"PEXPIRE"}
                              for c in self.caches),80)
        for c in self.caches:
            c.fail_flush = False
        first = {"1.2.3":2}
        self.check("flush-errors",all(versions(c)==first and ttl(c,key)==-1 for c in self.caches))
        self.clients("first-flush",first)
        self.fault(b"HGETALL",key,"error",lambda:self.clients("read-degraded",{}))
        self.call("record","new-sample",headers={"X-YuanHub-Client":"2.0.0-beta.4"})
        self.call("record","existing-field",headers={"X-YuanHub-Client":"1.2.3"})
        self.wait(lambda: all(len(c.expirations)>=2 for c in self.caches),75)
        expected = {"1.2.3":3,"2.0.0-beta.4":2}
        self.clients("retry",expected)
        self.check("hash-retry",all(versions(c)==expected and c.probe(key,b"TYPE")==b"+hash\r\n"
                   and abs(ttl(c,key)+(time.monotonic()-c.expirations[-1])*1000-691200000)<=self.tol for c in self.caches))

    def vectors(self):
        # Use the Rust quota function's fixed-time vectors. REMOVE_IF_EQUALS
        # has no Rust caller, so check the wire replies against the pure decoder test.
        cache = self.caches[1]
        with socket.create_connection(cache.server_address,timeout=5) as sock, sock.makefile("rb") as stream:
            def command(*args):
                sock.sendall(frame(args))
                return response(stream)
            for i,(keys,args) in enumerate(self.midnight):
                params = [b"2",*[k.encode() for k in keys],*[str(a).encode() for a in args]]
                if i == 0:
                    if not command(b"EVALSHA",QUOTA_DIGEST,*params).startswith(b"-NOSCRIPT"):
                        raise RuntimeError("expected cold quota script")
                    command(b"SCRIPT",b"LOAD",LUA[QUOTA_DIGEST])
                if command(b"EVALSHA",QUOTA_DIGEST,*params)!=b":0\r\n":
                    raise RuntimeError("UTC quota vector")
            command(b"SET",REMOVE_KEY,b'"match"',b"EX",b"60")
            if not command(b"EVALSHA",REMOVE_SHA,b"1",REMOVE_KEY,b'"other"').startswith(b"-NOSCRIPT"):
                raise RuntimeError("missing simulated cache miss")
            command(b"SCRIPT",b"LOAD",REMOVE)
            replies = [command(b"EVALSHA",REMOVE_SHA,b"1",REMOVE_KEY,v) for v in (b'"other"',b'"match"',b'"match"')]
            self.check("boolean",replies==[b"$-1\r\n",b":1\r\n",b"$-1\r\n"])
        self.state("removed",REMOVE_KEY,None)
        self.state("midnight-minute",b"diag:user:x1:minute",2,60)
        self.state("midnight-new-day",b"diag:user:x1:2026-01-02",1,86400)
        self.wait(lambda: all(ttl(c,b"diag:user:x1:2026-01-01")==-2 for c in self.caches))
        self.state("midnight-old-day",b"diag:user:x1:2026-01-01",None)

    def scripts(self):
        for digest,name in self.names.items():
            vectors = []
            for c in self.caches:
                calls = [(cmd,raw) for d,cmd,raw in c.lua if d==digest]
                seq = [cmd for cmd,_ in calls]
                expected = [b"EVALSHA",b"EVAL"] if c==self.caches[0] else [b"EVALSHA",b"SCRIPT",b"EVALSHA"]
                ok = seq[:len(expected)] == expected and calls[0][1].startswith(b"-NOSCRIPT")
                if digest == QUOTA_DIGEST:
                    start = len(expected)+1
                    ok &= seq[start:start+len(expected)] == expected and calls[start][1].startswith(b"-NOSCRIPT")
                values = [raw for cmd,raw in calls if cmd!=b"SCRIPT" and not raw.startswith(b"-")]
                if digest==REMOVE_SHA:
                    ok &= values in ([b"_",b":1",b"_"],[b"$-1",b":1",b"$-1"])
                else:
                    ok &= all(re.fullmatch(rb":-?\d+",v) for v in values)
                if digest==CONSUME_SHA:
                    ok &= values == [b":0",b":1"] + [b":0"]*10
                vectors.append(ok and bool(values))
            self.check(name,all(vectors),digest.decode()+" NOSCRIPT "+str(vectors))
        for c in self.caches:
            self.notes.append(f"DB {c.number} 应用及向量命令 " + " ".join(cmd.decode() for cmd in sorted(c.commands)))
        self.check("key-set",self.caches[0].keys==self.caches[1].keys and len(self.caches[0].keys)==24,
                   str([len(c.keys) for c in self.caches]))

    def replay(self, ports, caches, mongo):
        self.ports,self.caches = ports,caches
        self.media.inputs = {"jpg":("test.jpg","image/jpeg",self.media.jpeg.read_bytes())}
        self.vectors()
        login = dict(route="login",case="login",user="parity",pair="parity")
        rows = list(self.auth.replay(dict(routes=self.routes,steps=[login]),ports,caches,None))
        self.rows.extend(rows)
        self.same += not rows[0][-1]
        self.http += 1
        self.raw += self.auth.raw
        for i,header in enumerate(self.cfg["versions"]):
            self.call("record","header-"+str(i),headers={"X-YuanHub-Client":header})
        self.clients("private",{},False)
        self.clients("buffered",{})
        self.windows()
        self.codes()
        self.quotas()
        self.failures()
        self.flush()
        self.scripts()
        # Shut down only our ephemeral listeners. Drop the existing transport
        # on the next command, then exercise a new request with reconnect refused.
        for c in caches:
            c.shutdown()
            c.server_close()
        invalid = dict(email="invalid",password=self.auth.password)
        self.fault(b"EVALSHA",LOGIN,"disconnect",lambda:self.call("login","disconnect",(200,500),invalid))
        self.call("login","refused",(200,500),invalid)
        self.state("refused-no-write",LOGIN,None)
        yield from self.rows

    def summary(self, rows):
        checks = [r for r in rows if r[0]=="Redis"]
        return [f"HTTP 原始 {self.raw}/{self.http}，归一后 {self.same}/{self.http}。"
                f"Redis 检查 {sum(not r[-1] for r in checks)}/{len(checks)}，PTTL 容差 {self.tol} ms。",
                *self.notes]
