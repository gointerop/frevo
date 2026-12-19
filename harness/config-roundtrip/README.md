# config-roundtrip

The oracle of `add-config-application-yaml` (design.md section 7): every
configuration case is run by HAPI FHIR JPA Server Starter 8.12.0 inside its
pinned image, and `frevo-config effective` must produce the same
effective-configuration document, or fail the same way.

| Path | What it is |
|---|---|
| `Dockerfile` | builds the HAPI side: the probe compiled against the pinned image's own `WEB-INF/lib` and `WEB-INF/classes`, added to the unchanged image at `/app/extra-classes/` |
| `src/main/java/dev/frevo/harness/config/ConfigRoundtrip.java` | the probe: boots Spring Boot with the starter's nine properties classes, dumps every bean property to the document of config.dump.001 (derived getters excluded, `CqlTerminologyProperties` flattened, the e-mail password redacted), reads the thirteen named keys, records `System.getProperties()` |
| `src/main/java/dev/frevo/harness/config/GateEvaluator.java` | the twenty-five gates: the starter's own condition classes, called on the annotation metadata of the starter class or `@Bean` method that carries them, during context refresh |
| `src/main/java/dev/frevo/harness/config/Schema.java` | prints the bean-property schema of the image's classes (`run.py schema`); `schema.tsv` is its committed output, read by `make_cases.py` |
| `loader.properties` | `loader.main` for the image's `PropertiesLauncher` (read from its home directory, `/app`; not a system property) |
| `make_cases.py` | writes `cases/`; edit it, not the case directories |
| `cases/<id>/` | one case: `case.yaml` (`covers:` tags), `files/` (into the working directory `/app`), `root/` (absolute paths), `env`, `args`, `requests.json` (server cases, below); a `%3A` in a name under `files/` stands for `:`, which NTFS refuses (config.source.035): `run.py` copies such files through a tar stream with the decoded name, and the test harness decodes it too |
| `packaged/` | the three `application*.yaml` files exactly as `main.war!/WEB-INF/classes/` holds them (config.source.001); Apache-2.0, from `hapi-fhir-jpaserver-starter@377e6eba` after Maven resource filtering, unmodified |
| `run.py` | `inspect`, `build`, `record`, `self-test`, `schema`, `case <id>` |
| `hapi-8.12.0-results.json` | the record the Rust tests compare against (`crates/frevo-config/tests/`); written only by `run.py record` |

## How a case runs on the HAPI side

`run.py` creates a container of the probe image with the image's own
`ENTRYPOINT` (`java --class-path /app/main.war
-Dloader.path=main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes
org.springframework.boot.loader.PropertiesLauncher`) and the case's arguments,
the image's environment plus the case's variables, copies `files/` into `/app`
(the image's `WORKDIR`, so `./application.yaml` is `/app/application.yaml` as
in HAPI) and `root/` to `/`, starts it, and records the exit status, standard
output and standard error separately, and the document the probe wrote. The
starter's classes and the packaged `application*.yaml` and `logback.xml` are
taken from the image's `WEB-INF/classes`, which precedes `/app/extra-classes`
on the class path, so nothing of the starter is recompiled.

### Two runners (review.md finding 1, owner decision 2026-11-22)

The probe is not HAPI's application context: it does not run the starter's
component scan, so a failure during context refresh is wrapped differently, or
is a different failure, in the real `Application`. Each recorded case therefore
says which runner produced it (`"runner"`):

- `probe` — every case runs the probe first. A case it does not fail is
  recorded from it: the document, reads, gates and properties.
- `application` — a case the probe fails is run again in a fresh container of
  the **unchanged** pinned image, with the same files, environment and
  arguments and no `loader.properties`, so `PropertiesLauncher` starts the war's
  own `Start-Class`, `ca.uhn.fhir.jpa.starter.Application`. That run's exit
  status, streams and config-related lines are the case's record; the probe's
  run is kept under `"probe"` for comparison. A real `Application` still
  running after `CONFIG_ROUNDTRIP_APP_TIMEOUT` seconds (600) has started the
  server: the case keeps the probe's result, is marked
  `"application_started": true` and is listed in `runner_disagreements`.
  `CONFIG_ROUNDTRIP_APP_JOBS` (3) bounds how many run at once.
- A case the probe passes is run by the application runner too (fifth
  review, finding 1). Its record is still the probe's run, so documents,
  reads, gates and properties come from the probe; the real `Application`'s
  outcome is kept beside it under `"application"`: `started`, `start_signal`,
  `exit`, `config_lines`, `stack_frame_lines`, `stderr`, and for a failure
  `stdout`. The cases whose real `Application` fails are listed in
  `application_failures`, the reverse of `runner_disagreements`. **A probe
  `exit: 0` means the configuration layer accepts the case; it says nothing
  about whether HAPI starts.**

A real `Application` has started the server when it prints Spring Boot's
start line (`ca.uhn.fhir.jpa.starter.Application : Started Application in
…`) and is still running `CONFIG_ROUNDTRIP_APP_SETTLE` seconds (15) later
(`"start_signal": "start line"`), or is still running after
`CONFIG_ROUNDTRIP_APP_TIMEOUT` seconds (600, `"start_signal": "timeout"`). It
is then killed, and `exit` is `null`. Every container `run.py` creates carries
the label `dev.frevo.config-roundtrip=1`; `docker ps -a --filter
label=dev.frevo.config-roundtrip=1` lists any a crashed run left behind.

