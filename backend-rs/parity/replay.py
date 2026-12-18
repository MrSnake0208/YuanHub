import decimal
import hashlib
from datetime import datetime
from http.client import HTTPConnection
import json
import time
from urllib.parse import quote

from isolation import HOST, ICON

HEADERS = """content-type content-encoding content-range accept-ranges etag last-modified
cache-control pragma expires vary allow location www-authenticate retry-after
access-control-allow-origin access-control-allow-credentials access-control-allow-methods
access-control-allow-headers access-control-max-age x-content-type-options x-frame-options
x-xss-protection x-robots-tag content-security-policy referrer-policy content-disposition""".split()
SETS = {"vary", "allow", "cache-control", "access-control-allow-methods", "access-control-allow-headers"}


class Confirmed(str):
    """Only an exact, independently checked difference may be non-blocking."""


def send(port, method, path, headers, body=None, pause=None, *, chunked=False):
    if pause and body is None:
        # A bodyless POST may execute as soon as the headers end. Hold the final LF.
        class PausedHeaders(HTTPConnection):
            def send(self, data):
                if not data.endswith(b"\r\n\r\n"):
                    raise RuntimeError("expected a single header block")
                super().send(data[:-1])
                pause()
                super().send(data[-1:])
        conn = PausedHeaders(HOST, port, timeout=20)
    else:
        conn = HTTPConnection(HOST, port, timeout=20)
    try:
        conn.putrequest(method, quote(path, safe="/?&=%:,+"))
        for name, value in headers.items():
            for part in value if isinstance(value, list) else [value]:
                conn.putheader(name, part)
        if chunked:
            if body is None or pause:
                raise ValueError("chunked requires an uninterrupted body")
            conn.putheader("Transfer-Encoding", "chunked")
            # Keep the first non-ASCII code point split across two wire chunks.
            cut = next((i+1 for i,b in enumerate(body) if b >= 128), 1)
            chunks = [body[:cut], *(body[i:i+16384] for i in range(cut,len(body),16384))]
            conn.endheaders(chunks, encode_chunked=True)
        elif body is not None:
            conn.putheader("Content-Length", str(len(body)))
        if pause and body is not None:
            conn.endheaders(body[:-1])
            pause()
            conn.send(body[-1:])
        elif not chunked:
            conn.endheaders(body)
        response = conn.getresponse()
        data = response.read()
        fields = {}
        for name in HEADERS:
            value = response.getheader(name, "")
            if name in SETS:
                value = sorted({part.strip().lower() for part in value.split(",") if part.strip()})
            elif name == "content-type":
                value = value.replace("; ", ";").lower()
            elif name == "location":
                value = value.removeprefix(f"http://{HOST}:{port}")
            fields[name] = value
        if response.getheader("Accept-Ranges") or response.status == 206:
            fields["content-length"] = response.getheader("Content-Length", "")
        return response.status, fields, data
    finally:
        conn.close()


