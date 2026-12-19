#!/usr/bin/env python3
"""The HAPI side of the config-roundtrip oracle: build, inspect, run, record, self-test.

    python harness/config-roundtrip/run.py inspect      # check the pinned image (versions, application files)
    python harness/config-roundtrip/run.py build        # docker build the probe image
    python harness/config-roundtrip/run.py record       # run every case, write hapi-8.12.0-results.json
    python harness/config-roundtrip/run.py record server.  # re-record the selected cases into the record
    python harness/config-roundtrip/run.py self-test    # run every case twice, compare (config.oracle.002)
    python harness/config-roundtrip/run.py schema       # print the bean-property schema of the starter's classes
    python harness/config-roundtrip/run.py case <id>    # run one case and print what was recorded

`record` and `self-test` run `inspect` and `build` first and stop if `inspect` fails
(tasks.md task 1: the build fails if spring-boot, spring-core or snakeyaml in
WEB-INF/lib is not the version the spec delta was measured with). `--diagnostic`
runs anyway and writes target/diagnostic-results.json instead of the committed record;
a diagnostic file is evidence for an owner decision, never the oracle.

Requires Docker with the pinned image available. Every case runs in a fresh container
of the probe image, through the image's own ENTRYPOINT (PropertiesLauncher), with the
working directory /app (the image's WORKDIR), the case's files copied into /app, its
root/ files copied to /, the image's environment plus the case's variables, and the
case's arguments. Standard output and standard error are captured separately.

Two runners (review.md finding 1, owner decision 2026-11-22). The probe runner
(loader.main=dev.frevo.harness.config.ConfigRoundtrip) is what a case's document, reads,
gates and properties come from; every case runs it. A case the probe fails is run a
second time by the application runner: the unchanged pinned image itself, whose
PropertiesLauncher starts the war's own Start-Class, ca.uhn.fhir.jpa.starter.Application,
with the same files, environment and arguments. Its failure output is what HAPI prints,
so it is the case's recorded result ("runner": "application"); the probe's own failure is
kept beside it under "probe". A case the application runner does not fail (it starts the
server) is listed under "runner_disagreements" and keeps the probe's result, flagged.

Every case the probe passes is run by the application runner too (review.md, fifth review,
finding 1): the probe's run stays its record, and the real Application's outcome is kept
under "application" (started, or exit status and config lines). The cases where that run
fails are listed under "application_failures", the reverse of "runner_disagreements". A
real Application has started the server when it prints Spring Boot's start line and is
still running APPLICATION_SETTLE seconds later, or is still running after
APPLICATION_TIMEOUT seconds (the 600 s safeguard); it is then killed. Every container
carries the label dev.frevo.config-roundtrip=1.
"""

from __future__ import annotations

import concurrent.futures
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
CASES = HERE / "cases"
PACKAGED = HERE / "packaged"
TARGET = HERE / "target"
RECORD = HERE / "hapi-8.12.0-results.json"
sys.path.insert(0, str(HERE.parent))
from recordio import pack, unpack  # noqa: E402  (long response bodies, server.* cases)
DIAGNOSTIC = TARGET / "diagnostic-results.json"

HAPI_IMAGE = "hapiproject/hapi:v8.12.0-2@sha256:0ff86aac4c7bd13a1ee226444a70263bb46ed1c28ef543c30a44f865b80ca04e"
PROBE_TAG = "frevo-config-roundtrip:local"

# proposal.md Risk 1: the versions the spec delta's THEN clauses were measured with.
# Re-pinned in reference/PINS.md (#38, #40): Spring Framework 6.2.19 is what the image ships.
EXPECTED_JARS = {
    "spring-boot": "3.5.14",
    "spring-core": "6.2.19",
    "spring-beans": "6.2.19",
    "spring-context": "6.2.19",
    "spring-aop": "6.2.19",
    "spring-expression": "6.2.19",
    # add-server-skeleton (proposal "Prerequisites", item 4): CorsConfiguration, DefaultCorsProcessor and
    # ForwardedHeaderUtils are ported from spring-web 6.2.19; the image must ship that version.
    "spring-web": "6.2.19",
    "snakeyaml": "2.4",
    "slf4j-api": "2.0.16",
}
# Must be absent from WEB-INF/lib (the image ships no spring-jcl jar).
ABSENT_JARS = ["spring-jcl"]
# Reported, not enforced: the rest of the probe's class path (design.md section 2).
REPORTED_JARS = [
    "spring-boot-autoconfigure", "logback-classic", "logback-core", "jul-to-slf4j", "jackson-core",
    "hapi-fhir-base", "hapi-fhir-storage", "hapi-fhir-jpaserver-model", "org.hl7.fhir.r4",
    "org.hl7.fhir.utilities", "cqf-fhir-cql", "cqf-fhir-utility", "cql-to-elm-jvm",
]
PACKAGED_FILES = ["application.yaml", "application-cds.yaml", "application-elastic.yaml"]
APPLICATION_FILE = re.compile(r"^(config/)?application[^/]*\.(properties|xml|yml|yaml)$|^config/application")

