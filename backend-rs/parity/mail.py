"""X2. Loopback SMTP, offline SES. Keep all credentials, codes and MIME bytes in memory."""
from email import policy
from email.parser import BytesParser
from email.utils import parsedate_to_datetime
from hashlib import sha256
import hmac
import json
import re
import secrets
import socketserver
import threading
import time
from urllib.parse import urlsplit

from auth import address, compact
from isolation import HERE, HOST, clean_env
from redis import mail_key, value
from replay import Confirmed, compare, send
from signatures import invoke


def signed(req, data, content_type):
    """Check each default signature independently before classifying D05."""
    stamp = req["X-TC-Timestamp"]
    date = time.strftime("%Y-%m-%d", time.gmtime(int(stamp)))
    host = urlsplit(req["url"]).hostname
    payload = sha256(req["body"].encode()).hexdigest()
    canonical = f"POST\n/\n\ncontent-type:{content_type}\nhost:{host}\n\ncontent-type;host\n{payload}"
    scope = date+"/ses/tc3_request"
    text = f"TC3-HMAC-SHA256\n{stamp}\n{scope}\n{sha256(canonical.encode()).hexdigest()}"
    key = ("TC3"+data["key"]).encode()
    for field in (date, "ses", "tc3_request", text):
        key = hmac.digest(key, field.encode(), "sha256")
    return req["Authorization"] == (f"TC3-HMAC-SHA256 Credential={data['id']}/{scope}, "
                                     f"SignedHeaders=content-type;host, Signature={key.hex()}")


class SmtpHandler(socketserver.StreamRequestHandler):
    def handle(self):
        try:
            self.session()
        except OSError:
            pass

    def session(self):
        self.connection.settimeout(45)
        self.wfile.write(b"220 localhost ESMTP\r\n")
        sender = recipient = None
        while line := self.rfile.readline(4096):
            cmd = line.split()[0].upper()
            if cmd in (b"EHLO", b"HELO", b"RSET", b"NOOP"):
                reply = b"250 localhost"
            elif cmd == b"QUIT":
                self.wfile.write(b"221 bye\r\n")
                return
            elif cmd in (b"MAIL", b"RCPT"):
                match = re.fullmatch(rb"(MAIL FROM|RCPT TO):\s*<([a-z0-9]+)@example\.com>(?: .*)?\r\n", line, re.I)
                if not match:
                    self.server.invalid = True
                    return
                user = match[2].decode()
                if cmd == b"MAIL":
                    sender = user
                else:
                    if recipient or user not in self.server.responses:
                        self.server.invalid = True
                        return
                    recipient = user
                reply = b"250 OK"
            elif cmd == b"DATA" and recipient:
                site = self.server
                site.attempts[recipient].append(time.monotonic())
                if recipient in site.held:
                    # Stop before the transport can hand off the body. EOF is observable.
                    if recipient == "stalled":
                        if self.rfile.read(1) == b"":
                            site.closed = time.monotonic()
                        return
                    if not site.release.wait(40):
                        return
                self.wfile.write(b"354 continue\r\n")
                raw = bytearray()
                while len(raw) < 65536:
                    part = self.rfile.readline(65536)
                    if part == b".\r\n":
                        break
                    if not part:
                        return
                    raw.extend(part[1:] if part.startswith(b"..") else part)
                else:
                    site.invalid = True
                    return
                site.messages[recipient].append((sender, bytes(raw)))
                status = site.responses[recipient]
                if not status:
                    return
                reply = f"{status} sample".encode()
                sender = recipient = None
            else:
                self.server.invalid = True
                return
            self.wfile.write(reply+b"\r\n")


class Smtp(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self, cfg, held):
        super().__init__((HOST, 0), SmtpHandler)
        self.held = held
        self.responses = {**cfg["smtp"], **dict.fromkeys(held, 250)}
        self.attempts = {k: [] for k in self.responses}
        self.messages = {k: [] for k in self.responses}
        self.invalid, self.closed = False, None
        self.release = threading.Event()
        threading.Thread(target=self.serve_forever, daemon=True).start()


