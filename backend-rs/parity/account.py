"""B2/T3/S3. Only synthetic references and the two isolated Hub stores participate."""
import base64
import fcntl
import hashlib
import hmac
import json
import re
import secrets
import time
import uuid
from datetime import datetime, timezone

from auth import ACCESS, compact, encode, millis, trace
from content import Content, UUID, expected, normalize, substitute
from replay import Confirmed, compare, first_diff, send

TAGS = [dict(id=str(i), name=name, operator_ids=["unit"]) for i, name in enumerate(["A组", "甲"], 1)]
REF = r"[a-zA-Z0-9_-]{43}"
INSTANCE = ["http://localhost", "example.com"]
EXTRA = {"retired_share_codes", "share_revocations", "operator_match_connection"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def reference(*parts):
    return digest("".join(f"{len(str(p).encode('utf-16-le')) // 2}:{p}" for p in parts).encode())


def instant(ms):
    value = datetime.fromtimestamp(ms // 1000, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")
    return value + (f".{ms % 1000:03}" if ms % 1000 else "") + "Z"


def plain(obj):
    if isinstance(obj, list):
        return [plain(v) for v in obj]
    if isinstance(obj, dict):
        if "$date" in obj:
            return instant(plain(obj["$date"]))
        if "$oid" in obj:
            return obj["$oid"]
        if "$numberLong" in obj:
            return int(obj["$numberLong"])
        return {k: plain(v) for k, v in obj.items()}
    return obj


def version(key, release, state, row, purpose="settings", *extra):
    def sign(*fields):
        return encode(hmac.digest(key, compact(fields), "sha256"))
    code = sign("share-code-v2", INSTANCE, row["userId"], row["accountId"], row["_id"], row.get("shareToken"))
    tag = sign("share-version-v2", purpose, code, row["game"], row.get("shareRevision", 0),
               row.get("shareScopes"), row.get("shareGame"), dict(sorted(row.get("shareViewGrants", {}).items())),
               row.get("shareContent"), state, release, extra)
    return f'"{code}.{tag}"'


def exclusive(lock):
    try:
        fcntl.lockf(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except BlockingIOError:
        return False


def wait_lock(lock, available):
    deadline = time.monotonic() + 2
    while True:
        got = exclusive(lock)
        if got:
            fcntl.lockf(lock, fcntl.LOCK_UN)
        if got == available:
            return True
        if time.monotonic() >= deadline:
            return False
        time.sleep(.01)


def match_rejection(route, step, actor, pair):
    (ks, kh, kb), (rs, rh, rb) = pair
    missing = (404, "connection_not_found", "连接不存在")
    target = {
        ("connect", "reuse", "copy", "second"): missing,
        ("stop", "owner", "copy", None): missing,
        ("stop", "foreign", "stop", "second"): missing,
        ("connect", "rebuild", "stop", "second"): missing,
        ("connect", "rotate", "matched", None): (401, "unauthorized", "作业匹配连接码无效或已停止"),
        ("connect", "rebuild", "matched", None): (401, "unauthorized", "作业匹配连接码无效或已停止"),
        ("stop", "owner", "matched", None): (401, "unauthorized", "作业匹配连接码无效或已停止"),
        ("delete", "commit", "roster", None): (404, "account_not_found", "子账号不存在"),
    }.get((step["route"], step["case"], route, actor))
    if not target or ks != 200 or kh != rh or rs != target[0]:
        return False
    return (json.loads(kb) == dict(status_code=500, message="服务暂时不可用，请稍后再试")
            and json.loads(rb) == dict(error=dict(code=target[1], message=target[2])))


def differences(route, case, pair):
    delta = compare(*pair, [])
    if not delta or pair[0][1] != pair[1][1]:
        return delta
    codes = [r[0] for r in pair]
    kt, rs = [json.loads(r[2]) for r in pair]
    failure = {"error": {"code": "service_unavailable", "message": "服务暂时不可用，请稍后重试"}}
    if (route == "delete" and case == "rollback" and codes == [500, 503] and rs == failure
            and kt == {"error": {"code": "internal_error", "message": "Unexpected server error"}}):
        return [Confirmed("b D11 HTTP 500/503 internal_error/service_unavailable")]
    if (case == "ambiguous" and route in ("save", "preference") and codes == [200, 503] and rs == failure
            and kt == dict(status_code=200, data=dict(account_id="ambiguous", game="如鸢", preference="zhuyu"))):
        return [Confirmed("b D12 HTTP 200/503 ambiguous string ID")]
    return delta


class Account:
    race = Content.race

    def __init__(self, auth, env, suite, root):
        self.auth, self.suite, self.routes = auth, suite, suite["routes"]
        self.start = time.time_ns() // 1000000
        self.raw = self.checkpoints = self.reads = 0
        self.passed = [0, 0]
        self.counts = {}
        self.locks = []
        self.ids = [{}, {}]
        self.values = [dict(password=auth.password) for _ in range(2)]
        blocked = str(uuid.uuid4())
        auth.fixture.update(account=True, blocked=blocked, blockedDigest=digest(blocked.encode()),
                            remove=str(uuid.uuid4()), legacy=[secrets.token_hex(16) for _ in range(4)])
        env.update(YUANHUB_JAR="parity")
        self.dirs = [root / side / "shared/state" for side in ("kt", "rs")]
        for directory in self.dirs:
            directory.mkdir(parents=True)
            (directory / "share-content.lock").touch()
        self.publish("initial")
        # Resolve the default full preset independently from the bootJar's feature registry.
        registry = root / "BOOT-INF/classes/yuanhub/feature-settings.tsv"
        rows = [line.split("\t") for line in registry.read_text().splitlines()[1:] if not line.startswith("#")]
        self.release = "f-" + digest("".join(f"{r[0]}={r[3]}\n" for r in sorted(rows)).encode())

    def publish(self, phase):
        epoch = 2 if phase == "reopen" else 1
        closed = 2 if epoch == 2 else 0
        self.snapshot = dict(epoch=epoch, operator=closed, star=0, locked=phase == "locked",
                             operatorMode="full", starMode="full")
        raw = compact(dict(epoch=epoch, operator=closed, star=0, locked=phase == "locked",
                           operator_mode="full", star_mode="full"))
        for directory in self.dirs:
            (directory / "share-content-epoch").write_bytes(raw)
            (directory / "share-content.sha256").write_text(digest(raw))

    def request(self, port, side, route, step):
        method, path, *spec = self.routes[route]
        values = {**self.values[side], **step}
        actor = step.get("as", spec[0] if spec else "parity")
        headers = {}
        if actor != "public":
            token = values["matchSecret"] if actor == "match" else self.auth.tokens[side][actor]["token"]
            headers["Authorization"] = "Bearer " + token
        if "match" in step:
            headers["If-Match"] = values[step["match"]]
        body = step.get("body", spec[1] if len(spec) > 1 else None)
        if body is not None:
            body = compact({k: substitute(v, values) if isinstance(v, str) else v for k, v in body.items()})
            headers["Content-Type"] = "application/json"
        args = port, method, substitute(path, values), headers, body
        if not step.get("pause") and not step.get("exclusive"):
            return send(*args)
        with (self.dirs[side] / "share-content.lock").open("r+b") as lock:
            if step.get("exclusive"):
                if not exclusive(lock):
                    raise RuntimeError("undrained before exclusive lock")
                return send(*args)

            def held():
                if not wait_lock(lock, False):
                    self.lock_errors.append("missing read lease")
            response = send(*args, pause=held)
            if not wait_lock(lock, True):
                self.lock_errors.append("lease did not drain")
            else:
                self.locks.append(route + "-" + ("kt" if side == 0 else "rs"))
            return response

    def flow(self, state, data, route, values, ids, signed, delta):
        flows = state["share_revocations"]
        if not flows["rows"]:
            return
        if not any(i["key"] == [["expires", 1]] and i.get("expireAfterSeconds") == 0 for i in flows["indexes"]):
            delta.append("revocation TTL")
        flow, = plain(flows["rows"])
        session = self.auth.tokens[0]["aged"]
        issued = session["issued"]
        binding = reference(*INSTANCE, "parity", session["id"], issued, instant(issued),
                            "2025-01-01T00:00:00Z", self.auth.fixture["hash"])
        if flow["binding"] != binding or flow["expires"] != instant(issued + ACCESS):
            delta.append("receipt binding/expiry")
        if route == "verify" and data:
            if flow["status"] != "verified" or not re.fullmatch(REF, flow["_id"]):
                delta.append("verified flow")
            ids[flow["_id"]] = "flow"
            accounts = [r for r in plain(state["sub_accounts"]["rows"]) if r["userId"] == "parity"]
            accounts.sort(key=lambda r: millis(r["createdAt"]))
            targets = []
            for n, (row, choice) in enumerate(zip(accounts, data, strict=True)):
                selection = choice["selection"]
                if not re.fullmatch(REF, selection) or row["name"] != choice["name"] or row["game"] != choice["game"]:
                    delta.append("choice")
                if row["accountId"] == "shared":
                    values["selection"], values["selected"] = selection, n
                identity = reference(row["_id"], row["accountId"], row["createdAt"], row["game"], row["name"])
                targets.append(dict(entity=row["_id"], hash=reference(selection), identity=identity))
                ids[selection], ids[reference(selection)], ids[identity] = f"s{n}", f"h{n}", f"i{n}"
            if flow["choices"] != targets:
                delta.append("choice hashes")
        if route == "prepare" and data:
            if "confirmation" in values:
                values["priorConfirmation"] = values["confirmation"]
            values.update(confirmation='"' + data["confirmation"] + '"', request=data["request"])
            for field in ("confirmation", "request"):
                raw = data[field]
                if not re.fullmatch(REF, raw) or flow[field] != reference(raw) or raw in ids:
                    delta.append("receipt " + field)
                ids[raw], ids[reference(raw)] = field, field + "-hash"
            row = next(r for r in plain(state["sub_accounts"]["rows"]) if r["_id"] == "shared-parity")
            if (flow["status"] != "ready" or flow["selected"] != flow["choices"][values["selected"]]
                    or flow["version"] != signed(row, "emergency", row["name"], row["createdAt"])
                    or data["valid_seconds"] != 119):
                delta.append("emergency version/target")
            ids[flow["version"]] = "emergency"
        if route == "confirm" and data:
            if (flow["status"] != "completed" or flow["choices"] or "version" in flow
                    or "completedAt" not in flow or data != {"status": "completed"}):
                delta.append("completion")
        for name, offset in [("verifiedUntil", 300000), ("deadline", 120000)]:
            if name in flow:
                stamp = millis(flow[name])
                if not self.start <= stamp - offset <= time.time_ns() // 1000000:
                    delta.append("deadline " + name)
                ids[str(stamp)] = name

    def capture(self, i, step, state, data, delta):
        route = step["route"]
        values, ids = self.values[i], self.ids[i]
        rows = plain(state["sub_accounts"]["rows"])
        shared = next(r for r in rows if r["_id"] == "shared-parity")

        def signed(row, *args):
            return version(self.auth.key, self.release, None if self.snapshot["locked"] else self.snapshot, row, *args)

        def save(key, value, pattern):
            if not re.fullmatch(pattern, value) or value in ids:
                delta.append("invalid " + key)
            ids[value] = key + "-" + step["case"]
            values[key] = value

        if route == "create" and data:
            save("account", data["id"], r"acc_[0-9a-f]{32}")
            row = next(r for r in rows if r["accountId"] == data["id"])
            save("entity", row["_id"], "[0-9a-f]{24}")
            if row["createdAt"] != row["updatedAt"] or millis(row["createdAt"]) != millis(data["created_at"]):
                delta.append("creation dates")
        if route in ("switch", "patch") and data:
            row = next(r for r in rows if r["accountId"] == data["id"])
            if millis(row["updatedAt"]) != millis(data["updated_at"]) or row["game"] != data["game"]:
                delta.append("account post-image")
            if route == "switch" and (row["gameChangedAt"] != row["updatedAt"] or
                    row.get("dailyZhuyuPreference") != (None if step["case"] == "change" else "zhuyu")):
                delta.append("game/preference")
        if route == "check" and data:
            row = next(r for r in rows if r["accountId"] == step.get("account", values["account"]) and r["userId"] == "parity")
            if (data["version"] != signed(row, "game", row["name"], row["name"], step["body"]["game"])
                    or data["revocation_version"] != (signed(row) if row.get("shareToken") else None)):
                delta.append("game signature")
            values["gameVersion"] = data["version"]
            ids[data["version"]] = "gameVersion"
            if data["revocation_version"]:
                values["version"] = data["revocation_version"]
                ids[values["version"]] = "version"
        if route == "connect" and data:
            if step["case"] != "reuse":
                save("connection", data["connection_id"], UUID)
                save("matchSecret", data["token"], "ymatch_[a-f0-9]{32}")
            row, = state["operator_match_connection"]["rows"]
            if (data != dict(connection_id=values["connection"], token=values["matchSecret"])
                    or row["token"] != data["token"] or row["publicId"] != data["connection_id"]):
                delta.append("match connection")
        if route in ("issue", "authorize") and data:
            row, = state["open_api_token"]["rows"]
            if route == "issue":
                save("tokenId", data["token_id"], UUID)
                save("secret", data["token"], "[a-f0-9]{32}")
                if (row["token"] != "sha256:" + digest(data["token"].encode())
                        or len(base64.b64decode(row["encryptedSecret"], validate=True)) != 60):
                    delta.append("token storage")
                ids[row["token"]], ids[row["encryptedSecret"]] = "digest", "ciphertext"
            else:
                values["previousTokenVersion"] = values["tokenVersion"]
                if data["token_hint"] != values["secret"][-4:]:
                    delta.append("token hint")
                ids[data["token_hint"]] = "hint"
            save("tokenVersion", data["version"], '"sha256:[a-f0-9]{64}"')
            if row["_id"] != values["tokenId"] or row["authorizationVersion"] != {"$numberLong": str(data["authorization_version"])}:
                delta.append("authorization version")
        if route in ("settings", "scope", "view", "tags", "rotate", "revoke") and data:
            if data["version"] != signed(shared):
                delta.append("settings signature")
            if "version" in values:
                values["previousVersion"] = values["version"]
            values["version"] = data["version"]
            ids[data["version"]] = "version"
            code = shared.get("shareToken")
            if code and code != values.get("share"):
                if "share" in values:
                    values["old"] = values["share"]
                save("share", code, UUID)
                ids[digest(code.encode())] = "digest-" + step["case"]
            if data["share_code"] != (code if data["active"] else None) or data["revision"] != shared.get("shareRevision", 0):
                delta.append("share code/revision")
        if route == "preview" and data:
            values["preview"] = data["preview"]
            ids[data["preview"]] = "preview"
            projection = digest(compact([[t["name"], t["operator_ids"]] for t in TAGS]))
            values["projection"] = projection
            if data["tags"] != TAGS or data["preview"] != signed(shared, "content", data["after"], 7, projection):
                delta.append("preview digest")
        if route == "tags" and data:
            if shared.get("shareContent") != dict(codeDigest=digest(values["share"].encode()), scopes=data["scopes"],
                    epoch=1, revision=data["revision"], organizationRevision=7, projectionDigest=values["projection"]):
                delta.append("tag approval")
        self.flow(state, data, route, values, ids, signed, delta)

    def storage(self, i, step, before, state, delta):
        changes = step.get("change", "").split()
        deleting = step["route"] == "delete"
        for name, table in state.items():
            old, new = before[name]["rows"], table["rows"]
            if deleting and name not in EXTRA:
                target = "parity-" + step["account"]
                removed = [r for r in old if r["_id"] == target]
                commit = step["case"] == "commit"
                keep = [r for r in old if not commit or r["_id"] != target]
                if (len(removed) != int(step["case"] != "repeat") or keep != new
                        or not any(r["_id"] == "second-" + step["account"] for r in old)):
                    delta.append("ownership/rollback " + name)
                self.counts.setdefault(name, []).append(f"{len(old)}→{len(new)}")
            elif name == "retired_share_codes":
                previous = {r["_id"]: r.get("shareToken") for r in plain(before["sub_accounts"]["rows"])}
                current = {r["_id"]: r.get("shareToken") for r in plain(state["sub_accounts"]["rows"])}
                retired = [digest(code.encode()) for key, code in previous.items() if code and current.get(key) != code]
                if (new[:len(old)] != old or [r["_id"] for r in new[len(old):]] != retired
                        or bool(retired) != ("cascade" in changes or name in changes)):
                    delta.append("retired digest")
            elif (old != new) != (name in changes):
                delta.append("unexpected change " + name)
            if not deleting:
                others = lambda rows: [r for r in rows if r.get("userId") == "second"]
                if others(old) != others(new):
                    delta.append("foreign mutation " + name)
        if deleting and len(self.counts) != 52:
            delta.append("cascade size")
        return normalize(state, self.ids[i], self.start)

    def reads_for(self, step):
        for item in step["read"].split():
            target, _, status = item.partition(":")
            route, _, actor = target.partition("@")
            params = {k: step[k] for k in ("account",) if k in step}
            if actor:
                params["as"] = actor
            yield route, params, int(status or 200)

    def local_read(self, port, i, route, params, write, data):
        # Some read paths need identifiers returned by the immediately preceding write.
        args = params.copy()
        if data and isinstance(data, dict):
            if write == "create":
                args.update(account=data["id"])
            if write == "issue":
                args.update(tokenId=data["token_id"])
            if write == "connect":
                args.update(connection=data["connection_id"], matchSecret=data["token"])
            if write == "prepare":
                args.update(request=data["request"])
            if data.get("share_code"):
                args.update(share=data["share_code"], old=self.values[i].get("share"))
        return self.request(port, i, route, args)

    def check_read(self, i, step, route, data, delta):
        if route == "secret" and data != {"token": self.values[i]["secret"]}:
            delta.append("decryption")
        if route == "box" and data is not None:
            if data.get("tags") != (TAGS if step["case"] == "approve" else []):
                delta.append("public tags")
        if route == "receipt" and data is not None:
            status = "completed" if step["case"] in ("submit", "replay") else "not_submitted"
            if data != {"status": status}:
                delta.append("receipt status")

    def replay(self, ports, caches, mongo):
        login = {"routes": self.routes, "steps": [
            dict(route="login", case=user, user=user, pair=user) for user in self.suite["users"]]}
        yield from self.auth.replay(login, ports, caches, None)
        self.raw = self.auth.raw
        before = mongo("account")
        for step in self.suite["steps"]:
            route, case = step["route"], step["case"]
            label = route + "-" + case
            if "fixture" in step:
                before = mongo(step["fixture"])
            if "state" in step:
                self.publish(step["state"])
            for cache in caches:
                cache.events.clear()
            self.lock_errors = []
            if step.get("race"):
                replies, conflicts = zip(*(self.race(p, i, route, step) for i, p in enumerate(ports)))
                delta = compare(*conflicts, [])
                self.raw += not delta
                for response in conflicts:
                    expected(response, {"http": 409}, delta)
                yield route, "T3", case + "-conflict", delta
            else:
                replies = [self.request(p, i, route, step) for i, p in enumerate(ports)]
            delta = self.lock_errors
            if trace(caches[0].events) != trace(caches[1].events):
                delta.append("Redis order")
            self.raw += not compare(*replies, [])
            status = step.get("http", 200)
            rejected = match_rejection(route, step, step.get("as"), replies)
            data = [expected(reply, {"code": 500} if rejected and i == 0 else
                             {"http": status[i] if isinstance(status, list) else status}, delta)
                    for i, reply in enumerate(replies)]
            # Capture the writer's read before the exchange (including failures).
            reads = list(self.reads_for(step))
            local = [[self.local_read(p, i, r, params, route, data[i]) for i, p in enumerate(ports)]
                     for r, params, _ in reads]
            states = mongo("swapCascade" if route == "delete" else "swapAccounts")
            self.checkpoints += 1
            snapshots, normalized = [], []
            for i, (http, headers, raw) in enumerate(replies):
                self.capture(i, step, states[i], data[i], delta)
                snapshots.append(self.storage(i, step, before[i], states[i], delta))
                body = compact(normalize(json.loads(raw), self.ids[i], self.start)) if raw else raw
                normalized.append((http, headers, body))
            for name in snapshots[0]:
                difference = first_diff(*(s[name] for s in snapshots))
                if difference:
                    delta.append(f"BSON {name}" + difference[1:])
            delta.extend([Confirmed("b D76 HTTP 200/404")] if rejected else differences(route, case, normalized))
            print(label, delta or "OK", flush=True)
            yield route, "B2/T3/S3", case, list(dict.fromkeys(delta))
            before = states[::-1]
            self.values.reverse()
            self.ids.reverse()
            for (r, params, http), original in zip(reads, local, strict=True):
                cross = [self.request(p, i, r, params) for i, p in enumerate(ports)]
                self.reads += 1
                for i, pair in enumerate(((original[0], cross[1]), (cross[0], original[1]))):
                    delta = differences(r, case, pair)
                    self.raw += not delta
                    status = 503 if case == "ambiguous" and not params.get("as") and i == 1 else http
                    rejected = match_rejection(r, step, params.get("as"), pair)
                    if rejected:
                        delta = [Confirmed(f"b D76 HTTP 200/{pair[1][0]}")]
                    data = expected(pair[i], {"code": 500} if rejected and i == 0 else {"http": status}, delta)
                    if http == 200:
                        self.check_read(1-i, step, r, data, delta)
                    self.passed[i] += not delta
                    name = label + ("-" + params["as"] if "as" in params else "")
                    if delta:
                        print(name, r, i, delta, flush=True)
                    yield r, ["Kotlin→Rust", "Rust→Kotlin"][i], name, delta

    def summary(self, rows):
        return [f"登录 {len(self.suite['users'])}，核签 {self.auth.pairs} 对令牌，检查点 {self.checkpoints}。"
                f"原始 HTTP 一致 {self.raw}/{len(rows)}，Kotlin 写 Rust 读 {self.passed[0]}/{self.reads}，"
                f"Rust 写 Kotlin 读 {self.passed[1]}/{self.reads}。",
                "排空检查 " + "、".join(self.locks),
                "删除集合（回滚、提交、重复，分别为 Kotlin 和 Rust）\n\n" +
                "\n".join(f"- {name} {' / '.join(values)}" for name, values in self.counts.items()),
                *[f"`{r}` " + "、".join(s["case"] for s in self.suite["steps"] if s["route"] == r)
                  for r in self.routes if any(s["route"] == r for s in self.suite["steps"])]]