`config_lines` keeps the logger field of every line, `WARN` and `INFO`
included (config.oracle.003 compares it); only the timestamp and PID are
masked. The two-run comparison of `record` and `self-test` (config.oracle.002)
also masks the `Bindable@<hex>` identity hash (config.collection.002), which
differs between HAPI processes; the record keeps it unmasked.

A Java stack frame, removed and counted in `stack_frame_lines`, is tab-led
only: `\tat …`, `\t... N more`, `\t... N common frames omitted` (review.md
finding 2). Jackson's ` at [Source: REDACTED …]` location line is led by a
space and is kept.

Logback's own status lines (`HH:MM:SS,mmm |-INFO in …`, printed because the
packaged `logback.xml` sets `scan="true"`) are removed from both streams before
recording and counted in `logback_status_lines`.

## Server cases: start-up plus requests (add-server-skeleton)

The cases `server.*` are graded by `crates/frevo-server/tests/startup.rs`, not
by `frevo-config`'s tests. A case may carry `requests.json`:

- `requests`: issued once the real `Application` has started (the start line,
  then `/frevo-harness-ready` answers), each with its wire rules
  (`../normalize.py`); answers and access lines are recorded under
  `application.requests` (server.oracle.005). Requests go through `../wire.py`
  from a helper container in the HAPI container's network namespace, from
  `127.0.0.1` with `Host: localhost:8080`, and never follow a redirect.
  Without a readiness URL (no listener: `server.port: -1`,
  `web-application-type: none`) the outcome is `start_signal: running` once
  the process is alive 15 s after the start line;
- `hold_port`: a listener the helper holds on that port before HAPI starts
  (server.listen.005);
- `sigterm_during_request`: a request whose body is sent in two halves
  `pause_s` apart, with `SIGTERM` sent `term_after_s` after the first; the
  exit status, the seconds to exit and the in-flight answer are recorded under
  `application.sigterm` (server.listen.009).

`run.py record server.` re-records only the cases whose id starts with
`server.` and merges them into the record.

## Inspection (task 1)

`run.py inspect` reads `main.war` out of the pinned image and fails if:

- `WEB-INF/lib` does not hold exactly `spring-boot` 3.5.14, `spring-core`,
  `spring-beans`, `spring-context`, `spring-aop` and `spring-expression`
  6.2.19, `snakeyaml` 2.4 and `slf4j-api` 2.0.16, or holds a `spring-jcl` jar
  (proposal Risk 1; the re-pin of `reference/PINS.md`, #40);
- any `WEB-INF/lib` jar carries `application*.{properties,xml,yml,yaml}` or
  `config/application*` (config.oracle.001);
- `packaged/` is not byte-identical to `WEB-INF/classes/application*.yaml`.

`record` and `self-test` refuse to run while `inspect` fails. `--diagnostic`
runs anyway and writes `target/diagnostic-results.json`, which is evidence for
an owner decision and is never read by a test.

## Frevo side

`crates/frevo-config/tests/common/mod.rs` runs `frevo-config effective` on the
same case with a cleared environment plus the case's variables, in
`<tmp>/root/app/` with `root/` under `<tmp>/root/`, and passes
`FREVO_CONFIG_TEST_ROOT=<tmp>/root` so absolute paths resolve there (a test
seam; see `tasks/blockers.md`). Comparison: config.oracle.004 for documents
(sets sorted, member order ignored, `random:`/`process:` paths compared by
shape; a `random:` path may also name a read, `reads:<key>`, or a gate,
`gates:<gate>`, which is then compared as a value of its type: config.read.009), config.oracle.003 for failures (the masked config-related lines).

## Host-dependent values in the record

`system_properties` comes from case `config.oracle.001`. `os.version` is the
kernel of the Docker host that recorded it, not a property of the image, and
`java.vm.compressedOopsMode` follows the JVM's default heap, a quarter of the
host's memory (`32-bit` on the 2026-11 host, `Zero based` on the 31 GB host of
2026-12-16).
`PID` is `1`, `user.dir` `/app`, `user.name` `nonroot`, as in HAPI's container.

## Checking the tests against the record

`replay/` is a stand-in for `frevo-config effective` that prints a case's
recorded HAPI result (the document, or the failure output with stack frames and
non-config log lines removed). Running the tests with it shows which assertions
disagree with HAPI before any Frevo code exists:

```sh
cargo build --manifest-path harness/config-roundtrip/replay/Cargo.toml
FREVO_CONFIG_TEST_BIN=harness/config-roundtrip/replay/target/debug/config-roundtrip-replay \
FREVO_CONFIG_TEST_RECORD=harness/config-roundtrip/target/diagnostic-results.json \
  cargo test -p frevo-config
```

Every test that fails under the replay is either a scenario with no HAPI
counterpart (a `DEV-nnnn` deviation, `config.perf.*`, the packaged-file copy of
config.source.001, the process-dependent values of config.placeholder.012), a
check on the record itself (`diagnostic` must be `false`), or a test that
disagrees with HAPI and must be fixed. Against the committed record of
2026-12-16 exactly eight fail: config.source.001, config.placeholder.012,
config.profile.014, config.relaxed.007, config.source.020 (the last three are
`DEV-0031`/`DEV-0032`) and the three `config.perf.*` tests.
