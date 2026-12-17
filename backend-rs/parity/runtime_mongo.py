"""X4 loopback relay. Inspect command boundaries, never persist payloads or session IDs."""
import socket
import socketserver
import struct
import threading
import zlib

from isolation import HOST


def packet(stream):
    header = stream.read(16)
    if len(header) != 16:
        raise EOFError
    length, _, _, opcode = struct.unpack("<iiii", header)
    if not 16 <= length <= 48_000_000:
        raise ValueError("bad message size")
    body = stream.read(length-16)
    if len(body) != length-16:
        raise EOFError
    raw = header + body
    if opcode == 2012:
        opcode, size, method = struct.unpack_from("<iiB", body)
        if method != 2 or not 0 <= size <= 48_000_000:
            raise ValueError("unexpected compressor")
        body = zlib.decompress(body[9:])
        if len(body) != size:
            raise ValueError("bad uncompressed size")
    return raw, opcode, body


def transaction(body):
    # Both drivers send lsid.id as a subtype-4 UUID and txnNumber as int64.
    sid = body.partition(b"\x03lsid\0")[2].partition(b"\x05id\0\x10\0\0\0\x04")[2][:16]
    number = body.partition(b"\x12txnNumber\0")[2][:8]
    return (sid, number) if len(sid) == 16 and len(number) == 8 else None


class Relay(socketserver.StreamRequestHandler):
    def handle(self):
        server = self.server
        try:
            with socket.create_connection((HOST, 27017), timeout=5) as upstream, upstream.makefile("rb") as replies:
                upstream.settimeout(45)
                while True:
                    request, opcode, body = packet(self.rfile)
                    if server.offline:
                        server.refused += 1
                        return
                    cmd = body[10:].partition(b"\0")[0].lower() if opcode == 2013 else b""
                    if cmd == b"findandmodify" and b"hub_beta_campaign\0" in body:
                        server.beta += 1
                        if not server.release.is_set():
                            server.blocked.set()
                            if not server.release.wait(55):
                                raise ValueError("maintenance gate timed out")
                    if cmd == b"insert" and b"recruitment_requests\0" in body and server.armed:
                        server.target = transaction(body)
                    lose = (cmd == b"committransaction" and server.armed and server.target is not None
                            and transaction(body) == server.target)
                    upstream.sendall(request)
                    if opcode == 2013 and body[0] & 2:  # moreToCome, no response
                        continue
                    while True:
                        reply, kind, data = packet(replies)
                        if lose:
                            if b"\x01ok\0"+struct.pack("<d", 1.) not in data or b"writeConcernError\0" in data:
                                raise ValueError("commit was not acknowledged")
                            server.lost += 1
                            return
                        self.request.sendall(reply)
                        if kind != 2013 or not data[0] & 2:  # awaitable hello may stream
                            break
        except (EOFError, OSError):
            pass
        except (ValueError, struct.error, zlib.error):
            server.failed = True


class MongoRelay(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self):
        super().__init__((HOST, 0), Relay)
        self.armed = self.offline = self.failed = False
        self.target = None
        self.beta = self.refused = self.lost = 0
        self.blocked, self.release = threading.Event(), threading.Event()
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def cleanup(self):
        self.release.set()
        self.shutdown()
        self.server_close()
        if self.failed:
            raise RuntimeError("Mongo relay failed")
