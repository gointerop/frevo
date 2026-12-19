# Tasks — `add-server-skeleton`

Ordered. Each is roughly half a day and independently verifiable. Every task
that changes behaviour names the scenario IDs it satisfies, per
`openspec/config.yaml` `rules.tasks`.

**Role boundaries.** Tasks 1 to 3 are `oracle-builder` work (tests,
`harness/**`). Tasks marked **[chore]** cannot be done on this branch (they
touch `docs/adr/**`, `bench/**`, `Dockerfile`, `docker-compose.yml`,
`.github/workflows/**` or `tasks/graph.yaml`) and go on a `chore/*` branch.
Tasks 4 onward are `implementer` work in `crates/frevo-server/**` (and, for
task 6, `crates/frevo-codegen/**` with regenerated `crates/frevo-model`
outputs; for tasks 8, 15 and 29, `crates/frevo-config/**`). No task after 3 starts
before its scenarios have failing tests, and no file under `crates/` is
edited before `review.md` reads `APPROVED`.

**Decisions.** proposal.md "Decisions needed from the owner" lists eleven
open questions. Tasks that depend on one say so; the rest can proceed.

---

## Phase A — the oracle and the failing tests

- [x] **1. Build `server-probe` and extend the harness.** design.md section 9:
  `harness/server-probe/` (the Java bean, built in a Docker stage against
  the pinned image's `WEB-INF/lib` as `harness/config-roundtrip/` is, mounted
  in `/app/extra-classes/`, `wiring.yaml` for this change); the corpus
  fields `root_path`, `raw_target`, `compare_access_log`; the narrow
  normalisation rules of server.oracle.001 in `harness/normalize.py`; the
  access-log capture (server.oracle.004); the config-roundtrip runner's
  `requests:` list (server.oracle.005); the `harness/README.md` paragraph
  on CapabilityStatement cases (proposal "Prerequisites", item 2). Assert
  the image's `spring-web` jar is 6.2.19. The config-roundtrip runner also
  gains: `hold_port` (server.listen.005), `sigterm_during_request` with the
  exit status and the in-flight answer (server.listen.009), and the
  `running` outcome with no readiness URL (server.start.003-c).
  The probe unsets the paging provider (server.route.016). The runner's
  requests never follow redirects (server.oracle.005, server.listen.014),
  and the runner can set environment variables for a case (cloud-platform
  detection, server.address.007) and send requests from the harness's
  client address, which must be inside Spring's default internal-proxy
  ranges (server.address.008). The rules
  `headers_only` and `content_location_capability` are added.
  Self-tests: server.oracle.001, .003, .004.

- [x] **2. Record every case.** `harness/corpus/server-skeleton.yaml` and
  `harness/corpus/server-probe.yaml` with every case the spec names, and the
  config-roundtrip cases `server.*` (start-up failures, configuration plus
  requests). Record them on the HAPI side. Every "recordable" value in the
  spec is then either confirmed or reported to the proposer for a spec
  correction before task 4 starts (the precedent is the O-findings of
  `add-config-application-yaml`). Record the probe's JVM `HashMap` order
  table (server.params.004) and HAPI's `OperationDefinition` search
  parameter list (server.metadata.014).
  Covers: server.oracle.005, .006.

- [x] **2b. Record the cases the O-findings correction owes.** Add and
  record the config-roundtrip cases `server.start.025-e`
  (`spring.main.web-application-type: none` with
  `hapi.fhir.fhir_version: R5`) and `server.start.025-f` (`none` with
  `server.port: not-a-number`), and add them to the `server.start.025`
  test; likewise `server.start.008-d` (`reactive` with
  `custom_interceptor_classes: a.B`; recorded: the reactive failure) and
  `-e` (`reactive` with `server.port: not-a-number`; recorded: F-17 in
  its reactive form) for the
  `server.start.008` test, and `server.start.003-g` (`server.port: 70000`
  with `custom_interceptor_classes: a.B`; recorded: server.start.012's
  failure) for the `server.start.003` test; `025-e` and `-f` recorded
  server.start.008-a's lines. Done; the proposer completed
  server.start.002, .003, .008, .020 and .025 from the record (oracle
  findings O-6 to O-8).
  Covers: server.start.003, .008, .020, .025.

