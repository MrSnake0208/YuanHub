"""Admin image writes after the suite's last cross-read. Only synthetic rows leave Mongo."""
import hashlib
import time

from auth import compact, millis
from ledger import result, response_label
from media import multipart
from replay import compare, first_diff, send

HOST = "patchwiki.biligame.com"
BASE = "https://" + HOST + "/parity/fixture-"
WINDOW = dict(x=-0.25, y=0, w=1.5, h=1)
PORTRAIT = dict(WINDOW, feather=0.18, left=0, right=0, clipTop=0.125, clipBottom=0)
AVATAR = dict(WINDOW, mask="192x192", custom=True)


def replay_images(suite, ports, mongo, operator):
    kind = "operator" if operator else "item"
    admin = "/v1/admin/" + kind + "-catalog"
    public = "/v1/operator/catalog" if operator else "/v1/inventory/catalog"
    entry = dict(id="char_parity_image", name="合成", rarity=4, special_oddity_name="测试",
                 prof=["测试"], games=["如鸢"]) if operator else dict(id="parity_image", name="合成", category="测试")
    links = dict(xinzhiLink=BASE+"paper.png", portraitLink=BASE+"portrait.png",
                 avatarLink=BASE+"face.png") if operator else dict(icon_link=BASE+"icon.png")
    fields = dict(links)
    if operator:
        fields.update(portraitCrop=dict(WINDOW, clipTop=0.125), avatarCrop=AVATAR)
    bad = "invalid_image_link" if operator else "invalid_item_catalog_entry"
    key = "portraitLink" if operator else "icon_link"
    steps = [("hosts", "GET", admin+"/image-hosts", {}, None)] if not operator else []
    steps += [("scheme", "POST", admin, {key:BASE.replace("https:", "http:")+"bad.png"}, bad),
              ("userinfo", "POST", admin, {key:"https://u@"+HOST+"/parity/bad.png"}, bad),
              ("suffix", "POST", admin, {key:"https://"+HOST+".example.com/parity/bad.png"}, bad)]
    if operator:
        for case, crop, values in [("width","portraitCrop",dict(w=0)), ("feather","portraitCrop",dict(feather=0.51)),
                                   ("padding","portraitCrop",dict(left=0.25,right=0.75)),
                                   ("clip","portraitCrop",dict(clipBottom=1)), ("mask","avatarCrop",dict(mask="other"))]:
            steps.append((case,"POST",admin,{crop:dict(WINDOW, **values)},"invalid_image_crop"))
    steps.append(("create","POST",admin,{**fields, key:"  "+links[key]+" "},None))
    for case, patch in [("created", None), ("preserve", {}), ("clear", dict.fromkeys(links, "  "))]:
        if patch is not None:
            steps.append((case,"PUT",admin+"/"+entry["id"],patch,None))
        steps += [(case+"-list","GET",admin,{},None), (case+"-public","GET",public,{},None)]
    updated, tags = [None,None], [None,None]
    start = time.time_ns() // 1000000
    for case, method, path, patch, error in steps:
        replies, normalized, delta = [], [], []
        for i, port in enumerate(ports):
            headers = {"Authorization":"Bearer "+suite.auth.tokens[i]["parity"]["token"]}
            body = None
            if path == public:
                headers = {"If-None-Match":tags[i]} if tags[i] else {}
            elif method != "GET":
                payload = dict(entry, **patch)
                if updated[i] and not operator:
                    payload["updated_at"] = updated[i]
                body = compact(payload)
                headers["Content-Type"] = "application/json"
                if not operator:
                    body = multipart([("item", "fixture.json", "application/json", body)])
                    headers["Content-Type"] = "multipart/form-data; boundary=parity"
            reply = send(port, method, path, headers, body)
            replies.append(reply)
            obj = result(reply)
            data = obj.get("data")
            if error:
                if reply[0] != 422 or obj.get("error",{}).get("code") != error:
                    delta.append("拒绝 " + response_label(reply))
            elif reply[0] != 200 or obj.get("status_code") != 200:
                delta.append("成功 " + response_label(reply))
            elif case == "hosts":
                if data != [HOST]:
                    delta.append("hosts")
            else:
                if path == public:
                    tags[i] = reply[1]["etag"]
                    if tags[i] != 'W/"0' + hashlib.md5(reply[2], usedforsecurity=False).hexdigest() + '"':
                        delta.append("ETag")
                    data = data["operators" if operator else "entities"]
                elif method == "GET" and not operator:
                    data = data["items"]
                if isinstance(data, list):
                    data = next((x for x in data if x["id"] == entry["id"]), {})
                if data.get("id") != entry["id"] or any(
                        data.get(k) != (None if case.startswith("clear") else v) for k,v in links.items()):
                    delta.append("links")
                if operator and (data.get("portraitCrop") != PORTRAIT or data.get("avatarCrop") != AVATAR):
                    delta.append("crop")
                if path != public and not operator:
                    if data.get("updated_by") != "parity":
                        delta.append("actor")
                    updated[i] = data.get("updated_at")
                for row in (data, obj["data"]):
                    if isinstance(row, dict):
                        for field in ("updated_at", "created_at", "catalog_version"):
                            value = row.get(field)
                            if value and value != "now" and start <= millis(value) <= time.time_ns() // 1000000:
                                row[field] = "now"
            normalized.append((reply[0], {k:v for k,v in reply[1].items() if k != "etag" or path != public}, compact(obj)))
        suite.raw += replies[0] == replies[1]
        delta.extend(compare(*normalized, []))
        if not error and method != "GET":
            states = mongo("operatorImages" if operator else "itemImages")
            expected = {"_class":"com.lhs.share.hub.repository.entity." +
                        ("OperatorCatalogEntity" if operator else "EntityCatalogEntity")}
            if operator:
                expected.update(links, portraitCrop=PORTRAIT, avatarCrop=AVATAR)
            else:
                expected.update(iconLink=links["icon_link"], updatedBy="parity")
            if case == "clear":
                expected.update({k:"" for k in expected if k.endswith("Link")})
            for state in states:
                diff = first_diff(expected, state)
                if diff:
                    delta.append("BSON " + diff)
        if delta:
            print(kind, case, [response_label(r) for r in replies], delta, flush=True)
        yield method+" "+(admin+"/{id}" if method == "PUT" else path), "T4", case, list(dict.fromkeys(delta))