STATUS_LINE = re.compile(r"^\d\d:\d\d:\d\d,\d\d\d \|-(INFO|WARN|ERROR) in ")


def docker(*args: str, check: bool = True, capture: bool = True, **kw) -> subprocess.CompletedProcess:
    return subprocess.run(["docker", *args], check=check, capture_output=capture, **kw)


# ----------------------------------------------------------------------------------------
# inspect
# ----------------------------------------------------------------------------------------

def extract_war() -> Path:
    war = TARGET / "main.war"
    if not war.exists():
        TARGET.mkdir(parents=True, exist_ok=True)
        cid = docker("create", HAPI_IMAGE, text=True).stdout.strip()
        try:
            docker("cp", f"{cid}:/app/main.war", str(war))
        finally:
            docker("rm", cid)
    return war


def inspect() -> dict:
    """Read the pinned image's war: jar versions, application files, packaged YAML."""
    war = extract_war()
    report: dict = {"image": HAPI_IMAGE, "jars": {}, "problems": [], "application_files_in_lib": []}
    with zipfile.ZipFile(war) as z:
        libs = [n for n in z.namelist() if n.startswith("WEB-INF/lib/") and n.endswith(".jar")]
        versions: dict[str, list[str]] = {}
        for n in libs:
            base = n.rsplit("/", 1)[1][:-4]
            m = re.match(r"^(.*?)-(\d[\w.\-]*)$", base)
            if m:
                versions.setdefault(m.group(1), []).append(m.group(2))
            with z.open(n) as raw:
                inner = zipfile.ZipFile(io.BytesIO(raw.read()))
                for e in inner.namelist():
                    if APPLICATION_FILE.match(e):
                        report["application_files_in_lib"].append(f"{n}!/{e}")
        for name, want in EXPECTED_JARS.items():
            got = versions.get(name, [])
            report["jars"][name] = got
            if got != [want]:
                report["problems"].append(
                    f"WEB-INF/lib/{name}: expected {want} (proposal Risk 1), found {', '.join(got) or 'none'}")
        for name in ABSENT_JARS:
            got = versions.get(name, [])
            report["jars"][name] = got
            if got:
                report["problems"].append(f"WEB-INF/lib/{name}: expected absent, found {', '.join(got)}")
        for name in REPORTED_JARS:
            report["jars"][name] = versions.get(name, [])
        if report["application_files_in_lib"]:
            report["problems"].append(
                "WEB-INF/lib jars carry application files (config.oracle.001): "
                + ", ".join(report["application_files_in_lib"]))
        report["packaged"] = {}
        for f in PACKAGED_FILES:
            data = z.read(f"WEB-INF/classes/{f}")
            report["packaged"][f] = hashlib.sha256(data).hexdigest()
            committed = PACKAGED / f
            if not committed.exists() or committed.read_bytes() != data:
                PACKAGED.mkdir(exist_ok=True)
                committed.write_bytes(data)
                report["problems"].append(
                    f"packaged/{f} differed from the war's WEB-INF/classes/{f} and was rewritten; commit it")
        report["logback.xml"] = hashlib.sha256(z.read("WEB-INF/classes/logback.xml")).hexdigest()
    return report


# ----------------------------------------------------------------------------------------
# build
# ----------------------------------------------------------------------------------------

def build() -> str:
    docker("build", "-q", "-t", PROBE_TAG, str(HERE), capture=True, text=True)
    return docker("image", "inspect", PROBE_TAG, "--format", "{{.Id}}", text=True).stdout.strip()


# ----------------------------------------------------------------------------------------
# cases
# ----------------------------------------------------------------------------------------

def read_case(d: Path) -> dict:
    meta: dict[str, str] = {}
    for line in (d / "case.yaml").read_text(encoding="utf-8").splitlines():
        if line.startswith("#") or ":" not in line:
            continue
        k, v = line.split(":", 1)
        meta[k.strip()] = v.strip()
    env: list[tuple[str, str]] = []
    if (d / "env").exists():
        for line in (d / "env").read_bytes().decode("utf-8").split("\n"):
            if line == "":
                continue
            name, value = line.split("=", 1) if not line.startswith("=") else ("", line[1:])
            env.append((name, value))
    args: list[str] = []
    if (d / "args").exists():
        args = [a for a in (d / "args").read_bytes().decode("utf-8").split("\n") if a != ""]
    wire = None
    if (d / "requests.json").exists():
        wire = json.loads((d / "requests.json").read_text(encoding="utf-8"))
    return {"id": d.name, "meta": meta, "env": env, "args": args, "dir": d, "wire": wire}


