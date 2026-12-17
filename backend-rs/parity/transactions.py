"""T2/T9: one committed checkpoint per step, including both contenders of a race."""
import time
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier

from auth import compact, trace
from content import normalize
from ledger import outcome, response_label, result
from replay import compare, first_diff


def parallel(left, right):
    gate = Barrier(2)

    def start(call):
        gate.wait(timeout=5)
        return call()

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = [pool.submit(start, call) for call in (left, right)]
        return [task.result() for task in tasks]


class Transactions:
    def __init__(self, auth, env, suite):
        self.auth, self.suite, self.routes = auth, suite, suite["routes"]
        self.name = env["PARITY_SUITE"] = suite["fixture"]
        self.start = time.time_ns() // 1000000
        self.raw = self.reads = self.points = 0
        self.passed, self.notes = [0, 0], []
        self.ids, self.values = [{}, {}], [{}, {}]

    def compare(self, pair, delta, write):
        self.raw += not compare(*pair, [])
        if write:
            pair = [(s,h,compact(normalize(result(r),self.ids[i],self.start)) if b else b)
                    for i,r in enumerate(pair) for s,h,b in [r]]
        diff = compare(*pair, [] if write or self.name != "beta" else ["/data/server_now","/data/campaign/server_now"])
        if diff != ["bytes"]:
            delta.extend(diff)

    def commands(self, i, events):
        return sorted(trace(events))

    def changes(self,i,step):
        return set(step.get("change","").split())

    def snapshot(self,i,state):
        return normalize(state,self.ids[i],self.start)

    def compare_write(self,step,n,pair,issues):
        self.compare(pair,issues,True)

    def replay(self, ports, caches, mongo):
        login = dict(routes=self.routes, steps=[dict(route="login",case=u,user=u,pair=u) for u in self.suite["users"]])
        yield from self.auth.replay(login,ports,caches,None)
        self.raw = self.auth.raw
        self.ports = ports
        before = mongo(self.name)
        for step in self.suite["steps"]:
            route, case = step["route"], step["case"]
            label = route + "-" + case
            if step.get("reject"):
                before = mongo(step["reject"])
            for cache in caches:
                cache.events.clear()
            delta = []
            replies = [self.write(i,step) for i in range(2)]
            if self.commands(0,caches[0].events) != self.commands(1,caches[1].events):
                delta.append("Redis commands")
            states = mongo("swap" + self.name.capitalize())
            self.points += 1
            snaps = []
            for i,state in enumerate(states):
                expected = self.changes(i,step)
                for key, name in self.tables.items():
                    if (state[name]["rows"] != before[i][name]["rows"]) != (key in expected):
                        delta.append("change " + key)
                self.check(i,step,replies[i],before[i],state,delta)
                snaps.append(self.snapshot(i,state))
            for name in snaps[0]:
                diff = first_diff(*(snap[name] for snap in snaps))
                if diff:
                    delta.append("BSON " + name + diff[1:])
            for n,pair in enumerate(zip(*replies)):
                issues = [] if n else delta
                for i,reply in enumerate(pair):
                    self.check_response(i,step,n,reply,issues)
                self.compare_write(step,n,pair,issues)
                key = step.get("second",route) if n else route
                suffix = case + ("-second" if n else "")
                note = key+"-"+suffix+" "+" / ".join(response_label(r) for r in pair)
                self.notes.append(note)
                print(note, list(dict.fromkeys(issues)) or "OK",flush=True)
                yield key,self.name,suffix,list(dict.fromkeys(issues))
            # The exchange precedes reads. Each reader uses the writer's IDs, never the writer's JWT.
            originals = []
            for read in self.reads_for(step):
                for writer in range(2):
                    issues = []
                    cross = self.read(1-writer,writer,read,states[writer],issues)
                    originals.append((read,writer,cross,issues))
            if mongo("swap" + self.name.capitalize()) != states[::-1]:
                raise RuntimeError("cross-read changed business BSON")
            for read,writer,cross,issues in originals:
                local = self.read(writer,writer,read,states[writer],issues)
                pair = [local,cross] if not writer else [cross,local]
                self.check_pair(read,step,pair,issues)
                self.reads += not writer
                self.passed[writer] += not issues
                if issues:
                    print(label,read,writer,issues,flush=True)
                yield read.split("@")[0],["Kotlin→Rust","Rust→Kotlin"][writer],label,list(dict.fromkeys(issues))
            before = states

    def check_pair(self, read, step, pair, delta):
        self.compare(pair,delta,False)

    def check_response(self, i, step, n, reply, delta):
        outcome(reply,step,delta)

    def summary(self, rows):
        return [f"登录 {len(self.suite['users'])} 对，核签 {self.auth.pairs} 组令牌，检查点 {self.points}，原始 HTTP 一致 {self.raw}/{len(rows)}，"
                f"Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                *self.notes]
