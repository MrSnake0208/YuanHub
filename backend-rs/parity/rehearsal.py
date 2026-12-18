"""第 51 轮。仅在本机临时根内顺序切换，同一对随机库、同一个 Redis 前缀。"""
import argparse
import base64
from io import BytesIO
from pathlib import Path
import secrets
import signal
import socket
import tempfile
import time
import uuid

from auth import Auth
from boundaries import Boundaries, code, label, suite
from inventory import Inventory
from isolation import HOST, TARGET, RedisCache, mongo, prepare_jar, redis
from ledger import result
from recruitment import uid
from rehearsal_deploy import Deployment, KT, provision, require
from replay import first_diff, send
from run import check_interrupt, interrupt
from sse import Stream


def success(reply, name):
    require(code(reply) == 200, name + " " + label(reply))
    return result(reply).get("data")


class Journey:
    def __init__(self, deployment, cases):
        self.deploy, self.cases = deployment, cases
        self.auth = cases.auth
        cases.caches = [deployment.cache]
        cases.lookup, cases.wrong_password = {}, {}
        self.events, self.plans, self.commands = [], [], []
        self.stream = self.register = None
        self.share = "/v1/accounts/share/v2?account_id=mail"
        self.account = "/v1/accounts/sample"
        self.draft = "/v1/battle-drafts"
        self.notice = "/v1/notifications"
        self.command = "/v1/recruitment/commands"
        self.nav = "/v1/nav/preferences/desktop"
        self.inventory = "/v1/inventory/import"

    @property
    def port(self):
        return self.deploy.port

    def call(self, path, body=None, method="GET", actor="parity", match=None):
        check_interrupt()
        reply = self.cases.http(0, self.port, path, body, actor=actor, method=method, match=match)
        return success(reply, method+" "+path.split("?")[0][:35])

    def credentials(self, refresh=False):
        for user in ("parity", "third"):
            action = "refresh" if refresh else "login"
            step = dict(route=action, case="within-window" if refresh else "first", pair=user)
            step["token" if refresh else "user"] = user
            old = self.auth.tokens[0].get(user)
            reply = self.auth.request(0, step, suite("auth")["routes"][action], self.port)
            errors = []
            self.auth.response(0, step, reply, errors)
            require(not errors, str(errors))
            if old:
                require(old["token"] != self.auth.tokens[0][user]["token"], "access 未续期")
        print(action, "两位用户签名、身份与会话代次通过", flush=True)

    def connect(self):
        cfg = suite("sse")
        self.stream = Stream(self.port, self.account+"/events", self.auth.tokens[0]["parity"]["token"], timeout=65)
        require(self.stream.valid(cfg["cache"]["account"]), "账号 SSE 首帧或响应头不符")
        self.stream.resume()

    def rename(self, n):
        self.call(self.account, dict(name="演练"+str(n)), "PATCH")
        require(self.cases.wait(lambda: bool(self.stream.events()), 4), "缺少账号事件")
        frames = self.stream.events()
        require(len(frames) == 1 and frames[0].endswith(
            '\nevent:account_updated\ndata:{"game":"如鸢","account_id":"sample"}'), "账号事件错误")
        print("SSE 首帧和改名事件", n, self.stream.frames[0][0], flush=True)

    def close(self):
        if self.stream:
            self.stream.close(BytesIO(), "account", 0)
            self.stream = None

    def diagnostic(self, i, expected):
        media = self.cases.media
        if i == len(self.events):
            media.values[i].update(event=str(uuid.uuid4()), run=str(uuid.uuid4()))
            self.events.append(media.values[i]["event"])
        reply = media.request(self.port, i, "submit", dict(case="accepted"))
        require(reply[0] == 200 and result(reply) == dict(event_id=self.events[i], status=expected),
                "诊断 " + expected + " " + str(reply[0]))

    def first(self):
        cases = self.cases
        cases.media.inputs = {"jpg":("test.jpg","image/jpeg",cases.media.jpeg.read_bytes())}
        self.call("/v1/beta/test-reset", method="POST", actor="third")
        grant = dict(suite("sse")["grant"], campaign_id=cases.cfg["campaign"])
        self.call("/v1/beta/join", grant, "POST", "third")
        notice = self.call(self.notice, actor="third")
        require(notice["unread_count"] == 1, "内测通知未提交")
        self.notice_id = notice["notifications"][0]["id"]
        self.call("/v1/accounts", dict(name="新档案"), "POST")
        self.call(self.account+"/daily-zhuyu-preference", dict(game="如鸢",expected=None,preference="zhuyu"), "PUT")
        settings = self.call(self.share)
        share = self.call(self.share, dict(scope="operator",enabled=True,acknowledged=True),
                          "PATCH", match=settings["version"])
        require(share["active"] and share["share_code"], "未开启分享")
        self.share_code = share["share_code"]
        self.draft_id = self.call(self.draft+"?account_id=last", cases.drafts["bodies"]["TEAM"], "POST")["id"]
        ops = cases.ops
        for route, step in [("import",dict(level=5)), ("import",dict(id="next",at=2,level=6)),
                            ("upgradePreview",{}), ("upgrade",dict(key="increase")),
                            ("save",dict(stones=[["a",10,1],["b",10,0]]))]:
            data = success(ops.request(self.port,0,route,dict(route=route,account="sample",**step)), route)
            if route == "upgradePreview":
                ops.values[0]["preview"] = data["preview_token"]
        self.diagnostic(0, "accepted")

    def batch(self, n):
        self.connect()
        self.rename(n)
        if n == 1:
            self.first()
        if n == 2:
            self.cases.ports = [self.port]
            self.register = self.cases.setup(0,"register","race")
            self.registration = result(self.register(self.port))
            require(self.registration.get("status_code") == 200, "注册失败")
            self.diagnostic(1, "accepted")
            self.diagnostic(1, "duplicate")
            self.call(self.notice+"/"+self.notice_id+"/read", method="PATCH", actor="third")
        choice = ["star"] if n % 2 else ["operator"]
        pref = self.call(self.nav, dict(schema_version=1,expected_version=n-1,hidden_items=choice), "PUT")
        require(pref["version"] == n, "偏好版本不符")
        plan = next(s["body"] for s in suite("ledger")["steps"] if s["route"] == "createPlan")
        self.plans.append(self.call("/hub/ledger/plan", dict(plan,name="计划"+str(n)), "POST")["id"])
        doc = Inventory.body(self.cases, dict(route="import",account="sample",doc="increment"))
        doc["records"][0]["record_id"] = "gain-"+str(n)
        require(self.call(self.inventory,doc,"POST")["accepted"] == 1, "增量未提交")
        require(self.call(self.inventory,doc,"POST")["duplicates"] == 1, "库存重放")
        command = dict(account_id="sample",request_id=uid(n),expected_revision=n-1,
                       operation="baseline_set",data=dict(baseline=n*10))
        receipt = self.call(self.command,command,"POST")
        require(receipt["archive_revision"] == n, "招募修订错误")
        self.commands.append((command,receipt))
        print("写入批次", n, flush=True)

    def snapshot(self):
        n = len(self.commands)
        for command,receipt in self.commands:
            require(self.call(self.command, command, "POST") == receipt, "招募重放结果变化")
        if self.register:
            lookup = self.call("/user/registration/result", dict(lookup=self.cases.lookup[0]), "POST", None)
            require(lookup == {"status":"completed"}, "注册回查失败")
            retry = self.register(self.port)
            if self.deploy.active == KT:
                require(label(retry) == "409 (409) choice_changed", "旧端注册重试不符")
            else:
                require(retry[0] == 200 and result(retry) == self.registration, "注册幂等回执不符")
        state = mongo(self.deploy.base, self.deploy.run, "rehearsal")
        rows = state["rows"]
        require(all(rows.values()) if self.register else all(v for k,v in rows.items() if k != "yuanhub_registration"),
                "未写入 "+",".join(k for k,v in rows.items() if not v))
        require(len(rows["operator_upgrade_transaction"]) == 1 and len(rows["recruitment_requests"]) == n
                and len(rows["inventory_records"]) == n+1 and len(rows["hub_ledger_plan"]) == n
                and len(rows["notifications"]) == 1, "流水笔数不符")
        if self.register:
            flow, = rows["yuanhub_registration"]
            require(flow["submitted"] and flow["submission"], "缺 submission")
        receipts = {r["_id"]:r for r in rows["maayuan_diagnostic_receipts"]}
        require(len(receipts) == len(self.events) and "requestHash" not in receipts[self.events[0]], "旧诊断行变化")
        if len(self.events) > 1:
            require(receipts[self.events[1]]["requestHash"] == self.cases.media.diagnostic_digest(1), "诊断摘要不符")
        paths = ["/v1/accounts", self.account+"/daily-zhuyu-preference", self.nav, self.share,
                 self.draft+"/"+self.draft_id+"?account_id=last", "/v1/recruitment/archive?account_id=sample",
                 "/v1/inventory/current?account_id=sample", "/v1/inventory/records?account_id=sample&details=true&include_total=true",
                 "/v1/operator/current?account_id=sample", "/v1/operator/records?account_id=sample",
                 "/v1/star-state/current?account_id=sample", *("/hub/ledger/plan/"+ident for ident in self.plans)]
        reads = {path:self.call(path) for path in paths}
        reads["notifications"] = self.call(self.notice, actor="third")
        reads["share"] = self.call("/v1/operator/share/view", dict(code=self.share_code), "POST", None)
        for event in rows["maayuan_diagnostic_events"]:
            path = "/v1/admin/maayuan-diagnostics/events/"+event["_id"]
            reads[path] = self.call(path)
            for asset in [event["manifestAssetId"],event["images"][0]["assetId"]]:
                url = path+"/media/"+asset
                status, _, raw = send(self.port,"GET",url,{"Authorization":"Bearer "+self.auth.tokens[0]["parity"]["token"]})
                require(status == 200 and raw, "诊断文件缺失")
                reads[url] = raw
        require(len(rows["maayuan_diagnostic_events"]) == len(self.events), "诊断事件笔数")
        state["reads"] = list(reads.values())
        print("快照", len(reads), "项回读", len(state["indexes"]), "索引", flush=True)
        return state

    def switch(self, rollback=False):
        # 所有请求均同步收完正文，唯一仍连接的是账号事件流。
        start = time.monotonic()
        if rollback:
            self.deploy.deploy("rollback-kotlin")
        else:
            self.deploy.deploy("quiesce")
            self.deploy.deploy("release")
        require(self.stream.closed and self.stream.closed[1] in ("eof","IncompleteRead","ConnectionResetError"),
                "旧事件流未随 TERM 断开")
        print("维护至代理复核", round(time.monotonic()-start,3), "SSE", self.stream.closed[1], flush=True)
        self.close()

    def exercise(self):
        d = self.deploy
        d.deploy("prepare")
        d.start(KT)
        while d.started is not None:
            require(time.monotonic()-d.started < 100, "首次启动超时")
            d.observe()
            time.sleep(.05)
        self.credentials()
        differences = []
        for n in (1,2,3):
            start = time.monotonic()
            self.batch(n)
            before = self.snapshot()
            print("第", n, "批写入与回读秒", round(time.monotonic()-start,3), flush=True)
            self.switch(rollback=n == 2)
            start = time.monotonic()
            self.call("/v1/accounts")
            if n == 1:
                self.credentials(refresh=True)
            if n == 2:
                self.diagnostic(1, "duplicate")
            after = self.snapshot()
            errors = [diff for key in before["rows"]
                      if (diff := first_diff(before["rows"][key], after["rows"][key], key))]
            errors.extend(diff for i,(a,b) in enumerate(zip(before["reads"],after["reads"],strict=True))
                          if (diff := first_diff(a,b,f"reads[{i}]")))
            for key, value in before["indexes"].items():
                if after["indexes"].get(key) != value:
                    errors.append("index "+key)
            differences.extend(errors)
            print("跨端回读差异", errors, "秒", round(time.monotonic()-start,3), flush=True)
        self.connect()
        self.rename(4)
        d.deploy("quiesce")
        require(self.stream.closed and self.stream.closed[1] == "eof", "末次 Rust 未关闭 SSE")
        self.close()
        d.deploy("release", "readiness")
        d.deploy("release", "exit1")
        # 只发送部分无副作用的请求，故意让 Rust 的短排空期限到期。
        with socket.create_connection((HOST,d.port),timeout=5) as pending:
            pending.sendall(f"POST /user/login HTTP/1.1\r\nHost: {HOST}\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{".encode())
            d.deploy("rollback-kotlin", "exit1")
        require(not differences, "回读差异 " + str(differences))