APPLICATION_MAIN = "ca.uhn.fhir.jpa.starter.Application"
# The safeguard: a real Application that has not exited after this many seconds has started
# the server, whether or not its start line was seen.
APPLICATION_TIMEOUT = int(os.environ.get("CONFIG_ROUNDTRIP_APP_TIMEOUT", "600"))
# A real Application that printed Spring Boot's start line (StartupInfoLogger, before the
# runners are called) and is still running this many seconds later has started the server.
APPLICATION_SETTLE = int(os.environ.get("CONFIG_ROUNDTRIP_APP_SETTLE", "15"))
STARTED_LINE = b"ca.uhn.fhir.jpa.starter.Application      : Started Application in "
# The real Application boots H2, JPA and Quartz: fewer of them at once than probe runs.
APPLICATION_SLOTS = threading.Semaphore(int(os.environ.get("CONFIG_ROUNDTRIP_APP_JOBS", "3")))
# Every container this script creates carries this label, so its own can be found and removed.
LABEL = "dev.frevo.config-roundtrip=1"


def wait_application(cid: str, timeout: int) -> tuple[int | None, str | None]:
    """Waits for a real Application: (exit status, None) if it exits, (None, how) if it starts."""
    deadline = time.monotonic() + timeout
    seen_at = None
    while True:
        running = docker("inspect", "-f", "{{.State.Running}}", cid, text=True).stdout.strip()
        if running != "true":
            return int(docker("wait", cid, text=True).stdout.strip()), None
        now = time.monotonic()
        if seen_at is None and STARTED_LINE in docker("logs", cid).stdout:
            seen_at = now
        if seen_at is not None and now - seen_at >= APPLICATION_SETTLE:
            return None, "start line"
        if now >= deadline:
            return None, "timeout"
        time.sleep(3)


def run_container(case: dict, image: str, timeout: int | None = None) -> dict:
    """One run of a case in a fresh container of `image`: exit, both streams, probe files.

    With `timeout` (the application runner), a run that starts the server is killed and
    reported as started, with `exit` None.
    """
    wire = case.get("wire") if timeout is not None else None
    helper = None
    create = ["create", "--label", LABEL]
    if wire:
        # add-server-skeleton (server.oracle.005): requests are sent from a helper container that
        # shares the Application's network namespace, so they reach it from 127.0.0.1 (inside
        # Spring's default internal-proxy ranges, server.address.008) with Host localhost:8080,
        # as a Frevo test's requests reach frevo. No port is published.
        helper = docker("run", "-d", "--label", LABEL, "--entrypoint", "sleep", HELPER_IMAGE, "infinity",
                        text=True).stdout.strip()
        docker("cp", str(REPO / "harness" / "wire.py"), f"{helper}:/wire.py")
        if wire.get("hold_port"):
            # server.listen.005: the port is in use before the Application starts.
            docker("exec", "-d", helper, "python3", "-c", HOLD_PORT.format(port=int(wire["hold_port"])))
            time.sleep(1)
        create += ["--network", f"container:{helper}"]
    for name, value in case["env"]:
        create += ["-e", f"{name}={value}"]
    create += [image, *case["args"]]
    cid = docker(*create, text=True).stdout.strip()
    started = None
    exchanges = None
    sigterm = None
    try:
        d: Path = case["dir"]
        if (d / "files").is_dir():
            if any(ENCODED_COLON in p.name for p in (d / "files").rglob("*")):
                docker("cp", "-", f"{cid}:/app/", input=decoded_tar(d / "files"))
            else:
                docker("cp", f"{d / 'files'}{os.sep}.", f"{cid}:/app/")
        if (d / "root").is_dir():
            docker("cp", f"{d / 'root'}{os.sep}.", f"{cid}:/")
        docker("start", cid)
        if timeout is None:
            exit_code = int(docker("wait", cid, text=True).stdout.strip())
        elif wire:
            exit_code, started, exchanges, sigterm = run_with_requests(cid, helper, wire, timeout)
        else:
            exit_code, started = wait_application(cid, timeout)
            if started:
                docker("kill", cid, check=False)
                docker("wait", cid, text=True, check=False)
        if not started and docker("inspect", "-f", "{{.State.OOMKilled}}", cid,
                                  text=True).stdout.strip() == "true":
            # A run the Docker host killed for memory is no outcome of the case's.
            raise HostFailure(f"{case['id']}: container OOM-killed by the Docker host")
        logs = docker("logs", cid)
        stdout = logs.stdout.decode("utf-8", "replace")
        stderr = logs.stderr.decode("utf-8", "replace")
        document = None
        system_properties = None
        server_properties = None
        with tempfile.TemporaryDirectory() as tmp:
            r = docker("cp", f"{cid}:/tmp/config-roundtrip/.", tmp, check=False)
            if r.returncode == 0:
                p = Path(tmp) / "document.json"
                if p.exists():
                    document = json.loads(p.read_text(encoding="utf-8"))
                s = Path(tmp) / "system-properties.json"
                if s.exists():
                    system_properties = json.loads(s.read_text(encoding="utf-8"))
                sp = Path(tmp) / "server-properties.json"
                if sp.exists():
                    server_properties = json.loads(sp.read_text(encoding="utf-8"))
    finally:
        docker("rm", "-f", cid, check=False)
        if helper:
            docker("rm", "-f", helper, check=False)
    out_lines = [l for l in stdout.split("\n") if not STATUS_LINE.match(l)]
    err_lines = [l for l in stderr.split("\n") if not STATUS_LINE.match(l)]
    while out_lines and out_lines[-1] == "":
        out_lines.pop()
    while err_lines and err_lines[-1] == "":
        err_lines.pop()
    # Java stack frames are never compared (config.oracle.003): counted, not kept.
    frames = sum(1 for l in out_lines if FRAME.match(l))
    out_lines = [l for l in out_lines if not FRAME.match(l)]
    return {
        "exit": exit_code,
        "started": started is not None,
        "start_signal": started,
        "document": document,
        "stdout": out_lines,
        "stderr": err_lines,
        "stack_frame_lines": frames,
        "logback_status_lines": {
            "stdout": sum(1 for l in stdout.split("\n") if STATUS_LINE.match(l)),
            "stderr": sum(1 for l in stderr.split("\n") if STATUS_LINE.match(l)),
        },
        "config_lines": config_lines(out_lines) if exit_code not in (0, None) else [],
        "_system_properties": system_properties,
        "_server_properties": server_properties,
        **({"requests": exchanges} if exchanges is not None else {}),
        **({"sigterm": sigterm} if sigterm is not None else {}),
    }