def variants(route, share, key):
    path = route["path"].replace("$share", share)
    query = route.get("query", "")
    url = path + ("?" + query if query else "")
    method = route.get("method", "POST" if "body" in route else "GET")
    body = None
    headers = dict(route.get("headers", {}))
    if "body" in route:
        headers["Content-Type"] = "application/json"
        body = json.dumps(route["body"]).replace("$share", share).encode()
    if route.get("key"):
        headers["Authorization"] = "Bearer " + key
    parent = path.rsplit("/", 1)[0] or "/"
    missing = parent if route.get("param") else path
    suffix = ".png" if route.get("file") else ""
    absent = (parent.rstrip("/") if route.get("param") else path.rstrip("/")) + "/absent" + suffix
    if "$share" in route["path"]:
        absent = parent + "/00000000-0000-4000-8000-000000000000"
    if "absent" in route:
        absent = path + "?" + route["absent"]
    invalid = path + "?" + route.get("invalid", "invalid=%20")
    if route.get("param"):
        invalid = parent.rstrip("/") + "/%20" + suffix
    duplicate = query or "q=one"
    yield "base", method, url, headers, body
    if route.get("write"):
        return
    if missing == url and not body:
        missing += "?"
    yield "missing", method, missing, headers, b"{}" if body else None
    invalid_body = json.dumps({k: [] for k in route["body"]}).encode() if body else None
    yield "invalid", method, path if body else invalid, headers, invalid_body
    if body:
        absent = path
        body_missing = body.replace(share.encode(), b"00000000-0000-4000-8000-000000000000").replace(b"sample", b"absent")
    else:
        body_missing = None
    yield "missing-resource", method, absent, headers, body_missing
    yield "duplicate", method, path + "?" + duplicate + "&" + duplicate.split("=")[0] + "=x", headers, body
    yield "accept", method, url, dict(headers, Accept="application/xml"), body
    yield "slash", method, path + "/" + url[len(path):], headers, body
    yield "head", "HEAD", url, headers, None
    yield "options", "OPTIONS", path, {}, None
    yield "cors", "OPTIONS", path, {"Origin": "https://example.com",
        "Access-Control-Request-Method": method, "Access-Control-Request-Headers": "Content-Type"}, None
    if route.get("key"):
        yield "no-key", method, url, {}, None
    if route.get("file"):
        for label, value in [("range", "0-7"), ("suffix", "-4"), ("invalid-range", "999999-"), ("multi-range", "0-1,4-5")]:
            yield label, method, path, {"Range": "bytes=" + value}, None
        yield "modified", method, path, {"If-Modified-Since": "Wed, 01 Jan 2025 00:00:00 GMT"}, None
    if route.get("etag"):
        yield "etag", method, url, headers.copy(), None
        yield "duplicate-header", method, url, headers.copy(), None


def first_diff(a, b, path="$"):
    if type(a) is not type(b):
        return path
    if isinstance(a, dict):
        for k in dict.fromkeys([*a, *b]):
            name = k if k.isidentifier() and k.isascii() and len(k) <= 35 else "*"
            location = path + "." + name
            if k not in a or k not in b:
                return location
            delta = first_diff(a[k], b[k], location)
            if delta:
                return delta
    elif isinstance(a, list):
        if len(a) != len(b):
            return path + ".length"
        for i, (left, right) in enumerate(zip(a, b)):
            delta = first_diff(left, right, path + f"[{i}]")
            if delta:
                return delta
    elif a != b:
        return path


def omit(value, parts):
    if parts[0] == "*" and isinstance(value, list):
        for item in value:
            omit(item, parts[1:])
    elif isinstance(value, dict):
        if len(parts) == 1:
            value.pop(parts[0], None)
        elif parts[0] in value:
            omit(value[parts[0]], parts[1:])


def compare(left, right, ignore):
    (ls, lh, lb), (rs, rh, rb) = left, right
    differences = []
    if ls != rs:
        differences.append(f"HTTP {ls}/{rs}")
    for name in dict.fromkeys([*lh, *rh]):
        if lh.get(name) != rh.get(name):
            differences.append(name)
    if lb != rb:
        differences.append("bytes")
        try:
            values = [json.loads(b, parse_float=decimal.Decimal, parse_int=decimal.Decimal) for b in (lb, rb)]
        except (ValueError, UnicodeError):
            differences.append("non-JSON")
        else:
            for root in values:
                for pointer in ignore:
                    omit(root, pointer.removeprefix("/").split("/"))
            delta = first_diff(*values)
            if delta:
                differences.append("JSON " + delta)
    return differences


