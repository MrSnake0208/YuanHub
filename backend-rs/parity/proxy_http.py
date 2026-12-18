"""Compare each origin to itself through nginx before comparing Kotlin and Rust."""
from http.client import HTTPConnection, HTTPException
from select import select
import re

from auth import compact
from edges import confirmed
from isolation import HOST, ICON
from ledger import result, status
from media import MEDIA, multipart
from replay import compare, public_difference, send

MIB = 1024 * 1024
UPLOAD = "/v1/media/upload"
MULTIPART = "multipart/form-data; boundary=parity"
LIMIT = compact(dict(status_code=413, message="上传文件超过请求大小限制"))


def media(proxy):
    def get(label, path, headers, expected, body=None):
        direct, via = [[send(port, "GET", path, headers) for port in ports]
                       for ports in (proxy.direct, proxy.ports)]
        delta = compare(*via, [])
        known = public_difference("media", label, via, delta)
        ok = all(r[0] == expected and (body is None or r[2] == body) for r in via) if not known else True
        for a,b in zip(direct,via):
            if label == "multi-range" and a[0] == b[0] == 206:
                # Multipart boundaries are randomly generated for each response.
                def normalized(r):
                    marker = r[1]["content-type"].split("boundary=")[-1]
                    return re.sub(rb"(?m)^--[A-Za-z0-9_-]+", b"--range", r[2]) if marker else None
                ok &= normalized(a) == normalized(b) and all(data in a[2] for data in (ICON[:2],ICON[4:6]))
            else:
                ok &= a == b
        proxy.record("H6",label,ok and (not delta or known is not None),str([r[0] for r in via]),known)
        return via
    path = "/media/sample.png"
    plain = get("static", path, {}, 200, ICON)
    get("range", path, {"Range":"bytes=0-7"}, 206, ICON[:8])
    get("suffix", path, {"Range":"bytes=-4"}, 206, ICON[-4:])
    get("invalid-range", path, {"Range":"bytes=999999-"}, 416)
    get("multi-range", path, {"Range":"bytes=0-1,4-5"}, 206)
    get("modified", path, {"If-Modified-Since":plain[0][1]["last-modified"]}, 304, b"")
    catalog = "/v1/operator/catalog"
    replies = get("weak-tag", catalog, {}, 200)
    tag = replies[0][1]["etag"]
    cached = get("conditional",catalog,{"If-None-Match":tag},304,b"")
    proxy.record("H6","preserved-tag",tag.startswith('W/"') and all(r[1]["etag"]==tag for r in cached))


def check(proxy):
    media(proxy)
    def request(ports, method, path, body, mime, chunked=False):
        replies = []
        for i, port in enumerate(ports):
            headers = {"Content-Type":mime}
            if path != "/user/login":
                headers["Authorization"] = "Bearer " + proxy.token(i, "parity")
            try:
                replies.append(send(port, method, path, headers, body, chunked=chunked))
            except (TimeoutError, ConnectionError, HTTPException) as exc:
                replies.append((0, {}, compact({"error":{"code":type(exc).__name__}})))
        return replies

    def paired(label, method, path, body, mime, expected, decision=None, chunked=False):
        direct, via = [request(ports, method, path, body, mime, chunked)
                       for ports in (proxy.direct,proxy.ports)]
        stable = direct == via
        delta = compare(*via, [])
        observed = [(r[0],status(r)) for r in via]
        ok = stable and not delta and observed == [expected]*2
        known = None
        if decision == "D01":
            known = confirmed("size","ordinary-above",via)
        elif decision and stable and observed == [expected,(413,413)]:
            kt,rs = via
            if kt == baseline and rs[2] == (b"" if decision == "D30" else LIMIT):
                known = decision
        note = f"{len(body)} B，HTTP/业务 {observed}，直连与代理相同 {stable}，双端正文相同 {via[0][2]==via[1][2]}"
        if not ok and not known:
            note += " " + str(delta) + " " + str([compare(a,b,[]) for a,b in zip(direct,via)])
        proxy.record("H3", label, stable and (ok or bool(known)), note, known)
        return via[0]

    for size, method, path, payload, expected, decision in [
        (1,"POST","/v1/admin/operator-growth/resolve",{},(422,422),"D86"),
        (2,"POST","/user/login",dict(email="invalid",password=proxy.auth.password),(200,400),"D01"),
        (16,"POST","/v1/admin/level-catalog/import/preview",{},(422,422),"D30"),
        (32,"PUT","/v1/operator/organization?account_id=absent",{},(404,404),"D43"),
    ]:
        # A streaming JSON reader can respond as soon as it sees the closing brace.
        raw = compact(payload).rjust(size*MIB, b" ")
        label = f"json-{size}MiB"
        baseline = paired(label,method,path,raw,"application/json",expected)
        paired(label+"+1",method,path,b" "+raw,"application/json",expected,decision)
        if size == 2:
            paired(label+"+1-chunked",method,path,b" "+raw,"application/json",expected,decision,True)

    def file(data):
        return ("file","sample.png","image/png",data)
    success = request(proxy.ports, "POST", UPLOAD, multipart([file(ICON)]), MULTIPART)
    ok = True
    for i, reply in enumerate(success):
        data = result(reply).get("data") or {}
        if not (status(reply)==200 and re.fullmatch(MEDIA, data.get("id","")) and data.get("size")==len(ICON)):
            ok = False
            continue
        url = "/media/" + data["id"] + ".png"
        ok &= all(send(p,"GET",url,{})[2]==ICON for p in (proxy.direct[i],proxy.ports[i]))
    proxy.record("X3","upload-read",ok,str([status(r) for r in success]))
    # Invalid signature at the boundary avoids storing large blobs.
    for size, expected in [(10*MIB,(200,400)), (10*MIB+1,(200,413)), (12*MIB,(200,413)), (12*MIB+1,(413,413))]:
        paired(f"file-{size}","POST",UPLOAD,multipart([file(bytes(size))]),MULTIPART,expected)
    parts = [file(bytes(10*MIB))]*4 + [file(b"")]
    parts[-1] = file(bytes(50*MIB - len(multipart(parts))))
    paired("envelope","POST",UPLOAD,multipart(parts),MULTIPART,(200,400))

    # Large requests may be rejected on Content-Length before the body is consumed.
    over = multipart(parts) + b" "
    def declared(port, i):
        conn = HTTPConnection(HOST,port,timeout=8)
        try:
            conn.request("POST", UPLOAD, headers={"Content-Length":str(50*MIB+1),
                         "Content-Type":MULTIPART, "Authorization":"Bearer "+proxy.token(i,"parity")})
            for offset in range(0,len(over),65536):
                if select([conn.sock],[],[],0.1 if not offset else 0)[0]:
                    break
                try:
                    conn.send(over[offset:offset+65536])
                except BrokenPipeError:
                    break
            r = conn.getresponse()
            return r.status, r.getheader("Content-Type",""), r.getheader("X-Parity-Upstream"), r.read()
        except (TimeoutError, ConnectionError, HTTPException):
            return 0, "", None, b""
        finally:
            conn.close()
    direct,via = [[declared(p,i) for i,p in enumerate(ports)] for ports in (proxy.direct,proxy.ports)]
    proxy.record("X3","envelope+1-origin",all(r[0]==413 and r[3]==LIMIT for r in direct),
                 str([r[0] for r in direct])+" JSON")
    proxy.record("X3","envelope+1-nginx",via[0]==via[1] and all(r[0]==413 and r[1]=="text/html"
                 and r[2] is None and b"413" in r[3] for r in via), str([r[0] for r in via])+" HTML")