HELPER_IMAGE = "rust:1-bookworm"
HOLD_PORT = ("import socket,time\ns=socket.socket();s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)\n"
             "s.bind(('0.0.0.0',{port}));s.listen(8)\ntime.sleep(100000)\n")
# server.listen.009: a request still being sent when SIGTERM arrives. The helper sends the head
# and the first half of the body, waits, then the rest, and prints harness/wire.py's answer form.
IN_FLIGHT = r"""
import json, socket, sys, time
sys.path.insert(0, '/')
import wire
req = json.load(sys.stdin)
data = wire.build(req)
cut = len(data) - len(req.get('body', '')) // 2 - 1
s = socket.create_connection(('127.0.0.1', 8080), timeout=120)
s.sendall(data[:cut])
time.sleep(float(req.get('pause_s', 6)))
try:
    s.sendall(data[cut:])
    out = wire.read_response(s, req.get('method', 'GET'))
except Exception as e:
    out = {'status': 0, 'headers': [], 'body_b64': '', 'error': type(e).__name__ + ': ' + str(e)}
print(json.dumps(out))
"""


def expand_body_parts(req: dict) -> dict:
    """A body too long to write out in requests.json (server.params.005-n, -o): `body_parts`,
    [[text, times], ...], concatenated, as harness/server-probe/run.py does. The record holds
    the request as sent, with the body (packed by harness/recordio.py)."""
    if "body_parts" not in req:
        return req
    out = {k: v for k, v in req.items() if k != "body_parts"}
    out["body"] = "".join(str(t) * int(n) for t, n in req["body_parts"])
    return out


def wire_send(helper: str, reqs: list[dict]) -> list[dict]:
    r = docker("exec", "-i", helper, "python3", "/wire.py", "--port", "8080", input=json.dumps(reqs).encode())
    return json.loads(r.stdout)


def readable(resp: dict) -> dict:
    """A body that is UTF-8 text is kept as text (`body`, `body_gunzipped`), else as base64."""
    import base64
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


def stdout_of(cid: str) -> list[str]:
    return docker("logs", cid).stdout.decode("utf-8", "replace").split("\n")


def complete_lines_of(cid: str) -> list[str]:
    """Complete lines only: with a trailing "" counted, the first line a request writes was
    taken for already seen, and its access line was lost (see server-probe Server.stdout_lines)."""
    text = docker("logs", cid).stdout.decode("utf-8", "replace")
    return text[: text.rfind("\n") + 1].split("\n")[:-1]