def public_difference(route, label, pair, delta):
    """Match the public samples from round 29, including the entire reported delta."""
    (ks, kh, kb), (rs, rh, rb) = pair
    codes = ks, rs
    if (route == "inventory" and label == "head" and codes == (500, 200)
            and not kb and not rb and kh == rh and delta == ["HTTP 500/200"]):
        return "D85"
    missing_config = dict(status_code=404, message="请求资源 v3/api-docs/swagger-config 不存在")
    if route in ("avatar", "portraits", "xinzhi", "media"):
        if label == "invalid-range" and delta == ["HTTP 500/416"] and rh["content-range"] == f"bytes */{len(ICON)}":
            return "D71"
        if (label == "multi-range" and rb == ICON and kh["content-type"].startswith("multipart/byteranges")
                and delta == ["HTTP 206/200", "content-type", "content-length", "bytes", "non-JSON"]):
            return "D72"
    if label == "options" and codes == (200, 200):
        if route == "error" and delta == ["allow"]:
            return "D73"
        if delta == ["content-type", "vary", "allow", "bytes", "non-JSON"]:
            if route == "user" and not rb and json.loads(kb) == dict(status_code=500, message="服务暂时不可用，请稍后再试"):
                return "D73"
            if route == "swagger-config" and not kb and json.loads(rb) == missing_config:
                return "D73"
    if route in ("api", "swagger-config") and label in ("base", "missing", "invalid", "duplicate"):
        field = "$.info.license" if route == "api" else "$.configUrl"
        if codes == (200, 200) and delta == ["bytes", "JSON " + field]:
            kt, rust = json.loads(kb), json.loads(rb)
            if route == "swagger-config" and kt.get("configUrl") == "/v3/api-docs/swagger-config" and rust == missing_config:
                return "D74"
            if (route == "api" and set(rust["paths"]) == {"/", "/ready", "/version", "/version/clients", "/v1/public/config"}
                    and all(kt["info"][key] == rust["info"][key] for key in ("title", "description", "version"))):
                return "D74"
    if (route == "swagger-config" and label == "accept"
            and delta == ["HTTP 406/200", "content-type", "vary", "bytes", "non-JSON"]
            and not kb and json.loads(rb) == missing_config):
        return "D74"
    if route == "swagger-index":
        headers = ["accept-ranges", "last-modified", "content-length"]
        if (label in ("base", "missing", "invalid", "duplicate", "accept", "head")
                and codes == (200, 200) and delta == headers):
            return "D74"
        if label in ("missing-resource", "slash"):
            expected = ["HTTP 200/404", "content-type"] + (headers if label == "slash" else ["vary"])
            if delta == expected + ["bytes", "non-JSON"]:
                return "D74"
    if (route == "open-operator" and label in ("etag", "duplicate-header") and codes == (304, 304)
            and delta == ["etag"] and rh["etag"] and kh["etag"] == f'{rh["etag"]}, {rh["etag"]}'):
        return "D75"


def replay(suite, ports, share, key, after_write):
    groups = {variant: group for group, variants in suite["scenarios"].items() for variant in variants}
    for route in suite["routes"]:
        tags = []
        for label, method, path, headers, body in variants(route, share, key):
            started = time.time()
            responses = []
            for side, port in enumerate(ports):
                if label in ("etag", "duplicate-header"):
                    tag = tags[1 - side if route.get("cross_etag") else 0]
                    if not tag:
                        raise RuntimeError("catalog ETag missing")
                    headers["If-None-Match"] = tag if label == "etag" else ['"absent"', tag]
                responses.append(send(port, method, path, headers, body))
            left, right = responses
            if label == "base":
                tags = [response[1]["etag"] for response in responses]
                def status(response):
                    http, fields, data = response
                    if data and fields["content-type"].startswith("application/json"):
                        value = json.loads(data)
                        if isinstance(value, dict) and isinstance(value.get("status_code"), int):
                            return f"{http}/{value['status_code']}"
                    return str(http)
                print(route["id"], status(left), status(right), flush=True)
            delta = compare(left, right, route.get("ignore", suite["ignore"]))
            if route.get("cross_etag"):
                if label == "base" and any(code != 200 or not data or
                                           fields["etag"] != f'W/"0{hashlib.md5(data, usedforsecurity=False).hexdigest()}"'
                                           for code, fields, data in responses):
                    delta.append("catalog GET")
                if label == "head" and (right[0] != 200 or left[2] or right[2]):
                    delta.append("expected HEAD 200 empty")
                if label in ("etag", "duplicate-header") and any(code != 304 or data for code, _, data in responses):
                    delta.append("expected 304 empty")
            if route.get("write"):
                delta.extend(after_write())
            if route["id"] == "beta" and label in ("base", "missing", "invalid", "duplicate") and delta == ["bytes"]:
                # compare() already checked the entire JSON except /data/server_now.
                times = [json.loads(r[2])["data"]["server_now"] for r in responses]
                if all(started - .001 <= datetime.fromisoformat(t.replace("Z", "+00:00")).timestamp() <= time.time()
                       for t in times):
                    delta = []
            if delta and (known := public_difference(route["id"], label, responses, delta)):
                delta = [Confirmed(f"b {known} " + ", ".join(delta))]
            yield route["id"], groups[label], label, delta


