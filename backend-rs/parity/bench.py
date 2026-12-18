"""Local release comparison. Use only with explicit isolated benchmark authorization."""
import argparse
import asyncio
import base64
from collections import Counter
from http.client import HTTPException
import json
import math
from pathlib import Path
import secrets
import signal
import subprocess
import tempfile
import time
import uuid

from auth import Auth, compact
from isolation import BACKEND, Cache, HERE, HOST, TARGET, launch, mongo, prepare_jar, redis, stop
from operators import Operators
from replay import send
from run import check_interrupt, interrupt, reserve
from sse import FIRST


def production_options():
    # The first group in the deployment example is profile D.
    lines = (BACKEND / "deploy/memory.env.example").read_text().splitlines()

    def option(key):
        return next(line.split("=", 1)[1] for line in lines if line.startswith("# " + key + "="))

    return option("YUANHUB_JAVA_OPTS").split(), option("MALLOC_ARENA_MAX")


def rss(pid):
    return int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)])) / 1024


def startup(child, port, start):
    while time.monotonic() - start < 100 and child.poll() is None:
        check_interrupt()
        try:
            status, _, raw = send(port, "GET", "/actuator/health/readiness", {})
            if status == 200 and json.loads(raw)["status"] == "UP":
                return round((time.monotonic() - start) * 1000, 1)
        except (OSError, HTTPException):
            pass
        time.sleep(.02)
    raise RuntimeError("service did not become ready")


async def response(reader, stream):
    head = await reader.readuntil(b"\r\n\r\n")
    status, *lines = head.rstrip().split(b"\r\n")
    code = int(status.split()[1])
    headers = {k.lower(): v.strip() for k, v in (line.split(b":", 1) for line in lines)}
    close = headers.get(b"connection", b"").lower() == b"close"
    if code == 304:
        return code, b"", close
    if headers.get(b"transfer-encoding", b"").lower() == b"chunked":
        data = bytearray()
        while True:
            size = int((await reader.readline()).split(b";")[0], 16)
            if not size:
                while (await reader.readuntil(b"\r\n")) != b"\r\n":
                    pass
                break
            data.extend(await reader.readexactly(size))
            if await reader.readexactly(2) != b"\r\n":
                raise ValueError("chunk framing")
            if stream and b"\n\n" in data:
                break
    elif b"content-length" in headers:
        data = await reader.readexactly(int(headers[b"content-length"]))
    else:
        raise ValueError("unsupported framing")
    if stream and headers.get(b"content-type") != b"text/event-stream":
        return code, b"", True
    return code, data, close


async def measure(port, pid, case, path, extra, concurrency, seconds, warmup):
    stream, write = case == "sse", case == "preferences"
    method = "PUT" if write else "GET"
    prefix = f"{method} {path} HTTP/1.1\r\nHost: {HOST}:{port}\r\n{extra}".encode()
    start = time.monotonic() + warmup
    end = start + seconds
    samples, errors, warmup_errors = [], Counter(), Counter()
    peak = 0

    async def monitor():
        nonlocal peak
        while time.monotonic() < end:
            check_interrupt()
            peak = max(peak, await asyncio.to_thread(rss, pid))
            await asyncio.sleep(max(0, min(.2, end - time.monotonic())))

    async def worker():
        writer = None
        version = 0
        try:
            while (tick := time.monotonic()) < end:
                check_interrupt()
                request = prefix
                if write:
                    body = compact(dict(schema_version=1, expected_version=version,
                                        hidden_modules=["training"] if version % 2 else []))
                    request += f"Content-Type: application/json\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body
                else:
                    request += b"\r\n"
                problem, close = None, False
                try:
                    async with asyncio.timeout(5):
                        if writer is None:
                            reader, writer = await asyncio.open_connection(HOST, port)
                        writer.write(request)
                        await writer.drain()
                        code, data, close = await response(reader, stream)
                    if code != (304 if case == "304" else 200):
                        problem = f"http-{code}"
                    elif stream:
                        if data != (FIRST + "\n\n").encode():
                            problem = "first-frame"
                    elif code == 200:
                        value = json.loads(data)
                        if value.get("status_code") != 200 or "error" in value:
                            problem = "business"
                        elif write:
                            if value["data"]["version"] != version + 1:
                                problem = "version"
                            version = value["data"]["version"]
                        elif not value.get("data"):
                            problem = "empty"
                except (OSError, EOFError, ValueError, KeyError, asyncio.LimitOverrunError) as exc:
                    problem = type(exc).__name__
                elapsed = time.monotonic() - tick
                if problem:
                    (warmup_errors if tick < start else errors)[problem] += 1
                elif tick >= start:
                    samples.append(elapsed * 1000)
                if writer and (stream or close or problem or reader.at_eof()):
                    writer.close()
                    writer = None
                if stream:
                    # Limit abandoned subscriptions on the JVM until its next heartbeat.
                    await asyncio.sleep(.1)
        finally:
            if writer:
                writer.close()

    async with asyncio.TaskGroup() as tasks:
        tasks.create_task(monitor())
        for _ in range(concurrency):
            tasks.create_task(worker())
    duration = time.monotonic() - start
    samples.sort()

    def percentile(p):
        return round(samples[math.ceil(len(samples) * p / 100) - 1], 3) if samples else None

    return dict(case=case, concurrency=concurrency, success=len(samples), errors=sum(errors.values()),
                failures=dict(errors), warmup_errors=dict(warmup_errors),
                rps=round(len(samples) / duration, 1), peak_mib=round(peak, 1),
                ms=[percentile(p) for p in (50, 95, 99)])