def decode(raw, user, code, template):
    msg = BytesParser(policy=policy.default).parsebytes(raw)
    parts = [part for part in msg.walk() if not part.is_multipart()]
    issues = []
    if (msg.get_content_type() != "multipart/mixed" or not msg.get_boundary()
            or len(parts) != 1 or parts[0].get_content_type() != "text/html"
            or parts[0].get_content_charset() != "utf-8" or any(p.defects for p in msg.walk())):
        return ["expected one HTML UTF-8 part"], ""
    if any(msg.get_all(k) != [v] for k, v in [("From", address("sender")), ("To", address(user)),
                                              ("Subject", "Share Backend 验证码"), ("MIME-Version", "1.0")]):
        issues.append("MIME fields")
    if set(k.lower() for k in msg.keys()) - {"date", "from", "to", "subject", "message-id", "mime-version",
                                            "content-type", "content-transfer-encoding"}:
        issues.append("unexpected header")
    if len(msg.get_all("Message-ID", [])) != 1 or not re.fullmatch(r"<[^<>\s]+@[^<>\s]+>", str(msg["Message-ID"])):
        issues.append("Message-ID")
    if len(msg.get_all("Date", [])) != 1 or abs(time.time()-parsedate_to_datetime(str(msg["Date"])).timestamp()) > 120:
        issues.append("Date")
    part = parts[0]
    content = part.get_payload(decode=True).decode("utf-8").replace("\r\n", "\n")
    if content != template.replace("${obj}", code):
        expected = template.replace("${obj}", code)
        at = next((i for i, (a, b) in enumerate(zip(content, expected)) if a != b), min(len(content), len(expected)))
        issues.append(f"template {len(content)}/{len(expected)} offset {at}")
    return issues, f"{msg.get_content_type()} {part['Content-Transfer-Encoding']}"


