#!/usr/bin/python3 -I
import http.server
import json
import os
from pathlib import Path
import runpy
import signal
import sys
import threading
import time

env = os.environ
root = Path.cwd()
guard = runpy.run_path("shared/bin/rust-feature-guard.py")
slot = "blue" if env["SERVER_PORT"] == "8080" else "green"
target = guard["permitted"](root, slot)
info = (guard["slot_approval"](root, target) if target else guard["approved"](root))[1]
mode = env["YUANHUB_PRODUCT_VERSION"]
if mode == "exit":
    sys.exit(1)
if mode == "delay":
    time.sleep(2)
if mode == "restart":
    time.sleep(8)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/actuator/health/readiness":
            data = dict(status="DOWN" if mode == "timeout" else "UP")
        else:
            if mode == "gap" and self.headers.get("X-Drill") and self.headers.get("X-Release-Metadata"):
                Path("logs/public-probe").touch()
                time.sleep(3)
            bad = mode == "mismatch" or (mode == "public" and self.headers.get("X-Drill"))
            data = dict(status_code=200, data=dict(backend_version="wrong" if bad else env["YUANHUB_BACKEND_VERSION"],
                        backend_commit=Path("/drill/commit").read_text(), product_version=mode, **info))
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())

    def log_message(self, *args):
        pass


def stop(*_):
    if mode == "slow":
        time.sleep(2)
    if mode == "hang":
        time.sleep(10)
    sys.exit(1 if mode == "bad-drain" else 0)


signal.signal(signal.SIGTERM, stop)
for key in ("SERVER_PORT", "MANAGEMENT_SERVER_PORT"):
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", int(env[key])), Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
signal.pause()