def receipt_difference_80(step, route, first, second, receipts):
    """Only the three same-request races with a single owned, committed receipt."""
    targets = {
        "reset": ("/v1/operator/resets/execute",
                  dict(account="sample", case="execute", key="refund", change="current corrections stock reset fence"),
                  [dict(code="reset_state_conflict", message="数据已变化，请重新预览",
                        record_id=None, entry_id=None, operator_id=None, field_path=None)]),
        "sync": ("/open-api/star/inventory-sync",
                 dict(account="sync", case="first", stages=[0], change="fence stars slots points sync"),
                 [dict(code="star_state_revision_conflict", message="背包或账号已变化，请重新读取后再同步")]),
        "consume": ("/v1/star-state/completions",
                    dict(account="bottles", case="debit", balance=1, change="stock stars fence receipt"),
                    # StarCompletionService re-reads star and stock revisions in order after rollback.
                    [dict(code="star_state_revision_conflict", message="Star revision changed"),
                     dict(code="inventory_state_stale", message="Inventory revision changed"),
                     dict(code="star_completion_concurrent_change",
                          message="Concurrent account, loadout, or inventory mutation; reload and confirm again")]),
    }
    key = step["route"]
    if key not in targets or len(receipts) != 1:
        return False
    path, fields, errors = targets[key]
    kt, rs = second
    if (route != ["POST", path] or step != dict(route=key, race=200, **fields)
            or (first[0][0], first[1][0], kt[0], rs[0]) != (200, 200, 409, 200)
            or kt[1] != rs[1] or rs != first[1]):
        return False
    try:
        conflict, reply = json.loads(kt[2]), json.loads(rs[2])
    except (ValueError, UnicodeError):
        return False
    if not any(conflict == dict(error=error) for error in errors) or not isinstance(reply, dict):
        return False
    data = reply.get("data")
    if reply.get("status_code") != 200 or not isinstance(data, dict) or data.get("account_id") != step["account"]:
        return False
    receipt = receipts[0]
    if key == "reset":
        return receipt.get("idempotencyKey") == step["key"] and data.get("id") == receipt["_id"]
    if key == "sync":
        return (data.get("status") == "synced"
                and data.get("scan_id") == receipt.get("scanId") == "00000000-0000-4000-8000-000000000011"
                and data.get("recovery_point_id") == receipt.get("recoveryPointId")
                and all(receipt.get(k) == {"$numberLong": str(data.get(k))} for k in ("generation", "revision")))
    return (data.get("operation_id") == receipt.get("operationId") == "debit"
            and data.get("request_identity") == receipt["requestIdentity"])


def recruitment_append_80(step, route, first, second):
    """Only the append race. The caller must still verify persistence and cross-store replay."""
    if (route != ["POST", "/v1/recruitment/import/commit"]
            or step != dict(route="importCommit", case="append", account="backup", use="append",
                            key=2, change="account archive events batches requests", revision=2, race=True)):
        return False
    kt, rs = second
    if ((first[0][0], first[1][0], kt[0], rs[0]) != (200, 200, 409, 200)
            or not first[0][1] == kt[1] == rs[1] or rs != first[1]):
        return False
    try:
        conflict = json.loads(kt[2])
        original = json.loads(rs[2])
        if first_diff(json.loads(first[0][2]), original):
            return False
    except (ValueError, UnicodeError):
        return False
    return (isinstance(original, dict) and original.get("status_code") == 200
            and isinstance(original.get("data"), dict)
            and conflict == dict(error=dict(code="recruitment_revision_conflict",
                                            message="档案已变化，请刷新后重新确认保存")))