def run_with_requests(cid: str, helper: str, wire: dict, timeout: int):
    """The application runner for a case with requests (add-server-skeleton, server.oracle.005).

    Waits for Spring Boot's start line; then, when the listener answers (a path outside the FHIR
    base, which writes no access line and generates no CapabilityStatement), sends the case's
    requests one by one, never following a redirect, and keeps each answer with the lines its
    process wrote meanwhile. A process with no listener (server.port -1, web-application-type
    none) is "running" once it has printed the start line and is alive APPLICATION_SETTLE seconds
    later (server.start.003-c, .008-a); its requests are recorded as the transport errors they get.
    With `sigterm_during_request`, a request is left in flight, SIGTERM is sent, and the exit
    status and that request's answer are recorded (server.listen.009).
    Returns (exit status or None, start signal or None, exchanges, sigterm record).
    """
    deadline = time.monotonic() + timeout
    seen_at = None
    while True:
        running = docker("inspect", "-f", "{{.State.Running}}", cid, text=True).stdout.strip()
        if running != "true":
            return int(docker("wait", cid, text=True).stdout.strip()), None, None, None
        now = time.monotonic()
        if seen_at is None and STARTED_LINE in docker("logs", cid).stdout:
            seen_at = now
        if seen_at is not None:
            if wire_send(helper, [{"target": "/frevo-harness-ready"}])[0]["status"] != 0:
                signal = "start line"
                break
            if now - seen_at >= APPLICATION_SETTLE:
                signal = "running"
                break
        if now >= deadline:
            signal = "timeout"
            break
        time.sleep(2)
    logger = wire.get("logger_name", "fhirtest.access")
    exchanges = []
    for req in wire.get("requests", []):
        if req.get("wait_s"):
            time.sleep(req["wait_s"])
        req = expand_body_parts(req)
        before = len(complete_lines_of(cid))
        resp = wire_send(helper, [{k: v for k, v in req.items() if k != "wait_s"}])[0]
        lines, quiet, until = complete_lines_of(cid), 0, time.monotonic() + 5
        while quiet < 2 and time.monotonic() < until:
            time.sleep(0.25)
            now_lines = complete_lines_of(cid)
            quiet = quiet + 1 if len(now_lines) == len(lines) else 0
            lines = now_lines
        new = [l for l in lines[before:] if l != ""]
        exchanges.append({"request": req, "response": readable(resp),
                          "access_log": [l for l in new if (m := LOG_LINE.match(l)) and m.group("logger").strip() == logger],
                          "stdout": new})
    sigterm = None
    if wire.get("sigterm_during_request"):
        req = wire["sigterm_during_request"]
        result: dict = {}

        def in_flight():
            r = docker("exec", "-i", helper, "python3", "-c", IN_FLIGHT, input=json.dumps(req).encode())
            result["response"] = readable(json.loads(r.stdout)) if r.stdout.strip() else {"error": r.stderr.decode()}

        t = threading.Thread(target=in_flight)
        t.start()
        time.sleep(float(req.get("term_after_s", 2)))
        sent = time.monotonic()
        # `signal` (default TERM): the signal sent; INT for server.listen.009-e
        docker("kill", "-s", req.get("signal", "TERM"), cid, check=False)
        exit_code = int(docker("wait", cid, text=True).stdout.strip())
        t.join()
        sigterm = {"request": req, "exit": exit_code,
                   "seconds_to_exit": round(time.monotonic() - sent, 1), **result}
        return exit_code, None, exchanges, sigterm
    # Still running: the settle period applies as for any started case.
    while seen_at is not None and time.monotonic() - seen_at < APPLICATION_SETTLE:
        time.sleep(1)
    docker("kill", cid, check=False)
    docker("wait", cid, text=True, check=False)
    return None, signal, exchanges, None


# A case file name may hold %3A for ':' (config.source.035), which NTFS cannot hold; such a case's
# files/ are copied as a tar stream whose member names have ':' restored.
ENCODED_COLON = "%3A"


def decoded_tar(root: Path) -> bytes:
    import tarfile
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for p in sorted(root.rglob("*")):
            info = tarfile.TarInfo(p.relative_to(root).as_posix().replace(ENCODED_COLON, ":"))
            info.mtime = 0
            if p.is_dir():
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
            else:
                data = p.read_bytes()
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    return buf.getvalue()


class HostFailure(Exception):
    """The Docker host, not the case, ended a run (an OOM kill)."""


HOST_RETRIES = 3


def run_container_retrying(case: dict, image: str, timeout: int | None = None) -> dict:
    """run_container, rerun in a fresh container when the Docker host fails the run.

    An OOM kill, or a failed docker command (the engine answering 500 under memory pressure),
    says nothing about the case: the run is discarded and repeated, at most HOST_RETRIES times.
    A run that completes is never repeated, so a recorded result is always one whole run.
    """
    for attempt in range(1, HOST_RETRIES + 1):
        try:
            return run_container(case, image, timeout)
        except (HostFailure, subprocess.CalledProcessError) as e:
            if attempt == HOST_RETRIES:
                raise
            print(f"host failure, rerunning {case['id']} (attempt {attempt}): {e}", file=sys.stderr)
            time.sleep(60)
    raise AssertionError("unreachable")


