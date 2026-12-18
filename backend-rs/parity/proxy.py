"""Local nginx against disposable services. No production addresses or credentials."""
from contextlib import contextmanager
from io import BytesIO
import json
import re
import subprocess
from time import monotonic, sleep

from isolation import HERE, HOST
from replay import send
from runtime import probe
from sse import FIRST, Sse, Stream


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True, timeout=45).strip()


@contextmanager
def nginx(root, run, ports, image):
    name = "yh48-nginx-" + run
    if not re.fullmatch(r"yh48-nginx-[0-9a-f]{24}", name) or image != "nginx:alpine":
        raise ValueError("invalid fixture")
    config = root / "nginx.conf"
    text = (HERE / "proxy.conf").read_text()
    config.write_text(text.replace("KOTLIN_PORT", str(ports[0])).replace("RUST_PORT", str(ports[1])))
    # Docker Desktop can also return IPv6 for its host alias. The slots listen on IPv4 only.
    start = """set -eu
gateway=$(awk '$2 == "yh48-slot" && $1 !~ /:/ {print $1; exit}' /etc/hosts)
test -n "$gateway"
sed "s/HOST_GATEWAY/$gateway/g" /tmp/fixture.conf > /etc/nginx/nginx.conf
exec nginx -g 'daemon off;'
"""
    container = docker("run", "--pull=never", "--detach", "--name", name,
                       "--add-host=yh48-slot:host-gateway", "--entrypoint", "/bin/sh",
                       "--publish", HOST+"::8080", "--publish", HOST+"::8081",
                       "--mount", f"type=bind,src={config},dst=/tmp/fixture.conf,readonly", image, "-c", start)
    try:
        if docker("inspect", "-f", "{{.Name}}", container) != "/" + name:
            raise RuntimeError("container identity mismatch")
        published = []
        for internal in ("8080/tcp", "8081/tcp"):
            host, port = docker("port", container, internal).split(":")
            if host != HOST:
                raise RuntimeError("non-loopback publish")
            published.append(int(port))
        yield published
    finally:
        if docker("inspect", "-f", "{{.Name}}", container) == "/" + name:
            docker("stop", container)
            docker("rm", container)


