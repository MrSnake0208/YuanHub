"""Local macOS benchmarks, optionally with Linux services on Docker Desktop."""
import argparse
import asyncio
import base64
from collections import Counter
from contextlib import contextmanager
from http.client import HTTPException
import io
import json
import math
import os
from pathlib import Path
import random
import secrets
import select
import signal
import statistics
import subprocess
import tempfile
import time
import uuid

from auth import Auth, compact
from bench import production_options, response, rss, startup
from isolation import Cache, HERE, HOST, TARGET, launch, mongo, prepare_jar, redis, stop
from operators import Operators
from replay import send
from run import check_interrupt, interrupt, reserve
from sse import BEAT, FIRST, Stream

# One write every 50 slots. Preserve the order across implementations.
MIX = ["catalog"] * 10 + ["304"] * 15 + ["accounts", "stock", "operators"] * 8
random.Random(55).shuffle(MIX)
MIX.append("preferences")
STREAMS = 4
JDK = "eclipse-temurin:21-jdk-jammy"


@contextmanager
def sampler(child, container):
    if not container:
        yield lambda: process(child.pid)
        return
    # Keep one shell idle between samples. No docker exec or child processes per tick.
    script = """
    set -eu
    cd /sys/fs/cgroup
    read quota period < cpu.max
    read limit < memory.max
    test "$quota" -eq "$((2 * period))" && test "$limit" -eq "$((3700 * 1048576))" || exit 1
    while read tick; do
        while read key value; do
            case $key in user_usec) user=$value;; system_usec) sys=$value;; esac
        done < cpu.stat
        read bytes < memory.current
        while read key value; do
            if [ "$key" = inactive_file ]; then inactive=$value; break; fi
        done < memory.stat
        while read key value unit; do
            case $key in Threads:) threads=$value;; VmRSS:) rss=$value;; esac
        done < /proc/1/status
        echo "$user $sys $rss $threads $((bytes - inactive))"
    done
    """
    with subprocess.Popen(["docker", "exec", "-i", container, "sh", "-c", script],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as monitor:
        def sample():
            print("sample", file=monitor.stdin, flush=True)
            if not select.select([monitor.stdout], [], [], 5)[0]:
                raise TimeoutError("cgroup sampler")
            user, system, memory, threads, working = map(int, monitor.stdout.readline().split())
            return time.monotonic(), user / 1e6, system / 1e6, memory / 1024, threads, working / 2**20
        sample()
        yield sample


def process(pid):
    def seconds(field):
        total = 0
        for part in field.split(":"):
            total = total * 60 + float(part)
        return total

    user, system, memory = subprocess.check_output(
        ["ps", "-p", str(pid), "-o", "utime=,stime=,rss="], text=True, timeout=5).split()
    at = time.monotonic()
    threads = len(subprocess.check_output(["ps", "-M", "-p", str(pid)], timeout=5).splitlines()) - 1
    return at, seconds(user), seconds(system), int(memory) / 1024, threads


def resources(samples):
    start, end = samples[0], samples[-1]
    elapsed = end[0] - start[0]
    user, system = [(end[i] - start[i]) * 100 / elapsed for i in (1, 2)]
    memory, threads = zip(*(row[3:5] for row in samples))
    extra = {}
    if len(start) == 6:
        working = [row[5] for row in samples]
        extra.update(container_mib=round(statistics.median(working), 2),
                     container_peak_mib=round(max(working), 2))
    return dict(seconds=round(elapsed, 3), cpu_pct=round(user + system, 3),
                user_pct=round(user, 3), system_pct=round(system, 3),
                rss_mib=round(statistics.median(memory), 2), peak_mib=round(max(memory), 2),
                threads=statistics.median(threads), peak_threads=max(threads), **extra)


def connections(pid, cache, root, run):
    fields = subprocess.check_output(["lsof", "-nP", "-p", str(pid), "-Ffn"],
                                     timeout=10, text=True).splitlines()
    def sockets(port):
        return sum(f"->{HOST}:{port}" == field[field.find("->"):] for field in fields if "->" in field)
    return dict(fds=sum(line.startswith("f") and line[1:].isdigit() for line in fields),
                redis=sockets(cache.server_address[1]), mongo=sockets(27017),
                mongo_current=mongo(root, run, "benchConnections"))


async def until(deadline):
    await asyncio.sleep(max(0, deadline - time.monotonic()))
    check_interrupt()


async def subscription(port, token, events, ready):
    while True:
        stream = None
        try:
            stream = await asyncio.to_thread(Stream, port, "/v1/notifications/events", token, False, 35)
            if stream.status != 200 or not stream.frames or stream.frames[0][1] != FIRST:
                raise ValueError("SSE first frame")
            if ready.is_set():
                events["reconnects"] += 1
            ready.set()
            stream.resume()
            while not stream.closed:
                await asyncio.sleep(.1)
            events["disconnects"] += 1
            seconds, cause = stream.closed
            if (cause != "eof" or not 298 <= seconds <= 305 or not stream.beats()
                    or any(frame != BEAT for _, frame in stream.frames[1:])):
                events["unexpected"] += 1
        except (OSError, HTTPException, ValueError):
            if not ready.is_set():
                raise
            events["connect_failures"] += 1
        finally:
            if stream:
                await asyncio.to_thread(stream.close, io.BytesIO(), "steady", 0)
        await asyncio.sleep(3)


class Client:
    def __init__(self, port, token):
        self.port, self.version = port, 0
        self.idle = []
        self.write = asyncio.Lock()
        catalog = "/v1/operator/catalog"
        status, headers, data = send(port, "GET", catalog, {})
        if status != 200 or not headers.get("etag") or not data:
            raise RuntimeError("missing catalog ETag")
        bearer = f"Authorization: Bearer {token}\r\n"
        self.prefix = {}
        for name, path, extra in [
            ("catalog", catalog, ""),
            ("304", catalog, "If-None-Match: " + headers["etag"] + "\r\n"),
            ("accounts", "/v1/accounts", bearer),
            ("stock", "/v1/inventory/current?account_id=sample", bearer),
            ("operators", "/v1/operator/current?account_id=legacy", bearer),
            ("preferences", "/v1/today/preferences/desktop", bearer),
        ]:
            method = "PUT" if name == "preferences" else "GET"
            self.prefix[name] = f"{method} {path} HTTP/1.1\r\nHost: {HOST}:{port}\r\n{extra}".encode()

    def close(self):
        while self.idle:
            self.idle.pop()[1].close()

    async def exchange(self, name):
        request = self.prefix[name]
        if name == "preferences":
            body = compact(dict(schema_version=1, expected_version=self.version,
                                hidden_modules=["training"] if self.version % 2 else []))
            request += f"Content-Type: application/json\r\nContent-Length: {len(body)}\r\n\r\n".encode() + body
        else:
            request += b"\r\n"
        while self.idle and self.idle[-1][0].at_eof():
            self.idle.pop()[1].close()
        reader, writer = self.idle.pop() if self.idle else await asyncio.open_connection(HOST, self.port)
        close = True
        try:
            writer.write(request)
            await writer.drain()
            code, data, close = await response(reader, False)
        finally:
            if close or reader.at_eof():
                writer.close()
            else:
                self.idle.append((reader, writer))
        if code != (304 if name == "304" else 200):
            return f"http-{code}"
        if code == 200:
            value = json.loads(data)
            if value.get("status_code") != 200 or "error" in value or not value.get("data"):
                return "business"
            if name == "preferences":
                version = value["data"]["version"]
                if version != self.version + 1:
                    return "version"
                self.version = version

    async def issue(self, name, due, samples, errors):
        try:
            async with asyncio.timeout(5):
                if name == "preferences":
                    async with self.write:
                        problem = await self.exchange(name)
                else:
                    problem = await self.exchange(name)
        except (OSError, EOFError, ValueError, KeyError, asyncio.LimitOverrunError) as exc:
            problem = type(exc).__name__
        if problem:
            errors[f"{name}/{problem}"] += 1
        else:
            samples.append((time.monotonic() - due) * 1000)


async def load(client, start, seconds, qps, samples, errors):
    async with asyncio.TaskGroup() as requests:
        for slot in range(seconds * qps):
            due = start + slot / qps
            await until(due)
            requests.create_task(client.issue(MIX[slot % len(MIX)], due, samples, errors))
        await until(start + seconds)


def save(report, path):
    path.parent.mkdir(exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(report, indent=2) + "\n")
    tmp.replace(path)


async def windows(client, sample, qps, seconds, count, events, probe, rows, checkpoint):
    # Each window has its own counters. Pending responses and probes never gate the next slot.
    async def measure(start, index):
        await until(start)
        samples, errors, before = [], Counter(), events.copy()
        async with asyncio.TaskGroup() as group:
            group.create_task(load(client, start, seconds, qps, samples, errors))
            stats = [await asyncio.to_thread(sample)]
            for tick in range(1, seconds + 1):
                await until(start + tick)
                if tick == seconds:
                    changes = events - before
                stats.append(await asyncio.to_thread(sample))
            extra = await asyncio.to_thread(probe) if probe else {}
        samples.sort()
        def percentile(p):
            return round(samples[math.ceil(len(samples) * p / 100) - 1], 3) if samples else None
        row = dict(qps=qps, window=index + 1, success=len(samples), errors=sum(errors.values()),
                   failures=dict(errors), p50_ms=percentile(50), p95_ms=percentile(95), p99_ms=percentile(99),
                   sse=dict(changes), **resources(stats), **extra)
        rows.append(row)
        checkpoint()
        print(json.dumps(row), flush=True)

    start = time.monotonic()
    async with asyncio.TaskGroup() as group:
        for index in range(count):
            group.create_task(measure(start + seconds * index, index))


async def exercise(root, run, cache, child, port, token, mode, result, checkpoint, sample, container):
    client = Client(port, token)
    events = Counter()
    result.update(rows=[], warmup_failures={}, sse=events)
    debug, soak = mode == "debug", mode == "soak"
    def probe():
        return connections(child.pid, cache, root, run)

    try:
        async with asyncio.TaskGroup() as group:
            ready = [asyncio.Event() for _ in range(STREAMS)]
            tasks = [group.create_task(subscription(port, token, events, event)) for event in ready]
            for event in ready:
                await event.wait()
            if soak:
                await windows(client, sample, 100, 300, 24, events, probe, result["rows"], checkpoint)
            else:
                for qps in (0, 25, 100):
                    errors = Counter()
                    await load(client, time.monotonic(), 2 if debug else 30, qps, [], errors)
                    result["warmup_failures"][qps] = dict(errors)
                    await windows(client, sample, qps, 6 if debug else 270, 1, events,
                                  probe if debug and not container else None, result["rows"], checkpoint)
            for task in tasks:
                task.cancel()
    finally:
        client.close()
    if container:
        return
    if not soak:
        start = time.monotonic()
        tail = []
        for tick in range(1, (5 if debug else 900) + 1):
            await until(start + tick)
            if debug or tick > 870:
                tail.append(rss(child.pid))
        result["recovery_mib"] = round(statistics.median(tail), 2)
        print("recovery MiB", result["recovery_mib"], flush=True)
    else:
        memory = [row["rss_mib"] for row in result["rows"]]
        slope = statistics.linear_regression(range(24), memory).slope * 12
        result.update(first_30m_mib=statistics.median(memory[:6]), last_30m_mib=statistics.median(memory[-6:]),
                      slope_mib_hour=round(slope, 4))
    checkpoint()


def run_side(root, run, side, command, env, auth, mode, result, checkpoint, container=None):
    number = 12 if side == "kt" else 11
    if redis(number, "DBSIZE"):
        raise RuntimeError("Redis DB occupied")
    with reserve() as sock:
        port = sock.getsockname()[1]
    cache = Cache(run, number)
    try:
        start = time.monotonic()
        child = launch(root, side, command, run, cache, env, port, docker_name=container)
        try:
            result["ready_ms"] = startup(child, port, start)
            print(side, child.pid, "ready ms", result["ready_ms"], flush=True)
            login = dict(route="login", user="parity", pair="bench", case="bench")
            delta = []
            index = int(side == "rs")
            auth.response(index, login, auth.request(index, login, ["POST", "/user/login"], port), delta)
            if delta:
                raise RuntimeError("fixture login failed")
            token = auth.tokens[index]["bench"]["token"]
            with sampler(child, container) as sample:
                asyncio.run(exercise(root, run, cache, child, port, token, mode, result, checkpoint,
                                     sample, container))
        finally:
            try:
                if container and child.poll() is None:
                    # Spring can spend 30 s draining SSE before finishing shutdown.
                    subprocess.run(["docker", "stop", "-t", "60", container], timeout=70, check=True)
                    child.wait(timeout=5)
            finally:
                stop(child)
            print(side, "stopped", child.poll(), flush=True)
            if container:
                result["exit_code"] = child.returncode
    finally:
        remaining = cache.cleanup()
        print("Redis", number, remaining, flush=True)
        if remaining or cache.rejected:
            raise RuntimeError("Redis isolation failed")


def main(root, args):
    image = args.docker_image
    if image:
        endpoint = subprocess.check_output(
            ["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"], text=True).strip()
        if (args.mode == "soak" or image.startswith("-") or os.getenv("DOCKER_HOST")
                or not endpoint.startswith("unix:///")):
            raise ValueError("container compare/debug requires a local Docker Desktop context")
        platforms = subprocess.check_output(
            ["docker", "image", "inspect", "--format", "{{.Os}}/{{.Architecture}}", JDK, image],
            text=True).splitlines()
        if platforms != ["linux/arm64", "linux/arm64"]:
            raise ValueError("both benchmark images must be linux/arm64")
    if any(redis(n, "DBSIZE") for n in (12, 11)):
        raise RuntimeError("both isolated DBs must be empty")
    env = dict(SHARE_JWT_SECRET=secrets.token_hex(48), YUANHUB_CATALOG_READ_KEY=secrets.token_hex(32),
               YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode())
    auth = Auth(env["SHARE_JWT_SECRET"])
    jar = args.kotlin_jar.resolve()
    command = prepare_jar(root, jar)
    options, arena = production_options()
    command[1:1] = options
    Operators(auth, env, json.loads((HERE / "operator.json").read_text()), root)
    env["PARITY_SUITE"] = "sse"  # Both schedulers run the 15 s heartbeat.
    groups = [["rs"]] if args.mode == "soak" else [["kt", "rs"]]
    commands = {"kt": command, "rs": [TARGET / "release/yuanhub-server"]}
    settings = {"kt": dict(env, MALLOC_ARENA_MAX=arena), "rs": env}
    if image:
        groups = [["kt"], ["kt-prod", "rs"]]
        java = ["-v", f"{jar}:/app.jar:ro", JDK, "java"]
        commands = {"kt": [*java, *options, "-jar", "/app.jar"],
                    "kt-prod": [*java, "-XX:MaxRAMPercentage=25", "-jar", "/app.jar"],
                    "rs": [image]}
        settings["kt-prod"] = dict(env, MALLOC_ARENA_MAX="0")
    path = HERE / "reports" / f"steady-{'docker-' if image else ''}{args.mode}.json"
    report = dict(mode=args.mode, mix_per_50=Counter(MIX), streams=STREAMS, results={}, complete=False)
    def checkpoint():
        save(report, path)
    share = str(uuid.uuid4())
    for group in groups:
        run = secrets.token_hex(12)
        mongo(root, run, "list")
        work = root
        if image:
            work = root / run
            work.mkdir()
        print(args.mode, run, group, options, arena, flush=True)
        try:
            created = mongo(root, run, "seed", share, auth.fixture)
            if len(created) != 4 or any(mongo(root, run, "compare")):
                raise RuntimeError("unequal initial fixtures")
            for key in group:
                check_interrupt()
                result = report["results"][key] = {}
                side = "rs" if key == "rs" else "kt"
                run_side(work, run, side, commands[key], settings[key], auth, args.mode, result,
                         checkpoint, f"steady-{run}-{key}" if image else None)
        finally:
            print("removed", len(mongo(root, run, "drop")), "parity left",
                  mongo(root, run, "rehearsalList"), flush=True)
    report["complete"] = True
    checkpoint()
    return int(any(any(row["errors"] for row in result["rows"]) or any(result["warmup_failures"].values())
                   or result.get("exit_code", 0) not in (0, 143)
                   or result["sse"]["unexpected"] or result["sse"]["connect_failures"]
                   for result in report["results"].values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["debug", "compare", "soak"])
    parser.add_argument("--kotlin-jar", required=True, type=Path)
    parser.add_argument("--docker-image", help="Local Linux Rust image for debug/compare on Docker Desktop")
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupt)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        raise SystemExit(main(Path(directory), parser.parse_args()))