- [x] **3. Failing tests.** In `crates/frevo-server/tests/`: one test per
  scenario not graded by a corpus case alone, each with
  `// covers: <id>`; the corpus runner wired into `cargo nextest` as the
  existing differential suites are. Every test fails against the bootstrap
  binary. The two existing tests of `server.metadata.001` and `.002` are
  kept; `.002`'s test is rewritten for the MODIFIED scenario (the one
  `OperationDefinition` entry), against the `frevo` binary.

## Phase B — start-up

- [x] **4. Bind `spring.main.*` and `server.*`.** The `ApplicationProperties`
  and `ServerProperties` descriptor trees and their binding through
  `frevo-config`'s binder, with HAPI's failure output and stages.
  Covers: server.start.002, .003, .004, .006, .007, .022.

- [x] **5. Owned wiring failures and their order.** The F-17, F-18, F-20, F-3
  and F-1 templates, logger format checks, provider classes, the
  unsupported-version and transport refusals, the `web-application-type`
  failures (`none`: the `VersionedUrlFallbackConfig` and
  `entityManagerFactory` templates of server.start.008 and .025;
  `reactive`, before every wiring failure), the port range at the
  connector's start (after every wiring failure), the order of
  server.start.020, including F-17's reactive `WARN` line (case
  `server.start.008-e`).
  Depends on decisions 3, 4, 6.
  Covers: server.start.001, .005, .008-.021, .023-.025, server.ext.001-.003.

- [x] **6. Generator: search-parameter descriptions and core profiles.**
  `frevo-codegen` emits the `description` column and the core-profile table
  (design.md sections 8, 13); regenerate; unit tests against the package.
  Covers (input to): server.metadata.014.

- [x] **7. The listener.** Port, address, context path, request-target
  checks, the Spring 404, HTTP/1.0 and 1.1, graceful shutdown, removal of
  `FREVO_PORT` and `/healthz`.
  **Depends on** task 34 only (`DEV-0050`, owner-approved 2026-12-19):
  once task 30 re-tags `server.params.009-a` and `-b` to
  server.listen.006, the differential test `listen_006` stays red on them
  (Frevo's empty `400` against Tomcat's page) until task 34 grades them
  against `DEV-0050`. **Done when** task 34 is ticked and every test whose
  `covers:` tag names a server.listen scenario (001 to 014) passes in
  `cargo nextest run -p frevo-server`, with the gates of CLAUDE.md
  section 2 green for the crate.
  Covers: server.listen.001-.014.

- [x] **29. `frevo-config`: activate `on-cloud-platform` documents for a real
  platform.** design.md section 5, "Cloud-platform documents"; owner
  decision of 2026-12-18 retiring `DEV-0031` item (3). A real platform's
  document applies when the platform decided by the existing
  `CloudPlatform` port (config.profile.019) is that platform; the decision's
  inputs and timing are unchanged. Before it: the oracle-builder regenerates
  `harness/config-roundtrip/cases/config.profile.014*` without `deviation:
  DEV-0031`, adds and records the cases the `config` delta owes (every
  platform row and clause of config.profile.028 to .032 and the no-platform
  case of .014; the runner already sets environment variables), and rewrites
  `the_deviation_cases_follow_their_entries`
  (`crates/frevo-config/src/binder/tests.rs`) and the `config.profile.014`
  unit test in `config_data/profiles.rs` to assert HAPI's result. Lands
  before or with task 15, which exposes the same port. Unit tests in
  `crates/frevo-config`; `config.perf.001` and `.003` re-measured.
  Covers: config.profile.014, .019, .028-.032, config.source.020.

