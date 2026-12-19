#!/usr/bin/env python3
"""A wire-level HTTP/1.x client for the server oracles (add-server-skeleton, design.md section 9).

`urllib` cannot send what these oracles need to send, nor show what they need to see: a
request target sent byte for byte (`raw_target`, `"<>[\\]^`{|}` unescaped, absolute form),
methods such as `TRACK` or `FOO`, HTTP/1.0, repeated request headers, a gzipped body, a
response header list in order with its repetitions (three `Vary` lines), the exact body
bytes of a pretty-printed answer, and a `3xx` answer that is never followed
(server.oracle.005). This client writes the request itself and reads the answer itself.

Standard library only, Python 3.11 or later: it also runs inside the helper container that
shares a HAPI container's network namespace (`harness/server-probe/run.py`,
`harness/config-roundtrip/run.py`), so requests reach HAPI from 127.0.0.1, which is inside
Spring's default internal-proxy ranges (server.address.008), exactly as a Frevo test's
requests reach Frevo.

A request is a JSON object:

    method       "GET" (default), any token, sent as given
    target       the request target, sent as given (UTF-8 encoded): "/fhir/metadata?x=a|b"
    version      "HTTP/1.1" (default) or "HTTP/1.0"
    headers      [[name, value], ...] in order; `Host` is added first unless one is given
                 (value "localhost:8080" by default, so every side derives the same base)
    no_host      true: send no Host header at all
    body         text body (UTF-8)
    body_b64     binary body, base64
    gzip_body    true: gzip the body before sending
    raw          the whole request, base64: sent exactly, nothing added
    timeout      seconds (default 30)

A response is a JSON object: status, reason, version, headers [[name, value], ...] as
received, body_b64 (the body bytes exactly as framed on the wire, after de-chunking),
body_gunzipped_b64 (when Content-Encoding is gzip), error (transport failure, else null).

    python harness/wire.py --port 8080 < requests.json > responses.json
"""

from __future__ import annotations

import argparse
import base64
import gzip
import json
import socket
import sys
import time

DEFAULT_HOST_HEADER = "localhost:8080"


def build(req: dict) -> bytes:
    if req.get("raw") is not None:
        return base64.b64decode(req["raw"])
    method = req.get("method", "GET")
    target = req.get("target", "/")
    version = req.get("version", "HTTP/1.1")
    headers = [list(h) for h in req.get("headers", [])]
    body = b""
    if req.get("body_b64") is not None:
        body = base64.b64decode(req["body_b64"])
    elif req.get("body") is not None:
        body = req["body"].encode("utf-8")
    if req.get("gzip_body"):
        body = gzip.compress(body, mtime=0)
    names = {h[0].lower() for h in headers}
    if "host" not in names and not req.get("no_host"):
        headers.insert(0, ["Host", DEFAULT_HOST_HEADER])
    if (body or req.get("body") is not None or req.get("body_b64") is not None) \
            and "content-length" not in names and "transfer-encoding" not in names:
        headers.append(["Content-Length", str(len(body))])
    head = f"{method} {target} {version}\r\n".encode("utf-8")
    for name, value in headers:
        head += f"{name}: {value}\r\n".encode("latin-1")
    return head + b"\r\n" + body


class Reader:
    def __init__(self, sock: socket.socket):
        self.sock = sock
        self.buf = b""
        self.eof = False

    def fill(self) -> bool:
        if self.eof:
            return False
        chunk = self.sock.recv(65536)
        if not chunk:
            self.eof = True
            return False
        self.buf += chunk
        return True

    def line(self) -> bytes:
        while b"\r\n" not in self.buf:
            if not self.fill():
                raise EOFError("connection closed inside a line")
        i = self.buf.index(b"\r\n")
        out, self.buf = self.buf[:i], self.buf[i + 2:]
        return out

    def exactly(self, n: int) -> bytes:
        while len(self.buf) < n:
            if not self.fill():
                raise EOFError(f"connection closed after {len(self.buf)} of {n} body bytes")
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def rest(self) -> bytes:
        while self.fill():
            pass
        out, self.buf = self.buf, b""
        return out


def read_response(sock: socket.socket, method: str) -> dict:
    r = Reader(sock)
    while True:
        status_line = r.line().decode("latin-1")
        version, _, rest = status_line.partition(" ")
        code, _, reason = rest.partition(" ")
        status = int(code)
        headers = []
        while True:
            line = r.line()
            if line == b"":
                break
            name, _, value = line.decode("latin-1").partition(":")
            headers.append([name, value.strip(" \t")])
        if 100 <= status < 200 and status != 101:
            continue  # an interim answer; the final one follows
        break
    lower = {}
    for n, v in headers:
        lower.setdefault(n.lower(), v)
    if method.upper() == "HEAD" or status in (204, 304) or 100 <= status < 200:
        body = b""
    elif "chunked" in lower.get("transfer-encoding", "").lower():
        body = b""
        while True:
            size = int(r.line().split(b";")[0].strip(), 16)
            if size == 0:
                while r.line() != b"":
                    pass
                break
            body += r.exactly(size)
            r.line()
    elif "content-length" in lower:
        body = r.exactly(int(lower["content-length"]))
    else:
        body = r.rest()
    out = {"status": status, "reason": reason, "version": version, "headers": headers,
           "body_b64": base64.b64encode(body).decode("ascii"), "error": None}
    if lower.get("content-encoding", "").strip().lower() == "gzip" and body:
        try:
            out["body_gunzipped_b64"] = base64.b64encode(gzip.decompress(body)).decode("ascii")
        except OSError as e:
            out["body_gunzipped_b64"] = None
            out["gunzip_error"] = str(e)
    return out


def send(host: str, port: int, req: dict) -> dict:
    data = build(req)
    method = req.get("method", "GET")
    if req.get("raw") is not None:
        method = data.split(b" ", 1)[0].decode("latin-1")
    t0 = time.perf_counter()
    try:
        with socket.create_connection((host, port), timeout=req.get("timeout", 30)) as s:
            s.sendall(data)
            out = read_response(s, method)
    except (OSError, EOFError, ValueError) as e:
        out = {"status": 0, "reason": "", "version": "", "headers": [], "body_b64": "",
               "error": f"{type(e).__name__}: {e}"}
    out["elapsed_ms"] = round((time.perf_counter() - t0) * 1000, 1)
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=8080)
    ap.add_argument("--wait", type=float, default=0.0,
                    help="first wait up to this many seconds for GET /fhir/metadata to answer 200")
    args = ap.parse_args()
    if args.wait:
        deadline = time.monotonic() + args.wait
        while True:
            r = send(args.host, args.port, {"target": "/fhir/metadata"})
            if r["status"] == 200:
                break
            if time.monotonic() > deadline:
                print(json.dumps({"error": "not ready"}))
                return 1
            time.sleep(2)
    reqs = json.load(sys.stdin)
    single = isinstance(reqs, dict)
    out = [send(args.host, args.port, r) for r in ([reqs] if single else reqs)]
    json.dump(out[0] if single else out, sys.stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main())
