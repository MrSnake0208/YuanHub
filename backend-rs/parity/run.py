"""Run from any directory after bootJar and cargo build --release."""
import base64
import argparse
import json
from http.client import HTTPException
import secrets
import shutil
import signal
import socket
import tempfile
import time
import uuid
from pathlib import Path

from isolation import Cache, RedisCache, HERE, HOST, TARGET, launch, mongo, prepare_jar, redis, select_empty, stop
from replay import Confirmed, replay, send
from auth import Auth
from content import Content
from account import Account
from media import Media
from ledger import Ledger
from inventory import Inventory
from operators import Operators
from recruitment import Recruitment
from drafts import Drafts
from beta import Beta
from openapi import OpenApi
from edges import Edges
from signatures import Signatures
from sse import Sse
from redis import Redis
from rules import Rules
from mail import Mail
from runtime import Runtime
from boundaries import Boundaries
from matrix import Matrix


def reserve():
    while True:
        sock = socket.socket()
        sock.bind((HOST, 0))
        if sock.getsockname()[1] not in (16198, 16199):
            return sock
        sock.close()


def ready(root, children, ports):
    pending = set(ports)
    deadline = time.monotonic() + 100
    while time.monotonic() < deadline:
        check_interrupt()
        for side, child in children.items():
            if child.poll() is not None:
                lines = (root / side / "startup.log").read_text(errors="replace").splitlines()
                for line in lines:
                    if line.startswith(("Caused by:", "Error:", "Exception in thread", "error:", "Parameter ")):
                        print(line.split(":", 2)[:2] if not line.startswith("Error:") else line[:100])
                raise RuntimeError(side + " startup failed")
        for port in list(pending):
            try:
                status, _, body = send(port, "GET", "/actuator/health/readiness", {})
                if status == 200 and json.loads(body)["status"] == "UP":
                    pending.remove(port)
            except (OSError, HTTPException):
                pass
        if not pending:
            return
        time.sleep(.25)
    raise RuntimeError("readiness timeout")


def report(run, summary, rows, complete, auth, signatures=False):
    folder = HERE / "reports"
    folder.mkdir(exist_ok=True)
    bad = [r for r in rows if r[-1]]
    routes = {r[0] for r in rows}
    failed = {r[0] for r in bad}
    byte_only = sum(delta == ["bytes"] for _, _, _, delta in bad)
    if signatures:
        summary.append(f"按回放检查点计，一致 {len(rows)-len(bad)}/{len(rows)}，差异 {len(bad)}。")
        summary.append(f"回放{'结束' if complete else '中断'}。按上表逐项计数，下表只列差异。")
        summary += ["|检查组|场景|变体|差异|", "|---|---|---|---|"]
    else:
        summary.append(f"整条路由一致 {len(routes - failed)}/{len(routes)}，仅原始字节不同 {byte_only} 个请求。")
        metric = "归一并核对后通过" if auth else "按报告口径一致"
        summary += [f"回放{'结束' if complete else '中断'}，{len(routes)} 条路由，"
                    f"{len(rows)} 个请求，{metric} {len(rows)-len(bad)}，差异 {len(bad)}。",
                    "按 Kotlin / Rust 顺序。bytes 单独出现表示仅字节不同。",
                    "|路由 ID|场景|变体|差异|", "|---|---|---|---|"]
    with (folder / f"{run}.md").open("x") as out:
        out.write(f"# 双端比对 {run}\n\n" + "\n\n".join(summary[:-2]) + "\n\n")
        out.write("\n".join(summary[-2:]) + "\n")
        for route, group, label, delta in bad:
            out.write(f"|{route}|{group}|{label}|{', '.join(delta)}|\n")
    print(*summary[:-2], sep="\n")