def main(root, jar, commit):
    run = secrets.token_hex(12)
    require(mongo(root,run,"rehearsalList") == 0 and not any(redis(n,"DBSIZE") for n in (11,12)), "隔离环境非空")
    env = dict(SHARE_JWT_SECRET=secrets.token_hex(48), YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    share = str(uuid.uuid4())
    fixture = Boundaries(Auth(env["SHARE_JWT_SECRET"]),env,suite("boundaries"),root,run,[],{},share,check_interrupt)
    fixture.auth.fixture["payloads"] = {}
    env["PARITY_SUITE"] = "rehearsal"
    batch = provision(root/"kt",jar,env,commit)
    java = prepare_jar(root,root/"kt/releases/local/app.jar")
    cache = RedisCache(run,12)
    cache.fail_flush = False
    deploy = Deployment(root,run,cache,java,batch)
    journey = Journey(deploy,fixture)
    try:
        created = mongo(root,run,"seed",share,fixture.auth.fixture)
        require(len(created) == 4 and not any(mongo(root,run,"compare")), "初始夹具不一致")
        journey.exercise()
    finally:
        for sig in (signal.SIGINT,signal.SIGTERM,signal.SIGHUP):
            signal.signal(sig, signal.SIG_IGN)
        try:
            journey.close()
        finally:
            try:
                deploy.cleanup()
            finally:
                try:
                    end = cache.cleanup()
                finally:
                    dropped = mongo(root,run,"drop")
        remaining = mongo(root,run,"rehearsalList")
        sizes = [redis(n,"DBSIZE") for n in (11,12)]
        print("Mongo 删除",len(dropped),"残留",remaining,"Redis DB 11/12",sizes,"拒绝命令",cache.rejected,flush=True)
        require(not remaining and not end and not any(sizes) and not cache.rejected,"隔离或清理异常")


if __name__ == "__main__":
    for sig in (signal.SIGINT,signal.SIGTERM,signal.SIGHUP):
        signal.signal(sig, interrupt)
    parser = argparse.ArgumentParser()
    parser.add_argument("--kotlin-jar", type=Path, required=True)
    parser.add_argument("--rust-commit", required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        main(Path(directory),args.kotlin_jar,args.rust_commit)
    require(not Path(directory).exists(),"临时目录残留")