def run_case(case: dict) -> dict:
    """The probe runner, and for a case the probe fails, the application runner too."""
    covers = [c.strip() for c in case["meta"].get("covers", "").split(",") if c.strip()]
    probe = run_container_retrying(case, PROBE_TAG)
    probe.pop("started")
    probe.pop("start_signal")
    with APPLICATION_SLOTS:
        app = run_container_retrying(case, HAPI_IMAGE, timeout=APPLICATION_TIMEOUT)
    app.pop("_system_properties")
    app.pop("_server_properties")
    started = app.pop("started")
    if probe["exit"] == 0:
        # The probe's run stays the case's record (document, reads, gates, properties). The
        # real Application's outcome is kept beside it: a probe exit 0 says the configuration
        # layer accepts the case, not that HAPI starts (review.md, fifth review, finding 1).
        outcome = {"main": APPLICATION_MAIN, "started": started, "start_signal": app["start_signal"],
                   "exit": app["exit"], "config_lines": app["config_lines"],
                   "stack_frame_lines": app["stack_frame_lines"], "stderr": app["stderr"]}
        for k in ("requests", "sigterm"):
            if k in app:
                outcome[k] = app[k]
        if not started:
            outcome["stdout"] = app["stdout"]
        return {"covers": covers, "runner": "probe", **probe, "application": outcome}
    if started:
        # The real Application did not fail: the probe's failure is not HAPI's. Kept, flagged.
        # Its outcome is kept too, with the answers to the case's requests (server.oracle.005):
        # a server case is graded on the real Application (server.start.008-c, whose
        # web-application-type: servlet the non-web probe cannot run).
        outcome = {"main": APPLICATION_MAIN, "started": True, "start_signal": app["start_signal"],
                   "exit": app["exit"], "config_lines": app["config_lines"],
                   "stack_frame_lines": app["stack_frame_lines"], "stderr": app["stderr"]}
        for k in ("requests", "sigterm"):
            if k in app:
                outcome[k] = app[k]
        return {"covers": covers, "runner": "probe", "application_started": True, **probe,
                "application": outcome}
    app.pop("start_signal")
    probe_part = {k: probe[k] for k in ("exit", "stdout", "stderr", "stack_frame_lines", "config_lines")}
    return {"covers": covers, "runner": "application", "application_main": APPLICATION_MAIN,
            **app, "probe": probe_part, "_system_properties": probe["_system_properties"],
            "_server_properties": probe["_server_properties"]}


# ----------------------------------------------------------------------------------------
# config.oracle.003: the config-related lines of a failure
# ----------------------------------------------------------------------------------------

LOG_LINE = re.compile(
    r"^(?P<ts>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}(?:Z|[+-]\d\d:\d\d))\s+(?P<level>[A-Z]+) (?P<pid>\d*) --- "
    r"(?P<app>(?:\[[^\]]*\] )*)\[(?P<thread>[^\]]*)\] (?P<logger>.{40}) : (?P<msg>.*)$")
# The application-name and application-group fields (config.error.011) are each one bracketed
# field before the thread; `app` holds all of them ("" when there is none).
# A Java stack frame is tab-led only (review.md finding 2): `\tat ...`, `\t... N more`,
# `\t... N common frames omitted` (one more tab per level of a suppressed exception).
# Jackson's ` at [Source: REDACTED ...]` location line is led by a space: a message line, kept.
FRAME = re.compile(r"^\t+at |^\t+\.\.\. \d+ (more|common frames omitted)$")


def config_lines(lines: list[str]) -> list[str]:
    """The lines config.oracle.003 compares, with timestamp and PID masked.

    The WARN 'cancelling refresh attempt' line, the INFO ConditionEvaluationReportLogger line
    (with its message continuation), the ERROR line and everything after it, minus Java stack
    frames. Every line keeps its logger field: config.oracle.003 compares it (HAPI's real
    Application prints ConfigServletWebServerApplicationContext and
    .s.b.a.l.ConditionEvaluationReportLogger).
    """
    out: list[str] = []
    i = 0
    error_at = None
    while i < len(lines):
        m = LOG_LINE.match(lines[i])
        if m and m.group("level") == "ERROR" and (
                "LoggingFailureAnalysisReporter" in m.group("logger") or "o.s.boot.SpringApplication" in m.group("logger")):
            error_at = i
            break
        if m and m.group("level") == "WARN" and "cancelling refresh attempt" in m.group("msg"):
            out.append(mask(m))
        elif m and m.group("level") == "INFO" and "ConditionEvaluationReportLogger" in m.group("logger"):
            out.append(mask(m))
            j = i + 1
            while j < len(lines) and not LOG_LINE.match(lines[j]):
                out.append(lines[j])
                j += 1
            i = j
            continue
        i += 1
    if error_at is not None:
        out.append(mask(LOG_LINE.match(lines[error_at])))
        out += [l for l in lines[error_at + 1:] if not FRAME.match(l)]
    return out


def mask(m: re.Match) -> str:
    """A log line with its timestamp and PID masked; the logger field is kept."""
    app = m.group("app") or ""
    pid = "<pid>" if m.group("pid") else ""
    return f"<ts> {m.group('level'):>5} {pid} --- {app}[{m.group('thread')}] {m.group('logger')} : {m.group('msg')}"


