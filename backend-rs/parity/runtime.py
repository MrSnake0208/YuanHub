"""X4: four isolated services, two pairs of owned databases, no real deployment."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from http.client import HTTPConnection, HTTPException
from io import BytesIO
import json
import re
import secrets
import time

from account import wait_lock
from auth import compact
from isolation import HOST, TARGET, launch
from ledger import result, response_label, status
from recruitment import command, uid
from redis import versions
from replay import Confirmed, compare, send
from runtime_mongo import MongoRelay
import runtime_publish
from sse import Stream
from transactions import parallel


def get(port, path, timeout=.4):
    conn = HTTPConnection(HOST, port, timeout=timeout)
    try:
        conn.request("GET", path)
        reply = conn.getresponse()
        payload = reply.read()
        if path.startswith("/actuator/"):
            return f'{reply.status} {json.loads(payload).get("status")}'
        return str(reply.status)
    except TimeoutError:
        return "timeout"
    except (OSError, HTTPException):
        return "closed"
    finally:
        conn.close()


def probe(port, kind="readiness", timeout=5):
    return get(port, "/actuator/health/"+kind, timeout)


class Runtime:
    sides = ("kt", "rs", "kt-peer", "rs-peer")

    def __init__(self, auth, env, cfg, root, run, commands, children, share, interrupt):
        self.auth, self.env, self.cfg, self.root, self.run = auth, env, cfg, root, run
        self.commands, self.children, self.interrupt = commands, children, interrupt
        self.proxies, self.notes, self.streams, self.rows = [], [], {}, []
        self.share = compact(dict(code=share))
        self.metadata = env["YUANHUB_RELEASE_METADATA_TOKEN"] = secrets.token_hex(32)
        auth.fixture.update(runtime=int(time.time()*1000),
                            grants={k:"sha256:"+secrets.token_hex(32) for k in ("link","limited")})
        env.update(PARITY_SUITE="runtime", YUANHUB_JAR="parity", YUANHUB_BETA_LOCAL_TEST="true",
                   YUANHUB_BETA_CAMPAIGN_ID=cfg["campaign"])

    def prepare(self, kotlin_jar=None):
        self.commands[1] = [TARGET/"release/parity-runtime"]
        if not self.commands[1][0].is_file():
            raise RuntimeError("build the isolated parity-clock binary first")
        runtime_publish.prepare(self.root, kotlin_jar)
        for _ in range(2):
            self.proxies.append(MongoRelay())

    def wait(self, predicate, limit):
        end = time.monotonic()+limit
        while not predicate():
            self.interrupt()
            if time.monotonic() > end:
                return False
            time.sleep(.025)
        return True

    def check(self, group, case, ok, detail, *, d83=False):
        label = f"{group} {case} {detail}"
        self.notes.append(label)
        print(label, "OK" if ok else "DIFF", flush=True)
        delta = [] if ok else [Confirmed("D83") if d83 else "check "+case]
        self.rows.append((group, "X4", case, delta))

    def launch_pair(self, sockets, caches, reserve):
        self.caches = caches
        self.ports = [s.getsockname()[1] for s in sockets]
        self.admin, self.peers = [], []
        starts = []
        for i, side in enumerate(self.sides):
            j = i % 2
            sock = sockets[j] if i < 2 else reserve()
            management = reserve()
            app, port = sock.getsockname()[1], management.getsockname()[1]
            if i >= 2:
                self.peers.append(app)
            self.admin.append(port)
            caches[j].fail_flush = False
            sock.close()
            management.close()
            starts.append(time.monotonic())
            self.children[side] = launch(self.root, side, self.commands[j], self.run, caches[j], self.env, app,
                                         runtime=(self.proxies[j], port))
        return starts

    def start(self, sockets, caches, reserve, ready):
        starts = self.launch_pair(sockets, caches, reserve)
        try:
            if not self.wait(lambda: all(p.blocked.is_set() for p in self.proxies)
                             or any(c.poll() is not None for c in self.children.values()), 75):
                raise RuntimeError("startup maintenance not observed")
            early = [probe(p, timeout=.4) for p in self.admin[:2]]
            self.check("health", "startup", all(p.blocked.is_set() for p in self.proxies)
                       and early[0]==early[1] and early[0] in ("closed","timeout","503 OUT_OF_SERVICE"), early,
                       d83=all(p.blocked.is_set() for p in self.proxies)
                       and early[0]=="503 OUT_OF_SERVICE" and early[1] in ("timeout","closed"))
        finally:
            self.release()
        ready(self.root, self.children, self.admin)
        up = [probe(p) for p in self.admin[:2]]
        self.check("health", "ready", up == ["200 UP"]*2,
                   f"{up} after release, all four ready by {round(time.monotonic()-starts[0],2)}s")
        self.check("health", "rules-missing", all(
            probe(p, "liveness") == "200 UP" and probe(p) == "200 UP" for p in self.admin[:2]), "UP/UP")

    def release(self):
        for proxy in self.proxies:
            proxy.release.set()

    def cleanup(self, errors):
        for p in self.proxies:
            try:
                p.cleanup()
            except RuntimeError:
                errors.append("Mongo 代理异常")
        for kind, streams in self.streams.items():
            for i, stream in enumerate(streams):
                stream.close(BytesIO(), kind, i)
        stopped = [key for key, child in self.children.items() if child.poll() is not None]
        if len(stopped) != len(self.children):
            errors.append("子进程未退出")
        return [f"已回收 {len(stopped)}/{len(self.children)} 个子进程（含发布调用方）。"]

    def health(self):
        for name in ("redis","mongo"):
            old = [len(c.injected) if name == "redis" else p.refused for c,p in zip(self.caches,self.proxies)]
            for c,p in zip(self.caches,self.proxies):
                c.fault = "health" if name == "redis" else None
                p.offline = name == "mongo"
            try:
                with ThreadPoolExecutor(2) as pool:
                    states = list(pool.map(probe, self.admin[:2]))
                live = [probe(p,"liveness") for p in self.admin[:2]]
                hits = [len(c.injected) if name == "redis" else p.refused for c,p in zip(self.caches,self.proxies)]
                self.check("health", name, states == ["503 DOWN"]*2 and live == ["200 UP"]*2
                           and all(a>b for a,b in zip(hits, old)), f"ready {states}, live {live}, hits {hits}")
            finally:
                for c,p in zip(self.caches,self.proxies):
                    c.fault, p.offline = None, False
            self.check("health", name+"-recover",
                       self.wait(lambda: all(probe(p)=="200 UP" for p in self.admin[:2]), 10), "UP")

    def read(self, i, pause=None):
        return send(self.ports[i], *self.cfg["routes"]["share"], {"Content-Type":"application/json"},
                    self.share, pause)

    def publish(self, i):
        side = self.sides[i]
        work = self.root/side
        state = work/"shared/state"
        journal = state/"share-transition.json"
        def start(phase):
            child = runtime_publish.spawn(work, phase, [self.ports[i], self.peers[i]], self.metadata)
            self.children[side+"-"+phase] = child
            return child
        before = self.read(i)
        checks = []
        def held():
            with (state/"share-content.lock").open("r+b") as lock:
                checks.append(wait_lock(lock, False))
            writer = start("publish")
            checks.append(self.wait(lambda: journal.exists() and
                         json.loads((state/"share-content-epoch").read_bytes())["locked"], 4))
            checks.append(start("compete").wait(timeout=5) == 23)
            checks.append(writer.poll() is None and json.loads(journal.read_bytes())["step"] == 1)
            checks.append(self.read(i)[0] == 503)
        during = self.read(i, held)
        published = self.children[side+"-publish"].wait(timeout=8)
        print(side, "guard exit", published, flush=True)
        checks.append(published == 0)
        checks.append(not journal.exists() and (work/"state/active-slot").read_text().strip()=="green")
        stale = self.read(i)
        candidate = send(self.peers[i], *self.cfg["routes"]["share"], {"Content-Type":"application/json"}, self.share)
        checks.append(start("fail").wait(timeout=5) == 24)
        torn = self.read(i)
        checks.append(journal.exists() and start("resume").wait(timeout=6) == 0)
        after = self.read(i)
        checks.append(not journal.exists() and (work/"state/active-slot").read_text().strip()=="blue"
                      and json.loads((state/"share-content-epoch").read_bytes())["epoch"] == 2)
        return checks, [before, during, stale, candidate, torn, after]

    def publication(self):
        results = [self.publish(i) for i in range(2)]
        for label, a, b in [("lease",0,2),("one-winner",2,5),("promote",5,7),("resume",7,10)]:
            samples = [checks[a:b] for checks,_ in results]
            self.check("publish", label, all(all(s) for s in samples), samples)
        for label, expected, pair in zip(("before","held","old-slot","new-slot","torn","after"), (200,503,503,200,503,200),
                                         zip(*(v for _,v in results))):
            diff = compare(*pair, [])
            self.check("publish", label, not diff and all(r[0]==expected for r in pair),
                       f"{[r[0] for r in pair]} {diff}")

    def writes(self):
        expected = []
        for n, scenario in enumerate(("race", "lost-commit"),1):
            body = dict(account_id="sample", request_id=uid(n), expected_revision=n-1,
                        operation="baseline_set", data={"baseline":n*10})
            expected.append(dict(userId="parity",accountId="sample",requestId=uid(n),
                                 requestHash=sha256(command(body)).hexdigest(),archiveRevision=n))
            def call(i, port, data=body):
                headers = {"Authorization":"Bearer "+self.auth.tokens[i]["parity"]["token"],
                           "Content-Type":"application/json"}
                return send(port,*self.cfg["routes"]["command"],headers,compact(data))
            if n == 1:
                races = [parallel(lambda:call(i, self.ports[i]),lambda:call(i,self.peers[i])) for i in range(2)]
                first, other = zip(*(sorted(pair,key=status) for pair in races))
            else:
                for p in self.proxies:
                    p.armed = True
                try:
                    first = [call(i,port) for i,port in enumerate(self.ports)]
                finally:
                    for p in self.proxies:
                        p.armed = False
                lost = [p.lost for p in self.proxies]
                self.check(scenario,"ack",min(lost)>0,lost)
            before = self.mongo("runtime")
            replay = [call(i,port) for i,port in enumerate(self.peers)]
            conflict = [call(i,port,dict(body,data={"baseline":99})) for i,port in enumerate(self.ports)]
            after = self.mongo("runtime")
            def matches(r):
                return status(r)==200 and result(r)["data"]["archive_revision"]==n
            for label,pair in [("first",first),("replay",replay),("conflict",conflict)]+(
                    [("second",other)] if n == 1 else []):
                diff = compare(*pair,[])
                if label == "conflict":
                    ok = all(status(r)==409 and result(r)["error"]["code"]=="recruitment_request_conflict" for r in pair)
                else:
                    ok = all(matches(r) and result(r)==result(replay[i]) for i,r in enumerate(pair))
                self.check(scenario,label,ok and not diff, f"{[response_label(r) for r in pair]} {diff}")
            def written(s):
                return (s["receipts"] == expected and s["fence"] == n and s["archives"] == [
                    dict(userId="parity",accountId="sample",archiveRevision=n,baseline=n*10)])
            self.check(scenario,"one-write",all(written(s) for s in before+after),
                       [(len(s["receipts"]),s["fence"],s["archives"],s["receipts"]==expected) for s in after])

    def jobs(self, i):
        log = (self.root/self.sides[i]/"startup.log").read_text(errors="replace")
        return [(phase,job,int(ms)) for phase,job,ms in re.findall(r"^X4 (start|end) (\w+) (\d+)$",log,re.M)]

    def maintenance(self):
        for kind in ("account","notice"):
            streams = self.streams[kind] = []
            for i, port in enumerate(self.ports):
                stream = Stream(port,self.cfg["routes"][kind][1],self.auth.tokens[i]["parity"]["token"],timeout=50)
                streams.append(stream)
                stream.resume()
        self.wait(lambda: all(c.expirations for c in self.caches) and all(
            len(s.beats())>=2 for pair in self.streams.values() for s in pair), 32)
        state = self.mongo("runtime")
        for name, period in self.cfg["jobs"].items():
            timings, ok = [], True
            for i in range(2):
                events = [(phase,ms) for phase,job,ms in self.jobs(i) if job==name]
                timings.append([ms for phase,ms in events if phase=="start"])
                ok &= (len(events)>=2 and events[0][0]=="start" and events[1][0]=="end"
                       and all(ms-prev >= period*1000-100 for (_,prev),(phase,ms) in zip(events,events[1:])
                               if phase=="start"))
            if name in ("Account","Notification"):
                streams = self.streams["account" if name=="Account" else "notice"]
                ok &= all(len(s.beats())>=2 and s.valid(self.cfg["cache"]["account" if name=="Account" else "notice"])
                          for s in streams)
                detail = [len(s.beats()) for s in streams]
            elif name == "Beta":
                detail = [s["revision"] for s in state]
                done = [sum((phase,job)==("end","Beta") for phase,job,_ in self.jobs(i)) for i in range(2)]
                ok &= min(done)>0 and [v-base for v,base in zip(detail,self.initial)] == done
            elif name == "Versions":
                detail = [versions(c) if c.expirations else {} for c in self.caches]
                ok &= detail == [{"1.2.3":1}]*2
            elif name == "Diagnostics":
                detail = [s["diagnostics"] for s in state]
                ok &= detail == [["keep"]]*2
            else:
                detail = [s["pending"] for s in state]
                ok &= detail == [1,1]
            self.check("jobs",name,ok,f"start ms {timings}, effect {detail}")
        for p in self.proxies:
            p.blocked.clear()
            p.release.clear()
        blocked = self.wait(lambda: all(p.blocked.is_set() for p in self.proxies), 14)
        counts = [p.beta for p in self.proxies]
        if blocked:
            time.sleep(10.3)
        self.check("jobs","non-reentrant",blocked and counts==[p.beta for p in self.proxies]
                   and all(self.jobs(i)[-1][:2]==("start","Beta") for i in range(2)), counts)

    def drain(self):
        prior = self.mongo("runtime")
        def terminate(i):
            with (self.root/self.sides[i]/"shared/state/share-content.lock").open("r+b") as lock:
                held = wait_lock(lock, False)
            child = self.children[self.sides[i]]
            start = time.monotonic()
            child.terminate()
            transitions = []
            while time.monotonic()-start < 2:
                state = probe(self.admin[i], timeout=.2)
                if not transitions or transitions[-1][0]!=state:
                    transitions.append((state,round(time.monotonic()-start,3)))
                if state=="closed":
                    break
                time.sleep(.02)
            time.sleep(.25)
            new = get(self.ports[i], self.cfg["routes"]["record"][1])
            self.proxies[i].release.set()
            return held,start,transitions,new
        def drain_one(i):
            info = []
            reply = self.read(i,lambda:info.extend(terminate(i)))
            return info,reply
        info, replies = zip(*parallel(lambda:drain_one(0), lambda:drain_one(1)))
        self.check("stop","in-flight",all(r[0]==200 for r in replies) and all(x[0] for x in info)
                   and not compare(*replies,[]),[r[0] for r in replies])
        self.check("stop","readiness",info[0][2][-1][0] == info[1][2][-1][0] and
                   all(x[2][-1][0] in ("closed","503 OUT_OF_SERVICE","503 DOWN") for x in info),
                   [x[2] for x in info],
                   d83=len(info[0][2])==len(info[1][2])==1
                   and info[0][2][0][0]=="503 OUT_OF_SERVICE" and info[1][2][0][0]=="closed"
                   and all(0 <= x[2][0][1] < .5 for x in info))
        new = [x[3] for x in info]
        self.check("stop","new",new[0]==new[1] and new[0] in ("closed","503"),new)
        exits = {}
        def stopped():
            for i,side in enumerate(self.sides[:2]):
                code = self.children[side].poll()
                if code is not None and side not in exits:
                    exits[side] = (code,round(time.monotonic()-info[i][1],3))
            return len(exits)==2
        self.wait(stopped,40)
        self.check("stop","exit", [exits.get(side,(None,))[0] for side in self.sides[:2]]==[0,0],exits,
                   d83=len(exits)==2 and exits["kt"][0]==143 and 29<=exits["kt"][1]<38
                   and exits["rs"][0]==0 and 0<=exits["rs"][1]<3)
        for kind,pair in self.streams.items():
            self.wait(lambda:all(s.closed for s in pair),2)
            closed = [(s.closed[1],round(s.start+s.closed[0]-info[i][1],3)) if s.closed else ("open",None)
                      for i,s in enumerate(pair)]
            self.check("stop",kind,all(reason=="eof" and 0<=t<3 for reason,t in closed),closed,
                       d83=kind in ("notice","account") and closed[0][0]=="IncompleteRead"
                       and 29<=closed[0][1]<35 and closed[1][0]=="eof" and 0<=closed[1][1]<3)
        final = self.mongo("runtime")
        increments = [b["revision"]-a["revision"] for a,b in zip(prior,final)]
        self.check("stop","maintenance",increments==[1,1] and all(
            self.jobs(i)[-1][:2]==("end","Beta") for i in range(2)), increments)

    def replay(self, ports, caches, mongo):
        self.mongo = mongo
        baseline = mongo("runtime")
        self.initial = [s["revision"] for s in baseline]
        self.check("jobs","startup-hooks", self.initial == [1,1], self.initial, d83=self.initial == [2,1])
        self.check("jobs","seed",all(s["diagnostics"]==["keep","old"] and s["pending"]==1 for s in baseline),
                   "two events, one pending upload")
        login = dict(route="login", case="login", user="parity", pair="parity")
        yield from self.auth.replay(dict(routes=self.cfg["routes"],steps=[login]),ports,caches,None)
        samples = [send(p,*self.cfg["routes"]["record"],{"X-YuanHub-Client":"1.2.3"}) for p in ports]
        self.check("jobs","sample",all(r[0]==200 for r in samples),[r[0] for r in samples])
        self.health()
        self.publication()
        self.writes()
        self.maintenance()
        self.drain()
        yield from self.rows

    def summary(self, rows):
        return [f"X4 一致 {sum(not row[-1] for row in rows)}/{len(rows)}（含登录）。", *self.notes]