def boundary_84(phase, name, checks):
    """Match the entire response sequence, including independent replay checks on each side."""
    ok = "200 (200)"
    internal = "500 (500) internal_error"
    unknown = "503 (503) commit_unknown"
    unavailable = "503 (503) service_unavailable"
    business = "200 (500)"
    choice = "409 (409) choice_changed"
    redeem = "409 (409) redeem_code_conflict"
    calendar = "409 (409) activity_calendar_version_conflict"
    version = "409 (409) version_conflict"
    mail = "changed 409 (409) mailbox_claim_conflict"
    record = "changed 409 (409) record_conflict"
    register = ["changed "+choice, "password "+choice]
    upload = "204 (204)"
    incomplete = "422 (422)"
    # Expected first, optional loser, replay and changed requests. Never waive storage or injection issues.
    lost = {
        "account": (internal, unavailable, ["409 (409) account_name_conflict"]),
        "calendar": (calendar, unavailable, [calendar]),
        "redeem": (redeem, unavailable, [ok]),
        "inventory": (internal, unknown, [ok, record]),
        "mail": (internal, unknown, [ok, mail]),
        "operator": (business, unavailable, [ok, record]),
        "training": (business, unavailable, [ok, "changed 409 (409) batch_in_progress"]),
        "choice": (choice, ok, [ok, "changed "+choice]),
    }
    race = {
        "approve": (business, version, [version]),
        "choice": (choice, ok, [ok, "changed "+choice]),
        "share": ("503 (503) receipt_required", ok, [ok]),
        "redeem": (redeem, ok, [ok]),
        "mail": (internal, ok, [ok, mail]),
    }
    if phase not in ("lost", "race"):
        return False
    prefix = [ok] if phase == "race" else []
    if name == "register":
        errors = ["replay", "second"] if prefix else ["replay"]
        return checks == [(prefix+[business, choice]+register, errors), (prefix+[ok, ok]+register, [])]
    if name == "upload":
        errors = ["changed", "second"] if prefix else ["changed"]
        first = [upload] if prefix else []
        return checks == [(first+[incomplete, upload, "changed "+incomplete], errors),
                          (first+[upload if prefix else incomplete, upload, "changed 409 (409)"], [])]
    case = (race if prefix else lost).get(name)
    if not case:
        return False
    kt, rs, tail = case
    errors = ["CAS or limit" if name == "approve" else "second"] if prefix else []
    return checks == [(prefix+[kt]+tail, errors), (prefix+[rs]+tail, [])]


def upload_84(step, route, second=False):
    """Return the mandated Rust status only for the known single-key upload samples."""
    if len(route)!=2 or route[0]!="POST" or step.get("as") or step.get("digest"):
        return None
    inventory = "/open-api/v2/inventory/upload"
    operator = "/open-api/v2/operator/upload"
    case = (route[1], step["route"], step["case"], step.get("key"), step.get("dto"))
    if second:
        if step.get("race") and case in ((inventory,"inventory","claim","one","first"),
                                         (operator,"operator","claim","one","first")):
            return 204
    elif step.get("http")==422 and case in (
        (inventory,"upload","collision","first","reward"), (operator,"upload","conflict","one","next"),
        (inventory,"inventory","collision","one","reward"), (operator,"operator","collision","one","next")
    ):
        return 409


def upload_difference_84(step, route, pair, second=False):
    expected = upload_84(step,route,second)
    return (expected is not None and (pair[0][0],pair[1][0])==(422,expected)
            and pair[0][1]==pair[1][1] and pair[0][2]==pair[1][2]==b"")