def main(root, name, legacy=False, panel_off=False, missing=False, skip_pending_catalog=False, kotlin_jar=None, proxy_part=None):
    suite = json.loads((HERE / f"{name}.json").read_text())
    if suite["fixture"] != name:
        raise ValueError("unknown fixture")
    run = secrets.token_hex(12)
    print(run, "existing", mongo(root, run, "list"), flush=True)
    numbers = select_empty()
    print("Redis", numbers, flush=True)
    commands = [prepare_jar(root, kotlin_jar), [TARGET / "release/yuanhub-server"]]
    share = str(uuid.uuid4())
    # 测试值，每轮生成。两端共享本轮配置。
    env = dict(SHARE_JWT_SECRET=secrets.token_hex(48), YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    summary, rows, caches, children = [], [], [], {}
    auth = Auth(env["SHARE_JWT_SECRET"]) if name != "public" else None
    business = None
    managed = {"runtime":Runtime,"boundaries":Boundaries,"matrix":Matrix}
    if name in managed:
        cls = managed[name]
        if panel_off:
            env["PARITY_PANEL_OFF"] = "true"
        business = cls(auth, env, suite, root, run, commands, children, share, check_interrupt)
    elif name == "mail":
        business = Mail(auth, env, suite, root, commands[0], children, check_interrupt)
    elif name == "rules":
        business = Rules(auth, env, suite, root, run, commands[0], missing)
    elif name == "redis":
        business = Redis(auth, env, suite, root, check_interrupt)
    elif name == "proxy":
        from proxy import Proxy
        business = Proxy(auth, env, suite, run, check_interrupt, root, children, proxy_part)
    elif name == "sse":
        business = Sse(auth, env, suite, run, check_interrupt)
    elif name == "signatures":
        business = Signatures(auth, env, suite, root, commands[0])
    elif name == "edges":
        business = Edges(auth, env, suite)
    elif name == "openapi":
        business = OpenApi(auth, env, suite, root)
        summary.append("T9/H7 撤权、匹配重建、上传占位与重试、开放字段。")
    elif name == "beta":
        business = Beta(auth, env, suite)
        summary.append("T2 内测末名额、排队重排、通知与重置回滚。")
    elif name == "drafts":
        business = Drafts(auth, env, suite, panel_off)
        summary.append("B9、T10、H8 草稿与预设。面板与自动索引" + ("关闭。" if panel_off else "开启。"))
    elif name == "recruitment":
        business = Recruitment(auth, env, suite, legacy)
        summary.append("B8、T8、S6 招募，" + ("旧追加" if legacy else "合并") + "模式。")
    elif name == "operator":
        business = Operators(auth, env, suite, root)
        summary.append("B7、T7、S5、T8 密探、星石、训练、扫描与共建。交换业务 BSON 与本地私图。")
    elif name == "inventory":
        business = Inventory(auth, env, suite, root)
        summary.append("B7、T7、S5 库存与邮箱。交换业务 BSON，核对原端及对端读取、库存基线和回执。")
    elif name == "ledger":
        business = Ledger(auth, env, suite, root)
        summary.append("B5、B6、T6、S4、H5。逐步核对业务集合、索引、写栅栏和双向回读。")
    elif name == "media":
        business = Media(auth, env, suite, root)
        summary.append("B4、T5、X3 本地卷。逐检查点交换 BSON 和文件，原端与对端读取相同内容。")
    elif name == "content":
        business = Content(auth, env, suite)
        summary.append("B3、T4。每次写后核对内容集合、索引、TTL 和预期变化。每条读路径按原写端分别计一对请求，"
                       "交叉读取与原端读取比较同一份 BSON。原始字节单列，JSON 按字段和数组顺序比较。")
    elif name == "account":
        business = Account(auth, env, suite, root)
        summary.append("B2、T3、S3。按写端交换业务 BSON，逐方向比较同一份数据的 HTTP 回读。")
    elif auth:
        summary.append("登录与权限。按预期状态、业务码、关键头、正文、Redis 命令顺序及指定存储检查点计。"
                       "JWT 独立验签后归一，动态时间和随机 ID 按字段核对。")
    elif skip_pending_catalog:
        suite["routes"] = [r for r in suite["routes"] if r["id"] not in ("inventory", "operator")]
        summary.append("跳过待同步的库存、密探目录两条路径及其全部变体。")
    else:
        summary.append("S4、H6 库存与密探目录严格比较正文和 ETag，HEAD 要求 200 空体，"
                       "交换两端的 ETag 发单值和重复 If-None-Match，要求 304 空体。")
    summary.append(f"Redis Kotlin DB {numbers[0]}，Rust DB {numbers[1]}。")
    complete = False
    errors = []
    try:
        check_interrupt()
        if name == "runtime":
            business.prepare(kotlin_jar)
        elif name in managed or name in ("rules", "mail"):
            business.prepare()
        summary.append("创建 " + ", ".join(mongo(root, run, "seed", share, auth.fixture if auth else None)))
        check_interrupt()
        if any(mongo(root, run, "compare")):
            raise RuntimeError("Mongo 初始夹具不一致")
        summary.append("启动前两组 Mongo 夹具一致。")
        sockets = [reserve(), reserve()]
        ports = [s.getsockname()[1] for s in sockets]
        for number in numbers:
            caches.append((RedisCache if name in managed or name in ("redis", "mail") else Cache)(run, number))
        if name == "signatures":
            business.vectors(env)
        if name == "mail":
            rows.extend(business.vectors())
        if [redis(n, "DBSIZE") for n in numbers] != [0, 0]:
            raise RuntimeError("Redis DB no longer empty")
        if name in managed:
            business.start(sockets, caches, reserve, ready)
        else:
            for side, command, cache, port, sock in zip(("kt", "rs"), commands, caches, ports, sockets):
                check_interrupt()
                sock.close()
                smtp = business.sites[len(children)] if name == "mail" else None
                management = None
                if name == "proxy":
                    with reserve() as admin:
                        management = admin.getsockname()[1]
                        business.admin.append(management)
                children[side] = launch(root, side, command, run, cache, env, port, smtp, management=management)
            ready(root, children, business.admin if name == "proxy" else ports)

        def after_write():
            delta = []
            if any(mongo(root, run, "compare")):
                delta.append("BSON")
            if caches[0].keys != caches[1].keys or redis(numbers[0], "DBSIZE") != redis(numbers[1], "DBSIZE"):
                delta.append("Redis")
            return delta

        if business:
            cases = business.replay(ports, caches, lambda action: mongo(root, run, action,
                                    auth=auth.fixture if action == "cascade" else None))
        elif auth:
            cases = auth.replay(suite, ports, caches, lambda: mongo(root, run, "auth"))
        else:
            cases = replay(suite, ports, share, env["YUANHUB_CATALOG_READ_KEY"], after_write)
        for row in cases:
            rows.append(row)
            check_interrupt()
        if business:
            summary.extend(business.summary(rows))
        elif auth:
            summary.append(f"归一前 HTTP 严格一致 {auth.raw}/{len(rows)}，核签 {auth.pairs} 对令牌，"
                           f"BSON 与事务检查点 {auth.checkpoints} 个。")
            summary.append("Retry-After 秒数（Kotlin / Rust）" + "，".join(
                f"{case} {'/'.join(map(str, seconds))}" for case, seconds in auth.retries.items()))
            for route in suite["routes"]:
                cases = [s["case"] + (f" ×{s['repeat']}" if "repeat" in s else "")
                         for s in suite["steps"] if s["route"] == route]
                summary.append(f"`{route}` " + "、".join(cases))
        if any(cache.rejected for cache in caches):
            raise RuntimeError("unexpected Redis command")
        complete = True
    finally:
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(sig, signal.SIG_IGN)
        if name in managed:
            business.release()
        for child in children.values():
            try:
                stop(child)
            except Exception:
                errors.append("停止子进程失败")
        if name in managed:
            summary.extend(business.cleanup(errors))
        else:
            summary.append(f"已回收 {sum(c.poll() is not None for c in children.values())}/{len(children)} 个服务子进程。")
        for cache in caches:
            try:
                end = cache.cleanup()
                summary.append(f"Redis DB {cache.number} 0 → {end}，记录 {len(cache.keys)} 个业务键。")
                if end:
                    errors.append(f"Redis DB {cache.number} 非空，保留未知键")
            except Exception:
                errors.append(f"Redis DB {cache.number} 清理失败")
        try:
            summary.append("删除 " + ", ".join(mongo(root, run, "drop")))
        except Exception:
            errors.append("Mongo 清理失败")
        if name == "mail":
            business.cleanup()
        if name == "rules":
            shutil.rmtree(business.folder, ignore_errors=True)
            if business.folder.exists():
                errors.append("规则副本未清理")
            else:
                summary.append("临时规则目录已复查不存在。")
        for side in (business.sides if name in managed else ("kt", "rs")):
            volume = root / side / "data"
            if volume.exists():
                shutil.rmtree(volume, ignore_errors=True)
            if volume.exists():
                errors.append(side + " 本地卷未清理")
            else:
                summary.append(side + " 临时数据卷已复查不存在。")
        report(run, summary + errors, rows, complete, auth, name in managed or name in ("proxy", "signatures", "sse", "redis", "rules", "mail"))
        if errors:
            raise RuntimeError(errors)
    return int(any(not isinstance(diff, Confirmed) for row in rows for diff in row[-1]))


interrupted = False


def interrupt(*_):
    global interrupted
    interrupted = True


def check_interrupt():
    # Never interrupt a spawn before the child handle is registered for cleanup.
    if interrupted:
        raise KeyboardInterrupt()


if __name__ == "__main__":
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupt)
    parser = argparse.ArgumentParser()
    parser.add_argument("suite", choices=["proxy", "public", "auth", "content", "account", "media", "ledger", "inventory", "operator", "recruitment", "drafts", "beta", "openapi", "edges", "signatures", "sse", "redis", "rules", "mail", "runtime", "boundaries", "matrix"], default="public", nargs="?")
    parser.add_argument("--panel-off", action="store_true", help="关闭面板路由，drafts 另关闭自动索引")
    parser.add_argument("--legacy", action="store_true", help="recruitment 旧追加和撤销模式")
    parser.add_argument("--missing", action="store_true", help="rules 启动时缺少入战规则文件")
    parser.add_argument("--skip-pending-catalog", action="store_true", help="public 排除待同步的库存和密探目录")
    parser.add_argument("--kotlin-jar", type=Path, help="指定 Kotlin bootJar，默认从 backend/build/libs 选择")
    parser.add_argument("--proxy-part", choices=["streams", "http", "growth"])
    args = parser.parse_args()
    if (args.suite == "proxy") != bool(args.proxy_part):
        parser.error("proxy requires --proxy-part streams|http|growth")
    if args.skip_pending_catalog and args.suite != "public":
        parser.error("--skip-pending-catalog requires public")
    if args.missing and args.suite != "rules":
        parser.error("--missing requires rules")
    if args.legacy and args.suite != "recruitment":
        parser.error("--legacy requires recruitment")
    if args.panel_off and args.suite not in ("drafts","matrix"):
        parser.error("--panel-off requires drafts or matrix")
    TARGET.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        raise SystemExit(main(Path(directory), args.suite, args.legacy, args.panel_off, args.missing,
                              args.skip_pending_catalog, args.kotlin_jar, args.proxy_part))
