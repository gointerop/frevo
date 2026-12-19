# `bench/micro/` -- in-process model and FHIRPath workloads

The workloads of `design.md` section 8 in
`openspec/changes/add-fhirpath-and-codegen-r4/`, declared in
[`workloads.yaml`](workloads.yaml) and implemented in three bench targets:

| Bench | Rows | Graded by |
|---|---|---|
| [`crates/frevo-model/benches/model_micro.rs`](../../crates/frevo-model/benches/model_micro.rs) | the five `model-*` workloads (six rows) | `model.perf.001` .. `.006`, `crates/frevo-model/tests/model_bytes_lazy_perf.rs` |
| [`crates/frevo-model/benches/path_bytes.rs`](../../crates/frevo-model/benches/path_bytes.rs) | `path-eval-compiled`, `path-extract-patient` | `path.perf.002` .. `.004` and `.006`, `crates/frevo-path/tests/path_perf.rs` |
| [`crates/frevo-path/benches/path_micro.rs`](../../crates/frevo-path/benches/path_micro.rs) | `path-compile`, `path-suite-wallclock` | `path.perf.001`, `.005` and `.006`, the same file |
| [`crates/frevo-config/benches/config_micro.rs`](../../crates/frevo-config/benches/config_micro.rs) | `config-load-packaged`, `config-get` | `config.perf.001` .. `.003`, `crates/frevo-config/tests/perf.rs` |
| [`crates/frevo-server/benches/server_micro.rs`](../../crates/frevo-server/benches/server_micro.rs) | `server-pipeline`, `server-negotiate` | `server.perf.003`, `.004` and `.006`, `crates/frevo-server/tests/bench.rs` |

`model.perf.006` and `path.perf.006` are the regression policy of
[`../targets.md`](../targets.md) over the rows.

The two path workloads that evaluate over a stored resource live in
`frevo-model` because `path.perf.004` needs a byte-backed resource and
`frevo-path` may not name `frevo-model` (`path.api.008`). `path_micro.rs`
includes the committed oracle harness (`crates/frevo-path/tests/oracle/`) by
path, so `path-compile` and `path-suite-wallclock` drive the same seam the
tests do.

## Reproducing

```text
cargo bench -p frevo-model --bench model_micro                         # -> bench/micro/results.json
cargo bench -p frevo-model --bench model_micro -- --out bench/micro/baseline.json
cargo bench -p frevo-model --bench model_micro -- --no-write --diagnose  # print only, plus a meta-update breakdown
cargo bench -p frevo-model --bench model_micro -- --write-fixtures     # regenerate fixtures/ from the generator
cargo bench -p frevo-model --bench path_bytes                          # path-eval-compiled, path-extract-patient
cargo bench -p frevo-path  --bench path_micro                          # path-compile, path-suite-wallclock
cargo bench -p frevo-config --bench config_micro                       # config-load-packaged, config-get
cargo bench -p frevo-config --bench config_micro -- --no-write --diagnose  # print only: the median of each start stage
cargo bench -p frevo-server --bench server_micro                       # server-pipeline, server-negotiate
cargo bench -p frevo-server --bench server_http                        # the HTTP rows: bench/results-frevo.json
cargo bench -p frevo-server --bench server_http -- --out bench/baseline-frevo.json
```

The path, config and server benches take `--out <file>` and `--no-write` as `model_micro` does.
Every bench writes through [`record.rs`](record.rs), which replaces the rows
that bench owns and keeps every other row as it was, so the four can run in
any order. Each row names the `bench`, `commit`, `worktree_dirty` flag,
`measured_at` time and `environment` it was taken with, because one file's rows
can come from different runs on different hosts. Rows recorded before the
row-level `environment` existed (the `model-*` and `path-*` rows of
2026-11-21) have none; theirs is Windows on the development host, as the
top-level `environment` of that write said.

Every bench refuses to run in a debug build. Every number in `results.json` and
`baseline.json` is written by that binary; none is typed in.

## Method

`std::time::Instant` only -- no criterion or divan, so the workspace takes no
dependency for it. Windows' `Instant` resolves to about 100 ns, coarser than the
1 us budget allows to be read off one operation, so each sample times a batch
of operations sized to run for at least 500 us, and the per-operation figure is
the batch time over its length. The recorded figure is the median of 201
samples after 300 ms of discarded warm-up; p10, p90 and min are recorded
beside it. Within one run, workloads run in a fixed order in one process.

Each bench does five such runs (`model.perf.006`), and each run is its own cold
process: the bench re-executes itself with `--cold-run` and reads the rows
back (`bench/micro/record.rs`, `cold_runs`). Every row records the five
per-run medians in run order as `run_medians_us`, and its other figures come
from the run whose median is the middle one. Runs share no process because a
probe on 2026-11-21 found in-process runs 2 to 5 about 1.6 times slower than
run 1, while cold runs agreed within a few percent. The gate compares the
median of five on both sides. A recording on a development host is advisory:
the authoritative baseline is recorded on CI or the reference environment of
`bench/targets.md`.

`path-suite-wallclock` is the exception: a wall-clock figure in seconds
(`median_s`), the median of five cold runs, each a fresh child process of
`path_micro` that loads the suite, its inputs and the R4 package and runs all
1,191 cases once. The run's per-status counts are recorded with it.

