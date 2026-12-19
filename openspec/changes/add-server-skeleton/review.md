APPROVED

## Round 16 (2026-12-19), against `f53c72d` (the spec corrected from the task 30 records): APPROVED

Scope: `git diff cda24f2..f53c72d -- openspec/changes/add-server-skeleton`
(design.md, proposal.md, register-entries.md, the server delta, tasks.md).
I checked each new or changed claim about HAPI against the records myself
(`harness/config-roundtrip/hapi-8.12.0-results.json`: the case's
`application.yaml`, `config_lines`, `application.requests` and `sigterm`;
`harness/server-probe/hapi-8.12.0-results.json`: the exchanges, the
`access_log` and `stdout`). `openspec validate add-server-skeleton --strict`
passes. `check-registries.sh` reports "registers agree" (47 deviations, 38
debts). `scenario-coverage.sh` reports 1011 scenarios in scope, 1011
covered, 0 uncovered and 0 unresolved tags. The `###`/`####` headings of the
server delta are identical at `cda24f2` and `f53c72d` (187 lines). No id was
removed or renumbered.

### (1) The claims against the records: every case sampled agrees

- **server.route.018-c**: `GET /f%68ir/metadata` gives `404`,
  `HAPI-0302: Unknown resource type 'ir' - Server knows how to handle: []`,
  access line `ERROR - GET http://localhost:8080/f%68ir/metadata`.
  **route.010-g**: `HAPI-2245: OperationDefinition`, `404`, the error
  access line. **route.013-f** (`trace`) and **-g** (`get`, `head`): `501`,
  `application/json`, `Connection: close`, the Spring document with
  epoch-ms `timestamp` (`head` has an empty body), and no access line.
  **-h** (`TRACE /nope`, live corpus): `405`,
  `Allow: HEAD, DELETE, POST, GET, OPTIONS, PUT`, `Content-Length: 0`, and
  no access line.
- **server.listen.011-b**: Tomcat's `400` page
  (`text/html;charset=utf-8`, `Content-Language: en`, `Content-Length: 435`,
  `Connection: close`), with no FHIR header and no access line. **-c**
  (`OPTIONS *`): `200`, `Allow: GET, HEAD, POST, PUT, DELETE, OPTIONS`,
  `Content-Length: 0`, and an empty body.
- **server.address.003-h** (`Host: a_b`): the same `400` page. The `INFO`
  line `Http11Processor : The host [a_b] is not valid`, the "Note:" line
  and `IllegalArgumentException: The character [_] is never valid in a
  domain name.` all match.
- **server.cors.013-b** (`Origin: http://a:x`): `500` `Bad authority`,
  `Connection: close`, the error access line, and the
  `BaseInterceptorService` `ERROR` for `SERVER_INCOMING_REQUEST_PRE_PROCESSED`
  raised from `RfcUriParser…captureHost`.
- **server.log.002-k**: `GET /fhir/metadata` gives `200` with no access
  line. `POST /fhir/Foo/$a/$b` gives `500` Spring JSON, `Connection:
  close`, and no access line. The `ServletRequestDetails : Could not load
  request resource` line is present in both. **log.004-c**: `500` Spring
  JSON with no access line. The `SERVER_HANDLE_EXCEPTION` `ERROR` line
  matches word for word (`Infinite loop in property interpolation of E
  ${requestHeader.x-a}: requestHeader.x-a`).
- **server.params.005-l** (`GET /nope`): `404` JSON with the ISO-8601
  timestamp `2026-12-19T17:10:40.291+00:00` and the three `Vary` headers.
  **-m**: `500` Spring JSON with an ISO timestamp, no access line, and the
  container `ERROR` with `HttpMessageNotReadableException: Could not decode
  HTTP form payload` (stack through `FormContentFilter`). **-n**:
  `[[q, b]]`. **-o**: `[[q, a, b]]`. **-p**: `[[q, b , c]]`.
- **server.route.003-b**: `500`, `Connection: close`, the
  `theVersionIdPart` diagnostics, and the access line `E id[] ior[]
  ex[…]` (an NPE from `Validate`).
- **server.start.020, the order**:
  - **-j**: the `spring.main.banner-mode` failure analysis.
  - **-n**: `WARN` on `PartitionModeConfigurer.class`, then
    `hapi.fhir.default-page-size`.
  - **-o**: `WARN Unable to start web server`, then `server.address` /
    `InetAddress`.
  - **-p**: the `FhirServerConfigR4` import-candidates `WARN` and
    `PlaceholderResolutionException`.
  - **-k**: `restfulServer`, `Interceptor class was not found on
    classpath: a.B`, `ClassNotFoundException: a.B`.
  - **-l**: `WARN` on the springdoc
    `SpringDocWebMvcActuatorDifferentConfiguration` condition, then the
    `server.port` failure analysis (F-17).
  - **-m**: logger field `onfigReactiveWebServerApplicationContext`, the
    `HealthEndpointAutoConfiguration` condition, and the placeholder.
  - **008-f, 025-g**: the `AppProperties` form, in the reactive and in
    the plain contexts. **025-h**: the `FhirServerConfigR4` form.
- **server.start.026, as rewritten**:
  - **-a**: the `restfulServer` chain ending
    `IllegalArgumentException: theValue must not be null or empty`.
  - **-b, -c, -d, -e, -g**: `started: true` and `GET /fhir/metadata`
    `200`.
  - **-f**: `PartitionModeConfigurer` `WARN` plus
    `ConverterNotFoundException … [java.lang.String] to
    [AppProperties$Logger]`.
  - **-h**: the empty class name.
  - **-i**: `XmlBeanDefinitionStoreException` /
    `SAXParseException … Content is not allowed in prolog.`, with no
    `WARN` line.
- **server.cors.008-d**: the `corsInterceptor` chain ending
  `PatternSyntaxException: Illegal/unsupported escape sequence near index
  13`. I recomputed the compiled `\Qhttp://a\E.\E.*\Q\E`, and index 13 is
  the stray `\E`. **cors.010-d**: `Access-Control-Expose-Headers:
  Location,`. The preflight for `accept, x-b` allows `accept`. `x-b` alone
  gets `403` `Invalid CORS request`.
- **server.address.008-j**: `remote[203.0.113.9]
  url[https://ext.example/fhir/metadata]`. **-k**: `Content-Location`
  `http://ext.example/…` with the headers and `http://localhost:8080/…`
  without them.
- **server.listen.003-e**: the Whitelabel page with
  `text/html;charset=UTF-8`, `Content-Language: en`, and
  `Sat Dec 19 17:07:51 GMT 2026`. **listen.006-f**: `?x=a{b` gives `200`
  and `?x=a^b` gives Tomcat's `400`. **-g**: `Value: "94"` and the
  `CharacterEditor` reason, word for word. **-h**: "were left unbound"
  with both elements. **listen.005-b**: the `webServerStartStop` chain
  ending `BindException: Cannot assign requested address`.
  **listen.009-e**: exit `130`, in-flight request answered. **-f**: exit
  `143`. **listen.014-f** and **-g**: `Location:
  http://localhost:8080/ctx/`, and `-g` has `Connection: close`.
- **server.start.011-c**: `WARN Unable to start web server`, then
  `IllegalStateException: SSL is enabled but no trust material is
  configured for the default host`, in the run-failed form.
- **Also sampled, all in agreement**: route.001-h, route.019-a/-b,
  negotiate.013-b (`a\u0001`, compact), negotiate.017-c,
  negotiate.018-a/-b/-c, header.002-c/-d, params.006-j/-k/-l, params.009-d,
  address.001-i, address.006-c, cors.004-d, cors.008-e, and log.002-j.

### (2) UNVERIFIED

What remains asserted without a record is marked UNVERIFIED and names its
owed case. That covers the siblings of start.026 (-j to -m), params.006-m,
negotiate.013-c, address.003-i and cors.013-c. The params.005 mechanism
(`@EnableWebMvc`) and the long-standing non-recordable items are also
marked. Comparing the spec's 17 `UNVERIFIED` lines with the owed lists, the
round 16 list in register-entries.md section 5, item 9, matches the spec's
eight new owed cases exactly. Withdrawing server.start.015-e is right: every
`On<V>Condition` reads the single `hapi.fhir.fhir_version`.

**Classification of the remaining UNVERIFIED items.** None is (a), a
blocker. All eight new owed cases are (b): peripheral variants of a recorded
behaviour, which the owner can turn into debt (one `DEBT-` candidate
covering all of them) instead of reopening task 30.

| Owed case | Why it is (b) |
|---|---|
| `server.start.026-j` | `use_apache_address_strategy_https: ~` is a `Boolean` leaf like `-b`, which starts |
| `server.start.026-k` | `logger.log_exceptions: ~` is a `Boolean` leaf. The spec names no analogue for it (see note 5) |
| `server.start.026-l` | `custom_provider_classes: [~]` is symmetric with `-h` (the same `restfulServer` loop, provider message) |
| `server.start.026-m` | `spring.main.sources: [~]`: `-i` records `[""]`, and `~` is the empty string, as `-g`, cors.010-d and address.008-k show |
| `server.params.006-m` | the second gzip member: `-j`, `-k` and `-l` record the main error and decoding paths |
| `server.negotiate.013-c` | the case of the hex digits in `\u00XX`. `-b` records the escape form |
| `server.address.003-i` | another form Tomcat's `Host` parser refuses. `-h` records the answer and the line |
| `server.cors.013-c` | other `RfcUriParser` failures. `-a` and `-b` record the `Bad authority` path |

### (3) and (4) Consistency

DEV-0048, DEV-0049 and DEV-0050 are "approved" everywhere: the spec
(`:987`, `:1654`, `:2075`, `:3237`, `:3361`), proposal.md `:341-344`, the
table and items 1 to 3 of register-entries.md, and tasks.md task 33 with its
commits. The `Reviewed: … owner: approved` lines of the three entries are in
`docs/deviations.md`. design.md section 5 (steps 1, 3 and 6, start.026,
params.005) and the "Per case" list of task 31 agree with the spec. The
tests the list names exist (`differential.rs`, `startup.rs`).

### Non-blocking notes (none changes behaviour; fix on the next pass)

1. **Wrong oracle labels.** server.listen.011-c, server.cors.013-b and
   server.route.013-h are in the live corpus (`server-skeleton.yaml`,
   `target: live`). The spec labels them "server-probe" (`:1092`,
   `:3001`, and the route.013 oracle at `:1382`). The tests
   (`differential::listen_011_c`, `cors_013_b`, `route_013_h`) are right.
2. **A stale "owed".** server.start.025's oracle clause (`:802-805`) still
   says "owed: `-g` … and `-h`". Both are recorded, and server.start.020
   says so.
3. **A stale preamble.** register-entries.md section 5 opens with "Nothing
   below is written to `docs/`", but DEV-0048, -0049 and -0050 are already
   in `docs/deviations.md`. The table and the "Decided" headings are right.
4. **negotiate.004.** Record `-h` and the `q=Infinity` request of `-i`
   cannot tell the readings apart: JSON wins either way. The `0.5f` and
   `0x1p-1` requests of `-i` do discriminate, since an unreadable `q`
   would leave `1.0` and select XML. The space-as-separator reading is
   therefore still unsupported by any record. It is peripheral, (b).
5. **No analogue for start.026-k.** It says "taken to behave as the
   recorded value they resemble" without naming that value. Say "as `-b`
   (starts)" so that the implementer does not have to guess.

## Round 15 (2026-12-19), against `8fa5498` (the fix of the round 14 findings and the record of the owner's DEV-0050 decision): APPROVED

Scope: `git diff 000356d..8fa5498 -- openspec/changes/add-server-skeleton`
(design.md, proposal.md, register-entries.md, the server delta, tasks.md).
I checked it against the pinned sources, the config-roundtrip record
(`harness/config-roundtrip/hapi-8.12.0-results.json`), the corpora,
`harness/normalize.py`, `crates/frevo-server/src/listen.rs` and
`docs/deviations.md`. `openspec validate add-server-skeleton --strict`
passes. `check-registries.sh` reports "registers agree" (44 deviations, 38
debts). `scenario-coverage.sh` gives 1011 scenarios in scope, 1006 covered
and 0 unresolved tags. The 5 uncovered ones are the new scenarios whose
tests task 30 owes (server.error.008, .log.010, .negotiate.018, .route.019,
.start.026), as in rounds 13 and 14. That is not a finding. The `###`/`####`
headings of the server delta are identical to `000356d`'s, and the config
delta is untouched.

Round 14 findings:

- **(1) Fixed.** server.start.020 phase (1) now ends with the strict read
  of `custom-bean-packages`, after every scanned class is read, in both
  forms. Phase (2) is only F-17 and `cloud-platform`, under the
  `[ca.uhn.fhir.jpa.starter.Application]` import-candidates line. I checked
  the forms in the record. `config.read.007-e`, `-e-dstu2`, `-e-dstu3`,
  `-e-r4b`, `-e-r5` and `config.gate.026-c` carry `Failed to process
  import candidates for configuration class
  [ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]` (R4, Dstu2, Dstu3,
  R4B, R5, R4). `config.gate.026-d`, `config.read.010` and `-b` carry
  `Failed to parse configuration class
  [ca.uhn.fhir.jpa.starter.Application]`. The citations hold:
  `FhirServerConfigR4.java:12-21` is the `@Configuration`/`@Conditional(OnR4Condition)`/`@Import`
  block that imports `StarterJpaConfig`, and `StarterJpaConfig.java:109`
  is `@ComponentScan(basePackages = {"${hapi.fhir.custom-bean-packages:}"})`.
  Owed case `-p` now has an expected outcome: the R4 form, because the
  packaged version is R4. The `none` clause covers this read, as
  UNVERIFIED, with owed case `server.start.025-h`. No record, corpus or
  `make_cases.py` id uses that id. server.start.025's oracle, design.md
  section 5 step 1, task 31 and item 9 of register-entries.md section 5
  say the same thing. The count is now "130 record cases … 92". My own
  count over each whole case gives 130 and 92.
- **(2) Fixed.** DEV-0049's normalizer impact now lists every place
  `header_name_case` appears. I grepped `harness/`, `crates/`, `docs/`
  and `.github/` and found nothing missing. The list has:
  - the `normalize.py` description at `:131-135`, `WIRE_RULES` at
    `:464` and the lower-casing at `:565` (lines checked);
  - the inline lists at `server-probe.yaml:59` and
    `server-skeleton.yaml:337`, `:338`, `:346`, `:350`;
  - the rule sets in both corpora and `make_cases.py:1788-1794`;
  - `wire.rs:366`, `:522`;
  - 102 of the 103 `cases/*/requests.json` (counted);
  - `probe-self-test.json`;
  - the two records.
- **(3) Fixed.** Each of tasks 7, 10, 12, 30, 32, 33 and 34 now has a
  **Done when** that can be checked. Task 34's covers the three points I
  asked for: the list-exact grading, a differing case outside the list
  still failing, and the function failing on a body or `Content-Type`.
  Task 7 depends on 34 only, 34 on 33, and 33 names `DEV-0050` first. No
  cycle. Tasks 35 and 36 are ticked as cancelled. Nothing in the change
  files or in `tasks/graph.yaml` still depends on them. The only remaining
  mention outside the cancelled tasks is the decision note in
  register-entries.md:419.

Owner decision (option (e), `DEV-0050`, 2026-12-19):

- **Format.** The entry has the same fields, in the same order, as
  `DEV-0039`..`DEV-0047` in `docs/deviations.md`: Area, Scenario IDs,
  HAPI 8.12.0 behaviour, Specification requirement, Chosen behaviour,
  Configuration flag, Debt, Rationale, Normalizer impact, Reviewed.
  `Debt:` is exactly `none`. The heading form is `### DEV-nnnn — …`.