# ----------------------------------------------------------------------------------------
# commands
# ----------------------------------------------------------------------------------------

def all_cases() -> list[dict]:
    return [read_case(d) for d in sorted(CASES.iterdir()) if (d / "case.yaml").exists()]


def run_all(cases: list[dict], jobs: int) -> dict[str, dict]:
    results: dict[str, dict] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        futs = {pool.submit(run_case, c): c["id"] for c in cases}
        for n, f in enumerate(concurrent.futures.as_completed(futs), 1):
            cid = futs[f]
            results[cid] = f.result()
            r = results[cid]
            app = r.get("application")
            extra = "" if app is None else (
                f", application {'started' if app['started'] else 'exit ' + str(app['exit'])}")
            print(f"[{n}/{len(cases)}] {cid}: exit {r['exit']} ({r['runner']}){extra}", file=sys.stderr)
    return dict(sorted(results.items()))


def strip_random(doc, paths: list[str]):
    if doc is None:
        return None
    doc = json.loads(json.dumps(doc))
    for p in paths:
        prefix, _, rest = p.partition(":")
        if prefix in ("reads", "gates"):
            doc[prefix][rest] = "<random>"
            continue
        node = doc["properties"][prefix]
        keys = rest.split(".")
        for k in keys[:-1]:
            node = node[k]
        node[keys[-1]] = "<random>"
    return doc


def dump_record(record: dict) -> str:
    """Compact JSON, one case per line, so a re-record diffs case by case; long response
    bodies packed (harness/recordio.py)."""
    import copy
    record = pack(copy.deepcopy(record))
    cases = record.pop("cases")
    head = json.dumps(record, ensure_ascii=False, separators=(",", ":"))[:-1]
    lines = [head + ',"cases":{']
    items = list(cases.items())
    for i, (k, v) in enumerate(items):
        sep = "," if i < len(items) - 1 else ""
        lines.append(json.dumps(k) + ":" + json.dumps(v, ensure_ascii=False, separators=(",", ":")) + sep)
    lines.append("}}")
    return "\n".join(lines) + "\n"


# config.oracle.002/.003: a Java identity hash, not stable across HAPI processes
# (config.collection.002), masked when two runs are compared. The record keeps it unmasked.
BINDABLE_HASH = re.compile(r"Bindable@[0-9a-f]+")


def compared_lines(lines: list[str]) -> list[str]:
    """Config lines as config.oracle.002 compares two runs: the Bindable@<hex> hash masked."""
    return [BINDABLE_HASH.sub("Bindable@<hex>", l) for l in lines]


def application_outcome(r: dict):
    """What the self-test compares of the real Application's run of a probe-passing case."""
    app = r.get("application")
    return None if app is None else (app["started"], app["exit"], compared_lines(app["config_lines"]))