`config-get` also records `allocations` (`config.perf.002`): `config_micro`
installs a counting global allocator (the bench target's only `unsafe`, with
its `// SAFETY:` justification; the bench checks the counter counts a known
allocation before it trusts a zero), and the row's figure is every allocation
counted over the measured operations, `operations` of them. Warm-up and batch
calibration are not counted. The graded read is the typed one
(`frevo_config::config`, a key resolved to its slot at compile time); the same
read by name is recorded beside it as `by_name_median_us`, not graded.

`server-pipeline` and `server-negotiate` are counted the same way.
`server-negotiate` records `allocations` (`server.perf.004`) as `config-get`
does, with the same allocator and self-check; the same negotiation without
`_format`, so that `Accept` decides, is recorded beside it as
`accept_only_median_us`, not graded. `server-pipeline` records `json_encodes`
and `json_parses` (`server.perf.003`): every JSON encoder in `frevo-server`
counts itself in thread-local counters (`frevo_server::respond::work`), the
bench reads them around the measured requests, checks first that a
CapabilityStatement generation is counted, and records the count per request
rounded up (any work at all shows as 1) with the totals beside it. Its request
is built and its answer dropped inside the timed operation, on the pipeline
`main.rs` builds for the packaged configuration, access log on with its
writer thread discarding the lines.

The HTTP workloads of `../workloads.yaml` that need no dataset (`metadata`,
`unknown-type`, `server.perf.001` and `.002`) are measured by
`crates/frevo-server/benches/server_http.rs`, not by `../run.py`, whose
one-connection-per-request Python client tops out near 2,000 requests per
second: the `frevo` binary runs in its own process with the packaged
configuration (access lines to `/dev/null`), and the bench is the client, one
keep-alive connection per unit of concurrency, one thread each. Each workload
runs eleven times against the same server, warm-up repeated before each run;
the recorded figures are the medians of the runs', each run's beside them
(one run's p99 is its 50th-slowest request and moves by tens of percent, and
the first run after the start is several times slower, so five runs were not
stable enough for the 10% regression policy). It
writes `../results-frevo.json` (`--out ../baseline-frevo.json` for the
baseline) in the form `run.py --json` writes, plus the server's first-answer
time and resident set (`server.perf.005`).

`config-load-packaged` reads the fixture and stats every location Spring Boot
searches (about 170 `statx` calls per start, most of them for files that do not
exist), so it measures the file system it runs on. Docker Desktop's bind mount
of a Windows checkout (9p) costs about 57 us per call, which is neither the CI
runner's nor a deployment's cost, so the `config-*` rows are recorded from a
clean export of the commit into the container's own file system, with the main
`.git` mounted read-only and `GIT_DIR`/`GIT_WORK_TREE` pointing at it for the
`commit` and `worktree_dirty` members. On the bind mount the same start takes
about 12.6 ms (2026-12-16).

`path-extract-patient` also records `untouched_elements_materialised`
(`path.perf.004`): a second pass over a tracked resource logs every element an
owned value was built for, and an element counts as touched when an expression
names every element on its path or when it lies inside a value an expression
returned (measured by walking each expression's results over a fresh tracked
resource). The path fixture is `patient-example.json` from the pinned
`fhir-test-cases` tree (`oracles/PINS.md`), canonicalised before timing: it is
the JSON form of the `patient-example.xml` the tests measure over, and it is
fetched rather than committed, like the tests' own fixture.

## Files

| File | What it is |
|---|---|
| `workloads.yaml` | the declaration: name, scenario, fixture, what it stresses, budget |
| `fixtures/patient-4kib.json`, `fixtures/patient-64kib.json` | the committed documents; the bench fails if they drift from the tests' generator |
| `fixtures/config-all-keys.yaml` | the 120-line configuration file of `config-load-packaged`: the values of the `config.key.005` corpus case (`harness/config-roundtrip/cases/all-keys.yaml`), nested, every nested object and map in full and the first top-level `hapi.fhir.*` scalars that fit, plus `spring.profiles.active: cds,elastic` |
| `record.rs` | the shared writer the three benches include by path |
| `results.json` | the measurement of the commit it names |
| `baseline.json` | the measurement the regression policy compares against |

`results.json` has the shape `bench/baseline-hapi-8.12.json` set: a `workloads`
array of objects keyed by `name`, with `median_us` (and `tokens_scanned` where
the scenario counts tokens).

## The baseline

`baseline.json` is the measurement recorded for the previous commit on `main`.
The `config-*` rows were first recorded on `change/add-config-application-yaml`
when those workloads landed (task 22), in the reference environment of
`bench/targets.md` (Docker Desktop on Windows, `rust:1-bookworm`), for the same
reason.
The first one was recorded on `change/add-fhirpath-and-codegen-r4` when these
workloads landed (the model rows with task 27, the path rows with task 55), because `main` had no `bench/micro/` to measure; from then on
it is re-recorded from `main` when a change that moves these numbers merges,
exactly as the HAPI baselines are re-measured deliberately rather than drifting.

## Measurement environment

`bench/targets.md` names Docker Desktop on Windows with a 12-CPU Linux VM as the
reference environment. The `environment` member of each results file says where
it was actually measured; a number taken elsewhere is a leading indicator, and
CI's measurement decides.
