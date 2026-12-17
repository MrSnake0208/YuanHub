"""E1–E3. Only synthetic SSE responses go to the local trace, never request headers."""
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection, HTTPException
import json
import re
import socket
import struct
from threading import Thread
from time import monotonic, sleep, time
import uuid

from auth import REFRESH, claims, compact, millis, sign
from content import IDS, UUID
from isolation import HERE, HOST
from ledger import result, status
from replay import Confirmed, send

FIRST = "retry:3000\n:connected"
BEAT = ":keepalive"
UPDATE = "account_updated"
PREFERENCE = "daily_zhuyu_preference_changed"


class Stream:
    def __init__(self, port, path, token, slow=False, timeout=25):
        self.start = monotonic()
        self.frames = []
        self.closed = self.reader = None
        self.conn = HTTPConnection(HOST, port, timeout=timeout)
        self.conn.connect()
        if slow:
            self.conn.sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1024)
        self.conn.request("GET", path, headers={"Authorization": "Bearer " + token,
                                               "Accept": "text/event-stream", "Cache-Control": "no-cache"})
        self.res = self.conn.getresponse()
        self.status = self.res.status
        self.headers = [(k.lower(), v) for k, v in self.res.getheaders() if k.lower() != "set-cookie"]
        self.pending = b""
        self.error = ""
        self.body = None
        if self.status == 200:
            self.next_frame()
        else:
            body = self.body = self.res.read()
            if body:
                self.error = "other"
                if self.res.getheader("Content-Type","").startswith("application/json"):
                    error = json.loads(body).get("error")
                    if isinstance(error, dict) and re.fullmatch("[a-z_]{1,48}", str(error.get("code",""))):
                        self.error = error["code"]
            self.end("http")

    def elapsed(self):
        return round(monotonic() - self.start, 4)

    def end(self, reason):
        if self.closed is None:
            self.closed = [self.elapsed(), reason]

    def next_frame(self):
        while b"\n\n" not in self.pending:
            chunk = self.res.read1(8192)
            if not chunk:
                self.end("partial" if self.pending else "eof")
                return
            self.pending += chunk
            if len(self.pending) > 65536:
                raise ValueError("oversized SSE frame")
        raw, self.pending = self.pending.split(b"\n\n", 1)
        self.frames.append((self.elapsed(), raw.decode()))

    def resume(self):
        def drain():
            try:
                while not self.closed:
                    self.next_frame()
            except (HTTPException, OSError, ValueError) as exc:
                self.end(type(exc).__name__)
        if not self.closed:
            self.reader = Thread(target=drain, daemon=True)
            self.reader.start()

    def valid(self, cache):
        return (self.status == 200 and bool(self.frames) and self.frames[0][1] == FIRST
                and self.res.getheader("Content-Type") == "text/event-stream"
                and self.res.getheader("Cache-Control") == cache
                and self.res.getheader("X-Accel-Buffering") == "no"
                and not self.res.getheader("Content-Encoding"))

    def events(self):
        return [raw for _,raw in self.frames[1:] if raw != BEAT]

    def beats(self):
        return [at for at,raw in self.frames if raw == BEAT]

    def close(self, trace, name, side):
        if not self.closed:
            self.end("cancel")
            sock = self.conn.sock
            if sock:
                if self.reader:
                    try:
                        sock.shutdown(socket.SHUT_RDWR)
                    except OSError:
                        pass
                else:
                    # Release the dedicated capacity probes without holding local ephemeral ports.
                    sock.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
        if self.reader:
            self.reader.join(timeout=2)
        self.res.close()
        self.conn.close()
        trace.write(compact(dict(case=name, side=["kt","rs"][side], status=self.status, error=self.error,
                                 headers=self.headers, frames=self.frames, closed=self.closed)) + b"\n")


