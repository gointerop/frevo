# server-probe

The HAPI side of the server oracles of `add-server-skeleton` (design.md
section 9; server.oracle.001 to .004). `run.py`'s docstring is the reference
for its commands.

| Path | What it is |
|---|---|
| `Dockerfile` | the probe image: `src/` compiled against the pinned image's own `WEB-INF/classes` and `WEB-INF/lib`, added to the unchanged image at `/app/extra-classes/`, and the wiring files at `/app/probe/` (the pattern of `../config-roundtrip/`) |
| `src/main/java/dev/frevo/harness/probe/ServerProbe.java` | a Spring `@Component` found through `--hapi.fhir.custom-bean-packages=dev.frevo.harness.probe`; on `ContextRefreshedEvent` it unregisters from `RestfulServer` every resource provider, plain provider and interceptor `wiring.yaml` does not list, unsets the paging provider, prints the wiring before and after (`FREVO-PROBE WIRING`) and `FREVO-PROBE READY`; any failure prints `FREVO-PROBE FAILED` and halts with 97 |
| `src/main/java/dev/frevo/harness/probe/HashMapOrder.java` | writes the JVM's `HashMap` iteration order for three name sequences, every prefix of 1 to 64 names: inserted one by one (`insert`), parsed by the image's `UrlUtil.parseQueryString` (`parse`, cross-checked against the same map built by hand: `computeIfAbsent`, then a `put` copy), parsed with the name `q<` added and rebuilt sanitised as `RequestDetails.setParameters` does (`sanitised`, server.params.009), and copied (`new HashMap<>(map)`, `copy`) (server.params.004) |
| `wiring.yaml` | what Frevo wires; edited by each change that wires more, then re-record |
| `wiring-all.yaml` | keep everything: the probe self-test (server.oracle.003) |
| `run.py` | `build`, `record [ids]`, `self-test`, `probe-self-test`, `case <ids>` |
| `hapi-8.12.0-results.json` | the record `crates/frevo-server/tests/` grades Frevo against; written only by `run.py record` |
| `hashmap-order.json` | the JVM's table, copied out of the probe by `record` |
| `operationdefinition-searchparams.json` | HAPI's `OperationDefinition` entry as the probe serves it (server.metadata.014), extracted by `record` |
| `probe-self-test.json` | the result of `probe-self-test` (server.oracle.003) |

## The two corpora

- `../corpus/server-skeleton.yaml` (`transport: wire`, target `live`): the
  pinned image unmodified, with no environment and no arguments, so the
  starter's packaged configuration, the configuration `frevo`'s tests start
  it with. Bodies that depend on what is wired are compared as headers only
  (`../README.md`, "CapabilityStatement cases").
- `../corpus/server-probe.yaml` (target `probe`): the same image wired as
  Frevo is. A case's `server_args` start a probe with those arguments added.

A case is a `request` or a list of `requests` (`method`, `path` under `/fhir`,
or `root_path` from the server root, or `raw_target` sent verbatim; `headers`
as an ordered list; `body`, `body_b64`, `gzip_body`; `body_parts` (`[[text, times], ...]`,
concatenated, for bodies too long to write out; the record holds the body sent, packed); `raw` for whole request
bytes; `version`; `wait_s` before sending), the `normalize` rules
(`../normalize.py`, the wire rules), `compare_access_log` with optional
`access_log_masks` and `logger_name`, and for a deviation `deviation:` and
`expect_as: <case id>` (Frevo answers what HAPI answers to that case).

## How a request is sent

From a helper container (`rust:1-bookworm`, which has `python3`) sharing the
HAPI container's network namespace, by `../wire.py`: the client address is
`127.0.0.1`, inside Spring's internal-proxy ranges, as a Frevo test's client
is; `Host: localhost:8080` unless the case sets one; no redirect is followed;
no port is published. The access lines the request produced are taken from
the container's standard output once it is quiet.

## Recording

    python harness/server-probe/run.py record            # everything; about 25 minutes
    python harness/server-probe/run.py record <id> ...   # merge some cases into the record
    python harness/server-probe/run.py probe-self-test   # server.oracle.003

`record` runs each corpus twice and records the cases that differ between the
two runs under `self_test.differing` (server.oracle.001); the Rust tests fail
while that list is not empty, and while a corpus differs from the text the
record holds.

Every container carries the label `dev.frevo.server-probe=1`.