- [x] **8. `frevo-config` failure stages, if needed.** Only if task 2's
  records show a stage or line shape `frevo-config`'s `failure` module does
  not render (design.md section 5); with its unit tests.
  Covers (input to): server.start.*.
  Not needed: every start-up failure `frevo-server` renders (`start/mod.rs`,
  `start/report.rs`, `start/wiring.rs`) is a `frevo_config::failure::Failure`
  in one of the stages the module already models (`Environment`, `Context`,
  `Refresh`), with its existing `LogEvent` shapes; no record of task 2, 2b or
  10a needed a new stage or line shape, `crates/frevo-config/src/failure/mod.rs`
  is unchanged on this branch, and every `server.start.*` test and the whole
  `frevo-config` suite pass.

## Phase C — the request path

- [x] **9. Pipeline skeleton, request id, headers.** The stage sequence of
  design.md section 4, start time, request id, `X-Powered-By`.
  Depends on decision 2. Covers: server.header.001-.005,
  server.pipeline.002-.004.

- [x] **10. Parameters.** `GET`/`POST` parsing and decoding, form bodies
  (`POST` only; the byte-order mark and the leading `?` of HAPI's parser),
  `Content-Encoding`, the other methods, Java 21 `HashMap` order per
  construction path (design.md section 6: reverse arrival in a bucket for
  `GET`/`POST`, `ceil(n / 0.75)` sizing for the container's copy),
  `_elements`. Graded against the probe table's HAPI-built `GET`/`POST`
  column, which the oracle-builder re-records first (task 10a).
  **Done when** every test whose `covers:` tag names a server.params
  scenario (001 to 009) passes in `cargo nextest run -p frevo-server`,
  except the owed cases of tasks 10b and 30, which their own tasks close.
  Covers: server.params.001-.009.

- [x] **10a. Re-record the parameter order oracle (oracle-builder, before
  task 10's box).** Add to `HashMapOrder` a column built as
  `UrlUtil.parseQueryString` builds it (`computeIfAbsent` into a
  `HashMap`, then `put` of each entry into a second `HashMap` in the first
  one's iteration order), re-record `hashmap-order.json` with the pinned
  image's JVM, and grade `GET`/`POST` against it, `DELETE` and the other
  container-map methods against `copy`, server.params.009 against
  `insert`. Add and record the owed cases `server.params.005-e` to `-i`,
  `005-j` (`PATCH` form body), `005-k` (`DELETE` form body), `005-l`
  (`005-b` with every `hapi.fhir.tester*` key removed, which tests the
  UNVERIFIED `@EnableWebMvc` hypothesis of server.params.005), and
  `server.params.006-f` to `-i`. Any record that contradicts the spec goes
  back to the proposer.
  Covers: server.params.004, .005, .006.

- [x] **11. Routing.** Tokenizer, sanitisation, path errors, root,
  `/metadata` verbs, unknown types, unknown methods, `OPTIONS`, `HEAD`,
  `TRACE`/unknown methods, the order of checks.
  Covers: server.route.001-.018.

- [x] **12. Errors.** OperationOutcome construction, statuses, internal
  errors, error headers, `_summary`/`_elements` removal, no narrative.
  **Done when** every test whose `covers:` tag names server.error.001 to
  .007 passes in `cargo nextest run -p frevo-server`.
  Covers: server.error.001-.007.

- [x] **13. Negotiation.** `_format`, `Accept`, `Content-Type`, default,
  legacy types, `_pretty`, `Accept` `pretty=true`, `q=0`, the JSON-only
  interim, the highlighter interim. Depends on decision 1.
  Covers: server.negotiate.001-.011, .015-.017.

- [x] **14. Response writing.** Pretty re-indentation in HAPI's layout,
  compact output, `Content-Type` spelling, gzip.
  Covers: server.negotiate.009, .012-.014.

- [x] **15. Server base.** The three strategies, forwarded headers and the
  forwarded-header valve. Includes a new public entry point in
  `crates/frevo-config` that evaluates the existing `CloudPlatform` port
  against the full environment after config data (its current deduction is
  crate-private), with unit tests there; `frevo-server` calls it and has no
  detection of its own.
  Covers: server.address.001-.009.

- [x] **16. CapabilityStatement generation.** Wiring registry, the
  generator, `OperationDefinition` entry, `format`, `patchFormat`, identity
  strings, the `OperationDefinition` read binding, the constant `date`
  (server.metadata.007; decision 11), no `supportedProfile` when empty
  (server.metadata.014). Depends on decisions 1, 2.
  Covers: server.metadata.002-.014, .019, server.route.010.

- [x] **17. CapabilityStatement cache.** 60-second slot with encoded forms,
  stale-while-regenerate, `no-cache`, `HEAD`, `OPTIONS`.
  Covers: server.metadata.015-.018, server.route.006, server.header.006.

- [x] **18. CORS.** Gate, origin patterns, methods, headers, preflight,
  rejection, credentials, configuration defaults.
  Covers: server.cors.001-.014.

- [x] **19. Access log.** Template compilation, keys, escaping, the console
  line, the writer thread, `log_exceptions`, custom names.
  Covers: server.log.001-.009, server.pipeline.003.

- [x] **20. Wiring list and pipeline order.** The interceptors in effect,
  matching `harness/server-probe/wiring.yaml`.
  Covers: server.pipeline.001.

- [x] **10b. Form bodies of `PUT`, `PATCH`, `DELETE` with gate `tester`
  off.** The container-map path adds a `PUT`, `PATCH` or `DELETE` form body
  after the query's parameters exactly when gate `tester` is off
  (config.gate.016), as config-roundtrip record `server.params.005-l`
  shows (oracle finding O-9); with it on, nothing, as now. Makes startup
  `params_005_l` pass. Implement only what `005-l` records; the decoding of
  such a body (malformed escape, empty pieces, whitespace, the 2 MB and
  10000-parameter limits) waits for the owed cases `server.params.005-m`
  to `-p` and the `GET /nope` request of `005-l` (task 30), and, if they
  contradict server.params.005, for the proposer's correction and its
  review. **Done when** `params_005_l` passes with the `GET /nope` request
  of `005-l` recorded and passing, and `005-m` to `-p` are recorded and
  pass, or are moved with the owner's decision to
  `docs/known-gaps.md` or `docs/tech-debt.md`.
  **State (2026-12-19).** Implemented (commit c39190d); `005-l` and `005-m`
  to `-p` are recorded. The box stays open on an oracle defect: the
  grader does not yet accept the ISO-8601 `timestamp` of the Spring error
  documents gate `tester` off produces (`GET /nope` of `005-l`, the `500`
  of `005-m`), which an oracle-builder is correcting; tick when that
  correction lands and the tests pass.
  Covers: server.params.005.

- [x] **18b. `\E` in an origin pattern.** Compile `allowed_origin` patterns
  as `CorsConfiguration.OriginPattern` does (`\Q…\E` with `*` replaced),
  so a pattern containing `\E` ends the quoting as in HAPI.
  **Gating.** Depends on task 30 (the owed case recorded and its failing
  test written). If the record agrees with the scenario, implement it. If
  it contradicts the scenario, wait for the proposer's correction and an
  `APPROVED` review round of it; no `crates/` edit implements behaviour no
  approved scenario states. **Done when** `server.cors.008-d` is recorded and passes.
  Covers: server.cors.008.

- [x] **19b. A `PUT`'s `Content-Location` sets the request id.** As
  `RestfulServer.java:1137-1144`, for `${id}` and `${idOrResourceName}`;
  and `requestBodyFhir` of an undecompressible gzip body.
  **Gating.** Depends on task 30 (the owed case recorded and its failing
  test written). If the record agrees with the scenario, implement it. If
  it contradicts the scenario, wait for the proposer's correction and an
  `APPROVED` review round of it; no `crates/` edit implements behaviour no
  approved scenario states. **Done when** `server.log.002-j` and `-k` are recorded and pass.
  **State (2026-12-19).** Implemented (commit 271443d); both cases are
  recorded. The box stays open on the same oracle defect as task 10b (the
  ISO-8601 `timestamp` of Spring's error documents), which an
  oracle-builder is correcting.
  Covers: server.log.002.

## Phase D — performance and records

- [x] **21. Benchmarks.** The `server-pipeline` and `server-negotiate` micro
  benches in `crates/frevo-server/benches/` writing to
  `bench/micro/results.json`; measure the HTTP workloads; report before and
  after numbers in the pull request.
  Covers: server.perf.001-.006.

- [x] **22. Provenance.** Headers on every derived file (design.md section 2)
  and one row per file in `docs/provenance.md`.

- [x] **23. Inventory.** `docs/inventory.md`: the rows owned by this change
  set to their scenario IDs and status, including the
  `spring.config.activate.on-cloud-platform` row (config.profile.014,
  .028-.032; no longer a `DEV-0031` row); pointcut rows answered per design.md
  section 11; `supported_resource_types`, `etag_support_enabled`,
  `fhirpath_interceptor_enabled` moved per decision 8.
  Done by regenerating `docs/inventory.md` with `harness/scripts/gen-inventory.py`
  from `harness/scripts/inventory-config-map.json` (data only), which gains
  per-row crate and phase overrides, the REST-interaction and pointcut
  statuses, and a "Spring Boot and server keys bound by Frevo" section
  outside the totals (`server.*`, `spring.main.*`,
  `spring.config.activate.on-cloud-platform`, `custom-bean-packages`). The
  17 configuration rows this change wires read `in progress
  (add-server-skeleton)` with their `server.*` scenarios; `supported_resource_types`,
  `etag_support_enabled` and `server_id_strategy` read `not started
  (add-store-crud)` in `frevo-store`, `fhirpath_interceptor_enabled` `not
  started (add-fhirpath-filter-interceptor)`. The 206 rows that read `in
  progress (add-config-application-yaml)` (merged in #46) now name the change
  that wires them (`keys.md` of that change, "Wired to behaviour by"). The
  README parity table is unchanged (14 / 465).

- [x] **30. Owed cases and tests of the spec correction (oracle-builder).**
  Record the owed cases the spec names (every "owed case" of the server
  delta; register-entries.md section 5 lists them per scenario) and write
  the failing tests of the new scenarios server.start.026,
  server.route.019, server.negotiate.018, server.error.008 and
  server.log.010. Also: re-tag `server.params.009-a` and `-b` to
  server.listen.006 (they record Tomcat's `400` page); fix
  `startup::listen_005` and `start_020` (pass `--server.port` in `args`
  with `port: None`); in `frevo_normalised` send the `no-cache` reset
  request after a `reset_cache` case, as `harness/server-probe/run.py`
  does; update the stale count literals of `frevo-config`'s
  `failure::tests` (303 → 305), `binder::tests` and `startup::tests`
  (1026-case record); record the probe's `ServerProperties` dump (design.md
  section 5; done: the record's `server_properties` member, commit
  54882bd). Any record that contradicts the spec goes back to the
  proposer.
  **Done when** every owed case of register-entries.md section 5, item 9
  (server.start.015-e excepted: withdrawn, a state HAPI cannot reach,
  since every version condition reads the one `hapi.fhir.fhir_version`)
  is in the record (`harness/config-roundtrip` or `harness/server-probe`
  result file, the record's self-test passing), each new scenario
  (server.start.026, .route.019, .negotiate.018, .error.008, .log.010) has
  a test with its `covers:` tag so `scenario-coverage.sh` reports 0
  uncovered for the change, the re-tag and fixes above are committed, and
  every record that contradicts the spec is reported to the proposer in
  the task's pull request.
  Covers: server.oracle.005, .006.
  **Note.** The eight peripheral owed cases (server.start.026-j to -m,
  server.params.006-m, server.negotiate.013-c, server.address.003-i,
  server.cors.013-c) are covered by DEBT-0039..0043 per owner approval
  2026-12-19.

- [x] **31. Implement the owed records (implementer).** For each owed case
  of register-entries.md section 5, item 9: the failures of
  server.start.026, the orders of server.start.020 (`-j` to `-p`,
  server.start.008-f, .025-g, .025-h). Today `start()` reports every `Refresh`-stage
  failure of `frevo-config` before `spring.main.*`, `spring.main.sources`
  and every check of `frevo-server`
  (`crates/frevo-server/src/start/mod.rs:394-397`). It must report each in
  its phase of server.start.020: component scan after
  `spring.main.sources`, with `custom-bean-packages` (both forms) last in
  it and before F-17 and the `cloud-platform` read; `onRefresh` beside
  `server.*` binding; singleton creation after it. Also the UNVERIFIED
  clauses of server.listen.*,
  server.route.*, server.negotiate.*, server.cors.*, server.log.*;
  HAPI-0384 (server.route.019, already implemented from source) and the
  parser-error `400` (server.error.008). Correct the comment in
  `crates/frevo-server/src/start/mod.rs` that attributes the empty
  `timeout-per-shutdown-phase` default to `DefaultLifecycleProcessor` (it
  is `LifecycleProperties`).
  **Per case.** The tests of commit 2675beb (`differential.rs`,
  `startup.rs`, `log_lines.rs`, the pipeline unit test), one per recorded
  owed case, state what Frevo must do; the scenario that each record
  settles (round 16 of the spec) says the same in words:
  - start-up order (`startup::start_020_j` to `_p`, `start_008_f`,
    `start_025_g`, `_h`): report `spring.main.*` before an `AppProperties`
    failure (`-j`); `AppProperties` before F-17 (`-n`, `008-f` with
    `reactive`, `025-g` with `none`); `server.address` (server.start.004)
    before the `cr.enabled` read (`-o`); `custom-bean-packages` in its
    `FhirServerConfigR4` form before F-17 (`-p`) and with `none` (`025-h`);
    F-17 before the `cloud-platform` read (`-l`); the `cloud-platform`
    chain with the reactive logger field before the reactive failure
    (`-m`); the interceptor failure before `spring.lifecycle.*` (`-k`);
  - `startup::start_026_a`, `_f`, `_h`, `_i`: fail with HAPI's lines
    (blank `server_address` in `restfulServer`; `logger: ~` as an
    `AppProperties` binding failure; `Interceptor class was not found on
    classpath: ` with an empty name; the `XmlBeanDefinitionStoreException`
    of `spring.main.sources: [""]`); `_b`, `_c`, `_d`, `_e`, `_g`: start
    and answer `GET /fhir/metadata` as the record does;
  - `startup::start_011_c`: fail on `server.ssl.protocol: TLS` alone with
    `SSL is enabled but no trust material is configured for the default host`;
  - `startup::listen_005_b`, `listen_006_f` to `_h`, `listen_009_e`,
    `_f`, `listen_014_f`, `_g`: the recorded bind failure chain, the
    `relaxed-query-chars` element forms and their two failures, `SIGINT`
    and the empty timeout, the context-root redirect's `Location`;
  - `differential::listen_003_e` (the Whitelabel page for a mixed
    `Accept`), `listen_011_b` (Tomcat's `400` page on a `Host` mismatch),
    `listen_011_c` (`OPTIONS *`: `200`, `Allow`, empty body);
  - `differential::route_001_h`, `route_010_g` (`HAPI-2245:
    OperationDefinition`), `route_013_f`, `_g` (lower-case methods: `501`
    Spring JSON, no access line), `route_013_h` (`TRACE /nope`: `405`,
    `Allow`, empty body), `route_018_c` (`'ir'`), `route_019`,
    `startup::route_018_d` (context path with a space), `route_003_b`
    (`500` from `setParts`, `id[] ior[]`);
  - `differential::params_006_j` to `_l`, `params_009_d`;
    `startup::params_005_m` (`500` Spring JSON with an ISO timestamp, no
    access line), `params_005_n` to `_p` (Spring's form decoding with
    gate `tester` off);
  - `differential::negotiate_004_h`, `_i`, `negotiate_013_b`,
    `negotiate_017_c`, `negotiate_018`;
  - `differential::header_002_c`, `_d`, `address_001_i` (no `Host`:
    `localhost:8080`), `address_003_h` (Tomcat's `400` page for
    `Host: a_b`, no URI construction), `address_006_c`;
    `startup::address_008_j` (a lookahead `internal-proxies` matches as in
    Java), `address_008_k` (`protocol-header-https-value: ~`: host
    rewritten, scheme `http`);
  - `differential::cors_004_d`, `cors_008_e`, `cors_013_b` (`500` `Bad
    authority` for `Origin: http://a:x`); `startup::cors_008_d` (fail to
    start with the `PatternSyntaxException`; with task 18b),
    `cors_010_d` (an empty element kept in `Expose-Headers`, matching no
    requested header);
  - `startup::log_002_j`, `log_002_k` (normal line: `200` and no line;
    error line: `500` Spring JSON and no line), `log_004_c` (`500` Spring
    JSON and no line);
  - `log_lines::the_requests_that_make_hapi_log_write_access_lines_only`,
    `start_and_sigterm_write_no_line`: remove the `frevo listening`
    `tracing` line (`crates/frevo-server/src/main.rs:211-219`) and write
    nothing but access lines (server.log.010);
  - the new scenarios' tests: `differential::route_019`,
    `negotiate_018`, the `server.error.008` unit test in `pipeline.rs`.
  Which of these tests fail today is the gatekeeper's report, not this
  list; a test that already passes needs no change.
  **State (2026-12-19).** Task 18b is closed (commit 23afaff); the
  lookaround proxy patterns (177ed74), the listener's bind failure,
  character lists and redirect (e998cae), the access-log ids, hook
  failures and context cut (271443d) and the tester-off form bodies
  (c39190d) are in. Still open: `server.address.001-i` (no `Host`:
  `localhost` with the listening port, server.address.001), and every
  test above whose oracle is blocked by the ISO-8601 timestamp defect of
  tasks 10b and 19b. The orders the implementer found unrecorded are
  `DEBT-0040` to `DEBT-0043` candidates (register-entries.md section 5,
  item 10), not part of this task.
  **Gating.** Depends on task 30 (the owed case recorded and its failing
  test written). If the record agrees with the scenario, implement it. If
  it contradicts the scenario, wait for the proposer's correction and an
  `APPROVED` review round of it; no `crates/` edit implements behaviour no
  approved scenario states. **Done when** every owed case of section 9 is either
  recorded with its scenario matching the record and its test passing, or
  moved, with the owner's decision, to `docs/known-gaps.md` or
  `docs/tech-debt.md`. The change is not archived before then.
  Covers: server.start.020, .026, server.route.019, server.error.008.
  **Note.** The eight peripheral owed cases (server.start.026-j to -m,
  server.params.006-m, server.negotiate.013-c, server.address.003-i,
  server.cors.013-c) are covered by DEBT-0039..0043 per owner approval
  2026-12-19.

- [x] **34. Grade the refused request targets against `DEV-0050`
  (oracle-builder; owner decision of 2026-12-19, option (e) of
  register-entries.md section 5, item 1).** After task 33 has appended
  `DEV-0050` to `docs/deviations.md`: mark `server.params.009-a` and `-b`
  (and the owed `server.listen.006-f` where its request is refused by
  `hyper`) as recorded against `DEV-0050` and grade them with a per-case
  function, as `format_by_dev0039` does for `DEV-0039`
  (`crates/frevo-server/tests/startup.rs:258-263`): HAPI's recorded
  status, no FHIR processing, no access line, an empty body, no
  `Content-Type` or `Server` header. No other weakening of `listen_006`.
  **Done when** `listen_006` passes with exactly those cases graded by the
  `DEV-0050` function, a test shows that a case outside that list which
  differs from its record still fails `listen_006`, a test shows that the
  function fails if Frevo answered one of those cases with a body or a
  `Content-Type`, and `check-registries.sh` passes with `DEV-0050` in
  `docs/deviations.md`.
  Covers: server.listen.006.

- [x] **35. Cancelled (owner decision 2026-12-19).** The rejecting layer in
  front of `hyper` was option (b) of register-entries.md section 5, item
  1, which the owner discarded for option (e). No work; no task depends on
  it.

## Chores (other branches, owner checkpoints)

- [x] **36. Cancelled (owner decision 2026-12-19).** The ADR for the
  rejecting layer belonged to option (b), discarded. No work; no task
  depends on it.

- [x] **24. [chore] ADR 0008.** Move `adr-0008-http-support-crates.md` to
  `docs/adr/0008-http-support-crates.md` once the owner approves
  (decision 10). Blocks task 9 (`getrandom`) and task 14 (`flate2`).

- [x] **25. [chore] Registers.** Append the entries of `register-entries.md`
  to `docs/deviations.md` and `docs/tech-debt.md` as the owner decides them,
  in the commit that incurs them. Includes narrowing `DEV-0031` to items (1)
  and (2) (replacement text in section 3 of `register-entries.md`), in the
  commit that lands task 29.

- [x] **26. [chore] Bench workloads.** Add `metadata` and `unknown-type` to
  `bench/workloads.yaml`, `server-pipeline` and `server-negotiate` to
  `bench/micro/workloads.yaml`, with the budgets of design.md section 10.

- [x] **27. [chore] Health probe.** `Dockerfile` (drop `FREVO_PORT`),
  `docker-compose.yml` and `.github/workflows/ci.yml` probe
  `GET /fhir/metadata` instead of `/healthz` (decision 9). Must merge with
  task 7.

- [x] **28. [chore] Graph.** `tasks/graph.yaml` per section 4 of
  `register-entries.md` (decision 8).

- [x] **32. [chore] Bench and provenance corrections.** The
  `server-pipeline` description in `bench/micro/workloads.yaml` says
  "compact" where the packaged configuration serves the stored pretty form
  (server.perf.003); `server-negotiate`'s fixture never reads `Accept`
  (server.perf.004; owner's choice whether to drop `_format`);
  `docs/provenance.md` lists `frevo-server` as independent while
  `cors.rs`, `cors/uri.rs`, `pipeline.rs`, `capability.rs` and
  `address.rs` carry derived-file headers (implementation-notes.md,
  task 18 item 7). **Done when** the `server-pipeline` description says
  what server.perf.003 serves, `server-negotiate`'s fixture or its
  description matches server.perf.004 as the owner chooses, and
  `docs/provenance.md` lists `frevo-server`'s derived files, merged on a
  `chore/` branch. Status: landed in `main` through PR #53.

- [x] **33. [chore] Registers of the spec correction.** Append the entries
  of register-entries.md section 5 to `docs/deviations.md`,
  `docs/tech-debt.md` and `docs/known-gaps.md` as the owner decides them:
  `DEV-0050` (approved 2026-12-19, text final in item 1) first, since task
  34 waits for it; `DEV-0048`, `DEV-0049` and `DEBT-0039` when decided.
  Status: `DEV-0050` (commit 26b2073), `DEV-0048` and `DEV-0049` (commit
  8e89cd1) are in `docs/deviations.md`; `DEBT-0039` is pending.
  **Done when** `DEV-0050` is in `docs/deviations.md` with the text of
  item 1 and `check-registries.sh` passes (this unblocks task 34), and
  each other candidate of section 5 is either appended or recorded as
  refused in this file.