- **Consequence for `relaxed-path-chars` / `relaxed-query-chars`.** The
  consequence is correct against the code. `listen.rs:86` (`RELAXABLE`, Tomcat's relaxable set) lets either list exempt `<`, `>`, `` ` `` and
  `"`, and the decision at `:179`/`:184` runs only on a request `hyper`
  has already accepted. So when the list names one of the bytes `hyper`
  refuses, Frevo still answers the empty `400`. Tomcat's `HttpParser`
  accepts the same set when it is listed, so HAPI processes the request.
  server.listen.006 states this ("also when `relaxed-query-chars` or
  `relaxed-path-chars` lists the character"). No recorded case exercises
  it, so no graded case is affected.
- Proposal, design.md section 3, tasks 7, 33 and 34 and the server delta
  all describe the decision the same way. Nothing was written to `docs/`
  on this branch, which matches task 33 (the coordinator appends it).

Non-blocking:

- `DEV-0050`'s `Scenario IDs` lists server.listen.006 and
  server.params.009. Its Chosen behaviour also cites server.listen.007:
  path characters listed in `relaxed-path-chars`. Adding
  `server.listen.007` to the field when task 33 appends the entry would
  keep the register's index complete. Nothing grades or parses that
  field today.
- Phase (1) of server.start.020 explains both forms through
  `FhirServerConfig<V>` importing `StarterJpaConfig`. That explains the
  gate-on form only. With no gate on, the read comes from
  `StarterJpaConfig` itself. It is an unconditional `@Configuration` in
  `ca.uhn.fhir.jpa.starter.common`, so `Application`'s scan parses it
  directly, hence the `Application` parse line. The recorded outcomes
  stated for each form are correct, so no test changes.


## Round 14 (2026-12-19), against `e4a6f39` (the fix of the round 13 findings): CHANGES_REQUESTED

Scope: `git diff 643fe6c..e4a6f39 -- openspec/changes/add-server-skeleton`.
I checked it against the pinned sources, both records
(`harness/config-roundtrip/hapi-8.12.0-results.json`, 1026 cases;
`harness/server-probe/hapi-8.12.0-results.json`), the corpora,
`harness/config-roundtrip/make_cases.py`, `harness/normalize.py`,
`docs/known-gaps.md`, `docs/deviations.md` and the archived `config` spec.
`openspec validate add-server-skeleton --strict` passes.
`check-registries.sh` reports "registers agree" (44 deviations, 38 debts).
`scenario-coverage.sh` gives 1011 scenarios in scope, 1006 covered and 0
unresolved tags. The 5 uncovered ones are the new scenarios whose tests
task 30 owes (server.error.008, .log.010, .negotiate.018, .route.019,
.start.026), as in round 13. That is not a finding.

What the round 13 fix got right:

- **Headings.** The 16 `### Requirement` headings are identical to
  `e5e5329`'s. The 171 scenario headings are identical to `643fe6c`'s. No
  heading was removed or renumbered against `e5e5329`, and no id is
  duplicated across the two deltas.
- **(1), mostly.** server.start.020 now orders the context refresh in four
  phases, and design.md section 5 step 1, server.start.001 and task 31
  agree with it. I classified every case of the record by its `WARN`
  exception. Candidate-component reads: `PartitionModeConfigurer`,
  `FhirServerConfigDstu2`, `ElasticsearchBootSvcImpl`,
  `WebAppFilesConfigurer`, `CustomContentFilesConfigurer`,
  `McpServerConfig`, `CrCommonConfig`, `StarterCdsHooksConfig`.
  `ConfigurationPropertiesBindException`: the seven beans named, 23 cases.
  `Unable to start web server`: 113 cases. Deferred
  `Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]`:
  F-17 (`server.start.002-b`, `config.unknown.004`) and `cloud-platform`
  (`server.address.007-p`). The archived table
  (`openspec/specs/config/spec.md:2768-2778`) matches. The new `-o`
  (`hapi.fhir.cr.enabled: maybe`, server.start.004 expected) and `-n` (the
  `AppProperties` failure expected) follow from it. One misplacement
  remains (finding 1). It comes from my own round 13 finding 1, which put
  `custom-bean-packages` in the deferred-import phase.
- **(2).** I checked each new or renamed owed id with my own script
  against both records, every `harness/corpus/*.yaml`, the server-probe
  YAML files and the literal and `f"…-{suffix}"` ids of `make_cases.py`:
  `server.start.020-j` to `-p`, `.008-f`, `.025-g`, `server.listen.009-e`,
  `-f`, `.006-f`, `server.cors.010-d`, `server.route.001-h`,
  `server.params.006-j` to `-l` and `.005-m` to `-p`. None exists. The
  recorded `server.listen.009-c`/`-d`, `.006-e`, `server.cors.010-c` and
  `server.route.001-d` to `-g` are now listed as recorded in their oracle
  bullets.
- **(3).** server.log.010, server.cors.001 and server.listen.009 quote
  `server.listen.009-a`'s `application.stdout` exactly. The record has the
  two `StarterJpaConfig` `CORS` lines (`*`), `GracefulShutdown`'s
  `Commencing graceful shutdown. Waiting for active requests to complete`
  on `ionShutdownHook` and `Graceful shutdown complete` on
  `tomcat-shutdown`, then `MatchingQueueSubscriberLoader`,
  `BaseSchedulerServiceImpl` `Shutting down task scheduler...`, Quartz's
  `shutting down.`/`paused.`/`shutdown complete.`, `Closing JPA
  EntityManagerFactory for persistence unit 'HAPI_PU'` and Hikari's two
  lines. The `008-c` reading is gone.
- **(4).** server.params.006 has `-k` (concatenated gzip members) and `-l`
  (raw `0xFF`), both free ids. It states that a body read failure cannot
  be recorded deterministically, so no case is owed for it.
- **(5), except the normalizer list.** The GAP-0001 precedent is
  withdrawn, with the right distinction: `KNOWN_NONDETERMINISTIC` in a
  self-test is not a Frevo-versus-HAPI exception. The section 3 versus
  `docs/known-gaps.md:6-8` conflict is now put to the owner, not resolved
  by the proposer. Option (e) is added and recommended. The recommendation
  holds: `docs/deviations.md` covers "where Frevo deliberately differs
  from HAPI" (its line 4), and the cited `expected_by_deviation` /
  `format_by_dev0039` (`crates/frevo-server/tests/startup.rs:258-263`,
  `:324`) are the per-case pattern it names. Nothing was applied in
  `docs/`: `e4a6f39` touches only the four change files, and
  `DEV-0048` to `-0050` are absent from `docs/deviations.md`.
- **(6), mostly.** Task 7 now depends on the item 1 decision. Tasks 34, 35
  and 36 are conditioned on the option. Task 10b's done condition names
  the `GET /nope` request. There is no dependency cycle: 7 depends on 34,
  or on 35 with 36. 34 depends on the decision and on task 33. 35 depends
  on 36. None of them depends on 7.

1. **`custom-bean-packages` is in the wrong phase. The record shows it is
   raised in phase 1, not with the deferred auto-configuration imports.**
   server.start.020 phase (2) and design.md section 5 step 1 ("import
   candidates (`custom-bean-packages`, beside F-17 and the
   `cloud-platform` read)") group it with F-17 and `cloud-platform` "in
   an order among them not recorded". Task 31 says "import candidates
   beside F-17". The record contradicts that grouping:
   - The deferred imports fail as `Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error processing condition on …`
     (F-17, `cloud-platform`). The `custom-bean-packages` failure names
     another class: `[ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]`
     (`config.read.007-e`, `-e-dstu2`, `-e-dstu3`, `-e-r4b`, `-e-r5`,
     `config.gate.026-c`).
   - `FhirServerConfigR4` is not in `Application`'s `@Import` list
     (`Application.java:30-41`). It is a `@Configuration` in
     `ca.uhn.fhir.jpa.starter.common` (`FhirServerConfigR4.java:12-21`),
     so `@SpringBootApplication`'s component scan registers it. Its
     `@Import` brings in `StarterJpaConfig`, whose
     `@ComponentScan(basePackages = {"${hapi.fhir.custom-bean-packages:}"})`
     (`StarterJpaConfig.java:109`) is the strict read. That import is
     processed while the scanned configuration classes are parsed, which is
     inside `Application`'s component-scan step. The deferred selectors run
     only after `Application`'s whole parse.
   - With no version gate on, the same key fails as `BeanDefinitionStoreException: Failed to parse configuration class [ca.uhn.fhir.jpa.starter.Application]`
     with `Caused by: … PlaceholderResolutionException`
     (`config.gate.026-d`, `config.read.010`, `-b`; config.gate.026 in the
     archived spec). None of the four phases lists this form.

   So the derived order is: candidate-component reads (all scanned classes
   are read before any is parsed), then `custom-bean-packages` (either
   form), and only then F-17 and `cloud-platform`.

   Consequences in the current text:
   - Owed case `-p` (`custom-bean-packages: ${nope}` with
     `server.port: not-a-number`) has no expected outcome, so no failing
     test can be written from it. The source gives one: the
     `custom-bean-packages` failure.
   - The `none` clause ("a component-scan failure of phase 1 when there is
     one, … else server.start.008's or .025's") does not say what
     `custom-bean-packages: ${nope}` gives with `none`. Scanning
     `Application` with a plain `AnnotationConfigApplicationContext` hits
     the same read.

   Fix:
   - Move `custom-bean-packages` into phase 1, after the candidate reads,
     with both of its `WARN` forms (gate on: the `FhirServerConfig<V>`
     import-candidates line; no gate: the `Application` parse line).
     Leave phase 2 as F-17 and `cloud-platform`.
   - Give `-p` its expected outcome (the `custom-bean-packages` failure).
   - Make the `none` clause cover this read too, UNVERIFIED with an owed
     case on a free id (for example `server.start.025-h`: `none` with
     `custom-bean-packages: ${nope}`).
   - Make the same change in design.md section 5 step 1 and task 31.

2. **DEV-0049's normalizer impact still omits places where
   `header_name_case` is defined or applied.** Item 3 of
   register-entries.md section 5 says it names "every rule set" and the
   grader. It misses:
   - `harness/normalize.py`, the harness's own implementation: the rule's
     description at `:131-135` ("which HTTP says is not significant", the
     reason a `DEV-0049` citation would replace), `WIRE_RULES` at `:464`
     and the lower-casing at `:565`;
   - the inline `normalize:` lists that do not go through a rule set:
     `harness/corpus/server-probe.yaml:59` and
     `harness/corpus/server-skeleton.yaml:337`, `:338`, `:346`, `:350`;
   - the generated per-case files that carry it
     (`harness/config-roundtrip/cases/*/requests.json`, 102 files, written
     by `make_cases.py`) and `harness/server-probe/probe-self-test.json`.

   If the owner refuses the entry ("the rule … has to go"), a removal
   working from this list would leave the rule active in those places.
   Add them to the list. For the generated files, saying that they are
   regenerated from `make_cases.py` is enough.

3. **Tasks 34 and 36 have no done condition.** Round 13 point (6) asked
   for one on each new task. Task 35 has one. Task 34 does not. It could
   say: done when `listen_006` passes, with `server.params.009-a`, `-b`
   (and `server.listen.006-f` if it is refused) graded by the `DEV-0050`
   function, or by the `GAP-0002` exception, and when a test shows that a
   case outside the list still fails. Task 36 could say: done when the ADR
   is merged with the owner's approval. Task 7 depends on task 34, so
   without a done condition on 34, task 7 has no point at which it
   unblocks.

Non-blocking: server.start.020 says "127 record cases, 90 of them naming
`common/PartitionModeConfigurer.class`". My count over each whole case
(all runners) is 130 and 92. The figure is descriptive and no scenario
grades it. Restate it with the member it counts, or drop it.


## Round 13 (2026-12-19), against `2345cd5` (the fix of the round 12 findings): CHANGES_REQUESTED

Scope: `git diff efda38d..2345cd5 -- openspec/changes/add-server-skeleton`.
I checked it against the pinned sources, both records
(`harness/config-roundtrip/hapi-8.12.0-results.json`, 1026 cases;
`harness/server-probe/hapi-8.12.0-results.json`, 283 cases), the corpora,
`docs/known-gaps.md`, `crates/frevo-config/tests/oracle.rs` and the archived
`config` spec. `openspec validate add-server-skeleton --strict` passes.
`check-registries.sh` reports "registers agree" (44 deviations, 38 debts).
`scenario-coverage.sh` gives 1011 scenarios in scope, 1006 covered and 0
unresolved tags. The 5 uncovered ones are the new scenarios whose tests
task 30 owes (server.error.008, .log.010, .negotiate.018, .route.019,
.start.026). That is expected at this stage and is not a finding.

What the round 12 fix got right:

- **(1)** The 16 `### Requirement` headings are identical to `e5e5329`'s.
  "CapabilityStatement generated from the wiring" is back above its SHALL
  paragraph. Against `e5e5329`, no scenario heading was removed or
  renumbered, and none is duplicated across the two deltas.
- **(2)** server.params.005: the tester-off decoding is UNVERIFIED. It is
  no longer taken to follow `POST`'s rules. Owed cases `005-m` to `-p` and
  the `GET /nope` request of `005-l` are named, and task 10b implements
  only `005-l` until they are recorded. None of these ids exists in a
  record or corpus.
- **(5)** server.log.010 now matches `ExceptionHandlingInterceptor.java`:
  `:181` is `oo == null`, `:186` is the `ERROR` for an
  `InternalErrorException`, `:193`/`:195` are the `WARN` lines and `:207`
  is the `ERROR` with `toString`. A `DataFormatException` reaches `:207`,
  because `createOperationOutcome` is passed the original exception
  (`:163-165`), so "a parser error" is right. Record `server.params.005-c`
  has no such line. server.params.005 no longer says that Frevo writes
  Tomcat's lines. register-entries.md item 2 agrees, and both scenarios
  cite `DEV-0048, proposed`.
- **(6)** server.error.001 is now conditional. The three cases the unit
  test covers are enough: `InternalErrorException`'s constructors
  (`InternalErrorException.java:56-68`) take one message, and
  `myAdditionalMessages` is only set by the varargs constructor
  (`BaseServerResponseException.java:101-108`), so the `:186` branch
  never has additional messages to drop.
- **(8)** Tasks 31, 18b and 19b depend on task 30. A contradicting record
  waits for a correction and an `APPROVED` round, and each task has a done
  condition. There is no dependency cycle: 10b, 18b, 19b and 31 depend on
  30, and 30 depends on none of them.
- Owed cases that are realistic: `server.route.003-b`
  (`GET /fhir/$x/abc/_history/2`) does reach `id.setParts(null, null,
  "abc", "2")` (`RestfulServer.java:1654`, `:1667`). In
  `server.negotiate.013-b`, the first decoding gives `a%01`, which
  `sanitizeUrlPart` keeps, and the second decoding gives U+0001 in
  HAPI-2249 (`ServerCapabilityStatementProvider.java:718`).
  `server.route.013-h`, `server.address.006-c`, `server.start.020-n` and
  `-o` can all be recorded with the existing runners.

**Correction of my own round 12 finding 3.** I wrote that "the starter's
`@ConfigurationProperties` beans bind when they are created, so on the
sources F-17 comes before a bean-binding failure". The record shows that
this is wrong for `AppProperties`. The proposer followed that premise, so
finding 1 below is mine as much as the proposer's.

1. **server.start.020, .001, design.md section 5 step 1 and task 31 put
   "the starter's bean-binding failures" in one place. HAPI raises them in
   four different phases, and the records show which.** The archived
   config.error.008 table (`openspec/specs/config/spec.md:2768-2778`) and
   the config-roundtrip record show:
   - **Component scan.** These fail while `Application` is parsed:
     binding `AppProperties` (any `hapi.fhir.*` key), a missing
     `fhir_version`, `ElasticsearchProperties`, the strict reads of
     `app_content_path`/`custom_content_path`/`spring.ai.mcp.server.enabled`,
     `cr.enabled` and `cdshooks.enabled`. The `WARN` line is
     `BeanDefinitionStoreException: Failed to read candidate component class: … PartitionModeConfigurer.class`
     (90 cases, `config.dump.006` among them) or the same line naming
     `FhirServerConfigDstu2`, `ElasticsearchBootSvcImpl`,
     `WebAppFilesConfigurer`, `CustomContentFilesConfigurer`,
     `McpServerConfig`, `CrCommonConfig` or `StarterCdsHooksConfig` (37
     more). The mechanism is in `reference/`: `@Conditional(OnPartitionModeEnabled.class)`
     on the `@Component` (`PartitionModeConfigurer.java:18-19`) binds all
     of `hapi.fhir` (`OnPartitionModeEnabled.java:12`,
     `EnvironmentHelper.java:16-17`) while the class path is scanned.
   - **Import candidates.** The strict read of `custom-bean-packages`
     fails as `Failed to process import candidates for configuration class [… FhirServerConfig<V>]`.
     This is the same phase as F-17 (O-6) and the `cloud-platform` read
     (`server.address.007-p`).
   - **`onRefresh`.** `scheduling_disabled` fails as
     `ApplicationContextException: Unable to start web server`, the same
     wrapper as `server.*` binding (server.start.004-c and the 113 cases
     that carry it).
   - **Singleton creation, after `onRefresh`.** The `CrProperties`,
     `CareGapsProperties`, `CqlCompilerProperties`, `CdsHooksProperties`,
     `CqlProperties`, `CqlData` and `CqlTerminologyProperties` beans fail
     as `ConfigurationPropertiesBindException: Error creating bean with name '<bean>'`,
     not wrapped in "Unable to start web server" (23 cases, for example
     `config.error.008-cr`, `config.unknown.005`).

   Component scanning runs while `Application` is parsed. The
   auto-configuration imports, whose conditions raise F-17 and the
   `cloud-platform` failure, are deferred until after it. So the order
   derived from the record is:

   1. the environment stage;
   2. `spring.main.*`;
   3. `spring.main.sources`;
   4. the component-scan failures (`AppProperties` and the others above);
   5. F-17, the `cloud-platform` read and `custom-bean-packages`, in an
      order not yet recorded;
   6. the reactive failure (`onRefresh`);
   7. `server.*` binding and `scheduling_disabled`;
   8. the singleton-creation binding failures, the context path, the
      wiring failures and the rest of the list.

   With `none`, the component-scan failures come before server.start.008's
   `VersionedUrlFallbackConfig` failure, which is a bean-creation failure.

   What the current text gets wrong:
   - server.start.020's new THEN puts F-17 and `cloud-platform` "before
     any singleton bean exists … then the configuration layer's failures in
     binding the starter's beans … both raised when their bean is created".
     That is the reverse of the record for every `hapi.fhir.*` key of
     `AppProperties`.
   - "Frevo reports the starter's beans first" against server.start.004
     and .006 is wrong for the singleton-creation beans: their records
     show they are created after `onRefresh`.
   - The `none` clause ("the failure after `spring.main.sources` is always
     server.start.008's or .025's") is wrong for a component-scan failure.
     The reactive clause omits the starter's beans altogether.
   - Task 31's note "with `-n`, F-17 before the starter's bean-binding
     failures, which Frevo currently reports first" now asks the
     implementer to break a correct order. What Frevo does today is
     different again. `start()` returns `frevo-config`'s `Refresh` failure
     before `checks()` runs (`crates/frevo-server/src/start/mod.rs:394-397`,
     `crates/frevo-config/src/failure/mod.rs:388-394`), so every
     `Refresh`-stage failure is reported before `spring.main.*` and
     `spring.main.sources` too. That is the `-j` defect, and it also
     affects `none` and `reactive`.

   Fix:
   - Split the "starter's beans" entry of server.start.020's order (and
     server.start.001 and design.md section 5) by the phases above, citing
     the config.error.008 rows and the `WARN` exceptions that show them.
   - Keep `-n` (`server.port: not-a-number` with an unconvertible
     `hapi.fhir.default_page_size`), now expected to report the
     `AppProperties` failure.
   - Change `-o` to a singleton-creation bean (`server.address: not a host`
     with config.error.008's `hapi.fhir.cr.enabled: maybe`), expected to
     report server.start.004.
   - Add owed pairs for the cases nothing records yet:
     `server.start.008-f` (`reactive` with
     `hapi.fhir.default_page_size: abc`), `server.start.025-g` (`none`
     with the same), and `server.start.020-p` (`custom-bean-packages:
     ${nope}` with `server.port: not-a-number`). None of these ids exists
     yet.
   - Reword task 31 to state what Frevo does today (all `Refresh`-stage
     failures first) and what it must do once the cases are recorded.

2. **Five owed case ids are already recorded cases with other content.**
   An oracle-builder working from section 9 cannot record them under these
   ids, and a test written from the scenario would grade the wrong record.
   - `server.listen.009-c` is owed for `SIGINT` (server.listen.009). The
     record's `-c` is `server.shutdown: immediate`
     (`make_cases.py:1957`).
   - `server.listen.009-d`, added in this round, is owed for an empty
     `timeout-per-shutdown-phase`. The record's `-d` is
     `timeout-per-shutdown-phase: 2s` (`make_cases.py:1959`).
     `startup::listen_009` already grades `-a` to `-d`.
   - `server.listen.006-e` is owed for the `CharacterEditor` forms. The
     record's `-e` is `relaxed-query-chars: ["{", "|"]`
     (`make_cases.py:1948`).
   - `server.cors.010-c` is owed for `null` header elements. The record's
     `-c` is `allowed_headers: []` (`make_cases.py:2096`).
   - `server.route.001-g` is owed for `/fhir//`. The probe corpus's `-g`
     is `GET /fhir?_getpages=`.

   Rename the owed cases to free ids (`server.listen.009-e`, `-f`,
   `.006-f`, `server.cors.010-d`, `server.route.001-h`) in the spec, in
   section 9 and in tasks.md. Also list the recorded `-c`/`-d`/`-e` cases
   in the oracle bullets of server.listen.009, .006 and server.cors.010:
   server.listen.009's bullet names only `-a`, `-b`, although `-c`
   (immediate) and `-d` are recorded and graded.

3. **server.log.010: the start-up and shutdown lines are already recorded,
   but not in the case it names.** The scenario marks the
   `CORS is enabled…` lines and Spring Boot's graceful-shutdown lines
   UNVERIFIED and owes "readings of the standard output already recorded"
   for `server.start.008-c` and `server.listen.009-a`. Record
   `server.start.008-c` has no `stdout` in its `application` member
   (keys: `main`, `started`, `start_signal`, `exit`, `config_lines`,
   `stack_frame_lines`, `stderr`, `requests`), so that reading cannot be
   done. `server.listen.009-a`'s `application.stdout` holds both groups:
   - `c.u.f.j.starter.common.StarterJpaConfig : CORS is enabled on this server`
     and `CORS allows the following origins: *`;
   - `o.s.b.w.e.tomcat.GracefulShutdown : Commencing graceful shutdown. Waiting for active requests to complete`
     and `Graceful shutdown complete`;
   - the Quartz, Hikari and JPA shutdown lines.

   State them as recorded (case `server.listen.009-a`), drop the
   UNVERIFIED and the `008-c` reading, and make server.log.010's oracle
   include that case's start and `SIGTERM`. Update register-entries.md
   item 2 and section 9 to match.

4. **server.params.006: three of the four UNVERIFIED items still have no
   owed case.** The clause lists a gzip stream corrupt after its header,
   bytes after the first gzip member, a body that is not valid UTF-8 and a
   read failure. Only the first has a case (`006-j`). The notation comment
   says "Each names the owed case that decides it", and round 12 point (4)
   asked for none to be left without one.
   - Add `server.params.006-k`: `POST` form body made of two concatenated
     gzip members, with `Content-Encoding: gzip`. Java's `GZIPInputStream`
     reads concatenated members, so the record decides whether the second
     member's parameters appear.
   - Add `-l`: a form body holding the raw byte `0xFF`.
   - Say that a read failure cannot be recorded deterministically.

   Both ids are free.

5. **register-entries.md section 5, item 1 (GAP-0002) and item 3 (DEV-0049):
   the precedent and the mechanisms are not described correctly.**
   - (a1) is presented as "on the GAP-0001 precedent", but GAP-0001 is a
     different kind of entry. It records that HAPI's own record cannot be
     reproduced ("HAPI 8.12.0 on the same cases: not applicable"). Its test
     is the record's self-test (`crates/frevo-config/tests/oracle.rs:171-198`),
     not a comparison of Frevo with HAPI. (a1) would be the first gap that
     turns a Frevo-versus-HAPI difference green. `docs/known-gaps.md` allows
     that with owner approval ("A gate may only be considered green with a
     gap open if …"). CLAUDE.md section 3 says that recording a gap "does
     not make a red gate green". The owner has to see this conflict and
     rule on it. The item hides it behind a precedent.
   - The item also leaves out the constitution's own exception mechanism
     (section 1: "`docs/deviations.md` is the only exception mechanism").
     That is a deviation entry with a per-case grader, as `DEV-0039` uses
     `format_by_dev0039`. The same delta handles another `hyper`
     limitation, lower-case header names, as `DEV-0049` with a normalizer.
     Add it as an option, say why it is or is not preferred to (a1), and
     restate the recommendation.
   - DEV-0049's normalizer impact lists `server-probe.yaml` lines 22-23
     and `make_cases.py` lines 1788-1794. It omits
     `harness/corpus/server-skeleton.yaml:22-26`, the live corpus that
     server.oracle.001 (the scenario that cites DEV-0049) governs. It also
     omits `server-probe.yaml:24` (`capbase`) and the grader that
     implements the rule (`crates/frevo-server/tests/common/wire.rs:366`,
     `:522`). The entry has to name every place the rule is applied.

6. **tasks.md: the consequences of GAP-0002 have no task, and task 7 does
   not depend on that decision.**
   - Task 30 re-tags `server.params.009-a` and `-b` to server.listen.006.
     After that, `differential::listen_006` stays red until the owner
     decides item 1, and task 7 (Covers server.listen.001-.014) cannot be
     done. Task 7 should say that it depends on item 1.
   - No task writes the (a1) oracle exception (oracle-builder, after the
     owner's approval). No task builds the (b) adapter or its ADR (an
     implementer task plus a `[chore]` ADR).
   - Add these conditioned on the decision, or one task per option.
   - Task 10b's done condition omits the owed `GET /nope` request of
     `005-l`, which its own text says it waits for.


## Round 12 (2026-12-19), against `1c4145b` (the spec correction from implementation-notes.md, tasks 4 to 21): CHANGES_REQUESTED

Scope: `git diff e5e5329..1c4145b -- openspec/changes/add-server-skeleton`.
I checked it against `harness/config-roundtrip/hapi-8.12.0-results.json`
(1026 cases), `harness/server-probe/hapi-8.12.0-results.json` (283 cases)
and the pinned sources. I also read commits `68951a6` (task 12) and
`f557ff2` (task 6), and the two oracle fixes `7dc1ace` and `d44c17c`.
`openspec validate add-server-skeleton --strict` passes. No scenario heading
was removed or renumbered, and there are no duplicate IDs (171 headings).

What I confirmed in the records and sources:

- **CONNECT, TRACE, FOO.** Record `server.route.013-c` is Tomcat's `501`
  page with no FHIR headers and no access line. `-d` is `405` with
  `Allow: HEAD, DELETE, POST, GET, OPTIONS, PUT` and an empty body. `-e`
  is Spring's JSON `501` with `Connection: close`. server.route.001, .013,
  server.header.007 and design.md section 3 now agree with each other.
- **O-9.** Record `server.params.005-l` (`gates.tester` false, `started`
  true) prints `[[q, b]]` for `PUT`, `PATCH` and `DELETE`. Records
  `005-b`, `-j` and `-k` (tester on) print `[[q]]`. Records `005-e` to `-i`
  and `006-f` to `-i` match the values the scenarios now quote.
- **server.log.009.** `addLogAndSwallow(Throwable.class)` is at
  `Pointcut.java:668-672`. Record `-a` has a `200`, an empty `access_log`
  and the `BaseInterceptorService` `ERROR` line as quoted.
  `SERVER_HANDLE_EXCEPTION` (`Pointcut.java:222-228`) declares no swallow
  spec, so server.log.004's new clause is right.
- **server.pipeline.001.** The registrations are at
  `StarterJpaConfig.java:435` and `:477`, and
  `DEFAULT_EXCEPTION_HANDLER.handleException` is at
  `RestfulServer.java:1281`. Correct.
- **Counts.** 1026 cases, 584 with `application.started`, 138
  `application_failures`, as `crates/frevo-config/tests/oracle.rs:159`
  asserts.
- **Context-root redirect before the valve.** No recorded redirect
  contradicts it: the only 302s are `server.listen.014-a`, `-b`, `-d` and
  `-e`. It is UNVERIFIED with owed case `-f`. Acceptable.
- **New scenarios checked against source.** server.route.019
  (`ReadMethodBinding.java:124-160,168-195`; `_count` starts with `_`, so
  the read matches and HAPI-0384 is thrown in `invokeServer`).
  server.negotiate.018 (`RestfulServerUtils.java:528-531`, the strict map
  built before the lenient entries in `EncodingEnum.java:85-103`).
  server.error.008 (`ExceptionHandlingInterceptor.java:153-156`).
  `BaseServerResponseException(int, Throwable)` takes `getMessage()`, so
  the parser message is the diagnostics. server.start.011's SSL rule
  (`Ssl.java:33`, `TomcatServletWebServerFactory.java:359`).

**Point (4), codegen.output.006 and `\u{75}nsafe`: keep the escape and do
not reword the scenario.** The scenario requires "no `unsafe` block" and the
`forbid`. The test (`codegen_r4.rs:5232`) is stricter: it rejects any
`unsafe` that is not `unsafe_code`. Tests may be stricter than their
scenarios. Rewording it to "outside string literals" would loosen an
archived oracle so that it accepts what the generator now emits, which is
what constitution section 3 forbids. It would also need a MODIFIED `codegen`
delta in a change that does not own that capability. The escape is a
generator rule (section 4: fix the generator, not the output). The `&str`
value is byte-identical, and `rustsrc.rs:242` has a unit test for it. It
does not hide real unsafe code: `quote` escapes only inside string
literals, so an `unsafe` keyword or block emitted anywhere else, doc
comments included, still fails the test, and `#![forbid(unsafe_code)]`
still rejects any unsafe code at compile time (section 5). Close
register-entries.md section 5 item 5 this way. design.md's sentence
"`codegen.output.006` forbids the word `unsafe`" describes the test, not
the scenario.

**Point (5), tests edited by implementers: nothing was weakened.**
- `68951a6` moves `an_internal_error_with_no_message_has_no_diagnostics`
  from a route added to `app()` to `app_with(handler)` on
  `GET /fhir/metadata`. The assertion block is not in the diff, so it is
  unchanged. The test's earlier doc comment already said it should move to
  this seam.
- `f557ff2` (task 6) removes no assertion: its removed lines are doc
  comments, the old `supported_profiles` and `description` stubs, and
  generator plumbing. `generated_code_contains_no_unsafe` is untouched.
- `7dc1ace` sets `narrative_enabled: false`, the packaged value, in
  `server.cors.001-a`.
- `d44c17c` swaps one request in `server.log.002-b` and still compares
  every field of the line.
- The `format_by_dev0039` grader asserts that HAPI's `Content-Type` was XML
  or Turtle and that the `Content-Location` id appears in HAPI's body
  before it replaces either. Status, the other headers and the access line
  stay compared.

None of these narrows an oracle.

**Point (3), scope.** These are needed, because each is reachable with
this change's wiring and would otherwise produce an unexplained diff:
server.route.019, server.negotiate.018 and task 10b (`005-l` is a recorded
case that starts). server.error.008 and the additional-messages clause of
server.error.001 cannot be reached in this change, but they are small and
belong to the exception handler this change ports. Keeping them is fine.
server.start.026 belongs here because `restfulServer`,
`loggingInterceptor` and `corsInterceptor` are this change's beans.
Tasks 18b and 19b are small. The exotic owed cases (the `\E` pattern,
lookahead in `internal-proxies`, `protocol-header-https-value: null`, Host
case) cost one config-roundtrip case each, which is cheaper than a debt
entry, so they can stay. The scope problem is task 31 (finding 8), not the
list of cases.

**Point (6), owner items:** see findings 5 and 7. Items 2 and 4 to 9 are
honest and give their options.

1. **The requirement "CapabilityStatement generated from the wiring" was
   deleted.** The diff replaces
   `### Requirement: CapabilityStatement generated from the wiring` with
   `#### Scenario: [server.error.008] …`. As a result:
   - the requirement's SHALL paragraph ("Frevo SHALL answer
     `GET <base>/metadata`, …", spec.md:2020-2024) now sits inside
     server.error.008, after its oracle bullet;
   - server.metadata.003 to .015 now belong to "Error responses";
   - on archive, the requirement disappears from `openspec/specs/server/`
     and its scenarios merge into the error requirement.

   `openspec validate --strict` does not catch this, because the file is
   still well formed. The heading list before the change had 16
   requirements; after it, 15. Put the heading back between
   server.error.008's oracle bullet and the SHALL paragraph.

2. **Form bodies of `PUT`, `PATCH` and `DELETE` with gate `tester` off:
   the decoding rules have no owed case, and the stated rule is probably
   wrong.** server.params.005 says that such a body, "beyond this record
   (its limits, `+`, a malformed escape), follows `POST`'s rules here,
   UNVERIFIED". It names no owed case, and task 10b implements it.

   Record `005-l` itself says the body comes from Spring's form filter, not
   from Tomcat's `Parameters`. That filter decodes with
   `FormHttpMessageConverter.read` (spring-web 6.2, not in `reference/`).
   As I know that code, it differs from the container on every point the
   clause names:
   - `StringUtils.tokenizeToStringArray(body, "&")` trims each piece and
     drops empty ones;
   - `URLDecoder.decode` throws `IllegalArgumentException` on `%zz`. That
     probably fails the request in the filter, before HAPI. It is not
     dropped with Tomcat's `INFO` line;
   - the filter reads the body stream itself, so neither
     `max-http-form-post-size` nor `max-parameter-count` applies.

   This is unrecorded, which is the point. If task 10b reuses `POST`'s
   rules, each of these becomes an unexplained diff in a config-roundtrip
   case.

   Add owed config-roundtrip cases with the `005-l` file:
   - `005-m`: `PUT`, body `a=%zz&b=1`;
   - `005-n`: `PUT`, a form body over 2 MB;
   - `005-o`: `PUT`, 10001 body parameters;
   - `005-p`: `PUT`, body ` b =2&&c` (whitespace, an empty piece, a name
     with no `=`).

   Mark the rule UNVERIFIED with those cases, and make 10b depend on them,
   implementing only `005-l` until they are recorded.

   Only two recorded cases start with the tester gate off (`005-l` and
   `server.cors.001-a`). Neither sends a request outside `/fhir`. Under the
   same mechanism, `WebMvcAutoConfiguration` is active in that mode. Add
   one owed request for server.listen.003 (`GET /nope`) to `005-l`'s
   requests, so the record shows whether the non-FHIR answers depend on
   the gate.

3. **server.start.020: the new place of the "starter's beans" failures
   against `server.*` binding has no owed case and goes against O-6.** The
   corrected order puts "the configuration layer's failures in binding the
   starter's beans" after `spring.main.sources` and before `server.*`
   binding (server.start.002, …). Owed case `-j` only covers the
   `spring.main` side of that place.

   Oracle finding O-6 (oracle-findings.md:18) records that F-17 for an
   unconvertible `server.port` is raised "during bean-factory
   post-processing (configuration-class import), before `onRefresh`".
   That is before any singleton exists. The starter's
   `@ConfigurationProperties` beans bind when they are created, so on the
   sources F-17 comes before a bean-binding failure. The same reasoning
   applies to `spring.main.cloud-platform: ${nope}`, which is also raised
   in condition evaluation.

   Add owed case `server.start.020-n`
   (`server.port: not-a-number` with an unconvertible
   `hapi.fhir.default_page_size`). Either state the derived order (F-17
   first) or mark the bean-binding place UNVERIFIED on both sides. Right
   now the text asserts a place that only `-j` can decide, and `-j` does
   not test it.

4. **UNVERIFIED clauses that name no owed case.** The notation comment
   added in this round says "Each names the owed case that decides it".
   These do not:
   - server.listen.009: an empty `timeout-per-shutdown-phase` keeps `30s`.
     Recordable: a config-roundtrip case with
     `spring.lifecycle.timeout-per-shutdown-phase: ""` and a `SIGTERM`
     during a slow request, or at least the start.
   - server.route.013: "`TRACE` outside the FHIR base is UNVERIFIED". Owe
     `TRACE /nope`.
   - server.negotiate.013: control characters in a string ("no record
     contains one"). Owe a request whose OperationOutcome diagnostics
     carries one. If server.params.009's sanitising removes it from
     parameter names, use a path token (`GET /fhir/Foo%01`), or say why
     none is recordable.
   - server.log.002: "`${id}` of an id with a version and no resource
     type … is not modelled". This is a stated difference from HAPI with
     no case and no `DEV-`. Owe the request (for example
     `GET /fhir/_history/1/_history/2`, whichever path reaches `setParts`
     with a version and no type), or say why it is unreachable in this
     change.
   - server.params.005's tester-off decoding (finding 2).

   An oracle-builder working from register-entries.md section 9 will not
   record cases that are not listed. Add each to that list.

5. **server.log.010 and DEV-0048 misstate when HAPI writes
   `Failure during REST processing`, and the oracles of server.params.005
   and server.log.010 contradict each other.**
   `ExceptionHandlingInterceptor.createOperationOutcome` logs only when the
   exception carries no OperationOutcome (`oo == null`, `:181`).
   - Record `server.params.005-c` (a `400` from server.route.011, whose
     exception carries its own issue) has no such line. The scenario's
     "for an error below `500`, `WARN` …" is therefore wrong for every
     server.route.011 answer.
   - For an exception that is not a `BaseServerResponseException` (an
     escaped runtime exception, a `DataFormatException`), the line is
     `ERROR` `Failure during REST processing: <toString>` with the trace
     (`:207`). The plain `ERROR Failure during REST processing` (`:186`) is
     only for a thrown `InternalErrorException`.
   - The list also omits Tomcat's `INFO`
     `o.apache.coyote.http11.Http11Processor` "Error parsing HTTP request
     header" lines and their stack trace (record `server.params.009-a`).

   Fix log.010's bullet and register-entries.md section 5 item 2's "HAPI
   8.12.0 behaviour" the same way. add-observability will build from this
   text.

   Also fix the contradiction between the two oracles:
   - server.params.005's new THEN-style clause says "the container writes
     two physical lines" and "the log lines are owed to an access-log style
     comparison of the container's logger (server.log.010)";
   - server.log.010 says Frevo writes none and its oracle "does not see
     these lines".

   A test written from server.params.005 could assert that Frevo writes
   Tomcat's lines. State in server.params.005 that these are HAPI's lines,
   which Frevo does not write (server.log.010), and drop the owed
   comparison, or make log.010's oracle that comparison.

   Constitution section 1 says every difference cites its `DEV-` entry.
   server.log.010 and server.header.002 point at "register-entries.md
   section 5, item 2/3". Cite them as `DEV-0048, proposed` and
   `DEV-0049, proposed`, as the other proposed entries in this delta are.

6. **server.error.001: additional messages are unconditional in the
   scenario and conditional in HAPI.** The new clause says that an error
   carrying `getAdditionalMessages()` gets one more issue per message. In
   HAPI the loop (`ExceptionHandlingInterceptor.java:198-205`) is inside
   the `oo == null` branch of `createOperationOutcome`. An exception that
   carries its own OperationOutcome gets no extra issues, and neither does
   a non-HAPI exception. The unit test this clause names would assert the
   wrong thing for the first case. Add the condition: "an error with no
   OperationOutcome of its own".

7. **register-entries.md section 5, items 1 and 3: one consequence is
   missing from each.**
   - Item 1 (GAP-0002) does not say how the differential tests treat the
     cases. Once task 30 re-tags them, `server.params.009-a` and `-b` make
   `listen_006` (and today `params_009` and `error_003`) red. A known gap
   "does not make a red gate green" (CLAUDE.md section 3). The GAP-0001
   precedent is a test that names the case, cites the gap and requires
   that it, and only it, differs. Say whether option (a) means that
   mechanism, which is an oracle change the owner approves together with
   the gap, or a red gate until `add-server-transport-options`. The owner
   cannot weigh option (a) against (b) without knowing this.
   - Item 3 (DEV-0049) omits the normalizer impact. The difference is
     hidden today by `header_name_case`, which every rule set in
     `harness/corpus/server-probe.yaml:22-23` and `make_cases.py:1788-1794`
     applies, and which cites no `DEV-` entry. The entry has to name that
     normalizer as its mechanism, and server.oracle.001 has to cite the
     entry once it is accepted. Otherwise the normalizer keeps masking an
     undocumented difference.

8. **Task 31 lets the implementer change behaviour before the spec
   states it.** Task 30 says "Any record that contradicts the spec goes
   back to the proposer". Task 31 says "For each owed case once recorded:
   … follow" the record. For a record that agrees with the spec, Frevo
   already follows the spec, so there is nothing to do. For one that
   disagrees, the implementer would build behaviour no scenario states,
   and a test written from the spec would then fail. Constitution: no
   `crates/` edit without an approved spec.

   Reword task 31 so that:
   - it depends on task 30;
   - for each contradicting record it also depends on the proposer's
     correction and a review round;
   - it has a done condition: every owed case of section 9 is either
     recorded with its scenario matching, or moved, with the owner's
     decision, to `docs/known-gaps.md` or `docs/tech-debt.md`. Without one,
     the change cannot be archived.

   Do the same for 18b and 19b, which already say "once the owed case …
   is recorded".


## Round 11 (2026-12-19), against `7583cf0` (the round 10 fix only): APPROVED

Scope: `git show 7583cf0` (design.md, the server delta and tasks.md; the
review.md hunk in it is the round 10 text, unchanged).

Round 10 finding 1 is resolved:

- server.params.005 now says the packaged configuration's `PUT` form body
  adds nothing, citing record `005-b` (`[[q]]`). `PATCH` and `DELETE` are
  marked "not recorded (recordable, owed)", with sub-cases `-j` and `-k`
  that use the same request shape.
- The cause is stated as unexplained, and the scenario says the sources
  predict the opposite (`OrderedFormContentFilter`). The `@EnableWebMvc`
  explanation is labelled UNVERIFIED, and the scenario says its sources
  are not in `reference/`.
- Owed sub-case `005-l` (`005-b` with every `hapi.fhir.tester*` key removed)
  has a stated outcome rule: either a conditioned THEN clause or a statement
  that the behaviour does not depend on the tester keys. design.md section 6
  says the same.
- Task 10a lists `005-j`, `-k` and `-l` among the cases to record.
- The server.metadata.014 and design.md section 7 wording now describes the
  registry map as pre-sized (`new HashMap<>(myMap.size())`,
  `ResourceSearchParams.java:66`). The equal-table claim is limited to
  "no parameter filtered out, as in the record". That limit is needed: with
  filtering, the registry table is sized by the unfiltered count and can
  exceed the copy's, and then the order inside a bucket is no longer the
  insertion order. Correct as written.
- Scenario IDs: no heading added or removed; only sub-cases. No unlisted
  difference from HAPI, and no new deviation needed.

No findings.

## Round 10 (2026-12-19), against `bb523c7` (server.params.004-.006 correction from implementation-notes.md "Task 10" items 1-4, only): CHANGES_REQUESTED

Scope: `git show bb523c7` only. I checked it against
`harness/server-probe/hapi-8.12.0-results.json` (cases `server.params.004-*`
to `006-*`), `harness/server-probe/hashmap-order.json` (JVM `21.0.12.1`),
`UrlUtil.java:349-392,575-581`, `RestfulServer.java:1070-1110`,
`StringUtil.java:72-80`, `ResourceSearchParams.java:59-75,132-134`,
`Application.java:57-65` and Spring Boot's `WebMvcAutoConfiguration.java:146-177`.

These claims match the record or the source:

- `004-d`: `[[x, BBAa, AaBB, BBBB, AaAa]]`. The four names share a hash and
  land in bucket 15; `x` lands in bucket 8. `computeIfAbsent` inserts at the
  bucket head and `toQueryStringMap` copies with `put`, so the bucket comes
  out in reverse arrival order.
- `004-c`: `[[p12, p11, p1, ..., p10]]`. I recomputed this. With 16 slots,
  `p12` goes to bucket 0, `p11` and `p1` to bucket 1 in arrival order, and
  `p10` to bucket 14, which gives the recorded order. With 32 slots
  (`size/0.75+1`, the old Java 17 text) `p1` would come first. So Java 21's
  `ceil(n/0.75)` sizing is confirmed.
- `005-b` `[[q]]`, `005-c` `[[b]]` and `005-d` `[[a, b]]` are as quoted.
- The new `006` clauses follow `RestfulServer.java:1078-1087` and
  `UrlUtil.java:357-359`:
  - the leading `?` is dropped;
  - the BOM is dropped by `toUtf8String`;
  - `multipart/form-data` with a query gives the query's parameters only;
  - the body is read by `loadRequestContents`.
- `computeIfAbsent` resizes lazily, so the first map can be one doubling
  smaller than the text says. The final order depends only on the `put`
  copy's table, so this is not observable. Not a finding.
- `Application.hapiServletRegistration` sets no multipart configuration.
- Every unrecorded Tomcat claim (multipart, 2 MB, 10000 parameters,
  container BOM, container `??`) is marked "recordable, owed" and has a
  named sub-case. Task 10a records them and regrades GET/POST against a
  column built HAPI's way.
- Scenario IDs: no heading is added or removed. Only sub-cases were added
  (`004-d`, `005-c` to `-i`, `006-f` to `-i`).
- Side-note on server.metadata.014: it is consistent with the record.
  - `014-a` has 28 parameters. `ceil(28/0.75)=38` gives 64 slots, and the
    recorded order is in strictly ascending 64-slot buckets.
  - The registry map is presized (`new HashMap<>(myMap.size())`,
    `ResourceSearchParams.java:66`), not "grown by insertion from 16" as the
    parenthetical says. For every `n` its final table still equals the
    copy's `tableSizeFor(ceil(n/0.75))`, so each bucket keeps the registry's
    insertion order and the conclusion holds.
  - The colliding pairs (`code`/`instance`, `_lastUpdated`/`jurisdiction`,
    `title`/`type`, `status`/`base`) are fixed by the record.
  - Correct the wording when convenient. Not a finding.

1. **The `PUT`/`PATCH`/`DELETE` form-body clause claims more than the record
   holds, and treats a contradiction with the source as if it were
   explained.**
   - **PATCH and DELETE are not recorded.** server.params.005 says "for
     `PUT`, `PATCH` and `DELETE` a form body adds nothing ... as the record
     holds". Only `PUT` is recorded (`005-b`, `PUT /fhir/$foo?q=a+b`, body
     `b=2&q=3`, `[[q]]`). No `PATCH` or `DELETE` case with a form body
     exists. These two must be marked "recordable, owed" with named
     sub-cases (for example `005-j` `PATCH`, `005-k` `DELETE`).
   - **The source predicts the opposite.** Spring Boot 3.5.14 registers
     `OrderedFormContentFilter` by default
     (`WebMvcAutoConfiguration.java:173-177`,
     `spring.mvc.formcontent.filter.enabled`, `matchIfMissing = true`). That
     filter adds a `PUT`/`PATCH`/`DELETE` form body to `getParameterMap()`,
     which `RestfulServer.java:1106` copies. The record says it does not.
     design.md section 6 reads "so Spring's `FormContentFilter` contributes
     nothing observable here", which presents the record as the
     explanation. The cause is not identified anywhere in the artifacts.
   - **Likely cause, unverified.** `FormContentFilter`'s and
     `FhirTesterMvcConfig`'s sources are not under `reference/`.
     `WebMvcAutoConfiguration` is
     `@ConditionalOnMissingBean(WebMvcConfigurationSupport.class)` (`:148`).
     The starter's `FhirTesterConfig` imports `ca.uhn.fhir.to.FhirTesterMvcConfig`
     (`@EnableWebMvc` in the testpage overlay), and only under
     `FhirTesterConfigCondition`, which is true when any `hapi.fhir.tester*`
     property exists. If that is the cause, the packaged configuration has no
     form filter. A configuration without `hapi.fhir.tester` would get the
     auto-configured filter, and then a `PUT`/`PATCH`/`DELETE` form body
     *would* add parameters. That is a configuration-dependent parity
     difference that no scenario states.
   - **Required changes.**
     - Say plainly in server.params.005 and design.md section 6 that the
       cause is unexplained (or give the hypothesis above as unverified).
     - Add an owed sub-case that repeats `005-b` with every
       `hapi.fhir.tester.*` key removed. If it adds `b`, add a THEN clause
       conditioned on the tester keys. Otherwise state that the behaviour
       does not depend on them.
     - Add both to task 10a's list of cases to record.

No other findings. No unlisted difference from HAPI is introduced, and no
new deviation is needed.

## Round 9 (2026-12-18), against `7301358` (the task 2b record, O-6 to O-8, only): APPROVED

Scope: `git show 7301358` only, checked against
`harness/config-roundtrip/hapi-8.12.0-results.json` (recorded in `22ebcdd`)
and `oracle-findings.md` O-6, O-7, O-8.

Checked against the record:

- `server.start.008-e`: exit 1, `config_lines` hold F-17's analysis
  (`Invalid value 'not-a-number' ... 'URL [file:application.yaml] - 2:14'`,
  `Failed to convert to type java.lang.Integer`, one "Additionally" line,
  the action). The `WARN` line quoted in server.start.020 matches the
  recorded line character for character (logger field
  `onfigReactiveWebServerApplicationContext`, Actuator's
  `ManagementContextAutoConfiguration$DifferentManagementContextConfiguration`),
  and it is followed by the `ConditionEvaluationReportLogger` `INFO` line,
  as stated. The servlet form (`server.start.002-b`, `-c`) names springdoc's
  condition, so the "different `WARN` line" clause added to .002 is right.
- `server.start.008-d` config lines are identical to `-b`'s (reactive
  failure with F-1 present).
- `server.start.003-g` config lines are identical to `server.start.012-a`'s
  (`70000` with F-1 reports F-1), `application.started` false.
- `server.start.025-e` and `-f` config lines are identical to
  `server.start.008-a`'s (`VersionedUrlFallbackConfig`, parameter 1); F-17
  is not reported with `none`.
- config.oracle.001: 1025 cases, `application_failures` 138 (includes
  `003-g`, `025-e`, `025-f`), 583 with `application.started`;
  `runner_disagreements` still only `server.start.008-c`.
- Ordering rule (server.start.020), design.md section 5 step 3 and the
  `none` paragraph, tasks.md 2b/5 and proposal.md agree with each other and
  with the record. The added claim that `reactive` precedes the other
  `server.*` binding failures (.004, .006) is a source inference, not a
  recorded case; it is consistent with the servlet record (those failures
  surface as `Unable to start web server` in `onRefresh`) and with
  `ReactiveWebServerApplicationContext.onRefresh` failing on the factory
  bean-name lookup before any customiser binds `ServerProperties`, and the
  scenario's "the record wins" clause covers it. Not a finding.
- Scenario IDs: the set of `Scenario: [...]` headings in the server delta is
  unchanged; the config delta changes no heading.
- No difference from HAPI is introduced; no new deviation is needed.

No findings.

## Round 8 (2026-12-18), against `0c0d49a` (the round 7 fixes only): APPROVED

Scope: commit `0c0d49a`, covering `specs/config/spec.md` (config.oracle.001),
`specs/server/spec.md` (server.start.003, .008, .020), `design.md` section 5,
`tasks.md` (2b, 5) and `proposal.md` (the O-findings summary). I checked it
against `harness/config-roundtrip/hapi-8.12.0-results.json` and `reference/`.

1. **Round 7 finding 1 (config.oracle.001) is resolved.**
   - The record has 1020 cases. `application_failures` has 135 entries, and
     583 cases have `application.started: true`. These match the text.
   - The new AND clause grades every `server.*` case on its `"application"`
     member. It names 003-d, 008-a and 025-a to -d, all of which are in
     `application_failures`.
   - The `config.*` cases that the server scenarios cite are
     config.unknown.004, config.collection.006, config.gate.004 and -b,
     config.yaml.008 and config.coerce.016-b, .017-b, -d and .026. All are
     present and all are in `application_failures`, so grading them on
     their failure lines is well defined.
2. **Round 7 finding 2 (`reactive`) is resolved.**
   - `ReactiveWebServerApplicationContext.java:84-91` wraps
     `createWebServer()` in `onRefresh` and throws `Unable to start reactive
     web server`. The citation is correct.
   - In the servlet record, every listed wiring failure is raised inside
     `onRefresh`. That covers 012-a, 013-a, 015-*, 018-a, 019-*, 020-b to -d
     and -h, all under `Unable to start web server` /
     `Unable to start embedded Tomcat`. The context-path, server.address
     and other `server.*` binding failures (005-*, 004-c, 006-*) are raised
     there too, when the `tomcatServletWebServerFactory` customizers run.
   - Under `reactive`, no servlet factory is created, so all of these follow
     the reactive failure. server.start.020 and design step 3 say this.
   - The rule leaves one exception: post-processing failures can still
     precede `reactive`. The only such failure in the order list is F-17,
     which is a springdoc WebMvc condition and may not be evaluated in
     reactive mode. It is correctly left to the owed case 008-e, not guessed.
   - 008-d (`reactive` with an interceptor class) is the F-1 combination
     that round 7 asked for.
3. **Round 7 finding 3 (port range) is resolved.**
   - server.start.020 now places the `>65535` failure at the connector's
     start, alongside the port in use.
   - Record 003-d's chain starts with `Failed to start bean
     'webServerStartStop'`, which is consistent with `finishRefresh`.
   - Design step 3 states that `server.port` binding does no range check,
     and step 7 now carries the range failure.
   - Case 003-g (`70000` with `custom_interceptor_classes: a.B`, expected
     server.start.012) is owed.
4. **Consistency.**
   - Task 2b owes all five cases: 025-e, 025-f, 008-d, 008-e and 003-g.
     It also covers .003, .008, .020 and .025.
   - Task 5 now includes `reactive` (before the wiring failures) and the
     port range (after them).
   - The proposal's O-3 and `reactive` bullets agree with the spec and the
     design.
   - server.start.020-h (provider class with R5, reporting .013) and -i
     (context path with `r-4`, reporting .005) are recorded as stated.
     Their chains agree with the order.
   - There are no scenario headings added, removed or renumbered: there
     are 244 and none is duplicated.
   - No new difference from HAPI is introduced, and none needs a `DEV-`
     entry.

This is a note, not a finding. Task 2b says that task 4 implements "the port
range", but task 5's text is the one that carries it. Either task satisfies
the spec, because the behaviour is fixed by server.start.003 and .020.


## Round 7 (2026-12-18), against `3ecdcc7` (the O-1 to O-5 correction only): CHANGES_REQUESTED

Scope: only commit `3ecdcc7`, covering `specs/server/spec.md`, `specs/config/spec.md`
(config.oracle.001 to .005 restated), `design.md` section 5 and the
metadata paragraph, `tasks.md` (2b, 5, 16, "eleven"), and `proposal.md`
(decision 11, the O-findings summary). I checked it against the two records
and against `reference/`.

Checked and found correct:

- **O-1 (server.metadata.007).** `RestfulServer.createConfiguration`
  (`hapi-fhir-server/.../RestfulServer.java:259-263`) reads `Build-Time` from
  the first `/META-INF/MANIFEST.MF` and sets `new InstantDt(value)`.
  - Every CapabilityStatement body in both records has
    `"date":"2026-10-02T19:32:18Z"`. That includes the probe's two 007-a
    generations and the real `Application`'s bodies in config-roundtrip
    (003-a, 003-f, 008-c), so the probe's class path does not change the
    constant.
  - 007-a's rules omit `capability_date`, and 014-a and -b keep it, as
    server.oracle.002 now states.
  - Decision 11 matches HAPI and proposes no deviation, which is correct.
  - The TZ owner item no longer covers `date`, which is also correct.
- **O-2 (server.metadata.014).** Neither 014-a nor -b has `supportedProfile`.
  The design paragraph is consistent with this.
- **O-3 (server.start.003, server.listen.004).**
  `TomcatServletWebServerFactory.java:344` (`Math.max(getPort(), 0)`) and
  `:517` (`getPort() >= 0` auto-start) are cited correctly.
  - Record 003-c (`-1`): started, `start_signal` `running`, connection
    refused.
  - Record 003-e (`-2`): started.
  - Record 003-d (`70000`): its config lines are exactly the WARN line,
    INFO, ERROR, blank and five-line chain the scenario lists.
  - Record 003-f (`" 8080 "`): started, and answers `200`.
- **O-4 (server.start.008, .025).** The 008-a, 025-a, -b, -c and -d
  `application.config_lines` match the quoted WARN lines, descriptions,
  blank-line counts and actions verbatim.
  - 025-d carries no application-name field (server.start.022).
  - 008-b (`runner: application`) matches the reactive text, including the
    40-character logger field and the two action lines.
  - `register-entries.md` "web-application-type is honoured" is still true.
- **O-5 (config.oracle.001).** The record's `runner_disagreements` is
  exactly `["server.start.008-c"]`. 008-c is the only case with
  `runner: probe` and a non-zero exit. It has `application_started: true` and
  the quoted `ServletWebServerFactory` description. A diff against
  `openspec/specs/config/spec.md` shows that only the `runner_disagreements`
  sentences changed. config.oracle.002 to .005 are verbatim.
- **IDs.** Only config.oracle.001 to .005 are added to the delta, and they are
  restatements. No ID is new, removed or duplicated (244 headings, none
  repeated). The titles of 008 and 025 changed, but their IDs did not.
- **Tasks and proposal.** Task 2b exists, task 5 depends on it, task 16
  carries the date and `supportedProfile`, and the decision count is eleven.
  The `running` outcome no longer cites 008-a. No new difference from HAPI
  is introduced.

Findings:

1. **The restated config.oracle.001 contradicts this change's grading and
   the record.**
   - The scenario says `application_failures` holds "89 cases in the record
     of 799, against 425 that start". The record now holds 1020 cases.
     `application_failures` has 135 entries and 583 start.
   - It also says the one group graded on the `"application"` member is
     F-24 (config.gate.026-c, -d). Yet the record lists this change's
     server.start.003-d, .008-a and .025-a to -d (and other `server.*`
     cases) in `application_failures`. The server spec grades those on the
     `application` member (server.start.003, .008, .025: "graded on the
     `application` member's config-related lines").
   - An oracle-builder following config.oracle.001 as written would not
     compare them.

   Since this commit restates the scenario whole as this change's text, it
   must:
   - correct or drop the counts;
   - state that `server.*` cases of add-server-skeleton listed in
     `application_failures` are graded on the `"application"` member.

2. **`reactive` has no place in the start-up order.** The server.start.020
   addendum and design.md section 5 order only `none`.
   - `ReactiveWebServerApplicationContext.onRefresh`
     (`spring-boot/.../ReactiveWebServerApplicationContext.java:84-90`)
     throws `Unable to start reactive web server` in `onRefresh`. That is
     before `finishBeanFactoryInitialization`, so before every wiring
     failure (server.start.016, .015, .018, .019, .012, .013).
   - It is also before Frevo's .017 and .011 refusals and the
     servlet-container checks (context path .005, port in use .listen.005,
     port range). Only failures raised earlier, in bean-factory
     post-processing, can precede it.
   - An implementer who adds the reactive template after step 5 would
     report, for example, F-1 where HAPI reports the reactive failure.
   - State `reactive`'s position in server.start.020 and design.md
     section 5. Owe recordable combination cases as 025-e and -f do, for
     example `reactive` with F-1 and `reactive` with
     `server.port: not-a-number`.

3. **The out-of-range port failure is not placed in the order.** The
   corrected server.start.003 fixes the `>65535` failure as the
   `Failed to start bean 'webServerStartStop'` chain (record 003-d).
   - That bean's `start` runs in `finishRefresh`. This is after every bean
     is created, so after every wiring failure. F-1, for example, fails
     earlier, inside `onRefresh`, under `Unable to start web server`.
   - The port-range failure belongs with server.listen.005 at step 7.
   - However, server.start.020's list does not mention it. design.md
     step 3 binds `server.*` "in the context-refresh stage", which invites
     a `u16` range check at binding. That check would report `70000` ahead
     of F-1, F-3, F-18, F-20, .017 and .011.
   - Add the port-range failure to server.start.020, after Frevo's
     transport refusal and with the port in use. Add it to design.md
     step 7. Add a recordable case (for example `server.port: 70000` with
     F-1, expected to report F-1).


## Round 6 (2026-12-18), against `8d7aa6c` plus the uncommitted working tree (the `config` delta retiring `DEV-0031` item (3)): APPROVED

Scope: only the delta made after round 5: `specs/config/spec.md` (new),
`proposal.md` item 8, `design.md` section 5 "Cloud-platform documents",
`tasks.md` task 29 (and 23, 25), `specs/server/spec.md` server.address.007,
and `register-entries.md`. Before reading the delta I derived the behaviour
from `reference/spring-boot` at v3.5.14: `boot/cloud/CloudPlatform.java`,
`context/config/ConfigDataActivationContext.java` (`deduceCloudPlatform`),
`ConfigDataProperties.Activate.isActive`, `ConfigDataEnvironment.processAndApply`
and `createActivationContext`, `ConfigDataEnvironmentContributors.getBinder`
and `InactiveSourceChecker`, `ConfigDataEnvironmentContributorPlaceholdersResolver`,
and `SystemEnvironmentPropertyMapper.map`.

Checked and found correct:

- **Detection variables per platform** (config.profile.028). They match
  `CloudPlatform`: `VCAP_APPLICATION` or `VCAP_SERVICES`; `DYNO`;
  `HC_LANDSCAPE`; `NOMAD_ALLOC_ID`; `KUBERNETES_SERVICE_HOST` plus `_PORT`,
  or any `<X>_SERVICE_HOST` plus `<X>_SERVICE_PORT`, read from the
  `systemEnvironment` source only; all four `WEBSITE_*` (`allMatch`). Presence
  counts, not value: `containsProperty` and `getProperty != null` both accept
  the empty string. The non-Kubernetes checks use `Environment.containsProperty`
  over the sources present before config data is applied (`--DYNO`,
  `-DDYNO`, `SPRING_APPLICATION_JSON`). Values written in a file are not
  there, because config-data sources reach the environment only in
  `applyToEnvironment`.
- **Ordering** (.029). This is the declaration order of `getActive`
  (NONE, CLOUD_FOUNDRY, HEROKU, SAP, NOMAD, KUBERNETES, AZURE_APP_SERVICE), and
  NONE is never detected. The examples given (Cloud Foundry over Azure,
  Kubernetes over Azure, Heroku over Kubernetes) follow from it.
- **Enforcement** (.030, .019).
  - `deduceCloudPlatform` first binds the value through the initial binder with
    `isEnforced` (`equalsIgnoreCase` on `name()`, so it is not lenient). If
    nothing is enforced it falls back to `getActive(environment)`, where a
    non-null value that names no constant turns detection off. That value can
    come only from an initial source, which gives the asymmetry stated for
    `foo` and `cloud-foundry`.
  - Both env spellings, `SPRING_MAIN_CLOUDPLATFORM` and the legacy
    `SPRING_MAIN_CLOUD_PLATFORM`, are mapped.
  - `on-cloud-platform` binds leniently, but `spring.main.cloud-platform` does
    not. This is right.
- **Timing and error paths** (.031).
  - The platform is decided once, after `processInitial` with a null
    activation context. At that point plain documents and their imports are
    loaded and activated documents are inactive. It is never revised.
  - The binder is built with `FAIL_ON_BIND_TO_INACTIVE_SOURCE`. Its sources
    include the inactive contributors, so `spring.main.cloud-platform` in any
    activated document throws `InactiveConfigDataAccessException`, whether or
    not that document would apply. `createActivationContext` unwraps it.
  - The placeholder resolver ignores unresolvable placeholders, so the binder
    does not throw. The later `environment.getProperty` in `isActive` resolves
    strictly, which gives the stated `PlaceholderResolutionException` for an
    initial-source `${nope}`.
- **Combination with `on-profile`** (.032). `Activate.isActive` short-circuits,
  so the profile expression is parsed only when the platform passes. `null`
  platform maps to `NONE`, so `none` and real-platform documents are mutually
  exclusive.
- **Server consistency.** server.address.007 now agrees with config.profile.028
  and .031. The valve uses `getActive` over the full environment, so `DYNO: 1`
  in a file, or the property in a profile-specific file, reaches the valve
  only. This is the same port with two environments, as HAPI's two calls are.
- **Restated requirements.** A diff against `openspec/specs/config/spec.md`
  shows that only config.source.020, .014 and .019 and the requirement
  sentence changed. The other scenarios are verbatim. .028 to .032 do not
  collide (the archived maximum is .027), and no ID is renumbered.
- **Register text.** The narrowed `DEV-0031` drops .014 and .019 from its IDs.
  It keeps `DEBT-0027` correctly and is scheduled for the task-29 commit.
  Every scenario names `config-roundtrip`, the recorded cases and those owed
  to task 29. The performance budget reuses config.perf.001 and .003, which is
  appropriate for one extra comparison.
- **The stale title on config.profile.014 is acceptable.** The ID is what
  tests and the guard key on. The note under the title says plainly that it
  no longer describes the behaviour, and every bullet states HAPI's behaviour
  without ambiguity. An implementer cannot be misled. Renaming would break
  matching against the archived scenario, and requesting changes over wording
  is out of scope for this review.

Non-blocking:

- config.profile.019's oracle line still says "cases owed (task 27)". It
  refers to the earlier change's task numbering, but in this change task 27 is
  the health probe. This is pre-existing text and has no behavioural effect.

## Round 5 (2026-12-18), against `0f61d10`: APPROVED

I re-checked this round against `reference/` at the pinned SHAs. For Tomcat, I
fetched `java/org/apache/catalina/valves/RemoteIpValve.java` and
`java/org/apache/tomcat/util/buf/StringUtils.java` myself from the `apache/tomcat`
tag `10.1.54`, into a scratch directory outside the repository. Spring Boot paths
are relative to `reference/spring-boot/spring-boot-project/`.

**Round-4 findings verified as fixed against the source:**

- 1: server.address.007 now matches `CloudPlatform.java` (`spring-boot/.../boot/cloud/CloudPlatform.java`):
  - `isActive` detects only when the property is `null`. `isEnforced` uses
    `name().equalsIgnoreCase`, so `foo`, `""` and `cloud-foundry` give no
    platform (cases -j, -k, -l).
  - Kubernetes reads only the `systemEnvironment` source, with the
    `<X>_SERVICE_HOST`/`<X>_SERVICE_PORT` pair rule (case -i).
  - The other platforms use `environment.containsProperty` on the full
    environment, which `TomcatWebServerFactoryCustomizer` passes (cases -m, -n).
  - The `none` clause now carves out a `remoteip` header key with text
    (`TomcatWebServerFactoryCustomizer.java:235`, case -o).
  - Reuse is feasible. `CloudPlatform::deduce(None, property, sources)` in
    `crates/frevo-config/src/config_data/profiles.rs:684-695` is exactly
    `getActive`, and `is_detected` already takes an arbitrary source slice. It
    already has `java_equals_ignore_case` and the pair rule.
  - The `DEV-0031` amendment's premise is corrected.
- 2: server.address.008 matches `RemoteIpValve.invoke` at 10.1.54:
  - `setPorts` runs only in the non-null protocol-header branches. The port
    header is used when it parses as an `int`, otherwise 443 or 80 (cases -b, -e).
  - `Host.parse` drops a `:port` from the host header without moving the port
    (case -f, `http://ext.example:8080/fhir`).
  - The comma-separated "every part is https" rule matches
    `isForwardedProtoHeaderValueSecure`.
  - The remote-IP walk, the leftmost fallback and the removal or rewrite of
    `X-Forwarded-For`/`X-Forwarded-By` all match. Everything except the
    protocol and host rewrites is gated on `remoteIp != null`, which needs a
    remote-IP header.
  - Spring's defaults match `ServerProperties.Tomcat.Remoteip` and the
    customizer: protocol header `X-Forwarded-Proto` when unset, host and port
    headers set, and empty `internal-proxies`/`trusted-proxies` giving `null`.
- The round-4 notes are addressed:
  - `trusted-proxies` is in the WHEN clause, with case -g.
  - The header rewriting is specified, with cases -c and -g.
  - The stale proposal row is rewritten, and `DEV-0047` exists in
    `register-entries.md`.
  - The `none` clause is fixed.

All 166 scenario IDs are unique and correctly formatted. Every `server.*.nnn`
reference in the artifacts resolves. The case letters of server.address.007
(-a..-o) and .008 (-a..-g) do not repeat. server.metadata.001 and .002 are not
renumbered.

Non-blocking. Fix these in the spec text before task 15's tests are written.
Otherwise the task-2 record corrects them:

1. **The order of `X-Forwarded-By` is reversed in server.address.008.** The
   THEN says the client's own address comes "first" when it matched only
   `trusted-proxies`. In `invoke`, the client is added to the deque with
   `addFirst` *before* the walk, and every trusted `X-Forwarded-For` hop found
   after it is also added with `addFirst`. So the client ends up **last**.
   Example: client `C` (trusted only), `X-Forwarded-For: 1.1.1.1, T` with `T`
   trusted gives `X-Forwarded-By: T,C`. Case -g has no trusted hop, so it does
   not catch this. Say "last", and add a -g variant with one trusted hop.
2. **Separator of the rewritten headers.** `StringUtils.join(Collection)` joins
   with `,` and no space. A rewritten `X-Forwarded-For` reads `a,b`, not `a, b`.
   The input is still split with trimming (`splitCommaSeparated`). Case -c checks
   `${requestHeader.x-forwarded-for}`, so state the separator.
3. **Case -g must send `X-Forwarded-For`.** Without a remote-IP header,
   `remoteIp` stays `null` and `X-Forwarded-By` is never set, even for a
   trusted-only client. Name the header value in the case, for example a
   public address.
4. **Task scope for the `frevo-config` entry point.** design.md and
   server.address.007 require a new public entry point in `frevo-config`
   (`deduce` is `pub(crate)`). tasks.md allows `crates/frevo-config/**` only
   for task 8. Add it to task 15's scope so that the implementer neither
   steps outside its task nor writes a second detection.
5. **A strict read of `${nope}`.** The customizer's
   `environment.getProperty("spring.main.cloud-platform")` resolves
   placeholders strictly, as Actuator's read does (F-23). With the valve keys
   unset, an unresolvable `${nope}` there fails HAPI's start in the customizer
   as well. This belongs with F-23 in `add-observability`. Mention it in the
   F-23 row so that the owner of that node sees both readers.

---

## Round 4 (2026-12-18), against `b056fc4`: CHANGES_REQUESTED

I re-checked this round against `reference/` at the pinned SHAs. Spring Boot
paths are relative to `reference/spring-boot/spring-boot-project/`.

**Round-3 findings verified as fixed against the source:**

- 1: server.listen.014 now states the default absolute `Location`. Spring Boot
  3.5.14 leaves `use-relative-redirects` at `false`, and case -d covers it. Case -e
  checks that the default port is omitted. Case -c, `/ctx` and `/ctx/` go to
  `DEV-0045`, with the ID added to the entry and to row 7a. The whitespace-only
  `server-header` follows `StringUtils.hasText`, and case server.listen.013-d
  covers it.
- 2: the activation rule in server.address.007 matches
  `TomcatWebServerFactoryCustomizer.java:230-265`:
  - the valve is active when the protocol header or the remote-IP header has
    text, when the strategy is `native`, or when the strategy is unset and the
    platform is not `NONE`;
  - `none` keeps the valve off.

  The detection order matches the enum order in `CloudPlatform.java`. The
  `internal-proxies` default matches `ServerProperties.java:1069-1083`. `DEV-0044`
  is narrowed to `framework`. server.address.001 and the F-23 row are corrected.
- The round-3 note is addressed: server.oracle.005 and task 1 now say the runner
  does not follow redirects.

All 166 scenario IDs are unique and correctly formatted. Every `server.*.nnn`
reference in the artifacts resolves. server.metadata.001 and .002 are not
renumbered.

1. **server.address.007's cloud-platform rule differs from `CloudPlatform` and
   from the archived config.profile.019.**
   - **The Kubernetes test is broader than stated.** `KUBERNETES.isAutoDetected`
     (`spring-boot/src/main/java/org/springframework/boot/cloud/CloudPlatform.java:120-152`)
     also detects Kubernetes when *any* system-environment pair
     `<X>_SERVICE_HOST` / `<X>_SERVICE_PORT` exists, for example `DB_SERVICE_HOST`
     with `DB_SERVICE_PORT`.
     - config.profile.019 (`openspec/specs/config/spec.md:1229`) already states
       this.
     - `frevo-config` implements it (`crates/frevo-config/src/config_data/profiles.rs:657-667`).
     - server.address.007 says only "both `KUBERNETES_SERVICE_HOST` and
       `KUBERNETES_SERVICE_PORT`". An implementer following it would leave the
       valve off where HAPI turns it on.

     Fix: state the pair rule and add a case such as `DB_SERVICE_HOST` with
     `DB_SERVICE_PORT`.
   - **A set value that names no constant turns detection off.**
     - `isActive` (`:178-181`) detects only when `spring.main.cloud-platform` is
       `null`.
     - `isEnforced` (`:205-207`) compares with `name().equalsIgnoreCase`, so no
       relaxed form is accepted.
     - So `foo`, an empty value, and the hyphenated `cloud-foundry` or
       `azure-app-service` all give no platform, and the valve stays off even
       with the Kubernetes variables set.
     - The scenario says "names (case-insensitive)" and "when that is unset".
       That leaves the empty value undetermined, and suggests that a hyphenated
       value matches.

     Fix: state the rule and add cases for `foo`, `""` and `cloud-foundry`, each
     with the Kubernetes variables set.
   - **Which environment is read.** The customizer reads the application's full
     `Environment` (`TomcatWebServerFactoryCustomizer.java:76-79,259-265`), after
     config data has loaded. This differs from config.profile.019, which reads
     only the sources present before any file is read, and the two give different
     answers:
     - `DYNO: 1`, or `VCAP_APPLICATION: x`, written in `./application.yaml` is
       found by `environment.containsProperty` (`:62-80`) and turns the valve on.
     - `spring.main.cloud-platform: foo` in `./application.yaml` turns detection
       off for the valve, although config.profile.019 says it does not do so for
       documents.

     Fix: state that the valve's check reads the full environment. Kubernetes
     still reads only the system environment. Add one case of each kind.
   - **The `DEV-0031` amendment rests on a false premise.** The proposed amendment
     (`register-entries.md`) says item (3) was chosen "because Frevo had no
     detection; it now has", but `frevo-config` already has the detection. Also,
     design.md places a second detection in `listen.rs`.

     Fix: correct the premise, and say that the valve reuses `frevo-config`'s
     detection against the full environment. Then the two rules cannot drift
     apart. The amendment stays a proposal for the owner, as it is now.

2. **The port rule in server.address.008 is stated unconditionally.** Spring Boot
   3.5.14 ships Tomcat 10.1.54 (`reference/spring-boot/gradle.properties:24`). In
   its `RemoteIpValve.invoke`, `setPorts` (which reads `port-header`, or falls back
   to 443 or 80) runs only inside the branch where the protocol header is
   *present*. Two cases follow:
   - with no `X-Forwarded-Proto`, an `X-Forwarded-Port` alone changes nothing;
   - with `X-Forwarded-Proto` but no `X-Forwarded-Port`, the port becomes the
     scheme's default.

   Also, in that version a port inside `X-Forwarded-Host` is dropped, and the
   server port is not taken from it. Tomcat's source is not in `reference/`, so
   the record must decide, but the scenario's THEN currently states
   "the server port from `port-header` … or else the scheme's default port" as an
   unconditional rule. A test written from it would encode the wrong behaviour.
   Case -b (`X-Forwarded-Port: 8443`) does not say whether a protocol header is
   sent.

   Fix:
   - make the port rule conditional on the protocol header;
   - split -b into "port header with `X-Forwarded-Proto`" and "port header
     alone";
   - add a case with `X-Forwarded-Host: ext.example:9000`.

Non-blocking:

- **Clients that match only `trusted-proxies`.** Tomcat also processes headers
  for a client that matches `trusted-proxies` but not `internal-proxies`.
  server.address.008's WHEN names only `internal-proxies`, while .009 names
  both. A case with `trusted-proxies` set to the harness's client address and a
  narrowed `internal-proxies` would close the gap.
- **The valve also rewrites request headers.** It removes or shortens
  `X-Forwarded-For`, and it sets `X-Forwarded-By` when trusted proxies are
  passed. Both are visible through the access line's `${requestHeader.*}`
  (server.log.002). This could be one more case under server.address.008-c.
- **A stale row in the proposal.** Its out-of-scope row at `proposal.md:167`
  still lists `forward-headers-strategy` among the transport keys that fail
  loudly, and `tomcat.*` tuning among the keys with no effect. Since this round,
  only `framework` fails, and the `remoteip.*` and redirect keys are honoured.
- **server.address.007's `none` clause.** "`forward-headers-strategy: none` keeps
  the valve off whatever the platform" could be read as absolute. A
  `remoteip.*` header with text still turns the valve on under `none` (`:235`).
  Saying "whatever the platform, unless a `remoteip` header key has text" would
  remove the ambiguity.

---

## Round 3 (2026-12-18), against `e16d751`: CHANGES_REQUESTED

Re-checked against `reference/` at the pinned SHAs. Paths are relative to
`reference/hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/`
unless they name another tree.

**Round-2 findings verified fixed against the source:**

- 1: server.params.006 -c..-e match `servlet/ServletRequestDetails.java:98-118`
  (case-sensitive `"gzip".equals`, empty body not gunzipped, `IOException` to
  `HAPI-0308` `InvalidRequestException`), read from `RestfulServer.java:1083`
  before handler selection. The out-of-scope row is corrected.
- 2: the order in server.start.020 now follows `SpringApplication.run`.
  Cases -f and -g exercise it, and server.listen.005 is correctly named as the
  last check.
- 3: server.route.016 excludes `metadata`. Cases -d and -e match
  `RestfulServer.java:384-385` and `method/ConformanceMethodBinding.java:211-231`.
  `PageMethodBinding.java:198-209` confirms that GET or POST with a non-blank
  value is required. `DEV-0045` and row 7a list the scenario.
- 4: `server.server-header` (server.listen.013) and `redirect-context-root`
  (server.listen.014) are specified and excluded from `DEV-0047`. Findings 1
  and 2 below concern the new scenario and what it exposes.
- 5: server.oracle.002 gives the per-case base rule: a fixed `Host`, or
  `base_url`, which exists in `harness/normalize.py:69-72,156,174-177,266`.
  server.oracle.001 and server.header.006 describe the suffix-only comparison.

**Round-2 notes:** all three are addressed (the proposal wording, the
server.metadata.014 tie-break, and server.route.017-a headers-only with -c
grading the id).

All 163 scenario IDs are unique. Every `server.*.nnn` reference in the proposal,
design, tasks and register entries resolves. Task 7 covers server.listen.013
and .014.

1. **server.listen.014-c is an unexplained diff, and the redirect's `Location`
   depends on a key nobody handles.**
   - **The starter's tester serves the context root.** The packaged
     `hapi.fhir.tester.home` makes `FhirTesterConfigCondition` true
     (`hapi-fhir-jpaserver-starter/.../common/FhirTesterConfigCondition.java`).
     `FhirTesterMvcConfig` is then imported (`FhirTesterConfig.java`), and the
     spec itself says `/` is owned by `add-tester-ui`.
   - **So the live answer to case -c is the tester's.** With
     `redirect-context-root: false`, HAPI answers `GET /ctx` through the
     DispatcherServlet, not with server.listen.003's 404 that Frevo gives until
     `add-tester-ui`. The same holds for `/ctx/`.
   - The scenario says "answered as `/ctx/` is, as the record holds", but it
     cites no deviation, and `DEV-0045`'s **Scenario IDs** omit
     server.listen.014. Either cite `DEV-0045` and add the ID to the entry and
     to row 7a, stating Frevo's interim answer (server.listen.003's 404, with
     `path` `/ctx`), or grade -c some other way.
   - **`server.tomcat.use-relative-redirects` decides the `Location`.** Spring
     Boot's default is `false` (`spring-boot/.../autoconfigure/web/ServerProperties.java:445`),
     applied to every context
     (`TomcatServletWebServerFactoryCustomizer.java:61,70-73`). So the
     redirect's `Location` is absolute by default, built from the request's
     scheme, `Host` and port, and becomes `/ctx/` when the key is `true`. This
     key now changes an answer this change specifies, but it is neither
     honoured nor in `DEV-0047`. Honour it or list it, and state the default
     `Location` rule rather than only "as the record holds". The query string is
     appended after `?`, as the scenario says.
   - **A whitespace-only value.** server.listen.013's "absent or empty"
     should read "absent, empty or whitespace-only": Spring sets the connector
     property only when `StringUtils.hasText`
     (`TomcatServletWebServerFactory.java:346-347`). Add a case with `" "`.

2. **HAPI does not always ignore forwarded headers. Tomcat's `RemoteIpValve`
   is installed in default deployments that server.address.001 does not cover.**
   - **When the valve is installed.**
     `TomcatWebServerFactoryCustomizer.customizeRemoteIpValve`
     (`spring-boot/.../autoconfigure/web/embedded/TomcatWebServerFactoryCustomizer.java:230-257`)
     installs the valve whenever:
     - `server.tomcat.remoteip.protocol-header` or `remote-ip-header` has text;
       or
     - `getOrDeduceUseForwardHeaders()` (`:259-265`) is true. That is the case
       when `forward-headers-strategy` is unset and a cloud platform is active.
   - **When a cloud platform is active.** `CloudPlatform.getActive`
     (`spring-boot/.../cloud/CloudPlatform.java:110-151,180,223-224`) detects
     Kubernetes from the `KUBERNETES_SERVICE_HOST` and
     `KUBERNETES_SERVICE_PORT` environment variables, which every pod has.
     Cloud Foundry, Heroku, SAP and Azure App Service are detected likewise, and
     `spring.main.cloud-platform` forces a platform. Every platform but `NONE`
     uses forward headers.
   - **What the valve does.** For a client whose address matches
     `server.tomcat.remoteip.internal-proxies`, by default the private ranges
     including `10/8`, `172.16/12` and `192.168/16` (`ServerProperties.java:1069ff`),
     the valve rewrites:
     - the scheme, secure flag and port, from `X-Forwarded-Proto` and
       `X-Forwarded-Port`;
     - the server name, from `X-Forwarded-Host`;
     - the remote address, from `X-Forwarded-For`.
   - **The effect on this change.** These rewritten values feed
     `IncomingRequestAddressStrategy` (the server base, `implementation.url` and
     `Content-Location`) and the access log's `${remoteAddr}`
     (`interceptor/LoggingInterceptor.java:309-310`).
   - **What the spec says.** server.address.001 says "`Forwarded` and
     `X-Forwarded-*` headers are ignored". `DEV-0044` covers only
     `forward-headers-strategy`, and `DEV-0047` covers neither the `remoteip.*`
     keys nor platform detection. The proposal defers
     `spring.main.cloud-platform` as "Actuator's read" (F-23), but it also
     drives this valve.
   - **Why it matters.** HAPI on Kubernetes behind an in-cluster ingress
     reports the external base, and Frevo would report the internal one. That
     is a parity bug that surfaces only in deployment.
   - **What is needed.** Specify the valve's behaviour, with scenarios for the
     `remoteip.*` keys, an explicit `spring.main.cloud-platform: kubernetes`,
     the environment-variable detection and an external (non-internal) client.
     Otherwise record it: extend `DEV-0044`/`DEV-0047`, or add a deviation
     (with a `DEBT` entry if the owner accepts the hazard). In either case,
     correct server.address.001's "ignored" clause and the F-23 out-of-scope
     row.

Non-blocking:

- The server.listen.014 cases -a and -b need the config-roundtrip runner not to
  follow redirects. server.oracle.005 and task 1 do not say so. One clause in
  task 1 would prevent a runner that silently records the `/ctx/` answer
  instead.

---

## Round 2 (2026-12-18), against `6ee99dd`: CHANGES_REQUESTED

Re-checked against `reference/` at the pinned SHAs. As before, paths are
relative to `reference/hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/`
unless they name another tree.

**Round-1 findings verified fixed:** 1 (Content-Location, server.header.006;
`RestfulServerUtils.java:969-984`), 2 (message, not `toString()`, plus the
null-message case server.error.007; `ExceptionHandlingInterceptor.java:158,233`
and `OperationOutcomeUtil.populateDetails`), 3 (`headers_only` plus probe twins),
4 (`cleanContextPath`, `ServerProperties.java:286-295`), 5 (first `/fhir/` cut,
default port omitted), 8 (StringSubstitutor recursion, defaults and
self-reference, server.log.009, DEBT-0038), 11 (`makeCopy`, no gap-fill), 12
(MODIFIED server.metadata.002), 13 (task 1 runner capabilities) and 14. Also
fixed: 6 (construction paths, sanitisation, `Collectors.toMap` duplicate) and 7
(TRACK/CONNECT, `_getpages`/HAPI-0416 with the probe's paging provider unset,
double decoding, the read's `_` rule, `$x`, path parameters, the OPTIONS
cross-reference). Each of these needs one more correction, given below
(findings 1 and 3). Findings 9 and 10 are only partly fixed (findings 4 and 2
below).

Register numbering is correct: `DEV-0039`..`DEV-0047` and `DEBT-0033`..`DEBT-0038`
continue from `DEV-0038`/`DEBT-0032` on `main`. All 161 scenario IDs are unique.
Every ID referenced from the proposal, design, tasks and register entries
resolves.

1. **A form `POST` with a query string and `Content-Encoding: gzip` has its body
   gunzipped, or fails with HAPI-0308.** server.params.006 says "whether or not
   `Content-Encoding` is present", and that is wrong for `gzip`.
   - The form body is read through `requestDetails.loadRequestContents()`
     (`RestfulServer.java:1083`).
     `ServletRequestDetails.getByteStreamRequestContents` (`servlet/ServletRequestDetails.java:98-118`)
     then gunzips the body when `isUncompressIncomingContents()` is true
     (default `true`, `RestfulServer.java:171`; the starter does not change it)
     and the header is exactly `gzip`.
   - So `POST /fhir/_history?a=1` with `Content-Encoding: gzip` and a plain body
     `b=2&a=3` is **400** with
     `HAPI-0308: Could not load request resource: Not in GZIP format`. The same
     request with a gzipped body parses the decompressed form.
   - `GZIP` (case differs) and `br` read the raw bytes.
   - The proposal's out-of-scope row ("`Content-Encoding` decompression ... only
     matter to interactions with a body", `add-store-crud`) is therefore wrong
     for this path.

   Add these cases to server.params.006 (probe or differential). They do not
   depend on wiring if the path is `_history`.

2. **server.start.020 puts `spring.main.sources` in the wrong place.** The order
   in `SpringApplication.run` (`spring-boot/.../boot/SpringApplication.java:313-318`)
   is:
   - `prepareEnvironment`, which binds `spring.main.*`;
   - then `prepareContext`, which loads the sources (`:414`, so
     `BeanDefinitionLoader.load` throws `Invalid source` here);
   - only then `refreshContext`. That is where `ServerProperties` is bound
     (server.start.002, .004, .006) and `checkContextPath` runs (server.start.005).

   So `spring.main.sources: a.B` with `server.port: abc`, or with
   `context-path: x`, reports `Invalid source 'a.B'`, not the `server.*`
   failure. Move server.start.024 to directly after server.start.007. Add a
   recorded pair case (e.g. `server.start.020-f`: `sources: a.B` with
   `server.port: abc`); without one, the clause "the record wins" never fires.

3. **server.route.016's WHEN covers requests HAPI answers with the
   CapabilityStatement.**
   - `determineResourceMethod` asks `myServerConformanceMethod` first
     (`RestfulServer.java:384-385`), and `ConformanceMethodBinding` ignores
     parameters (`method/ConformanceMethodBinding.java:211-231`). So
     `GET /fhir/metadata?_getpages=abc` is `200` with the statement, and
     `POST /fhir/metadata?_getpages=abc` is HAPI-0388, not HAPI-0416.
   - "A `GET` or `POST` with no resource type in its path" includes both.
     Exclude the `metadata` operation and add a case. The paging binding sits
     in `myServerBinding`, because it is not global (`:527-533`), so
     `GET /fhir/$foo?_getpages=abc` and `GET /fhir/_history?_getpages=abc` are
     HAPI-0416. Those are correct as written.
   - `DEV-0045`'s **Scenario IDs** and proposal decision row 7a do not list
     server.route.016, although that scenario cites `DEV-0045` for the live
     difference. Add it.

4. **Finding 9 is only partly fixed: more `server.*` keys change answers this
   change specifies, and neither `DEV-0044` nor `DEV-0047` covers them.**
   - `server.server-header` sets the connector's `server` property
     (`spring-boot/.../autoconfigure/web/servlet/ServletWebServerFactoryCustomizer.java:91`,
     `spring-boot/.../web/embedded/tomcat/TomcatServletWebServerFactory.java:346-347`).
     HAPI then sends `Server: <value>` on every response, which contradicts
     server.header.005's "no ... `Server`".
   - `server.tomcat.redirect-context-root` (default `true`;
     `TomcatServletWebServerFactoryCustomizer.java:58-67`) decides whether
     `GET /ctx` under `context-path: /ctx` is answered with a redirect to
     `/ctx/`. No scenario states the answer to `GET <context-path>` without the
     trailing slash, so this is also a gap in server.listen.001/.003. Add a
     config-roundtrip case with a request, recordable.

   Add both keys to `DEV-0047`, or implement them, and specify the context-root
   answer.

5. **The probe's comparison does not say how the server base is normalised, so
   every CapabilityStatement probe case fails on `implementation.url`.**
   - The probe and Frevo listen on different ports, so with
     `use_apache_address_strategy: false` the body's `implementation.url`
     (`http://localhost:<port>/fhir`) differs on every
     `server.metadata.*`/`server.address.*` probe case.
   - server.oracle.002's masks are server.oracle.001's ("only these
     normalisations") plus `id` and `date`; none of them is `base_url`.
   - In the other direction, `harness/normalize.py:367-370` **always**
     replaces each side's own base in `Content-Location`. So server.header.006's
     "base compared" in the differential compares only the suffix, against
     each side's own base.

   State the rule: either every such case sends a fixed `Host` (and so also
   tests the port rule of server.address.001), or `base_url` applies to
   `implementation.url` and `Content-Location` with the base given per side.
   Reword server.header.006's differential clause to match.

Non-blocking:

- The proposal still says "the two existing `server.metadata.001` and `.002`
  are unchanged". That contradicts the MODIFIED section. It is wording, but
  the archive step reads it.
- server.metadata.014's `HashMap`-copy order leaves the order within a bucket
  to the source map. In practice that is the registry's insertion order:
  `toFilteredForContext` builds `new HashMap<>(n)` and the copy's table is never
  smaller (`util/ResourceSearchParams.java:59-79,132-134`). The probe grades it,
  but naming the tie-break would save the implementer a search.
- server.route.017-a (`/fhir/Foo/a%2525b`, live) answers HAPI-0302, which is
  `headers_only`. The double-decoded id is therefore visible only in case -c.

---

## Round 1 (2026-12-18), against `0aa4bfa`: CHANGES_REQUESTED

Reviewed against `reference/` at the pinned SHAs (`hapi-fhir` `7ab4c7c7`, starter
`377e6eba`, Spring Boot `7d7b3ac1`, Spring Framework `6214eae8`). Paths below are
relative to `reference/hapi-fhir/` unless they name another tree. Most of the
proposal checks out line by line: the tokenizer errors HAPI-0298/0299/0300, HAPI-0287,
0295/0296, 0302, 0303 (its own `not-supported` issue, `[[…]]`), 0388 (405, no `Allow`),
the `ConformanceMethodBinding` cache and `no-cache`, the `Accept`/`_format`/`_pretty`
algorithm, `EncodingEnum` legacy rules, the Jackson pretty layout, gzip only on
success, X-Request-ID validation and buffering (none on CORS answers), the CORS
processor, the `LoggingInterceptor` keys and the default format (duplication
included), the F-1/F-3/F-18/F-20 chains and their order, and the patchFormat,
format and versioning/conditionalDelete members. The findings are what is missing or
wrong.

1. **Every `/metadata` response carries a `Content-Location` header; server.header.005
   says it never does.** `ConformanceMethodBinding` does not override
   `isAddContentLocationHeader()` (default `true`,
   `hapi-fhir-server/.../method/BaseResourceReturningMethodBinding.java:275,333-335`).
   `RestfulServerUtils.streamResponseAsResource` then fully qualifies the resource id
   (`RestfulServerUtils.java:976`) and adds `Content-Location` (`:980-984`). The
   CapabilityStatement has a random UUID id, so `GET`/`HEAD /fhir/metadata` and
   `OPTIONS /fhir` answer with
   `Content-Location: <fhirServerBase>/CapabilityStatement/<id>`. The base is the
   current request's base (`getServerBaseForRequest`, trailing `/` trimmed,
   `RestfulServer.java:918-926`), not the cached `implementation.url`. With the cache
   (server.metadata.016), two hosts therefore see the same `id` and
   `implementation.url` but different `Content-Location` bases. Error responses pass
   `false` and get none. Needed:
   - a scenario for the header;
   - removal of `Content-Location` from server.header.005's forbidden list;
   - a mask in server.oracle.001/.002 that ties the header's UUID to the body's `id`.

2. **Internal-error diagnostics are the exception's message, not its `toString()`.**
   This affects server.error.003, server.params.003, server.address.006 and the
   proposal's out-of-scope row for escaped `Error`s.
   - `ExceptionHandlingInterceptor.preProcessOutgoingException` wraps a
     non-HAPI exception in `new InternalErrorException(theException)` (`:158`), whose
     message is `theCause.getMessage()` (`BaseServerResponseException.java:159-160`).
   - The OperationOutcome is built from the **original** throwable via
     `populateDetails` → `theException.getMessage()` (`:208`, `:233`).

   So `?a=%zz` gives diagnostics
   `URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: "zz"`,
   with no `java.lang.IllegalArgumentException: ` prefix. The forwarded-port case is
   `Failed to parse a port from "forwarded"-type headers.`, also with no prefix. An
   escaped throwable whose message is `null` (a `StackOverflowError`, say) produces an
   issue with **no** `diagnostics`. The access-log `${exceptionMessage}` is the same
   message, again with no prefix. Correct the three scenarios and the out-of-scope
   row, and add the null-message case.

3. **The live `differential` corpus cannot grade most of the cases assigned to it.**
   server.oracle.001 says "no case of this corpus depends on which providers are
   wired" and compares bodies with only narrow masks. Two groups of cases break that:
   - **CapabilityStatement bodies.** The cases are server.listen.001, .006-a,
     server.route.006, .007-a..g, server.negotiate.001-.012 and .014,
     server.metadata.018-a, .019-a..c and server.cors.003-a. The body of a live HAPI
     CapabilityStatement lists every resource and operation the starter wires. It also
     has a random `id`, a `date` and (finding 1) a random `Content-Location`. None of
     these is masked, and the body can never match Frevo's.
   - **The `/Foo` error bodies.** The cases are server.negotiate.017-a,
     server.error.005-a and server.cors.012-a. They carry HAPI-0302 with all 146 R4
     types listed, where Frevo lists `[]`.

   As written, an implementer must either fail the gate or narrow the oracle, and the
   constitution's section 3 forbids narrowing. Move each wiring-dependent case to
   `server-probe`, or state per case that only status and headers are compared. Then
   choose a wiring-independent body, such as the HAPI-0298/0299/0300 errors, for the
   layout cases (server.negotiate.012, .013, .017).

4. **`server.servlet.context-path` values `/` and `/x/` start in HAPI.**
   `ServerProperties.Servlet.setContextPath` runs `cleanContextPath`. It strips
   surrounding whitespace and removes one trailing `/`
   (`spring-boot/.../autoconfigure/web/ServerProperties.java:282-295`) before
   `AbstractServletWebServerFactory.checkContextPath` (`:133-143`) sees the value:
   - `/` becomes `""`: the root context, which starts.
   - `/x/` becomes `/x`, which starts.
   - ` /x ` becomes `/x`.
   - Only values such as `x`, `//` (which becomes `/`, giving the Root ContextPath
     error) or `/x//` fail.

   server.start.005's cases -a and -c state failures that the pinned source shows do
   not happen. Rewrite the scenario with the cleaning step and cover `//`, `/x//` and
   a whitespace value.

5. **The server base from the incoming request is not "`<context-path>/fhir`".**
   `IncomingRequestAddressStrategy.determineServerBase` cuts the request URL at the
   **first** `servletPath + "/"` after the authority
   (`hapi-fhir-server/.../IncomingRequestAddressStrategy.java:74-76`). It uses
   `getRequestURL()`, which Tomcat builds from the `Host` name and omits port 80 for
   `http`. This leads to three cases the scenarios miss:
   - With `context-path: /fhir`, or any context path with a `/fhir` segment
     (`/a/fhir`), `implementation.url` and `Content-Location` are
     `http://host/fhir`, not `…/fhir/fhir`.
   - `Host: example.org:80` gives `http://example.org/fhir`. server.address.001 says
     "port as sent".
   - The base comes from the raw URI, so path parameters (finding 7) are part of it.

   Add scenarios to server.address.001 and server.listen.001, with config-roundtrip
   plus request cases.

6. **Parameter-map behaviour that is missing or misstated (server.params.\*).**
   - *Names are sanitised.* `RequestDetails.setParameters`
     (`hapi-fhir-server/.../api/server/RequestDetails.java:342-359`) HTML-escapes every
     key, rebuilding the map with `Collectors.toMap`, when any key holds any of:
     - `'`, `"`, `<`, `>`;
     - CR or LF;
     - any other character below U+0020.

     Two consequences: a new `HashMap` order computed on the escaped names, and a
     **500** (`IllegalStateException: Duplicate key …`) when two keys escape to the
     same name (`?a<=1&a%26lt;=2`). This shows in HAPI-0303's `[[…]]` and in
     `${requestParameters}`. No scenario covers it.
   - *GET and POST with a blank query string do not use HAPI's parser.* Only a
     non-blank query takes the `UrlUtil` path (`RestfulServer.java:1078-1090`).
     Otherwise the map is `new HashMap<>(theRequest.getParameterMap())` (`:1106`), the
     container's. So a form `POST` **without** a query string is parsed by Tomcat, not
     as server.params.001 parses a query. server.params.006 states the opposite for
     every form POST.
   - *server.params.007 is wrong.* `Content-Encoding` matters only when `params` is
     still null (`:1093-1103`): a method other than GET or POST, or a blank query.
     A form `POST` with a query string and `Content-Encoding` still reads and parses
     the body. A blank query with `Content-Encoding` gives an empty map.
   - *The table-size rule of server.params.004 does not hold for container-parsed
     maps.* `new HashMap<>(Map)` sizes the table as `tableSizeFor(n/0.75+1)`. For 12
     names that is 32, where incremental insertion gives 16, so the iteration order
     differs. State the rule per construction path and add a 12-name `DELETE` case.

7. **Routing behaviour that is missing or misstated (server.route.\*).**
   - *`TRACK` and `CONNECT` are FHIR requests.* `RestfulServer.service`
     (`:1925-1960`) sends every `RequestTypeEnum` method (`CONNECT`, `PATCH`, `TRACE`,
     `TRACK`, `HEAD`) to `handleRequest`. Only names outside the enum reach
     `HttpServlet.service` (`:1933`, giving 501). `TRACE` is stopped earlier by
     Tomcat, but `TRACK /fhir/metadata` is HAPI-0388/405, `TRACK /fhir` is HAPI-0287,
     and `TRACK /fhir/Foo` is HAPI-0302, all with an access-log error line.
     server.route.013 and design.md section 3 treat these as fixed container answers.
     The `TRACK`/`CONNECT` cases also depend on wiring, so they need `server-probe`.
   - *`_getpages`.* `determineResourceMethod` (`:403-408`) answers HAPI-0303 before
     HAPI-0287 whenever a `_getpages` key is present, even blank (`GET /fhir?_getpages=`).
     server.route.001 and .012 omit this. Separately, `RestfulServer.init` always
     binds `PageProvider` (`:1450`). With no paging provider, HAPI answers
     `GET /fhir?_getpages=x` with **HAPI-0416** `This server does not support paging`
     (400, `PageMethodBinding.java:86-90`), not HAPI-0303. So the out-of-scope row's
     claim that answering 303 matches HAPI without the piece (`DEV-0045`) is wrong.
     Either specify HAPI-0416 or record a deviation for 303. The probe cannot remove
     `PageProvider`, so say how this is graded.
   - *Ids and versions are decoded a second time.* `UrlUtil.unescape` is applied again
     to the already decoded token (`:1654`, `:1667`). `GET /fhir/Foo/a%25zz` is
     therefore a **500** during path parsing, before the resource-type check, and is
     wiring-independent. `%2525` yields the id `a%b`. No scenario covers either.
   - *server.route.010-b is wrong.* `GET /fhir/OperationDefinition/$x` makes `$x` an
     operation token, so the answer is HAPI-0303, not HAPI-2249.
     `ReadMethodBinding.incomingServerRequestMatchesMethod`
     (`hapi-fhir-server/.../method/ReadMethodBinding.java:124-161`) also matches only
     when every parameter name starts with `_`. It accepts `HEAD` and rejects a
     compartment. So `?foo=1` gives HAPI-0303, and `HEAD` gives HAPI-2249 with no
     body. Add these cases.
   - *Path parameters.* Tomcat strips `;…` from the servlet mapping, but HAPI cuts the
     raw URI (`getRequestPath`, `:850-852`). So `GET /fhir/metadata;x=1` is HAPI-0302
     for type `metadata;x=1`, and `GET /fhir;x=1/metadata` makes `;x=1` the resource
     type. server.listen.008 should include `;`.
   - server.route.006 sends "`OPTIONS` with an operation" to .011. That contradicts
     server.route.007 for `OPTIONS /fhir/metadata` (HAPI-0388); fix the cross-reference.

8. **`${…}` expansion in the access line is under-specified (server.log.002).**
   `LoggingInterceptor` uses commons-text `StringSubstitutor` with its defaults
   (`hapi-fhir-server/.../interceptor/LoggingInterceptor.java:165,179`):
   - Values are substituted recursively, so a `User-Agent` of `${requestVerb}` logs
     `UA[GET]`.
   - A self-referencing value fails (`IllegalStateException: Infinite loop in property
     interpolation`) inside the hook.
   - `${key:-default}` defaults apply, so `${exceptionMessage:-none}` writes `none` on
     a normal line.

   The scenario states only `!VAL!` and `\${x}`. Add the recursion and default-value
   rules, and state what happens when the hook throws after the response is written.
   Cases can use only the request headers, because parameters are escaped.

9. **`server.*` keys that change HAPI's answers are declared to "have no effect" with no
   deviation.** server.start.011 and the out-of-scope row bind every remaining
   `server.*` key and ignore it. `DEV-0044` covers only the five transport keys. These
   keys change answers this change specifies:
   - `server.error.*` (`include-message`, `include-path`, `whitelabel.enabled`,
     `path`) changes server.listen.003's 404 document.
   - `server.servlet.encoding.charset` and `force`/`force-response` change the
     `Content-Type` charset and the body bytes.
   - `server.tomcat.uri-encoding` changes server.params.005's decoding.
   - `server.tomcat.max-http-form-post-size` and `max-parameter-count` change the
     form-parameter maps.

   Under constitution section 1 an undocumented difference is a bug. Either implement
   these keys, extend `DEV-0044` to fail on them, or add a deviation that lists them.

10. **`spring.main.*` statements that contradict the pinned sources.**
    - `spring.main.sources: a.B` (server.start.010-b) **fails** HAPI's start:
      `BeanDefinitionLoader.load(CharSequence)` throws
      `IllegalArgumentException: Invalid source 'a.B'`
      (`spring-boot/.../boot/BeanDefinitionLoader.java:181-202`). `DEV-0043`'s "binds
      and does nothing" is therefore a second deviation, with Frevo starting where HAPI
      fails. Specify HAPI's failure (consistent with `DEV-0042`) or name it in the
      entry.
    - `bindToSpringApplication` (`SpringApplication.java:544-551`) runs **after**
      `listeners.environmentPrepared`, which initialises logging. So server.start.007's
      derived "no process id" (by analogy with config.error.008's config-data
      failures) is unlikely. Mark it as unknown until recorded rather than derived.
    - With `web-application-type: none`, the owned failures (F-1, F-3, F-18, F-20)
      still occur when `hapiServletRegistration` is instantiated as an ordinary
      singleton, but without the `Unable to start web server` /
      `WebServerException` wrapper lines. server.start.008 and .020 do not cover the
      combination. Add cases such as `none` with F-1.

11. **server.metadata.014 misstates the search-parameter source.**
    - The `_`-prefixed gap-fill gated by `searchParamEnabled` (`_filter`, `_content`,
      `_text`, `_language`) comes only from **search method bindings**
      (`RestfulServerConfiguration.getActiveSearchParams`, `:429-443`;
      `ServerCapabilityStatementProvider.java:415-431`). In this change there are none,
      so `filter_search_enabled` cannot change the statement, and case -c tests
      nothing. The list is exactly the JPA registry's active parameters.
    - Their order is not "the record's order" but `HashMap` iteration order:
      `makeCopy()` is `new HashMap<>(myMap)` (`ResourceSearchParams.java:132-134`,
      used at `ServerCapabilityStatementProvider.java:423`). State the rule, as
      server.params.004 does, so later changes can derive it.
    - `supportedProfile` comes from the validation-support chain's
      `fetchAllNonBaseStructureDefinitions()` (`:640`), not from "the core package"
      alone. Say so, or scope the statement to this change.

12. **The existing scenario server.metadata.002 is left true only by an artificial
    build.** HAPI always binds the conformance provider's `OperationDefinition` read,
    so `rest[0].resource` is never empty. tasks.md task 3 keeps .002's test alive with
    "a build with no binding wired", which matches no HAPI configuration. Add a
    `## MODIFIED Requirements` entry for server.metadata.002 that keeps the ID and
    states HAPI's behaviour, rather than grading it against a build that never ships.

13. **Some "recordable" cases need runner capabilities that no task provides.** Task 1
    extends `config-roundtrip` with a `requests:` list only. Several cases need more:
    - server.listen.005-a needs the harness to hold the port.
    - server.listen.009-a/-b need `SIGTERM` with a request in flight, plus the exit
      status.
    - server.start.003-c and .008-a need a "keeps running with no listener" outcome,
      with no readiness URL.

    Without these capabilities the cases are not recordable. Add them to task 1, or
    reclassify the outcomes.

14. **Smaller negotiation details missing from server.negotiate.\*.**
    - `Accept-Encoding` uses only the **first** header (`theRequest.getHeader`,
      `RestfulServer.java:1147`).
    - A `q` that `Float.parseFloat` reads as `NaN` (`q=NaN`) is never selected,
      because both comparisons are false (`RestfulServerUtils.java:582-586`).
    - The `Content-Type` fallback splits every `Content-Type` value on `,` and skips a
      piece starting with `;` (`:457-492`).

    Each is a one-line THEN clause with a differential case.

Non-blocking:

- **Scope.** The change has 149 scenarios, two new oracles, a codegen change and a
  `frevo-config` stage change. The start-up group (server.start.\*, server.ext.\*) is
  graded only by `config-roundtrip` and shares no code path with the request
  pipeline. Splitting it into its own change would let it close the owed F-1, F-3,
  F-17, F-18 and F-20 failures, and owner item 5, independently. This is a
  recommendation, not a defect.
- **Checked and found correct.**
  - The register numbering continues from `DEV-0038` and `DEBT-0032`, with nothing
    applied to `docs/` yet.
  - The scenario IDs are unique, correctly formatted, and do not reuse .001 or .002.
  - The F-1, F-3, F-17, F-18 and F-20 groups and owner item 5 all have scenarios.
  - The performance budgets are consistent with `bench/targets.md` and achievable.