class Proxy(Sse):
    def __init__(self, auth, env, suite, run, interrupt, root, children, part):
        super().__init__(auth, env, json.loads((HERE/"sse.json").read_text()), run, interrupt)
        self.suite, self.run, self.root, self.children, self.part = suite, run, root, children, part
        self.routes["me"] = ["GET", "/v1/beta/me"]
        self.routes["accounts"] = ["GET", "/v1/accounts"]
        self.trace = BytesIO()
        self.admin = []
        auth.fixture["proxy"] = part
        if part == "growth":
            env["SHARE_GROWTH_EXPORT_USERS"] = " parity , "

    def replay(self, ports, caches, mongo):
        self.caches, self.mongo, self.direct = caches, mongo, ports
        steps = [dict(route="login", case=u, user=u, pair=u) for u in ("parity", "second")]
        if self.part == "growth":
            steps.append(dict(route="login", case="third", user="third", pair="third"))
        self.rows.extend(self.auth.replay(dict(routes=self.routes, steps=steps), ports, caches, None))
        with nginx(self.root, self.run, ports, self.suite["image"]) as self.ports:
            self.probes()
            try:
                if self.part == "streams":
                    self.stream_checks()
                elif self.part == "http":
                    from proxy_http import check
                    check(self)
                else:
                    from proxy_growth import check
                    check(self)
            finally:
                for name in list(self.streams):
                    self.close(name)
        self.notes.append("已按本轮容器 ID 和名称核对、停止并移除 nginx。")
        yield from self.rows

    def probes(self):
        path = self.suite["readiness"]
        direct = [probe(p) for p in self.admin]
        app = [send(p, "GET", path, {}) for p in self.direct]
        via = [send(p, "GET", path, {}) for p in self.ports]
        ok = direct == ["200 UP"] * 2 and all(
            a[0] == b[0] and a[2] == b[2] and not (a[0] == 200 and b'"UP"' in a[2])
            for a, b in zip(app, via))
        def label(r):
            return (r[0], json.loads(r[2]).get("status_code")) if r[2].startswith(b"{") else (r[0], None)
        self.record("X4", "readiness", ok, f"管理 {direct}，应用 {list(map(label,app))}，代理 {list(map(label,via))}")

    def subscribe(self, kind):
        pair = self.streams[kind] = []
        for i in range(2):
            stream = Stream(self.ports[i], self.routes[kind][1].format(account="sample"),
                            self.token(i, "second"), timeout=45)
            pair.append(stream)
            stream.resume()
        ok = all(s.status == 200 and s.frames and s.frames[0][1] == FIRST
                 and s.frames[0][0] < self.suite["first_seconds"]
                 and s.res.getheader("Content-Type") == "text/event-stream"
                 and s.res.getheader("Cache-Control") == self.cfg["cache"][kind]
                 and not s.res.getheader("Content-Encoding") for s in pair)
        self.record("E3", kind+"-connect", ok, str([s.frames[0][0] if s.frames else s.status for s in pair]))
        return pair

    def stream_checks(self):
        notices = self.subscribe("notice")
        self.request("reset")
        grant = dict(self.cfg["grant"], campaign_id=self.cfg["campaign"])
        self.request("grant", body=grant)
        accounts = self.subscribe("account")
        for name in ("account", "notice"):
            self.heartbeat(name)
        start = monotonic()
        self.request("reset")
        self.wait(lambda: all(s.closed for s in accounts), 18)
        ends = [(s.closed[1], round(s.start+s.closed[0]-start, 3)) if s.closed else ("open", 0) for s in accounts]
        self.record("E2", "revoke", all(reason == "eof" and 0 <= t <= 17 for reason,t in ends), str(ends))
        self.close("account")
        self.request("grant", body=grant)
        sleep(1)
        self.request("me")
        self.subscribe("account")
        self.request("rename", body={"name":"重连"})
        self.sequence("account", [[("account_updated","sample")]]*2, "E2")
        profiles = self.request("accounts")
        self.record("E2", "reread", all("重连" in str(p) for p in profiles))
        rotation = self.cfg["rotation"]
        self.wait(lambda: all(s.closed for s in notices), max(0, rotation+5-notices[0].elapsed()))
        self.record("E1", "rotate", all(s.closed and s.closed[1] == "eof"
                    and abs(s.closed[0]-rotation) <= 2 for s in notices), str([s.closed for s in notices]))
        self.heartbeat("notice")
        self.heartbeat("account")
        self.close("notice")
        sleep(1)
        self.subscribe("notice")
        self.request("reset")
        self.request("grant", body=grant)
        pages = self.request("list")
        self.sequence("notice", [[("notification_created", p["notifications"][0]["id"])] for p in pages], "E1")
        self.record("E1", "reread", all(p["unread_count"] >= 1 for p in pages))
        self.terminate()

    def terminate(self):
        start = monotonic()
        for child in self.children.values():
            child.terminate()
        exits = {}
        def stopped():
            for side, child in self.children.items():
                if child.poll() is not None and side not in exits:
                    exits[side] = (child.returncode, round(monotonic()-start, 3))
            return len(exits) == 2
        self.wait(stopped, 40)
        known = (len(exits) == 2 and exits["kt"][0] == 143 and 29 <= exits["kt"][1] < 39
                 and exits["rs"][0] == 0 and exits["rs"][1] < 3)
        self.record("X4", "exit", known, str(exits), "D83")
        for kind, pair in self.streams.items():
            ends = [(s.closed[1], round(s.start+s.closed[0]-start, 3)) if s.closed else ("open", 0) for s in pair]
            known = (ends[0][0] == "IncompleteRead" and 29 <= ends[0][1] <= 36
                     and ends[1][0] == "eof" and 0 <= ends[1][1] < 3)
            self.record("E3", kind+"-TERM", known, str(ends), "D83")
        self.record("X4", "stopped", all(probe(p)=="closed" for p in self.admin)
                    and all(send(p, "GET", self.suite["readiness"], {})[0]==502 for p in self.ports))

    def record(self, group, case, ok, note="", known=None):
        super().record(group, case, ok, note, known)
        self.rows[-1] = (group, self.part, case, self.rows[-1][-1])

    def summary(self, rows):
        return ["本机 nginx，" + self.part + "，以下按 Kotlin / Rust 顺序，时间单位秒。", *self.notes]
