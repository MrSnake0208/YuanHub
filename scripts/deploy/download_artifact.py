"""Fetch a public YuanHub Actions ZIP using its trusted GitHub metadata.

Standalone only. Does not extract, install, or activate the artifact.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import tempfile
import threading
import time

MIB = 1024 * 1024
PROBE = MIB // 4
MIRRORS = ('gh-proxy.org', 'gh-proxy.com')


class DownloadError(Exception):
    pass


class Downloader:
    def __init__(self, args):
        self.args = args
        self.path = (f'/https://github.com/MrSnake0208/YuanHub/actions/runs/'
                     f'{args.run_id}/artifacts/{args.artifact_id}')
        self.start = time.monotonic()
        self.deadline = self.start + args.timeout
        self.local = threading.local()
        self.connections = []
        self.lock = threading.Lock()
        self.stats = {}
        self.retries = 0
        self.cancel = threading.Event()

    def remaining(self):
        left = self.deadline - time.monotonic()
        if left <= 0 or self.cancel.is_set():
            raise DownloadError('download stopped or timed out')
        return left

    def request(self, host, start, stop, write_at, probe=False, whole=False):
        """Stream exactly [start, stop), rejecting redirects and mismatched ranges."""
        self.remaining()
        if not hasattr(self.local, 'clients'):
            self.local.clients = {}
        clients = self.local.clients
        if host not in clients:
            clients[host] = http.client.HTTPSConnection(host, timeout=5)
            with self.lock:
                self.connections.append(clients[host])
        conn = clients[host]
        before = time.monotonic()
        headers = {'User-Agent': 'YuanHub-download/1', 'Accept-Encoding': 'identity'}
        if not whole:
            headers['Range'] = f'bytes={start}-{stop - 1}'
        try:
            if conn.sock is None:
                conn.timeout = min(5, self.remaining())
                conn.connect()
            conn.sock.settimeout(min(10, self.remaining()))
            conn.request('GET', self.path, headers=headers)
            response = conn.getresponse()
            if probe and response.status == 200:
                conn.close()
                return None  # Retry as a single stream only if no mirror supports ranges.
            if response.status != (200 if whole else 206):
                raise DownloadError(f'unexpected HTTP {response.status}')
            expected = f'bytes {start}-{stop - 1}/{self.args.size}'
            if not whole and response.getheader('Content-Range') != expected:
                raise DownloadError('invalid Content-Range')
            if response.getheader('Content-Encoding', 'identity') != 'identity':
                raise DownloadError('unexpected content encoding')
            if response.length is not None and response.length != stop - start:
                raise DownloadError('incorrect Content-Length')
            offset = start
            while offset < stop:
                left = self.remaining()
                if conn.sock is not None:
                    conn.sock.settimeout(min(left, 10))
                chunk = response.read1(min(PROBE, stop - offset))
                if not chunk:
                    raise DownloadError('truncated response')
                write_at(offset, chunk)
                offset += len(chunk)
            if response.read(1):
                raise DownloadError('oversized response')
            return time.monotonic() - before
        except (http.client.HTTPException, OSError, DownloadError) as exc:
            conn.close()
            reason = str(exc) if isinstance(exc, DownloadError) else type(exc).__name__
            raise DownloadError(f'{host}: {reason}') from exc

    def probe(self, host):
        buf = bytearray()
        try:
            duration = self.request(host, 0, min(PROBE, self.args.size),
                                    lambda _, data: buf.extend(data), probe=True)
        except DownloadError as exc:
            print(f'probe failed: {exc}', flush=True)
            return None
        print(f'probe {host}: {duration:.3f}s' if duration is not None else
              f'probe {host}: no range support', flush=True)
        return host, duration, buf

    def fetch(self, file, pool):
        # Each segment has one writer. A retry rewrites its entire range.
        # The file stays private until a whole-file digest check succeeds.
        def write_at(offset, data):
            with self.lock:
                file.seek(offset)
                file.write(data)

        hosts = [self.args.mirror] if self.args.mirror else MIRRORS
        results = [r for r in pool.map(self.probe, hosts) if r]
        ranged = [r for r in results if r[1] is not None]
        if not self.args.ordered_mirrors:
            ranged.sort(key=lambda r: r[1])
        self.probe_time = time.monotonic() - self.start
        if not ranged:
            for host, _, _ in results:
                try:
                    self.request(host, 0, self.args.size, write_at, whole=True)
                    self.stats[host] = self.args.size
                    return
                except DownloadError as exc:
                    print(f'single stream failed: {exc}', flush=True)
            raise DownloadError('no usable mirror')

        primary, _, prefix = ranged[0]
        file.write(prefix)
        self.stats[primary] = len(prefix)
        if len(prefix) == self.args.size:
            return
        left = self.args.size - len(prefix)
        part = left if self.args.workers == 1 else min(
            self.args.part_mib * MIB, (left + self.args.workers - 1) // self.args.workers)
        starts = iter(range(len(prefix), self.args.size, part))
        preferred = 0
        rates = {}

        def worker(index):
            nonlocal preferred
            # A quick 256 KiB probe may hide a slow sustained transfer. Let one
            # worker measure the alternative on useful data, never duplicate it.
            try_alternate = not self.args.ordered_mirrors and index == 1 and len(ranged) > 1
            while not self.cancel.is_set():
                with self.lock:
                    start = next(starts, None)
                    route = 1 if try_alternate else preferred
                    try_alternate = False
                if start is None:
                    return
                stop = min(start + part, self.args.size)
                for attempt in range(3):
                    host = ranged[route][0]
                    try:
                        seconds = self.request(host, start, stop, write_at)
                    except DownloadError as exc:
                        if attempt == 2:
                            self.cancel.set()
                            raise
                        with self.lock:
                            self.retries += 1
                            # Stop sending new work to a failed probe winner.
                            rates.pop(route, None)
                            route = (route + 1) % len(ranged)
                            preferred = route
                        print(f'retrying offset {start}: {exc}', flush=True)
                        continue
                    with self.lock:
                        self.stats[host] = self.stats.get(host, 0) + stop - start
                        rate = (stop - start) / max(seconds, 0.001)
                        rates[route] = (rates.get(route, rate) + rate) / 2
                        if not self.args.ordered_mirrors and len(rates) == len(ranged):
                            preferred = max(rates, key=rates.get)
                    break

        futures = [pool.submit(worker, i) for i in range(self.args.workers)]
        for future in futures:
            future.result()

    def run(self, file):
        try:
            with ThreadPoolExecutor(max_workers=max(2, self.args.workers)) as pool:
                self.fetch(file, pool)
        finally:
            for conn in self.connections:
                conn.close()
        fetched = time.monotonic()
        if file.seek(0, os.SEEK_END) != self.args.size or sum(self.stats.values()) != self.args.size:
            raise DownloadError('incomplete artifact')
        file.seek(0)
        digest = hashlib.sha256()
        while chunk := file.read(MIB):
            digest.update(chunk)
        if digest.hexdigest() != self.args.sha256:
            raise DownloadError('SHA-256 mismatch, discarding artifact')
        return dict(run_id=self.args.run_id, artifact_id=self.args.artifact_id,
                    bytes=self.args.size, sha256=digest.hexdigest(), workers=self.args.workers,
                    probe_s=round(self.probe_time, 3), transfer_s=round(fetched - self.start - self.probe_time, 3),
                    total_s=round(time.monotonic() - self.start, 3), retries=self.retries, sources=self.stats)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('run-id', 'artifact-id', 'size'):
        parser.add_argument('--' + key, required=True, type=int)
    parser.add_argument('--sha256', required=True, help='SHA-256 of the Actions ZIP from GitHub')
    parser.add_argument('--workers', type=int, choices=range(1, 7), default=4)
    parser.add_argument('--part-mib', type=int, choices=(1, 2, 4, 8, 16, 32), default=4)
    parser.add_argument('--timeout', type=int, default=150)
    routing = parser.add_mutually_exclusive_group()
    routing.add_argument('--mirror', choices=MIRRORS, help='Pin one mirror for a controlled measurement')
    routing.add_argument('--ordered-mirrors', action='store_true', help='Prefer gh-proxy.org, fail over on errors')
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--benchmark', action='store_true', help='Discard verified bytes after timing')
    mode.add_argument('--output', type=Path, help='New ZIP path, never overwrite an existing file')
    args = parser.parse_args()
    args.sha256 = args.sha256.removeprefix('sha256:')
    if min(args.run_id, args.artifact_id, args.size, args.timeout) <= 0 or not re.fullmatch('[0-9a-f]{64}', args.sha256):
        parser.error('positive identifiers, size, timeout and a valid SHA-256 are required')
    if args.benchmark:
        with tempfile.TemporaryFile() as file:
            result = Downloader(args).run(file)
    else:
        if os.path.lexists(args.output):
            parser.error('output already exists')
        with tempfile.NamedTemporaryFile(dir=args.output.parent) as file:
            result = Downloader(args).run(file)
            os.link(file.name, args.output)
    print(json.dumps(result), flush=True)


if __name__ == '__main__':
    try:
        main()
    except (DownloadError, OSError) as exc:
        raise SystemExit(f'download failed: {exc}')