def run_side(root, side, command, run, env, auth, number, seconds, warmup):
    if redis(number, "DBSIZE"):
        raise RuntimeError("Redis DB occupied")
    with reserve() as sock:
        port = sock.getsockname()[1]
    cache = Cache(run, number)
    try:
        start = time.monotonic()
        child = launch(root, side, command, run, cache, env, port)
        try:
            ready_ms = startup(child, port, start)
            time.sleep(2)
            print(side, dict(ready_ms=ready_ms, idle_mib=round(rss(child.pid), 1)), flush=True)
            login = dict(route="login", user="parity", pair="bench", case="bench")
            reply = auth.request(0, login, ["POST", "/user/login"], port)
            delta = []
            auth.response(0, login, reply, delta)
            if delta:
                raise RuntimeError("fixture login failed")
            bearer = "Authorization: Bearer " + auth.tokens[0]["bench"]["token"] + "\r\n"
            catalog = "/v1/operator/catalog"
            status, headers, data = send(port, "GET", catalog, {})
            if status != 200 or not headers["etag"] or not data:
                raise RuntimeError("missing catalog ETag")
            cases = [
                ("catalog", catalog, "", 16),
                ("304", catalog, "If-None-Match: " + headers["etag"] + "\r\n", 16),
                ("accounts", "/v1/accounts", bearer, 16),
                ("stock", "/v1/inventory/current?account_id=sample", bearer, 16),
                ("operators", "/v1/operator/current?account_id=legacy", bearer, 16),
                ("preferences", "/v1/today/preferences/desktop", bearer, 1),
                ("sse", "/v1/notifications/events", bearer + "Accept: text/event-stream\r\n", 2),
            ]
            rows = []
            for case in cases:
                row = asyncio.run(measure(port, child.pid, *case, seconds, warmup))
                print(side, json.dumps(row), flush=True)
                rows.append(row)
            return sum(row["errors"] + sum(row["warmup_errors"].values()) + int(not row["success"]) for row in rows)
        finally:
            stop(child)
            print(side, "stopped", child.poll(), flush=True)
    finally:
        remaining = cache.cleanup()
        print("Redis", number, remaining, flush=True)
        if remaining or cache.rejected:
            raise RuntimeError("Redis isolation failed")


def main(root, args):
    run = secrets.token_hex(12)
    mongo(root, run, "list")
    if any(redis(n, "DBSIZE") for n in (12, 11)):
        raise RuntimeError("both isolated DBs must be empty")
    env = dict(SHARE_JWT_SECRET=secrets.token_hex(48), YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    auth = Auth(env["SHARE_JWT_SECRET"])
    command = prepare_jar(root, args.kotlin_jar)
    options, arena = production_options()
    command[1:1] = options
    Operators(auth, env, json.loads((HERE / "operator.json").read_text()), root)
    env["PARITY_SUITE"] = "bench"
    print(run, "seconds", args.seconds, "warmup", args.warmup, "jvm", options, "arena", arena, flush=True)
    try:
        created = mongo(root, run, "seed", str(uuid.uuid4()), auth.fixture)
        if len(created) != 4 or any(mongo(root, run, "compare")):
            raise RuntimeError("unequal initial fixtures")
        errors = run_side(root, "kt", command, run, dict(env, MALLOC_ARENA_MAX=arena),
                          auth, 12, args.seconds, args.warmup)
        check_interrupt()
        errors += run_side(root, "rs", [TARGET / "release/yuanhub-server"], run, env,
                           auth, 11, args.seconds, args.warmup)
        return int(bool(errors))
    finally:
        print("removed", mongo(root, run, "drop"), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--kotlin-jar", required=True, type=Path)
    parser.add_argument("--seconds", type=int, default=20, choices=range(1, 31))
    parser.add_argument("--warmup", type=int, default=3, choices=range(1, 11))
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupt)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        raise SystemExit(main(Path(directory), parser.parse_args()))
