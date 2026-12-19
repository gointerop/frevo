#!/usr/bin/env python3
"""The HAPI side of the server oracles of add-server-skeleton (design.md section 9).

    python harness/server-probe/run.py build              # docker build the probe image
    python harness/server-probe/run.py record             # record both corpora (and run server.oracle.001)
    python harness/server-probe/run.py self-test          # server.oracle.001: each corpus twice, compared
    python harness/server-probe/run.py probe-self-test    # server.oracle.003: probe with every provider vs the image
    python harness/server-probe/run.py case <id> ...      # run cases and print what would be recorded

Two corpora, two targets:

- harness/corpus/server-skeleton.yaml runs against the **live** pinned image, unmodified, with
  the starter's packaged configuration and nothing else (no environment, no arguments): the
  configuration Frevo's tests start `frevo` with.
- harness/corpus/server-probe.yaml runs against the **probe**: the same image with the
  ServerProbe bean of src/ loaded from /app/extra-classes/ through
  --hapi.fhir.custom-bean-packages=dev.frevo.harness.probe, which removes from RestfulServer
  every provider and interceptor wiring.yaml does not list and unsets the paging provider
  (server.oracle.002). A case with `server_args` runs in a probe started with those arguments
  added (server.address.*, server.metadata.014-b); cases are grouped by their arguments.

Requests are sent with harness/wire.py from a helper container that shares the HAPI container's
network namespace, so they reach HAPI from 127.0.0.1 as a Frevo test's requests reach Frevo,
with `Host: localhost:8080` unless the case sets its own. No container publishes a port. The
access logger's lines each request produced are taken from the HAPI container's standard output
(server.oracle.004).

The record, hapi-8.12.0-results.json, holds for every case its rules and every exchange: the
exact request sent and the answer received (status, the header list in order, the body bytes).
crates/frevo-server/tests/ sends the same requests to `frevo` and compares after the same
normalisation (harness/normalize.py WireNormalizer; tests/common/wire.rs). The probe also writes
the JVM's HashMap order table (hashmap-order.json, server.params.004), and record extracts HAPI's
OperationDefinition search parameters (operationdefinition-searchparams.json, server.metadata.014).

Every container carries the label dev.frevo.server-probe=1:
`docker ps -a --filter label=dev.frevo.server-probe=1` lists any a crashed run left behind.
"""

from __future__ import annotations

import base64
import json
import subprocess
import sys
import time
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
HARNESS = HERE.parent
REPO = HARNESS.parent
sys.path.insert(0, str(HARNESS))

import yaml  # noqa: E402

from normalize import WireNormalizer, access_lines  # noqa: E402
from recordio import pack, unpack  # noqa: E402

HAPI_IMAGE = "hapiproject/hapi:v8.12.0-2@sha256:0ff86aac4c7bd13a1ee226444a70263bb46ed1c28ef543c30a44f865b80ca04e"
HELPER_IMAGE = "rust:1-bookworm"
PROBE_TAG = "frevo-server-probe:local"
PROBE_ARGS = ["--hapi.fhir.custom-bean-packages=dev.frevo.harness.probe"]
LABEL = "dev.frevo.server-probe=1"
RECORD = HERE / "hapi-8.12.0-results.json"
HASHMAP = HERE / "hashmap-order.json"
SEARCHPARAMS = HERE / "operationdefinition-searchparams.json"
PROBE_SELF_TEST = HERE / "probe-self-test.json"
CORPORA = {"server-skeleton.yaml": "live", "server-probe.yaml": "probe"}
BASE = "http://localhost:8080/fhir"
STARTED = "ca.uhn.fhir.jpa.starter.Application      : Started Application in "


