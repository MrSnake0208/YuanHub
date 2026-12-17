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
                    fault = server.read_fault
                    if (fault and cmd in (b"find", b"aggregate") and cmd == fault[0]
                            and body[9:10] == b"\x02" and body[15+len(cmd):].partition(b"\0")[0] == fault[1]
                            and fault[2] in body):
                        # Non-retryable OP_MSG command error. No mutation or global failpoint.
                        server.read_hits += 1
                        fields = b"\x01ok\0"+bytes(8)+b"\x10code\0"+struct.pack("<i",2)
                        fields += b"\x02errmsg\0"+struct.pack("<i",7)+b"parity\0\0"
                        data = bytes(5)+struct.pack("<i",4+len(fields))+fields
                        self.request.sendall(struct.pack("<iiii",16+len(data),1,
                            struct.unpack_from("<i",request,4)[0],2013)+data)
                        continue
                    if cmd == b"findandmodify" and b"hub_beta_campaign\0" in body:
                        server.beta += 1
                        if not server.release.is_set():
                            server.blocked.set()
                            if not server.release.wait(55):
                                raise ValueError("maintenance gate timed out")
                    lose = server.intercept(cmd, body)
                    upstream.sendall(request)
                    if opcode == 2013 and body[0] & 2:  # moreToCome, no response
                        continue
                    while True:
                        reply, kind, data = packet(replies)
                        if lose:
                            if b"\x01ok\0"+struct.pack("<d", 1.) not in data or b"writeConcernError\0" in data:
                                raise ValueError("commit was not acknowledged")
                            if b"writeErrors\0" in data:
                                raise ValueError("write was not acknowledged")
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
        self.read_fault = None
        self.read_hits = 0
        self.collection = b"recruitment_requests"
        self.target = None
        self.hold = False
        self.kind = None
        self.at_commit = threading.Event()
        self.forward = threading.Event()
        self.beta = self.refused = self.lost = 0
        self.blocked, self.release = threading.Event(), threading.Event()
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def arm(self, collection, hold=False):
        self.target = self.kind = None
        self.collection = collection.encode()
        self.lost = 0
        self.forward.clear()
        self.at_commit.clear()
        self.hold = hold
        self.armed = True

    def intercept(self, cmd, body):
        if not self.armed:
            return False
        # The first BSON field carries the collection name. Never match embedded text.
        write = (cmd in (b"insert", b"update", b"findandmodify", b"delete")
                 and body[9:10] == b"\x02"
                 and body[15+len(cmd):].partition(b"\0")[0] == self.collection)
        if not write and cmd != b"committransaction":
            return False
        key = transaction(body)
        if write and self.target is None:
            if b"\x08autocommit\0\x00" in body:
                if key is None:
                    raise ValueError("transaction without identity")
                self.target, self.kind = key, "commit"
            elif not self.hold:
                self.target, self.kind = key or False, "write"
        if self.kind == "write":
            return write and (key == self.target or self.target is False and self.lost == 0)
        if self.kind != "commit" or cmd != b"committransaction" or key != self.target:
            return False
        if self.hold:
            self.at_commit.set()
            if not self.forward.wait(12):
                raise ValueError("commit gate timed out")
            return False
        return True

    def cleanup(self):
        self.forward.set()
        self.release.set()
        self.shutdown()
        self.server_close()
        if self.failed:
            raise RuntimeError("Mongo relay failed")