class Mail:
    def __init__(self, auth, env, cfg, root, java, children, interrupt):
        self.auth, self.cfg, self.root, self.children = auth, cfg, root, children
        self.java, self.interrupt = [*java[:-1], HERE/"ParityMail.java"], interrupt
        self.sites, self.notes = [], []
        self.held = ["stalled", *(f"delay{i}" for i in range(9))]
        auth.fixture["mail"] = [*cfg["smtp"], *self.held]
        env.update(PARITY_SUITE="mail")

    def prepare(self):
        for _ in range(2):
            self.sites.append(Smtp(self.cfg, self.held))
        folder = self.root/"BOOT-INF/classes/static/templates/ftlh"
        shell = (folder/"mail-includeHtml.ftlh").read_text()
        body = (folder/"mail-vCode.ftlh").read_text()
        self.template = re.sub(r'<#include "\$\{content\}">\n', lambda _: body, shell)
        if self.template.count("${obj}") != 1:
            raise RuntimeError("unexpected template")

    def cleanup(self):
        for site in self.sites:
            site.release.set()
            site.shutdown()
            site.server_close()

    def vectors(self):
        cases = [dict(purpose=p, to=address("sample"+str(i)), code=secrets.token_hex(3).upper())
                 for i, p in enumerate(self.cfg["ses"])]
        data = dict(id=secrets.token_hex(12), key=secrets.token_hex(32), sender=address("sender"),
                    name="合成", cases=cases)
        kt = invoke(self.java, data, self.root, clean_env(self.root))
        for sample, req in zip(cases, kt, strict=True):
            sample.update(body=req["body"], time=int(req["X-TC-Timestamp"]), type=req["Content-Type"] or req["type"])
        rs = invoke(["cargo", "test", "--offline", "-p", "yuanhub-server", "--lib", "parity_mail_vectors",
                     "--", "--ignored", "--nocapture"], data, HERE.parent)
        for sample, k, r in zip(cases, kt, rs, strict=True):
            p = sample["purpose"]
            register = p == "REGISTER"
            expected = dict(FromEmailAddress=f"{data['name']} <{data['sender']}>", Destination=[sample["to"]],
                            Subject="YuanHub 注册验证码" if register else "YuanHub 找回密码验证码",
                            TriggerType=1, Unsubscribe="0", Template=dict(TemplateID=101 if register else 202,
                            TemplateData=compact(dict(code=sample["code"])).decode()))
            fields = ("method", "url", "X-TC-Action", "X-TC-Version", "X-TC-Region", "X-TC-Timestamp")
            delta = []
            if any(k[f] != r[f] for f in fields):
                delta.append("request fields")
            if not (json.loads(k["body"]) == json.loads(r["body"]) == expected):
                delta.append("template fields")
            if not signed(k, data, sample["type"]) or not signed(r, data, r["Content-Type"]):
                delta.append("TC3 verification")
            if k["Authorization"] != r["same_input"]:
                delta.append("TC3 same input")
            if k["body"] != r["body"]:
                delta.append("c body bytes")
            if k["Authorization"] != r["Authorization"]:
                if not delta and (sample["type"], r["Content-Type"]) == ("application/json; charset=utf-8", "application/json"):
                    delta.append(Confirmed("b D05 TC3"))
                else:
                    delta.append("TC3 defaults")
            self.notes.append(f"SES {p} {sample['type']} / {r['Content-Type']} "
                              f"正文 UTF-8 字节相同 {k['body'] == r['body']} "
                              f"同输入 TC3 {k['Authorization']==r['same_input']}")
            yield "SES", "X2", p, delta

    def wait(self, predicate, timeout):
        deadline = time.monotonic()+timeout
        while not predicate():
            self.interrupt()
            if time.monotonic() > deadline:
                return False
            time.sleep(.02)
        return True

    def issue(self, ports, user):
        replies = [send(port, *self.cfg["routes"]["issue"], {"Content-Type":"application/json"},
                        compact(dict(email=address(user)))) for port in ports]
        delta = compare(*replies, [])
        if any(s != 200 or json.loads(b).get("status_code") != 200 for s, _, b in replies):
            delta.append("issue failed")
        return "HTTP", "X2", user, delta

    def check_mail(self, user, caches):
        delta, formats, intervals = [], [], []
        for site, cache in zip(self.sites, caches):
            times = site.attempts[user]
            intervals.append([round((b-a)*1000) for a, b in zip(times, times[1:])])
            if len(times) != 1 or len(site.messages[user]) != 1 or site.invalid:
                delta.append(f"attempts {len(times)} bodies {len(site.messages[user])} invalid {site.invalid}")
                formats.append("absent")
                continue
            sender, raw = site.messages[user][0]
            stored = value(cache, mail_key(b"email-code:RESET_PASSWORD", user))
            if sender != "sender" or not re.fullmatch(rb"5:[A-Z0-9]{6}", stored or b""):
                delta.append("sender/code")
                formats.append("invalid")
                continue
            issues, fmt = decode(raw, user, stored[2:].decode(), self.template)
            formats.append(fmt)
            delta.extend(issues)
        if len(intervals[0]) != len(intervals[1]) or any(abs(a-b) > self.cfg["intervalToleranceMs"]
                                                         for a, b in zip(*intervals)):
            delta.append("retry intervals")
        if formats != ["multipart/mixed quoted-printable"] * 2:
            delta.append("MIME encoding")
        self.notes.append(f"{user} MIME {formats}, retry ms {intervals}")
        return "SMTP", "X2", user, delta

    def replay(self, ports, caches, mongo):
        login = dict(route="login", case="login", user="parity", pair="parity")
        yield from self.auth.replay(dict(routes=self.cfg["routes"], steps=[login]), ports, caches, None)
        for user in self.cfg["smtp"]:
            yield self.issue(ports, user)
        self.wait(lambda: all(s.messages[u] for s in self.sites for u in self.cfg["smtp"]), 8)
        time.sleep(self.cfg["retryObservationSeconds"])
        for user in self.held:
            yield self.issue(ports, user)
        full = self.wait(lambda: all(s.attempts["stalled"] and sum(bool(s.attempts[u]) for u in self.held) >= 8
                                     for s in self.sites), 8)
        counts = [sum(bool(s.attempts[u]) for u in self.held) for s in self.sites]
        start = time.monotonic()
        for child in self.children.values():
            child.terminate()
        time.sleep(self.cfg["releaseAfterSeconds"])
        for site in self.sites:
            site.release.set()
        grace = self.cfg["graceSeconds"]
        self.wait(lambda: all(s.closed for s in self.sites), grace+4)
        self.wait(lambda: all(c.poll() is not None for c in self.children.values()), 5)
        elapsed = [round(s.closed-start, 3) if s.closed else None for s in self.sites]
        delivered = [sum(len(s.messages[u]) for u in self.held) for s in self.sites]
        exits = [c.poll() for c in self.children.values()]
        self.notes.append(f"TERM 前 DATA {counts}，放行后收到 {delivered}，阻塞连接 EOF 秒 {elapsed}，"
                          f"进程退出码 {exits}。")
        stalled = all(len(s.attempts["stalled"]) == 1 and not s.messages["stalled"] for s in self.sites)
        yield "shutdown", "X2", "drain", [] if full and stalled and delivered == [9, 9] else ["pending mail"]
        yield "shutdown", "X2", "deadline", [] if (
            all(t is not None and abs(t-grace) < 3 for t in elapsed)
            and None not in exits) else ["shutdown timeout"]
        timeout_error = 'Error: "shutdown timeout"' in (self.root/"rs/startup.log").read_text().splitlines()
        known = (exits == [143, 1] and timeout_error and full and stalled and delivered == [9, 9]
                 and grace == 30 and all(t is not None and abs(t-grace) < 3 for t in elapsed))
        yield "shutdown", "X2", "exit", [Confirmed("b D82 exit 143/1") if known else "unexpected exit "+str(exits)]
        for user in [*self.cfg["smtp"], *self.held[1:]]:
            yield self.check_mail(user, caches)

    def summary(self, rows):
        return [f"X2 一致 {sum(not row[-1] for row in rows)}/{len(rows)}（含登录）。", *self.notes]