def docker(*args: str, check: bool = True, input: bytes | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(["docker", *args], check=check, capture_output=True, input=input)


def build() -> str:
    docker("build", "-q", "-t", PROBE_TAG, str(HERE))
    return docker("image", "inspect", PROBE_TAG, "--format", "{{.Id}}").stdout.decode().strip()


class Server:
    """A HAPI container and the helper container whose network namespace it shares."""

    def __init__(self, image: str, args: list[str], env: dict[str, str] | None = None, probe: bool = False):
        self.image, self.args, self.env, self.probe = image, args, env or {}, probe
        self.helper = self.cid = None

    def __enter__(self) -> "Server":
        tag = uuid.uuid4().hex[:8]
        self.helper = docker("run", "-d", "--label", LABEL, "--name", f"frevo-sp-helper-{tag}",
                             "--entrypoint", "sleep", HELPER_IMAGE, "infinity").stdout.decode().strip()
        docker("cp", str(HARNESS / "wire.py"), f"{self.helper}:/wire.py")
        create = ["create", "--label", LABEL, "--name", f"frevo-sp-{tag}", "--network", f"container:{self.helper}"]
        for k, v in self.env.items():
            create += ["-e", f"{k}={v}"]
        self.cid = docker(*create, self.image, *self.args).stdout.decode().strip()
        docker("start", self.cid)
        self.wait_ready()
        return self

    def __exit__(self, *exc) -> None:
        for c in (self.cid, self.helper):
            if c:
                docker("rm", "-f", c, check=False)

    def stdout_lines(self) -> list[str]:
        # complete lines only: a trailing "" (or a line still being written) must not be counted,
        # or the first line of the next request's output is taken for already seen
        text = docker("logs", self.cid).stdout.decode("utf-8", "replace")
        return text[: text.rfind("\n") + 1].split("\n")[:-1]

    def wait_ready(self, timeout: float = 300) -> None:
        deadline = time.monotonic() + timeout
        while True:
            out = "\n".join(self.stdout_lines())
            if "FREVO-PROBE FAILED" in out:
                raise RuntimeError("the probe failed:\n" + out[-4000:])
            if STARTED in out and (not self.probe or "FREVO-PROBE READY" in out):
                # A path outside the FHIR base: no access line, no CapabilityStatement generated.
                if self.send([{"target": "/frevo-harness-ready"}])[0]["status"] == 404:
                    return
            running = docker("inspect", "-f", "{{.State.Running}}", self.cid).stdout.decode().strip()
            if running != "true" or time.monotonic() > deadline:
                raise RuntimeError("HAPI did not start:\n" + out[-4000:])
            time.sleep(2)

    def send(self, reqs: list[dict]) -> list[dict]:
        r = docker("exec", "-i", self.helper, "python3", "/wire.py", "--port", "8080",
                   input=json.dumps(reqs).encode())
        return json.loads(r.stdout)

    def file(self, path: str) -> bytes | None:
        r = subprocess.run(["docker", "cp", f"{self.cid}:{path}", "-"], capture_output=True)
        if r.returncode != 0:
            return None
        import io
        import tarfile
        with tarfile.open(fileobj=io.BytesIO(r.stdout)) as t:
            m = t.getmembers()[0]
            return t.extractfile(m).read()


# ----------------------------------------------------------------------------------------
# corpora
# ----------------------------------------------------------------------------------------

def load(name: str) -> tuple[str, list[dict]]:
    text = (HARNESS / "corpus" / name).read_text(encoding="utf-8")
    doc = yaml.safe_load(text)
    if doc.get("transport") != "wire":
        raise SystemExit(f"{name}: not a wire corpus")
    return text, doc["cases"]


def wire_request(case: dict, req: dict) -> dict:
    """A corpus request as harness/wire.py sends it (design.md section 9 corpus fields)."""
    if "raw" in req:
        return {"raw": base64.b64encode(req["raw"].encode("latin-1")).decode()}
    if "raw_target" in req:
        target = req["raw_target"]
    else:
        path = req.get("path", "")
        target = path if case.get("root_path") or req.get("root_path") else "/fhir" + path
    out = {"method": req.get("method", "GET"), "target": target,
           "headers": [list(h) for h in req.get("headers", [])]}
    for k in ("version", "no_host", "gzip_body", "body_b64"):
        if k in req:
            out[k] = req[k]
    if "body" in req:
        b = req["body"]
        out["body"] = b if isinstance(b, str) else json.dumps(b, separators=(",", ":"))
    elif "body_parts" in req:
        # a body too long to write out (server.params.005-f, -g, .006-h): [[text, times], ...]
        # concatenated; the record holds the body sent, packed (harness/recordio.py)
        out["body"] = "".join(str(t) * int(n) for t, n in req["body_parts"])
    return out


def exchanges_of(case: dict) -> list[dict]:
    reqs = case.get("requests") or [case["request"]]
    return [{"wait_s": r.get("wait_s", 0), "request": wire_request(case, r)} for r in reqs]


def run_case(server: Server, case: dict) -> dict:
    logger = case.get("logger_name", "fhirtest.access")
    out = []
    for ex in exchanges_of(case):
        if ex["wait_s"]:
            time.sleep(ex["wait_s"])
        before = len(server.stdout_lines())
        resp = server.send([ex["request"]])[0]
        # The access line is written after the answer: wait until standard output is quiet.
        lines, quiet, deadline = server.stdout_lines(), 0, time.monotonic() + 5
        while quiet < 2 and time.monotonic() < deadline:
            time.sleep(0.25)
            now = server.stdout_lines()
            quiet = quiet + 1 if len(now) == len(lines) else 0
            lines = now
        new = [l for l in lines[before:] if l != ""]
        out.append({**ex, "response": readable(resp), "access_log": access_lines(new, logger), "stdout": new})
    if case.get("reset_cache"):
        server.send([{"target": "/fhir/metadata", "headers": [["Cache-Control", "no-cache"]]}])
    return out


def readable(resp: dict) -> dict:
    """A body that is UTF-8 text is kept as text (`body`, `body_gunzipped`), else as base64."""
    for k in ("body", "body_gunzipped"):
        b64 = resp.get(k + "_b64")
        if b64 is None:
            continue
        try:
            resp[k] = base64.b64decode(b64).decode("utf-8")
            del resp[k + "_b64"]
        except UnicodeDecodeError:
            pass
    return resp


def case_record(corpus: str, target: str, case: dict, exchanges: list[dict]) -> dict:
    return {
        "corpus": corpus, "target": target, "scenarios": case.get("scenarios", []),
        "server_args": case.get("server_args", []), "rules": case.get("normalize", []),
        "compare_access_log": bool(case.get("compare_access_log")),
        "access_log_masks": case.get("access_log_masks", []),
        "logger_name": case.get("logger_name", "fhirtest.access"),
        "deviation": case.get("deviation"), "expect_as": case.get("expect_as"),
        "exchanges": exchanges,
    }


def run_corpus(name: str, only: list[str] | None = None) -> dict[str, dict]:
    target = CORPORA[name]
    _, cases = load(name)
    if only:
        cases = [c for c in cases if c["id"] in only]
    groups: dict[tuple, list[dict]] = {}
    for c in cases:
        groups.setdefault(tuple(c.get("server_args", [])), []).append(c)
    results: dict[str, dict] = {}
    for args, group in groups.items():
        if target == "live":
            server = Server(HAPI_IMAGE, list(args))
        else:
            server = Server(PROBE_TAG, PROBE_ARGS + list(args), probe=True)
        with server:
            for c in group:
                results[c["id"]] = case_record(name, target, c, run_case(server, c))
                print(f"  {name}: {c['id']}: " + ", ".join(
                    str(e["response"]["status"]) for e in results[c["id"]]["exchanges"]), file=sys.stderr)
            # the probe writes the table at start-up whatever the cases are (server.params.004)
            if target == "probe" and not args:
                data = server.file("/tmp/frevo-probe/hashmap-order.json")
                if data:
                    HASHMAP.write_bytes(data)
    return results


# ----------------------------------------------------------------------------------------
# comparison (the same normalisation the Rust tests apply)
# ----------------------------------------------------------------------------------------

def body_of(resp: dict) -> bytes:
    """The body as compared: decompressed when the answer was gzipped (server.negotiate.014)."""
    for k in ("body_gunzipped", "body"):
        if resp.get(k) is not None:
            return resp[k].encode("utf-8")
        if resp.get(k + "_b64") is not None:
            return base64.b64decode(resp[k + "_b64"])
    return b""


def normalised(rec: dict, side: str = "hapi") -> list[dict]:
    n = WireNormalizer(rec["rules"], BASE, side)
    out = []
    for ex in rec["exchanges"]:
        r = ex["response"]
        if r.get("error"):
            out.append({"transport_error": True})
            continue
        out.append(n.exchange(r["status"], r["headers"], body_of(r), ex["access_log"],
                              rec["access_log_masks"], rec["compare_access_log"]))
    return out


def compare(a: dict[str, dict], b: dict[str, dict], label: str) -> list[str]:
    bad = []
    for cid in sorted(a):
        if cid not in b:
            continue
        na, nb = normalised(a[cid]), normalised(b[cid])
        if na != nb:
            bad.append(cid)
            print(f"{label}: {cid} differs", file=sys.stderr)
            for x, y in zip(na, nb):
                if x != y:
                    print(json.dumps(x, ensure_ascii=False)[:1500], file=sys.stderr)
                    print(json.dumps(y, ensure_ascii=False)[:1500], file=sys.stderr)
    return bad


def dump(record: dict) -> str:
    """Compact JSON, one case per line, long bodies packed (harness/recordio.py)."""
    import copy
    record = pack(copy.deepcopy(record))
    cases = record.pop("cases")
    head = json.dumps(record, ensure_ascii=False, separators=(",", ":"))[:-1]
    lines = [head + ',"cases":{']
    items = sorted(cases.items())
    for i, (k, v) in enumerate(items):
        lines.append(json.dumps(k) + ":" + json.dumps(v, ensure_ascii=False, separators=(",", ":"))
                     + ("," if i < len(items) - 1 else ""))
    lines.append("}}")
    return "\n".join(lines) + "\n"


def searchparams(results: dict[str, dict]) -> None:
    rec = results.get("server.metadata.014-a")
    if not rec:
        return
    doc = json.loads(body_of(rec["exchanges"][0]["response"]))
    od = doc["rest"][0]["resource"][0]
    SEARCHPARAMS.write_text(json.dumps({
        "comment": "HAPI 8.12.0's CapabilityStatement entry for OperationDefinition as the server probe "
                   "serves it (server.metadata.014, case server.metadata.014-a), extracted by "
                   "harness/server-probe/run.py record. Do not edit.",
        "type": od["type"], "supportedProfile": od.get("supportedProfile"),
        "searchParam": od.get("searchParam", [])}, indent=1, ensure_ascii=False) + "\n",
        encoding="utf-8", newline="\n")


def cmd_record(only: list[str] | None) -> int:
    probe = build()
    first: dict[str, dict] = {}
    second: dict[str, dict] = {}
    corpora = {}
    for name in CORPORA:
        corpora[name] = load(name)[0]
        first.update(run_corpus(name, only))
        second.update(run_corpus(name, only))
    differing = compare(first, second, "self-test (server.oracle.001)")
    record = {}
    if only and RECORD.exists():
        record = unpack(json.loads(RECORD.read_text(encoding="utf-8")))
        record["cases"].update(first)
        prev = set(record.get("self_test", {}).get("differing", [])) - set(only)
        differing = sorted(prev | set(differing))
    else:
        record["cases"] = first
    record.update({
        "comment": "Recorded by harness/server-probe/run.py from the pinned HAPI image. Do not edit.",
        "image": HAPI_IMAGE, "probe_image": probe,
        "wiring": (HERE / "wiring.yaml").read_text(encoding="utf-8"),
        "corpora": corpora,
        "self_test": {"oracle": "server.oracle.001", "runs": 2, "cases": len(record["cases"]),
                      "differing": differing},
    })
    record["cases"] = record.pop("cases")
    RECORD.write_text(dump(record), encoding="utf-8", newline="\n")
    searchparams(record["cases"])
    print(f"wrote {RECORD}; self-test differing: {differing}", file=sys.stderr)
    return 0


def cmd_self_test() -> int:
    build()
    bad = []
    for name in CORPORA:
        bad += compare(run_corpus(name), run_corpus(name), "server.oracle.001")
    print(f"server.oracle.001: {len(bad)} differing", file=sys.stderr)
    return 1 if bad else 0


def cmd_probe_self_test() -> int:
    """server.oracle.003: the probe with every provider kept answers like the unmodified image."""
    build()
    _, cases = load("server-skeleton.yaml")
    live = run_corpus("server-skeleton.yaml")
    probe: dict[str, dict] = {}
    with Server(PROBE_TAG, PROBE_ARGS, env={"FREVO_PROBE_WIRING": "/app/probe/wiring-all.yaml"}, probe=True) as s:
        for c in cases:
            probe[c["id"]] = case_record("server-skeleton.yaml", "probe-all", c, run_case(s, c))
    bad = compare(live, probe, "server.oracle.003")
    print(f"server.oracle.003: {len(bad)}/{len(cases)} differing: {bad}", file=sys.stderr)
    PROBE_SELF_TEST.write_text(json.dumps({
        "comment": "server.oracle.003, written by harness/server-probe/run.py probe-self-test: the probe "
                   "with wiring-all.yaml against the unmodified image, every case of server-skeleton.yaml. "
                   "Do not edit.",
        "image": HAPI_IMAGE, "corpus": load("server-skeleton.yaml")[0],
        "cases": len(cases), "differing": bad}, indent=1, ensure_ascii=False) + "\n",
        encoding="utf-8", newline="\n")
    return 1 if bad else 0


def main(argv: list[str]) -> int:
    if not argv:
        print(__doc__)
        return 2
    cmd = argv[0]
    if cmd == "build":
        print(build())
        return 0
    if cmd == "record":
        return cmd_record(argv[1:] or None)
    if cmd == "self-test":
        return cmd_self_test()
    if cmd == "probe-self-test":
        return cmd_probe_self_test()
    if cmd == "case":
        build()
        res = {}
        for name in CORPORA:
            res.update(run_corpus(name, argv[1:]))
        print(json.dumps(res, indent=1, ensure_ascii=False))
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
