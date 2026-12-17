"""Two isolated principals. Only case IDs, status codes and field paths leave the runner."""
import base64
import copy
from datetime import datetime
import hashlib
import hmac
import json
import secrets
import subprocess
import time
import uuid

from replay import compare, first_diff, send

ACCESS = 21600000
REFRESH = 604800000


def compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def encode(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def sign(key, fields):
    head = encode(compact({"typ": "JWT", "alg": "HS256"}))
    raw = head + "." + encode(compact(fields))
    return raw + "." + encode(hmac.digest(key, raw.encode(), "sha256"))


def claims(user, sid, issued, generation=None):
    auth = generation is not None
    data = dict(sub=user, jti=sid, iat=issued, exp=issued + (ACCESS if auth else REFRESH),
                nbf=issued, typ="auth" if auth else "refresh")
    if auth:
        data.update(Authorities="0,1", refresh_iat=generation)
    return data


def millis(text):
    stamp = datetime.fromisoformat(text.replace("Z", "+00:00"))
    return int(stamp.timestamp()) * 1000 + stamp.microsecond // 1000


def address(user):
    return user if user == "invalid" else "@".join((user, "example.com"))


class Auth:
    def __init__(self, secret):
        self.key = secret.encode()
        self.password = secrets.token_hex(16)
        digest = subprocess.run(["htpasswd", "-niB", "-C", "5", "fixture"], check=True,
                                input=self.password.encode() + b"\n", capture_output=True).stdout
        sessions = []
        tokens = {}
        now = time.time_ns() // 1000000
        for name, user, age in [("shared", "second", 30000), ("aged", "parity", 360000),
                                ("retired", "parity", 720000)]:
            sid = str(uuid.uuid4())
            issued = now - age
            current = issued + 360000 if name == "retired" else issued
            row = dict(_id=sid, user=user, current=current, expires=current + REFRESH)
            if issued != current:
                row.update(previous=issued)
            sessions.append(row)
            tokens[name] = self.pair(user, sid, issued)
        tokens["expired"] = self.pair("parity", tokens["aged"]["id"], now - REFRESH - 1000)
        tokens["tampered"] = dict(tokens["aged"], refresh_token=tokens["aged"]["refresh_token"] + "x")
        self.fixture = dict(hash=digest.decode().strip().split(":", 1)[1], sessions=sessions)
        self.tokens = [tokens.copy(), tokens.copy()]
        self.version = [None, None]
        self.role_update = [None, None]
        self.previous = [None, None]
        self.raw = self.pairs = self.checkpoints = 0
        self.retries = {}

    def choice_digest(self, *fields):
        raw = compact(["yuanhub-choice-v1", "parity", fields])
        return encode(hmac.digest(self.key, raw, "sha256"))

    def pair(self, user, sid, issued):
        return dict(id=sid, user=user, issued=issued, refresh_token=sign(self.key, claims(user, sid, issued)),
                    token=sign(self.key, claims(user, sid, issued, issued)))

    def verify_pair(self, side, step, data, delta):
        def payload(name):
            part = data[name].split(".")[1]
            return json.loads(base64.urlsafe_b64decode(part + "==="))

        access, refresh = payload("token"), payload("refresh_token")
        issued, sid = refresh["iat"], refresh["jti"]
        old = self.tokens[side].get(step.get("token"))
        user = old["user"] if old else step["user"]
        expected = self.pair(user, sid, issued)
        if (expected["refresh_token"] != data["refresh_token"] or
                sign(self.key, claims(user, sid, access["iat"], issued)) != data["token"]):
            delta.append("S1 JWT")
        if (str(uuid.UUID(sid)) != sid or data["user_info"]["id"] != user or
                old and sid != old["id"] or issued > access["iat"]):
            delta.append("S1 identity")
        if step["case"] == "retry-previous":
            old = self.tokens[side]["rotated"]
        if old and (issued <= old["issued"] if step["case"] == "rotate" else issued != old["issued"]):
            delta.append("S1 generation")
        for prefix, token in [("", access), ("refresh_token_", refresh)]:
            for name, field in [("valid_before", "exp"), ("valid_after", "nbf")]:
                if millis(data.pop(prefix + name)) != token[field]:
                    delta.append("S1 " + prefix + name)
        expected.update(token=data.pop("token"), refresh_token=data.pop("refresh_token"))
        self.tokens[side][step["pair"]] = expected
        self.pairs += 1

    def request(self, side, step, route, port):
        method, path = route
        headers = {}
        if "as" in step:
            headers["Authorization"] = "Bearer " + self.tokens[side][step["as"]]["token"]
        body = step.get("body")
        if "user" in step:
            body = dict(email=address(step["user"]), password=self.password + ("!" if step.get("wrong") else ""))
        if "token" in step:
            pair = self.tokens[1 - side if step.get("swap") else side][step["token"]]
            body = dict(refresh_token=pair["token" if step.get("access") else "refresh_token"])
        if step["route"] == "decision":
            headers["If-Match"] = self.version[side]
        if body is not None:
            body = compact(body)
            headers["Content-Type"] = "application/json"
        return send(port, method, path.format(**step), headers, body)

    def response(self, side, step, reply, delta):
        http, headers, raw = reply
        result = json.loads(raw) if raw else {}
        code = result.get("status_code")
        if (http != step.get("http", 200) or http == 200 and code != step.get("code", 200)
                or "error" in step and result.get("error", {}).get("code") != step["error"]):
            delta.append(f"{['kt','rs'][side]} unexpected {http}/{code}")
            return reply
        if "retry" in step:
            seconds = int(headers["retry-after"] or 0)
            self.retries.setdefault(step["case"], []).append(seconds)
            if not (1 <= seconds <= 120 if step["retry"] == 120 else seconds == 60):
                delta.append("H2 Retry-After")
        data = result.get("data")
        if step.get("version"):
            self.version[side] = data["version"]
            expected = self.choice_digest("state", "parity:second", 0, 1,
                                          dict(feedbackDevice=1, sharing=1, tools=1), None)
            if data["version"] != '"' + expected + '"':
                delta.append("S1 choice version")
        if "pair" in step:
            self.verify_pair(side, step, data, delta)
        elif step["case"] == "demote":
            # Removing a binding preserves the original grant in the response.
            self.role_update[side] = millis(data.pop("updated_at"))
            original = next(row for row in self.previous[side]["roles"] if row["_id"] == step["id"])
            if millis(data["granted_at"]) != int(original["grantedAt"]["$date"]["$numberLong"]):
                delta.append("T1 original grant")
        elif step["route"] == "decision" and http == 200:
            millis(data.pop("changed_at"))
        else:
            return reply
        return http, headers, compact(result)

    def state(self, side, step, snapshot, delta):
        kind = step["state"]
        prev = self.previous[side]
        if kind == "unchanged" and snapshot != prev:
            delta.append("T1 unexpected write " + first_diff(prev, snapshot))
        self.previous[side] = copy.deepcopy(snapshot)
        if not snapshot["ttl"]:
            delta.append("B1 TTL")
        if kind == "demoted":
            if ([row["_id"] for row in snapshot["roles"]] != ["parity"] or len(snapshot["audit"]) != 1
                    or snapshot["audit"][0]["action"] != "ROLE_REVOKED"
                    or int(snapshot["audit"][0]["occurredAt"]["$date"]["$numberLong"]) != self.role_update[side]):
                delta.append("T1 role/audit")
        if kind == "withdrawn":
            choices, events = snapshot["choices"], snapshot["events"]
            session = self.tokens[side][step["as"]]
            actor = self.choice_digest("actor", "second", session["id"], session["issued"])
            intent = self.choice_digest("intent", actor, self.version[side], "withdraw", None, None, None)
            event_id = self.choice_digest("decision", "second", step["body"]["request_id"])
            if (len(choices) != 1 or len(events) != 1 or not choices[0]["paused"] or
                    choices[0]["changedAt"] != events[0]["at"] or events[0]["owner"] != "parity:second"):
                delta.append("T1 choice/event")
            elif events[0]["_id"] != event_id or events[0]["requestDigest"] != intent:
                delta.append("S1 choice digest")
        identities = {p["id"]: p for p in self.tokens[side].values()}
        pair = self.tokens[side].get(step.get("pair") or step.get("token") or step.get("as"))
        if len(snapshot["sessions"]) != len(identities):
            delta.append("B1 session count")
        generated = {p["id"] for name, p in self.tokens[side].items() if name in ("first", "second")}
        for row in snapshot["sessions"]:
            sid = row["_id"]
            identity = identities[sid]
            issued = int(row["current"]["$numberLong"])
            start = int(row["start"]["$numberLong"])
            expiry = int(row["expires"]["$date"]["$numberLong"])
            if row["user"] != identity["user"] or start > issued:
                delta.append("B1 owner/start")
            if expiry != issued + REFRESH:
                delta.append("B1 lifetime")
            if pair and pair["id"] == sid:
                if kind in ("login", "ack", "rotation") and issued != pair["issued"]:
                    delta.append("B1 current")
                if kind == "ack" and row.get("acknowledged") is not True:
                    delta.append("T1 acknowledgement")
                if kind == "rotation" and (row.get("acknowledged") is not False or
                        int(row["previous"]["$numberLong"]) != self.tokens[side]["aged"]["issued"]):
                    delta.append("T1 rotation")
                if kind == "revoked" and row.get("revoked") is not True:
                    delta.append("T1 revoke")
            if sid in generated:
                row["_id"] = row["user"]
                row["start"]["$numberLong"] = "*"
            if sid == self.tokens[side]["aged"]["id"] or sid in generated:
                row["current"]["$numberLong"] = row["expires"]["$date"]["$numberLong"] = "*"
        snapshot["sessions"].sort(key=lambda row: row["_id"])
        for row in snapshot["audit"]:
            row["_id"]["$oid"] = row["occurredAt"]["$date"]["$numberLong"] = "*"
        for name, field in [("choices", "changedAt"), ("events", "at")]:
            for row in snapshot[name]:
                row[field]["$date"]["$numberLong"] = "*"

    def replay(self, suite, ports, caches, read_state):
        for step in suite["steps"]:
            route, label = step["route"], step["case"]
            for index in range(step.get("repeat", 1)):
                delta = []
                for cache in caches:
                    cache.events.clear()
                replies = [self.request(i, step, suite["routes"][route], p) for i, p in enumerate(ports)]
                if not compare(*replies, []):
                    self.raw += 1
                normalized = [self.response(i, step, reply, delta) for i, reply in enumerate(replies)]
                delta.extend(compare(*normalized, []))
                traces = [trace(cache.events) for cache in caches]
                if traces[0] != traces[1]:
                    delta.append("Redis order")
                if route == "login" and any(not login_trace(step, events) for events in traces):
                    delta.append("H2 counters")
                groups = ["H2"]
                if "pair" in step:
                    groups.append("S1")
                if "state" in step:
                    groups.extend(["B1", "T1"])
                    snapshots = read_state()
                    self.checkpoints += 1
                    for i, snapshot in enumerate(snapshots):
                        self.state(i, step, snapshot, delta)
                    diff = first_diff(*snapshots)
                    if diff:
                        delta.append("BSON " + diff)
                if not index:
                    print(route, label, delta or "OK", flush=True)
                yield route, "/".join(groups), label if not index else f"{label}-{index+1}", list(dict.fromkeys(delta))


def trace(events):
    # A script cache miss can cause EVALSHA + EVAL or LOAD + EVALSHA.
    result = []
    for cmd, key, seconds in events:
        entry = ("increment" if seconds else cmd.decode(), key, seconds)
        if not seconds or not result or result[-1] != entry:
            result.append(entry)
    return result


def login_trace(step, events):
    if step["case"] == "already-authenticated":
        return not events
    if not events or events[0] != ("increment", b"access-limit:ip:127.0.0.1:POST:/user/login", b"60"):
        return False
    if step["case"] in ("invalid-before-mail", "source-limit"):
        return len(events) == 1
    digest = hashlib.sha256(address(step["user"]).encode()).hexdigest().encode()
    key = b"auth-attempt:login:" + digest
    expected = [("increment", key, b"120")]
    if "pair" in step:
        expected.append(("DEL", key, None))
    if step["case"] == "mail-limit":
        expected.append(("PTTL", key, None))
    return events[1:] == expected