def cmd_record(diagnostic: bool, jobs: int, only: list[str] | None = None) -> int:
    report = inspect()
    if report["problems"] and not diagnostic:
        for p in report["problems"]:
            print(f"inspect: {p}", file=sys.stderr)
        print("inspect failed: not recording (rerun with --diagnostic for target/ evidence only)", file=sys.stderr)
        return 1
    probe = build()
    cases = all_cases()
    if only:
        # an argument ending in "." selects every case whose id starts with it ("server.")
        cases = [c for c in cases if c["id"] in only or any(c["id"].startswith(o) for o in only if o.endswith("."))]
        only = [c["id"] for c in cases]
    results = run_all(cases, jobs)
    # config.oracle.002: a second run of the whole corpus must give the same record.
    second = run_all(cases, jobs)
    differing = []
    for c in cases:
        rnd = [p.strip() for p in c["meta"].get("random", "").split(",") if p.strip()]
        a, b = results[c["id"]], second[c["id"]]
        if not (a["exit"] == b["exit"] and strip_random(a["document"], rnd) == strip_random(b["document"], rnd)
                and compared_lines(a["config_lines"]) == compared_lines(b["config_lines"])
                and a["stderr"] == b["stderr"]
                and application_outcome(a) == application_outcome(b)):
            differing.append(c["id"])
    sysprops = None
    serverprops = None
    for cid, r in results.items():
        if cid == "config.oracle.001":
            sysprops = r["_system_properties"]
            # add-server-skeleton design.md section 5: ServerProperties bound from the packaged
            # configuration, the defaults frevo-server's descriptor tables state
            serverprops = r["_server_properties"]
        r.pop("_system_properties")
        r.pop("_server_properties")
    for r in second.values():
        r.pop("_server_properties", None)
    disagreements = [cid for cid, r in results.items() if r.get("application_started")]
    for cid in disagreements:
        print(f"record: {cid}: the probe fails but the real Application starts", file=sys.stderr)
    # The reverse direction: the probe starts the case, the real Application does not.
    application_failures = [cid for cid, r in results.items()
                            if r.get("application") and not r["application"]["started"]]
    for cid in application_failures:
        print(f"record: {cid}: the probe starts but the real Application fails", file=sys.stderr)
    record = {
        "comment": "Recorded by harness/config-roundtrip/run.py from the pinned HAPI image. Do not edit.",
        "image": HAPI_IMAGE,
        "probe_image": probe,
        "runners": {
            "probe": "the probe image, loader.main=dev.frevo.harness.config.ConfigRoundtrip: documents, "
                     "reads, gates and properties; every case runs it. A probe exit 0 means the "
                     "configuration layer accepts the case, not that HAPI starts",
            "application": f"the unchanged pinned image, its own Start-Class {APPLICATION_MAIN}: every "
                           "case runs it too. For a case the probe fails it is the recorded result (the "
                           "probe's run is kept under 'probe'); for a case the probe passes its outcome "
                           "is kept under 'application' (started, or exit and config lines). Started "
                           f"means Spring Boot's start line and still running {APPLICATION_SETTLE} s "
                           f"later, or still running after {APPLICATION_TIMEOUT} s; the run is then killed",
        },
        "runner_disagreements": disagreements,
        "application_failures": application_failures,
        "diagnostic": diagnostic,
        "inspection": report,
        "system_properties": sysprops,
        "server_properties": serverprops,
        "self_test": {"runs": 2, "cases": len(cases), "differing": differing},
        "cases": results,
    }
    out = DIAGNOSTIC if diagnostic else RECORD
    if only and out.exists():
        # `record <id> ...` re-records those cases into the existing record (add-server-skeleton):
        # every other case keeps its recorded result; the lists derived from cases are recomputed.
        old = unpack(json.loads(out.read_text(encoding="utf-8")))
        merged = {**old["cases"], **results}
        record["cases"] = dict(sorted(merged.items()))
        record["system_properties"] = sysprops if sysprops is not None else old.get("system_properties")
        record["server_properties"] = serverprops if serverprops is not None else old.get("server_properties")
        record["runner_disagreements"] = [cid for cid, r in record["cases"].items() if r.get("application_started")]
        record["application_failures"] = [cid for cid, r in record["cases"].items()
                                          if r.get("application") and not r["application"]["started"]]
        prev = [c for c in old.get("self_test", {}).get("differing", []) if c not in results]
        record["self_test"] = {"runs": 2, "cases": len(record["cases"]), "differing": sorted(prev + differing)}
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(dump_record(record).encode("utf-8"))
    print(f"wrote {out}", file=sys.stderr)
    return 0


def cmd_self_test(diagnostic: bool, jobs: int) -> int:
    report = inspect()
    if report["problems"] and not diagnostic:
        for p in report["problems"]:
            print(f"inspect: {p}", file=sys.stderr)
        return 1
    build()
    cases = all_cases()
    a = run_all(cases, jobs)
    b = run_all(cases, jobs)
    bad = 0
    for c in cases:
        cid = c["id"]
        rnd = [p.strip() for p in c["meta"].get("random", "").split(",") if p.strip()]
        ra, rb = a[cid], b[cid]
        same = (ra["exit"] == rb["exit"]
                and strip_random(ra["document"], rnd) == strip_random(rb["document"], rnd)
                and compared_lines(ra["config_lines"]) == compared_lines(rb["config_lines"])
                and application_outcome(ra) == application_outcome(rb))
        if not same:
            bad += 1
            print(f"self-test: {cid} differs between two runs", file=sys.stderr)
    print(f"self-test: {len(cases) - bad}/{len(cases)} cases identical", file=sys.stderr)
    return 1 if bad else 0


def main(argv: list[str]) -> int:
    diagnostic = "--diagnostic" in argv
    argv = [a for a in argv if a != "--diagnostic"]
    jobs = int(os.environ.get("CONFIG_ROUNDTRIP_JOBS", "6"))
    if not argv:
        print(__doc__)
        return 2
    cmd = argv[0]
    if cmd == "inspect":
        r = inspect()
        print(json.dumps(r, indent=1))
        return 1 if r["problems"] else 0
    if cmd == "build":
        print(build())
        return 0
    if cmd == "record":
        return cmd_record(diagnostic, jobs, argv[1:] or None)
    if cmd == "self-test":
        return cmd_self_test(diagnostic, jobs)
    if cmd == "schema":
        build()
        r = docker("run", "--rm", "--entrypoint", "java", PROBE_TAG, "--class-path", "/app/main.war",
                   "-Dloader.path=main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes",
                   "-Dloader.main=dev.frevo.harness.config.Schema",
                   "org.springframework.boot.loader.PropertiesLauncher", text=True)
        print(r.stdout, end="")
        return 0
    if cmd == "case":
        build()
        for cid in argv[1:]:
            r = run_case(read_case(CASES / cid))
            r.pop("_system_properties")
            print(json.dumps(r, indent=1, ensure_ascii=False))
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
