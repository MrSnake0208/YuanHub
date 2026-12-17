"""H3/H4. Preserve the response bytes even for rejected requests."""
import json
import secrets
from collections import Counter

from auth import address, compact, trace
from ledger import response_label, status
from replay import Confirmed, compare, send


def confirmed(group, case, pair):
    (ls, lh, lb), (rs, rh, rb) = pair
    invalid = compact(dict(status_code=400, message="参数校验错误: 邮箱格式错误"))
    failure = compact(dict(status_code=500, message="服务暂时不可用，请稍后再试"))
    if (group,case) in {("size","ordinary-above"),("size","ordinary-chunk-above"),
                        ("depth","128"),("depth","129")}:
        if ls == rs == 200 and lh == rh and lb == invalid and rb == failure:
            return "D01"
    if (group,case) == ("float","fraction"):
        missing = compact(dict(error=dict(code="registration_precondition_missing",message="请核对本次说明和选择。")))
        if (ls,rs) == (422,200) and lh == rh and lb == missing and rb == failure:
            return "D01"
    if (group,case) == ("alias","both"):
        def error(text, path):
            return compact(dict(error=dict(code="schema_validation_failed",message=text,field_path=path)))
        if (ls == rs == 422 and lh == rh and lb == error("至少需要一条更新条目","sections")
                and rb == error("请求体必须符合草稿 JSON 格式",None)):
            return "D18"


class Edges:
    def __init__(self, auth, env, suite):
        self.suite = suite
        self.credential = env["YUANHUB_CHANGELOG_DRAFT_TOKEN"] = secrets.token_hex(32)
        self.password = auth.password
        auth.fixture["edges"] = True
        self.equal = Counter()
        self.count = Counter()
        self.notes = []

    def body(self, step):
        if "raw" in step:
            return step["raw"].encode()
        data = step.get("body", {"email":"invalid","password":self.password})
        if step.get("valid"):
            data["sections"] = [dict(label="更新", items=[dict(text="甲😀乙")])]
        if step["route"] == "register":
            data = dict(email=address("sample"), user_name=step.get("name","测试账号"), password=self.password)
            if "generation" in step:
                data["confirmation"] = dict(flow="absent",generation=step["generation"],adult=True,
                    request_id="parity-absent-001",accept_terms=True,
                    notice=dict(terms="v1",privacy="v1",receipt="invalid"))
        if "depth" in step:
            tree = None
            for _ in range(step["depth"]-1):
                tree = [tree]
            data["ignored"] = tree
        raw = json.dumps(data,ensure_ascii=True).encode() if step.get("escaped") else compact(data)
        return raw.ljust(step.get("size",0), b" ")

    def replay(self, ports, caches, mongo):
        for step in self.suite["steps"]:
            route, group, case = step["route"], step["group"], step["case"]
            headers = {"Content-Type":"application/json"}
            if route == "release":
                headers["X-Release-Changelog"] = self.credential
            body = self.body(step)
            for cache in caches:
                cache.events.clear()
            pair = [send(p,"POST",self.suite["routes"][route],headers,body,
                         chunked=step.get("chunked",False)) for p in ports]
            delta = compare(*pair, [])
            self.count[group] += 1
            self.equal[group] += not delta
            if known := confirmed(group, case, pair):
                delta = [Confirmed(known)]
            elif [status(r) for r in pair] != [step["expect"]]*2:
                delta.append("unexpected result")
            if trace(caches[0].events) != trace(caches[1].events):
                delta.append("Redis")
            note = f"{route} {group}/{case} " + " / ".join(response_label(r) for r in pair)
            self.notes.append(note)
            print(note,delta or "OK",flush=True)
            yield route,group,case,delta

    def summary(self, rows):
        return ["H3/H4 状态、关键头及原文一致 " + "，".join(
            f"{g} {self.equal[g]}/{n}" for g,n in self.count.items()), *self.notes]