class Sse:
    def __init__(self, auth, env, suite, run, interrupt):
        self.auth, self.cfg, self.interrupt = auth, suite, interrupt
        self.routes = suite["routes"]
        self.deadline = monotonic() + 690
        self.path = HERE / "reports" / (run + ".sse.jsonl")
        self.notes, self.rows, self.streams = [], [], {}
        env.update(PARITY_SUITE="sse", YUANHUB_BETA_LOCAL_TEST="true", YUANHUB_BETA_CAMPAIGN_ID=suite["campaign"])
        self.issued = int(time()*1000) - 360000
        sid = str(uuid.uuid4())
        auth.fixture["sse"] = dict(id=sid, current=self.issued, expires=self.issued + REFRESH)
        for tokens in auth.tokens:
            tokens["initial"] = auth.pair("second", sid, self.issued)

    def guard(self):
        self.interrupt()
        if monotonic() > self.deadline:
            raise TimeoutError("SSE replay budget")

    def wait(self, predicate, seconds):
        until = monotonic() + seconds
        while not predicate() and monotonic() < until:
            self.guard()
            sleep(.05)
        return predicate()

    def record(self, group, case, ok, note="", known=None):
        delta = [] if ok else ["unexpected"]
        if ok and known:
            delta = [Confirmed(known)]
        self.rows.append((group, "SSE", case, delta))
        line = f"{group} {case} {note} " + (", ".join(delta) or "OK")
        print(line, flush=True)
        self.notes.append(line)

    def token(self, i, actor):
        return self.auth.tokens[i][actor]["token"]

    def request(self, route, actor="second", account="sample", body=None, ids=None, expect=200):
        self.guard()
        method, path = self.routes[route]
        replies = []
        for i, port in enumerate(self.ports):
            headers = {"Authorization": "Bearer " + self.token(i,actor)}
            if body is not None:
                headers["Content-Type"] = "application/json"
            replies.append(send(port, method, path.format(account=account, id=ids[i] if ids else ""),
                                headers, compact(body) if body is not None else None))
        codes = [r[0] if expect != 200 else status(r) for r in replies]
        if codes != (expect if isinstance(expect,list) else [expect]*2):
            raise RuntimeError(f"{route} unexpected {[(r[0],status(r)) for r in replies]}")
        return [result(r).get("data") for r in replies]

    def connect(self, kind, i, token, account="sample", slow=False):
        return Stream(self.ports[i], self.routes[kind][1].format(account=account), token, slow)

    def open(self, name, kind, actor="second", account="sample", slow=False, expect=200):
        pair = self.streams[name] = []
        for i in range(2):
            stream = self.connect(kind, i, self.token(i, actor), account, slow)
            pair.append(stream)
            if not slow:
                stream.resume()
        ok = all(s.valid(self.cfg["cache"][kind]) if expect == 200 else s.status == expect for s in pair)
        statuses = [s.status for s in pair]
        known = None
        if expect in (403,404):
            headers = all(s.res.getheader("Cache-Control") == "no-store"
                          and not s.res.getheader("X-Accel-Buffering") for s in pair)
            self.record("E3", name+"-headers", headers)
            expected = {
                ("foreign","parity","backup",404): ("account_not_found","Account not found"),
                ("revoked","second","sample",403): ("beta_access_required","请先报名本轮内测，名额已满时可登记候补。"),
            }.get((name,actor,account,expect))
            if (expected and headers and kind == "account" and not slow
                    and self.routes[kind] == ["GET","/v1/accounts/{account}/events"]
                    and statuses == [500,expect] and pair[0].body == b""
                    and pair[1].res.getheader("Content-Type") == "application/json"
                    and pair[1].body == compact(dict(error=dict(code=expected[0],message=expected[1])))):
                ok, known = True, "D81 " + expected[0]
        self.record("E1" if kind == "notice" else "E2", name, ok, str(statuses), known)
        return pair

    def close(self, name):
        for i,s in enumerate(self.streams.pop(name)):
            s.close(self.trace, name, i)

    def heartbeat(self, name):
        pair = self.streams[name]
        period, tolerance = self.cfg["heartbeat"], self.cfg["tolerance"]
        self.wait(lambda: all(len(s.beats()) >= 2 or s.closed for s in pair), 2*period+tolerance)
        beats = [s.beats() for s in pair]
        ok = all(len(b) >= 2 and 0 <= b[0] <= period+tolerance
                 and all(abs(y-x-period) <= tolerance for x,y in zip(b,b[1:])) for b in beats)
        self.record("E3", name+"-heartbeat", ok, str(beats))

    def resume_slow(self, name):
        windows = []
        for s in self.streams[name]:
            sock = s.conn.sock
            queued = len(sock.recv(65536, socket.MSG_PEEK))
            windows.append((queued, sock.getsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF)))
            s.resume()
        self.record("E3", name+"-pending", all(n > 0 for n,_ in windows), str(windows))

    def sequence(self, name, expected, group="E3", same=None):
        pair = self.streams[name]
        self.wait(lambda: all(len(s.events()) >= len(e) or s.closed for s,e in zip(pair,expected)), 4)
        actual = [s.events() for s in pair]
        ok = True
        for i, frames in enumerate(actual):
            if not pair[i].frames or pair[i].frames[0][1] != FIRST or len(frames) != len(expected[i]):
                ok = False
                continue
            seen = set()
            for raw, (event, value) in zip(frames, expected[i]):
                if event == "notification_created":
                    identity, data = value, {"id": value}
                    ok &= bool(re.fullmatch(IDS["notification"], identity))
                else:
                    identity = raw.split("\n",1)[0].removeprefix("id:")
                    ok &= bool(re.fullmatch(UUID, identity))
                    data = {"game":"如鸢"} if event == UPDATE else {}
                    data["account_id"] = value
                ok &= identity not in seen and raw == f"id:{identity}\nevent:{event}\ndata:{compact(data).decode()}"
                seen.add(identity)
            if same:
                ok &= frames == self.streams[same][i].events()
        self.record(group, name+"-sequence", ok, str([len(x) for x in actual]))

    def refresh(self, old, new, case):
        step = dict(route="refresh", case=case, token=old, pair=new)
        self.rows.extend(self.auth.replay(dict(routes=self.routes, steps=[step]), self.ports, self.caches, None))

    def notices(self):
        first = self.open("initial", "notice", "initial")
        self.open("tab", "notice")
        self.open("outsider", "notice", "parity")
        self.request("reset")
        self.request("grant", body=self.grant, expect=503)
        states = self.mongo("sseRecover")
        ok = all(not state["notifications"] and state["granted"] == {"$numberInt":"0"}
                 and [row["status"] for row in state["entries"]] == ["WAITING"] for state in states)
        self.record("E3", "grant-rollback", ok and all(not s.events() for s in first))
        self.refresh("initial", "rotated", "rotate")
        self.open("successor", "notice", "rotated")
        self.open("previous", "notice", "initial")
        self.close("previous")
        self.open("slow-notice", "notice", slow=True)
        expected = [[], []]
        for n in range(self.cfg["burst"]):
            if n:
                self.request("reset")
            grants = self.request("grant", body=self.grant)
            lists = self.request("list", "rotated")
            ids = []
            for i,(grant,page) in enumerate(zip(grants,lists)):
                if (grant["enrollment_status"] != "ACTIVE" or page["unread_count"] != 1
                        or len(page["notifications"]) != 1 or page["notifications"][0]["kind"] != "BETA_GRANTED"):
                    raise RuntimeError("missing committed notification")
                identity = page["notifications"][0]["id"]
                ids.append(identity)
                expected[i].append(("notification_created", identity))
            if not n:
                self.request("grant", body=self.grant)
                marked = self.request("read", ids=ids)
                again = self.request("read", "rotated", ids=ids)
                pages = self.request("list", "rotated")
                # The initial response can carry sub-millisecond time. Rereads use BSON Date.
                ok = all(item["id"] == again[i]["id"] == pages[i]["notifications"][0]["id"] == ids[i]
                         and millis(item["read_at"]) == millis(again[i]["read_at"])
                         and again[i]["read_at"] == pages[i]["notifications"][0]["read_at"]
                         and pages[i]["unread_count"] == 0
                         for i,item in enumerate(marked))
                self.record("E1", "read-other-tab", ok and self.request("count") == [{"count":0}]*2)
            if n == 1:
                ok = self.request("all","rotated") == [{"updated":1}]*2
                self.record("E1", "read-all", ok and self.request("count") == [{"count":0}]*2)
        self.resume_slow("slow-notice")
        for name in ("slow-notice","successor","tab"):
            self.sequence(name, expected, "E3" if name == "slow-notice" else "E1", "initial")
            self.close(name)
        self.sequence("outsider", [[],[]], "E1")
        self.close("outsider")
        return expected

    def accounts(self):
        # The real login session stays valid while only its signed access token expires.
        at = int(time()*1000)
        for tokens in self.auth.tokens:
            base = tokens["second"]
            fields = claims("second", base["id"], at, base["issued"])
            fields["exp"] = at + 4000
            tokens["short"] = dict(base, token=sign(self.auth.key, fields))
        active = self.open("short", "account", "short")
        self.open("other-profile", "account", account="backup")
        self.open("other-user", "account", "parity")
        self.open("foreign", "account", "parity", account="backup", expect=404)
        self.close("foreign")
        before = self.mongo("sse")
        self.request("rename", body={"name":"回滚"}, expect=[500,503])
        after = self.mongo("sse")
        self.record("E3","rename-rollback", before == after and all(not s.events() for s in active),
                    "500/503", "D11")
        self.wait(lambda: time()*1000 > at+4200, 5)
        self.open("expired", "account", "short", expect=401)
        self.close("expired")
        self.refresh("second", "renewed", "refresh-expired")
        self.open("reconnected", "account", "renewed")
        self.open("slow-account", "account", slow=True)
        self.request("rename", "parity", body={"name":"他人"})
        self.request("rename", account="backup", body={"name":"备用"})
        isolated = self.wait(lambda: all(s.events() for name in ("other-user","other-profile")
                                        for s in self.streams[name]), 3)
        self.record("E2", "isolated", isolated and all(not s.events() for s in active))
        expected, previous = [], None
        for n in range(self.cfg["burst"]):
            if n % 2:
                value = "zhuyu" if previous != "zhuyu" else "baijinbi"
                self.request("save", body=dict(game="如鸢", expected=previous, preference=value))
                previous = value
                expected.append((PREFERENCE,"sample"))
            else:
                self.request("rename", body={"name":f"主档{n}"})
                expected.append((UPDATE,"sample"))
        self.resume_slow("slow-account")
        self.request("save", body=dict(game="如鸢", expected=previous, preference=previous))
        self.heartbeat("short")
        self.sequence("slow-account", [expected]*2, same="short")
        self.close("slow-account")
        self.sequence("other-user", [[(UPDATE,"sample")]]*2, "E2")
        self.close("other-user")
        start = monotonic()
        self.request("reset")
        self.request("rename", body={"name":"拒绝"}, expect=403)
        for name in ("short","reconnected","other-profile"):
            pair = self.streams[name]
            self.wait(lambda: all(s.closed for s in pair), 18)
            times = [[round(s.start+s.closed[0]-start,3),s.closed[1]] if s.closed else None for s in pair]
            self.record("E2", name+"-revoke", all(t and t[1] == "eof" and 0 <= t[0] <= 17 for t in times), str(times))
            self.sequence(name, [[(UPDATE,"backup")]]*2 if name == "other-profile" else [expected]*2,
                          "E2", "short" if name == "reconnected" else None)
        for name in ("short","reconnected","other-profile"):
            self.close(name)
        self.open("revoked", "account", expect=403)
        self.close("revoked")

    def capacity(self, kind, total):
        # Independent connections, read exactly through the first frame. No worker per idle tab.
        cache = self.cfg["cache"][kind]
        for i in range(2):
            label = kind + "-" + str(total)
            def probe(index):
                self.guard()
                key = index // 8
                token = self.token(i, "parity")
                account = "sample"
                if total > 8:
                    account = "stream" + str(key)
                    if kind == "notice":
                        sid = f"00000000-0000-4000-8000-{key:012d}"
                        token = sign(self.auth.key, claims(account, sid, self.issued, self.issued))
                return self.connect(kind, i, token, account)
            opened = []
            try:
                with ThreadPoolExecutor(max_workers=12) as pool:
                    for begin in range(0,total,128):
                        opened.extend(pool.map(probe, range(begin,min(begin+128,total))))
                        if not all(s.valid(cache) for s in opened[begin:]):
                            break
                self.record("E3",label+"-admit-"+str(i),len(opened)==total and all(s.valid(cache) for s in opened),
                            f"{sum(bool(s.valid(cache)) for s in opened)}/{total}")
                if len(opened) != total:
                    continue
                extra = probe(total)
                retry = extra.res.getheader("Retry-After")
                ok = extra.valid(cache) if i == 0 else extra.status == 429 and retry == "3"
                self.record("E3",label+"-overflow-"+str(i),ok,f"{extra.status} retry={retry}", "D10" if i else None)
                extra.close(self.trace,label+"-overflow",i)
                opened.pop().close(self.trace,label+"-cancel",i)
                sleep(.25)
                replacement = probe(total)
                self.record("E3",label+"-replacement-"+str(i),replacement.valid(cache),str(replacement.status))
                replacement.close(self.trace,label+"-replacement",i)
            finally:
                for n,s in enumerate(opened):
                    s.close(self.trace,label+"-"+str(n),i)
        sleep(.5)

    def replay(self, ports, caches, mongo):
        self.ports, self.caches, self.mongo = ports, caches, mongo
        self.grant = dict(self.cfg["grant"],campaign_id=self.cfg["campaign"])
        steps = [dict(route="login",case=u,user=u,pair=u) for u in ("parity","second")]
        self.rows.extend(self.auth.replay(dict(routes=self.routes, steps=steps),ports,caches,None))
        self.path.parent.mkdir(exist_ok=True)
        with self.path.open("xb") as self.trace:
            try:
                expected = self.notices()
                self.accounts()
                for kind in ("notice","account"):
                    self.capacity(kind,8)
                pair = self.streams["initial"]
                rotate = self.cfg["rotation"]
                print("waiting for notification rotation", flush=True)
                self.wait(lambda: all(s.closed for s in pair), max(0,rotate+5-pair[0].elapsed()))
                self.heartbeat("initial")
                self.record("E1","rotation",all(s.closed and s.closed[1] == "eof"
                            and abs(s.closed[0]-rotate) <= self.cfg["tolerance"]
                            and s.beats() and rotate - s.beats()[-1] <= self.cfg["heartbeat"] + self.cfg["tolerance"]
                            for s in pair), str([s.closed for s in pair]))
                self.sequence("initial", expected, "E1")
                self.close("initial")
                self.open("after-rotation", "notice", "rotated")
                self.request("grant", body=self.grant)
                ids = [p["notifications"][0]["id"] for p in self.request("list")]
                self.sequence("after-rotation", [[("notification_created",v)] for v in ids],"E1")
                self.close("after-rotation")
                for kind in ("notice","account"):
                    self.capacity(kind,4096)
            finally:
                for name in list(self.streams):
                    self.close(name)
        yield from self.rows

    def summary(self, rows):
        seq = [row for row in rows if row[2].endswith("-sequence")]
        return [f"帧序列 {sum(not r[-1] for r in seq)}/{len(seq)}。原始帧及相对秒数见 {self.path.name}。",
                "原生心跳 15 秒，首跳按调度相位，后续及 300 秒轮换容差 ±2 秒。容量 0 为 Kotlin，1 为 Rust。",
                *self.notes]
