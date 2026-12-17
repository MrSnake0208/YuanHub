"""Run from any directory after bootJar and cargo build --release."""
import base64
import json
from http.client import HTTPException
import secrets
import signal
import socket
import tempfile
import time
import uuid
from pathlib import Path

from isolation import Cache, HERE, HOST, TARGET, launch, mongo, prepare_jar, redis, select_empty, stop
from replay import replay, send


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


def report(run, summary, rows, complete):
    folder = HERE / "reports"
    folder.mkdir(exist_ok=True)
    bad = [r for r in rows if r[-1]]
    routes = {r[0] for r in rows}
    failed = {r[0] for r in bad}
    byte_only = sum(delta == ["bytes"] for _, _, _, delta in bad)
    summary.append(f"整条路由一致 {len(routes - failed)}/{len(routes)}，仅原始字节不同 {byte_only} 个请求。")
    summary += [f"回放{'结束' if complete else '中断'}，{len(routes)} 条路由，"
                f"{len(rows)} 个请求，严格一致 {len(rows)-len(bad)}，差异 {len(bad)}。",
                "按 Kotlin / Rust 顺序。bytes 单独出现表示仅字节不同。",
                "|路由 ID|场景|变体|差异|", "|---|---|---|---|"]
    with (folder / f"{run}.md").open("x") as out:
        out.write(f"# 双端比对 {run}\n\n" + "\n\n".join(summary[:-2]) + "\n\n")
        out.write("\n".join(summary[-2:]) + "\n")
        for route, group, label, delta in bad:
            out.write(f"|{route}|{group}|{label}|{', '.join(delta)}|\n")
    print(*summary[:-2], sep="\n")


def main(root):
    suite = json.loads((HERE / "public.json").read_text())
    if suite["fixture"] != "public":
        raise ValueError("unknown fixture")
    run = secrets.token_hex(12)
    print(run, "existing", mongo(root, run, "list"), flush=True)
    numbers = select_empty()
    print("Redis", numbers, flush=True)
    commands = [prepare_jar(root), [TARGET / "release/yuanhub-server"]]
    share = str(uuid.uuid4())
    # 测试值，每轮生成。两端共享本轮配置。
    env = dict(SHARE_JWT_SECRET=secrets.token_hex(48), YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    summary, rows, caches, children = [], [], [], {}
    summary.append(f"Redis Kotlin DB {numbers[0]}，Rust DB {numbers[1]}。")
    complete = False
    errors = []
    try:
        check_interrupt()
        summary.append("创建 " + ", ".join(mongo(root, run, "seed", share)))
        check_interrupt()
        if any(mongo(root, run, "compare")):
            raise RuntimeError("Mongo 初始夹具不一致")
        summary.append("启动前两组 Mongo 夹具一致。")
        sockets = [reserve(), reserve()]
        ports = [s.getsockname()[1] for s in sockets]
        for number in numbers:
            caches.append(Cache(run, number))
        if [redis(n, "DBSIZE") for n in numbers] != [0, 0]:
            raise RuntimeError("Redis DB no longer empty")
        for side, command, cache, port, sock in zip(("kt", "rs"), commands, caches, ports, sockets):
            check_interrupt()
            sock.close()
            children[side] = launch(root, side, command, run, cache, env, port)
        ready(root, children, ports)

        def after_write():
            delta = []
            if any(mongo(root, run, "compare")):
                delta.append("BSON")
            if caches[0].keys != caches[1].keys or redis(numbers[0], "DBSIZE") != redis(numbers[1], "DBSIZE"):
                delta.append("Redis")
            return delta

        for row in replay(suite, ports, share, env["YUANHUB_CATALOG_READ_KEY"], after_write):
            rows.append(row)
            check_interrupt()
        if any(cache.rejected for cache in caches):
            raise RuntimeError("unexpected Redis command")
        complete = True
    finally:
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(sig, signal.SIG_IGN)
        for child in children.values():
            try:
                stop(child)
            except Exception:
                errors.append("停止子进程失败")
        for cache in caches:
            try:
                end = cache.cleanup()
                summary.append(f"Redis DB {cache.number} 0 → {end}，记录 {len(cache.keys)} 个限流键。")
                if end:
                    errors.append(f"Redis DB {cache.number} 非空，保留未知键")
            except Exception:
                errors.append(f"Redis DB {cache.number} 清理失败")
        try:
            summary.append("删除 " + ", ".join(mongo(root, run, "drop")))
        except Exception:
            errors.append("Mongo 清理失败")
        report(run, summary + errors, rows, complete)
        if errors:
            raise RuntimeError(errors)
    return int(any(row[-1] for row in rows))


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
    TARGET.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        raise SystemExit(main(Path(directory)))
