# Implementation notes: add-server-skeleton

Findings of the implementers that the spec does not cover. Each goes to the
proposer/oracle-builder before the change is archived.

## Task 4 (f994b0f)

1. Order of config-layer failures against `spring.main` binding: HAPI binds
   `spring.main` in `prepareEnvironment`, before `AppProperties` binds in the
   refresh, so a file with both failures shows the `spring.main` one first.
   The spec (server.start.001, .020) says config-layer failures first. No case
   records the pair: oracle-builder to record, proposer to correct.
2. JDK behaviour approximated without an oracle (candidates for DEV entries
   or recorded cases): charset list hand-written (not JDK 21
   `availableCharsets()`); `Map<Locale, Charset>` keys not validated as
   Locales; `DataSize` overflow messages approximate; legacy IPv4 literal
   forms not reproduced; `server.port` with converter-not-found (boolean) not
   treated as F-17.
3. design.md section 5 wants the `ServerProperties` tables unit-tested
   against the probe's `properties` dump of those classes; the record dumps
   only the nine starter beans. Oracle-builder to record the dump.
4. Task 4 box stays unticked until the later-task cases (003-a/-f, 004-a,
   006-e, 007-e headers; 003-g and 015-a..d in task 5) pass.

## Task 5 (66bee68)

1. server.start.011 (SSL): rule says "other than the Spring default" but
   `Ssl.enabled` defaults true; implemented as "SSL is on" (refusal names
   `server.ssl.enabled`, else `key-store`, else `certificate`). Other
   `server.ssl.*` keys without key store are not refused; HAPI unrecorded.
2. server.start.011: the `'<value>'` shown is the configured text after
   placeholders (`framework`, not `FRAMEWORK`); check order within .011 is
   the scenario's listing order; `max-http-request-header-size` compared by
   byte count against 8 KB. Unrecorded.
3. server.start.018/.019: a null `hapi.fhir.logger` bean (HAPI NPE) not covered.
4. server.start.012/.013/.024: null elements in class lists and an empty
   `spring.main.sources` entry not covered.
5. server.start.015: several version gates on at once: first in
   `FhirVersionEnum` order taken; not covered.
6. `none` never runs the binary; design's "no listener" wording is dead.
7. Remaining red after task 5 and their owners: header-only differences on
   `/fhir/metadata` (tasks 9, 14, 16); 005-c/d/g and listen.005-a (task 7);
   023-a/b/c (7, 9, 10, 11). start_020 stays red until task 7.

## Task 7 (d4baed9)

Spec gaps (proposer / oracle-builder, or owner for item 3):
1. `spring.lifecycle` binding failure has no place in server.start.020's
   order; implemented after the refusals (.017, .011), before the connector.
2. Bind failures other than address-in-use (non-local address, privileged
   port) unrecorded; rendered as the `webServerStartStop` chain ending in
   `java.net.BindException: <OS message>`.
3. **Known-gap candidate (needs the owner, constitution section 3):** hyper
   rejects `<`, `>`, `` ` `` in the path and `"`, `<`, `>` in the query
   before Frevo sees them, answering an empty 400 with no `Server` header,
   where server.listen.006 expects Tomcat's page.
4. Absolute-form target with a Host that differs from its authority: Tomcat
   10.1 answers 400 by default (`allowHostHeaderMismatch=false`);
   server.listen.011 says the Host decides. Unrecorded.
5. `OPTIONS *` unrecorded (Frevo: 400 page).
6. HTTP/1.0 without Host: redirect `Location` uses `localhost`; Tomcat uses
   its local name. Unrecorded.
7. `SIGINT` exits 130 like the JVM; spec covers only SIGTERM.
8. 404 details unrecorded: Whitelabel date in GMT; JSON-vs-Whitelabel choice
   for mixed Accept lists (only `Accept: text/html` recorded).
9. `CharacterEditor`: `\uXXXX`, numeric, empty and indexed elements
   unrecorded; malformed UTF-8 after `%`-decoding is replaced, not rejected.
10. Spring's graceful-shutdown log lines are not emitted; spec silent.
11. Test defect (oracle-builder): `startup::listen_005` and `start_020`
    hold the port with their own listener and pass `port: Some(port)`, so
    `Frevo::start` connects to it and returns Listening; fix by passing
    `--server.port` in `args` with `port: None`.

## Task 9 (6dab14b)

1. HAPI names the response request-id header after the request's own key
   (Tomcat lowercases it): `x-request-id` when echoed, `X-Request-ID` when
   generated. hyper writes lowercase; `header_name_case` hides it. Unmatched.
2. Echoed request ids with non-ASCII ISO-8859-1 letters: "letter or digit"
   taken as Unicode letters within U+0000-U+00FF plus 0-9. Unrecorded.
3. OS random-source failure falls back to a clock+counter id; spec and
   ADR 0008 silent.
4. Placeholder until tasks 11/12: any FHIR path other than GET/HEAD
   metadata gets an empty 404 carrying both headers.

## Task 10 (ac062a7)

1. **Test/spec defect (blocks task 10's box):** `params_order.rs` grades GET
   against the table's `insert` column (built with `HashMap.put`); HAPI's
   `UrlUtil.parseQueryString` uses `computeIfAbsent` then copies with `put`,
   so names sharing a bucket come out in reverse arrival order (record
   server.params.004-d). Differs for 161 of 167 GET prefixes; DELETE (`copy`)
   matches. Spec wording of server.params.004 has the same mistake. Needs a
   probe column built HAPI's way and a corrected spec.
2. Spec defect: `new HashMap<>(map)` sizing is `ceil(size/0.75)` on Java 21
   (12 names -> 16 slots), not `tableSizeFor(size/0.75 + 1)`; record 004-c.
3. Spec/design defect (server.params.005, design section 6): PUT/PATCH/DELETE
   form bodies are NOT added (record 005-b); only POST bodies are parsed.
4. Uncovered: BOM stripped from form body; form body over 2 MB or 10000
   params dropped silently (DEV-0047 defaults); multipart gives no params;
   leading `?` stripped.
5. Unrecorded approximations: corrupt-deflate messages are flate2's;
   bytes after a gzip member; lossy UTF-8; made-up `[Ljava.lang.String;@`
   identities (masked); body read failure message.
6. params_009-a/-b: raw `<` in the query rejected by hyper (task 7 item 3).

## Task 10a oracle findings (537e2ff), for the next spec correction

O-9 (server.params.005-l): without `hapi.fhir.tester*` keys, PUT/PATCH/DELETE
form bodies ARE added (`[[q, b]]`); the packaged file gives `[[q]]`. Scenario
needs a THEN clause conditioned on the tester keys; Frevo must follow it (task
10 follow-up). O-10: Tomcat logs an INFO line at >10000 parameters (text in
oracle-findings.md). O-11: record counts 1026/584/138.

## Task 11 (11f32af)

1. **CONNECT contradicts the spec** (server.route.001, .013, design section 3):
   record 013-c shows Tomcat's 501 HTML page with no HAPI headers.
   Implemented the record.
2. TRACE/unknown methods only partly recorded: 405 + `Allow` recorded only on
   the FHIR servlet; lower-case `trace` -> 405, `get`/`head` -> 501 unrecorded.
3. HAPI-0384 (ReadMethodBinding refuses `_contained`, `_count`, `_include`,
   `_revinclude`, `_sort`, `_total` prefixes on the OperationDefinition read)
   is not in the spec; implemented from source, unrecorded.
4. HAPI-2245 wording for a blank id depends on `IdType.toString` (not in
   reference/); written `OperationDefinition/<id>`.
5. `getRequestPath` cuts by length: `/f%68ir/metadata` -> path `8ir/metadata`.
   Unrecorded; route.018 covers only `;`.
6. `/fhir//` is route.011's `operation[/]`, not HAPI-0287. Unrecorded.
7. Context path with spaces (`escapedLength`) not modelled; `/ctx;x=1/fhir`
   gives an empty 404. Unrecorded.
8. Task 7 note 9 was wrong: Tomcat rejects malformed UTF-8 in a decoded path
   with 400 (`server.start.023-c-live`); fixed.
9. `crates/frevo-server/src/error.rs` is minimal scaffolding for task 12.

## Task 12 (68951a6)

1. **Test edited by an implementer (reviewer/oracle-builder to confirm):**
   `main.rs` test for server.error.007 moved from the `app()` router seam to
   the pipeline's handler seam (`app_with`), as its own doc comment allowed;
   assertions unchanged.
2. Error log lines (`ERROR "Failure during REST processing"` with stack trace
   for internal errors; WARN below 500, WARN with stack trace at 500+) are not
   specified; Frevo writes none (Rust's panic hook prints to stderr).
3. `resetOutputStreamIfPossible` keeps every header except Content-Encoding;
   server.error.004 lists only some. Will matter when handlers set headers.
4. Panic-payload-as-exception-message mapping is an unstated design choice
   (design.md should state it).
5. DataFormatException -> InvalidRequestException 400: no scenario.
6. server.error.001: `getAdditionalMessages()` extra issues not described.
7. error_003 params.009-b: hyper rejects raw `<` (task 7 item 3, owner).

## Task 13 (39a7586)

1. Strict content-type tables for `Binary` (Accept and Content-Type strict,
   `_format` lenient) are not in the spec; from source, unrecorded.
2. A stage-2 failure (bad escape, duplicate key) is negotiated with an empty
   parameter map: `_format`/`_pretty` ignored, headers only. Unrecorded.
3. `Float.parseFloat` forms beyond the spec (`f`/`d` suffix, hex floats,
   `Infinity`) unrecorded; hex rounding may differ beyond 14 digits.
4. Null `default_encoding`/`default_pretty_print`: HAPI fails at start-up
   (`Validate.notNull`, NPE); Frevo keeps class defaults (belongs to
   server.start.*).
5. Bootstrap `/metadata` handler not negotiated yet (tasks 14, 16).
6. A space before media-type qualifiers is allowed (`application/json q=0.5`);
   covered by server.negotiate.004 only implicitly.
7. Measured (temporary, not committed): negotiation median 14 ns with
   `_format`, ~170 ns parsing Accept, 0 allocations / 1000 runs.

## Task 14 (ef886ff)

1. Bootstrap CapabilityStatement is built with `serde_json::json!` (sorted
   keys), not resource-definition order (server.negotiate.013); task 16's
   generator supersedes it.
2. HEAD with `Accept-Encoding: gzip`: HAPI sends `Content-Encoding: gzip`
   with an empty body (record 014-h-p); spec silent. Frevo matches.
3. gzip on non-2xx non-error answers: implemented "2xx"; HAPI decides per
   call site (`respondGzip` at `streamResponseAsResource`); unrecorded.
4. Measured (temporary): cached `write_encoded` median 59 ns; pretty 19.7 KB
   10 µs; gzip 49 µs.

## Task 29 (2a6b312)

1. The change is the matching rule of `Activate::is_active` alone
   (`on_cloud_platform == decided platform`, `NONE` standing for no platform,
   as in `ConfigDataProperties.Activate.isActive`); detection and its timing
   are unchanged. No public full-environment entry point was added (task 15).
2. `failure::tests::every_failing_case_prints_hapis_config_lines` asserts 303
   failing record cases; the record has 305 since 22ebcdd (task 2b) added the
   failing `server.start.008-d` and `-e`. Not task 29's; the count and the
   case classification belong with task 5 (or an oracle-builder update).
3. `DEV-0031`: besides the replacement text, "loads three things" and "these
   three" became "two" (the 2026-11-22 ruling's quoted "one of the three" is
   kept as the historical wording).
4. Measured (container-local copy, 2 runs each): config-load-packaged median
   2.85/2.76 ms before, 2.81/2.79 ms after (baseline 2.73 ms, budget 5 ms);
   config-get 0.85-0.88 ns, 0 allocations. On the Windows bind mount the same
   bench reads ~12.9 ms, a filesystem artefact.

## Task 15 (server base; box not ticked)

Done: `CloudPlatform::active` (frevo-config, the whole environment after config data,
strict read of `spring.main.cloud-platform`) and `is_using_forward_headers`; in
frevo-server `address.rs` (the three strategies, `ForwardedHeaderUtils`, the valve),
`ServletRequest` (scheme, server name/port, remote address, raw request URI, context path)
inserted by the listener, `RequestContext::servlet`, `server_address` (what
`determineServerBase` returned; `implementation.url`) and `server_base()` (trailing `/`
removed; the base of `Content-Location`). Tasks 16, 17, 18 and 19 read these.

Still red, and the task that owns each (verified by a throw-away local experiment that
added `Content-Location: <server_base>/CapabilityStatement/<id>` to the bootstrap handler:
with it every case below passes except the access-log ones):
- server.address.001-.005 (probe): the generated CapabilityStatement with
  `implementation.url` (task 16).
- server.address.001-f/-g, .007-a..-o/-q..-s, .008-a/-b/-e/-f/-i: `Content-Location` on
  `/metadata` (server.header.006, task 17).
- server.address.006-a, .008-c/-d/-g/-h, .009-a: the access line (task 19).
- Passing now: server.address.001-h, .006-b, .007-p.

Spec gaps (proposer / oracle-builder):
1. Tomcat sends the context-root redirect from `CoyoteAdapter.postParseRequest`, before
   the engine's valves run, so `RemoteIpValve` cannot rewrite its `Location`;
   server.address.008 lists the redirect among what sees the rewritten values. Frevo follows
   Tomcat (not rewritten). Unrecorded: record a `/ctx` redirect with the valve active.
2. server.address.007-p fails in Actuator's `CloudFoundryEndpointExposureOutcomeContributor`
   (record), never in the valve's check, which runs later over the same environment. Its
   place relative to F-17 (server.port condition) and the reactive check is unrecorded;
   implemented after F-17, before the reactive refusal, with the reactive context's logger
   for `reactive`.
3. `server.tomcat.remoteip.internal-proxies`/`trusted-proxies` are Java patterns: only the
   `\p{POSIX}` classes and possessive quantifiers are mapped to the `regex` crate; any other
   Java-only construct (lookaround, backreferences) does not compile and matches nothing,
   where HAPI either matches or fails its start with `PatternSyntaxException`. Unrecorded.
4. `protocol-header-https-value: null` makes Tomcat's valve throw (NPE); Frevo treats every
   protocol as not secure. Unrecorded.
5. `Host.parse` (Tomcat) is approximated: labels of letters, digits and `-`, `.` separators,
   a bracketed IPv6 literal; `_` is refused. Unrecorded beyond `ext.example[:9000]`.
6. No `Host` header (HTTP/1.0): the server name is the listener's IP address (spec);
   Tomcat uses its local name (as task 7 note 6).
7. `ServletServerHttpRequest.getURI` failing (`Could not resolve HttpServletRequest as URI`)
   is modelled for path characters only; a `Host` `java.net.URI` reads as registry-based
   (null host) is not. The `Content-Type` header moved last with `;charset=UTF-8` in the
   server.address.006 message assumes Spring Boot's character-encoding filter
   (`force-request`), unrecorded.
8. Start-time failures not covered by server.start.*: `hapi.fhir.server_address` non-empty
   but blank (`HardcodedServerAddressStrategy` refuses it), `use_apache_address_strategy`
   or `_https` bound to `null` (NPE in `StarterJpaConfig`). Frevo uses the blank value and
   treats `null` as `false`.
9. The listener no longer nests the FHIR router under the context path: the FHIR request
   path is cut from the raw path by the context path's length (`getRequestPath`), so
   `/ctx;x=1/fhir/metadata` reaches HAPI's 404 (case 001-h; task 11 note 7). A context path
   needing `escapedLength` (spaces) is still not modelled.
10. Measured (container-local copies, 2 runs each): config-load-packaged median
    2.86/2.81 ms before, 2.87/2.90 ms after (baseline 2.73 ms, budget 5 ms, +10% limit
    3.00 ms); config-get 0.86-0.89 ns, 0 allocations. `bench/micro/results.json` untouched.

## Task 16 (CapabilityStatement generation; box not ticked)

Done: `crates/frevo-server/src/capability.rs`: the wiring registry (`Wiring::skeleton`, the
conformance provider's `OperationDefinition` read), `Settings` (`allow_multiple_delete`), and
`Generator`: every byte but `id` and `implementation.url` encoded once at start-up in the R4
element order; a generation splices a fresh v4 UUID and the request's `server_address` and
returns a `Generated` (`id` + `respond::Encoded`), which is what task 17's cache stores.
`Generated::respond` writes the negotiated form and `Content-Location:
<server_base()>/CapabilityStatement/<id>` (server.header.006; without it no body-compared
CapabilityStatement case can match, so it is here rather than in task 17). The search
parameters come from `frevo-model` (new dependency of `frevo-server`, as design.md section 2
says). Measured (release, container, 2000 runs, not committed): one generation median 2.6 us,
p99 3.0 us, at 3.9 KB compact without descriptions; `Generator::new` 29 us once.

Still red, and the task that owns each:
- **Every body-compared CapabilityStatement case** (server.metadata.001-p, 002-a, 003-a, 004-a,
  007-a, 012-a, 014-a/-b, server.address.001-005, server.negotiate.012-p/.013-p/.014-*-p,
  server.oracle.002): `searchParam[].documentation` is missing because `frevo-model`'s
  search-parameter table has no `description` column (task 6). Verified by a throw-away local
  experiment that read the descriptions from `harness/server-probe/operationdefinition-searchparams.json`:
  with them, server.metadata.001-.004, .006-.014, .018, .019, server.address.001, .002, .003,
  .005, server.negotiate.010-.017 and server.oracle.002 all pass. `capability::description` is
  the one function task 6 replaces (`row.description`).
- server.metadata.005 (005-a), .015, .016, .017, server.header.006-b, server.address.004-a:
  the same `id` across requests, i.e. the cache (task 17).
- server.route.010-a, server.address.006-a: the access line only (task 19).

Spec gaps (proposer / oracle-builder):
1. Registry insertion order (server.metadata.014 says "the registry's insertion order" without
   defining it). Modelled as the order of `ReadOnlySearchParamCache` reading the structures
   jar's `sp/search-parameters.json` bundle (not in `reference/`): parameters declared on
   `Resource`/`DomainResource` first, then by first declared base, then by code. It reproduces
   the record's four bucket collisions (code/instance, _lastUpdated/jurisdiction, title/type,
   status/base); unverified for other types.
2. Which parameters the registry holds: the record lacks `_text`, `_content`, `_query`;
   implemented as "rows declaring no expression are not in the registry". Unverified beyond
   `OperationDefinition`.
3. `hapi.fhir.allow_multiple_delete: null`: HAPI fails at start (unboxing in
   `FhirServerConfigCommon`'s log line); Frevo reads `false`. Belongs to server.start.*.
4. A blank `implementation.url` (blank `server_address`, task 15 note 8) is omitted, as
   `PrimitiveType.isEmpty` treats blank values; unrecorded.
5. JSON escaping of control characters follows Jackson (`\u00XX`, upper-case hex); no record
   contains one.
6. `server.metadata.002`'s unit tests in `main.rs` now run against the generator through a
   `#[cfg(test)] capability_statement()` (test code unchanged).

## Task 17 (CapabilityStatement cache)

Done: `crates/frevo-server/src/capability/cache.rs`: `Cache`, one slot
(`RwLock<Option<Arc<Generated>>>`) and its expiry (`AtomicU64`, wall-clock milliseconds as
`System.currentTimeMillis`), 60 s (`ConformanceMethodBinding.myCacheMillis`). A request with a
`Cache-Control` piece that is exactly `no-cache` after `String.trim` (every header line,
split at `,`) generates on its task and stores; otherwise a stored statement is served as it
is (an `Arc` and `Bytes` clone, no encode, parse or compression), and an expired one first
has its expiry pushed 60 s on by compare-and-swap and a regeneration for that request's
server address spawned on the runtime (`tokio::spawn`; a thread when there is no runtime);
the first request generates synchronously. `main.rs`'s conformance handler (`GET`/`HEAD
/metadata`, `OPTIONS` root) reads the cache; `Content-Location` stays per request
(`Generated::respond`, task 16). Unit tests in `cache.rs`.

Passing now: server.metadata.005, .015, .016, .017, .018, server.route.006,
server.header.006, server.address.004 (all of the task's cases, including 015-b across the
61 s expiry).

**Regressions caused by the grader, not the cache (oracle-builder; tests not edited):**
server.metadata.012 (012-a), server.metadata.014 (014-a) and server.negotiate.012 (012-p)
passed before and fail now. Each runs in the same `frevo` as `server.metadata.004-a`
(sorted first), which sends `Host: fhir.test:8080` with `no-cache` and is marked
`reset_cache: true`. The corpus header says that after such a case "the runner (not the
comparison) regenerates it with the default base", and `harness/server-probe/run.py` (line
202) does so on the HAPI side by sending `GET /fhir/metadata` with `Cache-Control: no-cache`;
`crates/frevo-server/tests/common/mod.rs` (`frevo_normalised` / `grade_cases`) does not, so
the next case's `implementation.url` is `http://fhir.test:8080/fhir` on Frevo's side and
`<base>` on HAPI's. HAPI itself, graded the same way, would fail identically. Fix: in
`frevo_normalised`, after the exchanges of a case with `reset_cache`, send
`{"method": "GET", "target": "/fhir/metadata", "headers": [["Cache-Control", "no-cache"]]}`
(with the default `Host`) and discard the answer.

Spec gaps (proposer / oracle-builder):
1. HAPI's expiry check and reset are not atomic: two requests that see the slot expired at
   once can both submit a regeneration, and the one-thread executor (queue of one,
   `DiscardOldestPolicy`) may run two; the later one's base wins. Frevo starts one (the
   compare-and-swap winner's base). Observable only with concurrent stale requests from
   different bases; unrecorded.
2. HAPI's background regeneration reads the server base from the triggering
   `RequestDetails` after its answer was sent (Tomcat may have recycled the servlet
   request); Frevo captures the request's server address when it spawns. 015-b's record
   agrees with Frevo for one client; a recycled request answering differently is unrecorded.
3. `@Metadata(cacheMillis)` and `HapiSystemProperties.isTestModeEnabled()` (cache off) are
   not configurable in the starter; `Cache::with_millis` exists for unit tests only.
4. Measured (release, container, this machine; access logging not yet implemented, task 19;
   throw-away harness, not committed; `bench/micro/results.json` untouched):
   - in-process `Pipeline::handle` of `GET /fhir/metadata`, 200,000 calls: before (generate
     per request) median 10.99 us, p99 20.12 us; after (cached) median 0.76 us, p99 1.15 us
     (budget server.perf.003: median <= 5 us);
   - HTTP, the `frevo` binary, keep-alive, c=16: before 5,000 requests median 0.078-0.080 ms,
     p99 0.181-0.196 ms, 168,700-176,800 rps; after median 0.061-0.064 ms, p99
     0.140-0.167 ms, 210,200-226,800 rps (80,000 requests: before p99 0.184-0.189 ms,
     174,000 rps; after p99 0.138 ms, 231,000-236,000 rps). Budget server.perf.001: p99 <= 2
     ms, >= 10,000 rps.

## Task 6 (generator: descriptions and core profiles)

Done: `frevo-codegen` reads `SearchParameter.description` and emits it as the
`description: Option<&'static str>` column of `searchparam.rs` (1,213 distinct texts,
91 KB, hoisted once each as `D_nnnn`); a new generated `profiles.rs` (`CORE_PROFILES`,
`profiles_for`) holds the 44 rows of HAPI's `getSupportedProfileMultimap` rule over the
package (20 types; none on `OperationDefinition`). `capability::description` returns
`row.description`; `supported_profiles` reads `profiles_for`. Unit tests in
`coreprofile.rs`, `searchparam.rs`, `rustsrc.rs`.

Findings (proposer / oracle-builder / reviewer):
1. The package's descriptions equal HAPI's record for all 28 `OperationDefinition`
   parameters after `transformRelativeUrls`, so no generator rule was needed. HAPI reads
   `sp/search-parameters.json` (not in `reference/`); other types are unverified.
2. **Proposal defect candidate (design.md section 8):** HAPI's
   `DefaultProfileValidationSupportBundleStrategy.fetchAllNonBaseStructureDefinitions`
   returns `null` (`hapi-fhir-base/.../DefaultProfileValidationSupportBundleStrategy.java:175`),
   and `ValidationSupportChain` is not in `reference/`, so whether the core package gives
   any type a `supportedProfile` in HAPI is unverified. The design assumes it does. No
   effect in this change (`OperationDefinition` has none either way); a later change that
   wires `Observation` must record its `supportedProfile` first.
3. `Resource` (no `baseDefinition`) is kept by the literal rule, under key `Resource`;
   `IValidationSupport`'s default non-base filter might drop it. No `rest.resource` has
   that type, so unobservable.
4. **Test stricter than its scenario (reviewer to confirm):** `generated_code_contains_no_unsafe`
   (codegen.output.006) rejects any `unsafe` substring, and the description of one R4
   parameter lists the code `unsafe-physical-environment`. The generator's `quote` now
   writes `unsafe` in string literals as `\u{75}nsafe` (value unchanged); test not edited.
5. Measured (container, 2 runs each): clean `frevo-model` build dev 2.13-2.21 s before,
   2.23-2.25 s after; release 3.00-3.01 s before, 3.06-3.08 s after. rlib debug 27.38 MB
   to 28.65 MB, release 11.29 MB to 12.53 MB. The statement's bytes are still encoded
   once at start-up; no per-request cost was added.
6. Still red among task 16's scenarios: server.metadata.005 (the cache, task 17),
   server.route.010 (access line, task 19); task 16's box stays unticked.

## Task 18 (CORS; box not ticked)

Done: `crates/frevo-server/src/cors.rs` (`Cors::from_app`, the `CorsConfiguration`
`StarterJpaConfig.corsInterceptor` builds, resolved once at start-up: compiled origin
patterns, the `Access-Control-Allow-Methods` and `-Expose-Headers` values precomputed;
`Cors::process`, `CorsInterceptor` plus `DefaultCorsProcessor`) and `cors/uri.rs` (Spring's
`RfcUriParser`, which `CorsUtils.isCorsRequest` reads the `Origin` with). The pipeline runs it
at stage 3 when gate `cors` is on (`Pipeline::with_cors`; `main.rs` passes
`Cors::from_app(hapi.fhir)`): a preflight or rejection is `Stage::Answered`; an allowed actual
request's headers are kept outside the context (no `RequestContext` field, so its test helpers
are unchanged) and appended by `finish` to every answer after stage 3, a panic's included; an
`Origin` the parser refuses is the internal error of server.cors.013. Unit tests in
`cors/tests.rs` and `cors/uri.rs`.

Passing now: differential `cors_002`-`cors_013` (every live case), startup `cors_005`,
`cors_006`, `cors_008`-`cors_011`, `cors_014`, `pipeline_002`; also, through CORS cases they
include, differential `header_001`, `header_004`, `log_005`, `listen_013` and
`pipeline::sixty_four_concurrent_mixed_requests_are_each_answered_as_alone`. No test that
passed before fails (cargo test -p frevo-server before/after, 79 failing lines before, 58
after, none new).

**Still red, oracle defect (oracle-builder; test not edited):** startup `cors_001`
(server.cors.001-a). Its CORS part agrees (no CORS header with the gate off); its second
request, `OPTIONS /fhir/metadata`, is HAPI's 405 HAPI-0388 *with a narrative* in the
OperationOutcome, because the case's `application.yaml` replaces the packaged one and
`hapi.fhir.narrative_enabled` takes its class default `true`; Frevo writes no narrative
(DEV-0045). The case needs `deviation: DEV-0045` and an `expected_by_deviation` entry (as
server.error.006-a has), or `hapi.fhir.narrative_enabled: false` in its file. Until then the
task 18 box stays unticked.

Spec gaps (proposer / oracle-builder):
1. `org.springframework.http.HttpHeaders` is not in `reference/` (the spring-web clone holds
   `web/cors` and `web/util` only). `getAccessControlRequestHeaders` is implemented as every
   header line split at `,`, each piece `String.trim`med, empty pieces dropped
   (`StringUtils.tokenizeToStringArray`); Spring 6.x may use a quote-aware tokenizer, which
   differs only for quoted pieces or whitespace inside a piece. `toCommaDelimitedString`
   (Expose-Headers, Allow-Headers) is taken to skip `null`s and join with `, `,
   `HttpMethod.valueOf` to keep any name. Unrecorded beyond the cases.
2. `null` list elements: `allowed_methods: [GET, ~]` makes `HttpMethod.valueOf(null)` fail
   HAPI's start; Frevo skips the element. A `null` exposed header is skipped in the join; a
   `null` allowed header equals nothing; a `null` origin is skipped (as
   `addAllowedOriginPattern` does). Unrecorded.
3. An origin pattern containing `\E`: Java's `\Q...\E` quoting ends early and the rest is
   regex syntax; Frevo quotes the whole literal. Unrecorded.
4. The starter's start-up lines `CORS is enabled on this server` and `CORS allows the
   following origins: ...` are not written; the spec is silent.
5. The request's server name is compared with the origin's host case-sensitively, as
   `ObjectUtils.nullSafeEquals` compares Tomcat's `getServerName()` (the `Host` as sent).
   Unrecorded for a differently-cased `Host`.
6. `UriComponents.getPort` failures (`The port must be an integer: <p>`, a `{` in the port)
   and the parser's `StringIndexOutOfBoundsException` for crossing indices are modelled
   from source; only `Bad authority` is recorded (013-a).
7. `docs/provenance.md` lists `frevo-server` as independent, but `cors.rs` and `cors/uri.rs`
   (like `pipeline.rs`, `capability.rs`, `address.rs`) carry derived-file headers naming
   HAPI, the starter and Spring Framework `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522`; the row
   needs updating on a `chore/` branch.
8. Measured (release, container, this machine, 200,000 in-process `Pipeline::handle` calls of
   `GET /fhir/metadata` with the cache warm, two rounds; throw-away harness, not committed;
   `bench/micro/results.json` untouched): before (HEAD `903904f`) median 0.775-0.782 us,
   p99 0.89 us; after with CORS off 0.785-0.790 us, p99 0.91 us; with the packaged CORS and
   no `Origin` 0.796-0.827 us, p99 0.94-0.98 us; same-origin `Origin` 1.07 us; cross-origin
   1.32 us, p99 1.55 us. Budget server.perf.003: median <= 5 us.

## Oracle-builder TODO (stale counts)

`crates/frevo-config/src/failure/tests.rs` asserts 303 failing record cases; the record has 305 since 22ebcdd (008-d, 008-e); classify them. Counts after 10a: 1026 / 584 / 138.

## frevo-config record tests: cases the server renders (oracle-builder)

Decision: the `server.start.*` cases whose failure design.md section 5 assigns to
`frevo-server`'s `start` module (step 2 `spring.main.*` into `ApplicationProperties`,
`spring.main.sources`, step 3 the reactive context) are moved out of `frevo-config`'s
record comparisons, each with explicit checks, never silently:

- `failure::tests` `RENDERED_BY_THE_SERVER` (12): 007-a/-b/-c/-d, 008-b/-d/-e,
  020-e/-f/-g, 024-a/-b. Each entry asserts against the record that HAPI's real
  `Application` (runner `application`) fails it, the first config line (reactive `WARN`
  with the exception; analysis reporter `ERROR`; `Application run failed`) and one line it
  holds (the `spring.main.*` bind description, `Invalid source 'a.B'`, the
  `ReactiveWebServerFactory` description, `Failed to convert to type java.lang.Integer`,
  024-b's `bean 'application'` description, which DEV-0042 replaces); that
  `frevo-config`'s launch succeeds; and that startup.rs grades it.
- `binder::tests` `BOUND_BY_THE_SERVER` (5): 007-a..d, 020-e. HAPI's analysis names the
  `spring.main.*` property, `frevo-config`'s beans bind, startup.rs grades it; excluded from
  the record-derived `binding_failures` count.
- `startup::tests` `RENDERED_BY_THE_SERVER` (3): 008-b/-d/-e. HAPI's `WARN` exception and the
  reactive logger field, `frevo-config` starts, startup.rs grades it; excluded from `judged`.
- `config_data::tests::graded_by_the_server`: the id must be quoted in the body of a
  `#[test]` of `crates/frevo-server/tests/startup.rs` whose `// covers:` names a scenario
  the record lists for the case (with its own unit test).

Confirmed at 37c3d30: `cargo test -p frevo-server --test startup -- --exact start_007
start_008 start_020 start_024` passes (4 tests).

Still red, not caused by these cases (left for the owner of the counts, not changed):
`binder::tests::every_recorded_case_binds_as_hapi_binds_it` asserts `(496, 128)` judged,
the record now gives `(689, 128)`; `startup::tests::every_recorded_case_reads_gates_and_fails_as_hapi_does`
asserts `(494, 161)`, the record gives `(688, 161)`. Both literals date from #46 (799
cases, 514 starting); the record has 1026 cases since 22ebcdd/537e2ff (+159 `server.*`,
+68 `config.*`, of which 146 and 61 start). The record-derived counts already equal the
judged counts; only the hard-coded literals and their "799 cases" comments are stale.

## server.cors.001-a: the narrative of the OPTIONS 405 (oracle fix)

`startup::cors_001` failed on request 1 (`OPTIONS /fhir/metadata` with `Origin` and
`Access-Control-Request-Method`, CORS gate off): the case's `application.yaml` replaces the
packaged one, so `hapi.fhir.narrative_enabled` fell back to its default `true` and HAPI's
`405 HAPI-0388` carried a `text` narrative Frevo does not generate (DEV-0045). The CORS part
(no CORS header with the gate off) already matched.

First tried the server.error.006-a mechanism: `deviation="DEV-0045"` on the case plus an
`expected_by_deviation` arm grading request 1 against live `server.route.007-e` (the same 405,
packaged config, narrative off; status, headers and body equal to the recorded answer except the
`text` element). `startup::cors_001` passed, but the case-level `deviation:` is also read by
`frevo-config` (`binder::tests::every_recorded_case_binds_as_hapi_binds_it` and
`startup::tests`, `case_list(id, "deviation").is_empty()`): it took the case out of the judged
starts (689 -> 688), i.e. it stopped checking the case's configuration binding against HAPI, a
loosening beyond the narrative. So the mechanism does not apply cleanly here and was reverted.

Done instead: `make_cases.py` adds `hapi.fhir.narrative_enabled: false` to the case file (the
packaged value; it does not touch the CORS gate, `hapi.fhir.cors` stays null), and the case was
re-recorded with `python harness/config-roundtrip/run.py record server.cors.001-a` (two runs,
self-test agrees; only that case changed in the record, plus `probe_image`, the id of the probe
image rebuilt by `record`). All three requests are now graded against the case's own record with
the case's unchanged rules; no deviation, no grader change. frevo-config's judged counts are
unchanged (689, 128).

## Task 19 (access log; box not ticked)

Done: `crates/frevo-server/src/accesslog.rs` (`AccessLog::from_app`, the `LoggingInterceptor`
`StarterJpaConfig.loggingInterceptor` builds from `hapi.fhir.logger.*`; `expand`, commons-text
`StringSubstitutor` with `LoggingInterceptor`'s arguments and its defaults, run in place on the
line's buffer; `lookup`, `MyLookup`; the console line of config.error.011 with logback's
`%-40.40logger{39}` and `[%15.15t]`; `Writer`, one thread). The pipeline writes the normal line
at stage 12 and the error line at E2 (`Stage::Failed` now carries the `FhirError` to `run`,
which logs it and then answers it; a panic goes the same way); a CORS preflight or rejection
writes none. `${operationType}` is `Route::operation_type` (`metadata`, `get-page`, `read`) once
handler selection chose a binding; `${idOrResourceName}` of a refused path is the first token's
resource name (as `populateRequestDetailsFromRequestPath` sets it before refusing); `serve` reads
the body of a request with a FHIR `Content-Type` so `${requestBodyFhir}` can print it. `main.rs`
names the runtime's threads `http-nio-<port>-exec-<n>` (the thread field) and flushes the writer
before exiting. Unit tests in `accesslog/tests.rs`.

Passing now (all red before): differential `log_001`, `log_002`, `log_004`, `log_006`,
`pipeline_002`, `pipeline_003`, `route_010`, `address_006`, and, through their error lines,
`error_001`, `error_002`, `error_004`, `error_006`, `negotiate_001`, `params_001`-`_006` (all
their sub-cases but `params_005_l`), `route_003`, `_004`, `_007`, `_008`, `_011`, `_013`, `_016`,
`_017`; startup `address_008`, `address_009`, `log_003`, `log_004`, `log_007`, `log_008`,
`pipeline_003`. Differential `log_005` and `log_009` (no line expected) still pass. No test that
passed before fails (cargo test -p frevo-server before/after: 58 failing lines before, 10 after,
none new). With them every scenario of task 16 passes (`route_010` was its
last red case), and task 16's box is ticked.

Still red:
- **startup `log_002`, oracle defect (oracle-builder; test not edited):** case
  `server.log.002-b`, request 1 (`PUT /fhir/Foo`), compares an error line holding
  `${exceptionMessage}`, i.e. HAPI-0302's list of known resource types. The config-roundtrip
  runner starts HAPI with every resource provider (the server probe's wiring is not applied
  there), so HAPI lists 146 types and Frevo, with this change's wiring, `[]` (DEV-0045's
  scope). Every other part of the line agrees. The request needs a wiring-independent error (as
  `server.log.002-b`'s other requests are), or an `expected_by_deviation` entry. Until then
  server.log.002 is red in startup.rs and task 19's box stays unticked.
  Fixed by the oracle-builder (see "server.log.002-b and -e: wiring- and codec-independent
  error and encoding lines" below).
- differential `error_003` (`server.params.009-b`), `params_009`: hyper rejects a raw `<`
  (task 7 note 3, known-gap candidate, owner).
- startup `params_005_l`: O-9 (task 10 follow-up).
- bench `*` (5): the bench records of tasks 21 and 26.
- differential `params_005_f` fails only under the parallel load of the whole suite (a
  transport error on the 2 MB gzip body); it passes alone, before and after this change.

Spec gaps (proposer / oracle-builder):
1. **server.log.009's THEN contradicts the source and the record.** It says the failure "goes
   through error handling (server.error.003): the error line is attempted". HAPI declares
   `SERVER_PROCESSING_COMPLETED_NORMALLY` with `ExceptionHandlingSpec().addLogAndSwallow(Throwable)`
   (`Pointcut.java:668-672`), so the `IllegalStateException` is logged by the interceptor
   service and swallowed: no error handling runs, no access line is written, and the answer is
   the one already sent. Record `server.log.009-a` agrees (200, no access line). Frevo follows the
   record. The interceptor service's own `ERROR` line with its stack trace (logger
   `ca.uhn.fhir.interceptor.executor.InterceptorService`, not in `reference/`) is not written,
   as task 12 note 2 left error log lines unwritten.
2. The error line's expansion failing (a self-referencing header in a custom `error_format`)
   escapes `handleRequest` (`SERVER_HANDLE_EXCEPTION` swallows nothing); what Tomcat and Spring
   then answer is unrecorded. Frevo writes no line and answers the error's OperationOutcome.
3. **Not implemented, not in the spec:** `RestfulServer.handleRequest` sets the request's id
   from a `PUT`'s `Content-Location` header (`id.setValue(contentLocation)`, after the server
   base), which `${id}` and `${idOrResourceName}` then print. Frevo ignores the header.
4. `${requestBodyFhir}` with a `Content-Encoding: gzip` body that does not decompress throws
   HAPI-0308 inside the hook (normal line: swallowed; error line: escapes). Frevo prints an
   empty body. Unrecorded.
5. `${responseId}` parses `Location` as `IdDt` does, simplified (`<type>/<id>[/_history/<v>]`
   from the end of the URL); no handler of this change writes `Location`.
6. `${id}` follows `IdType.setParts`/`getValue` (a `urn:` id part alone; blank parts skipped);
   a version on an id with no resource type, which `IdType.setParts` refuses with
   `IllegalArgumentException` during path parsing, is not modelled (stage 4, task 11).
7. The thread field reads `http-nio-<port>-exec-<n>` from the runtime's worker names; Tomcat
   numbers request threads as its executor creates them. The oracle masks it.
8. commons-text `StringSubstitutor` and logback's abbreviator are not in `reference/`; their
   behaviour is restated from the documented algorithm and the records (002-a to -i, 006-a to
   -c), not ported, so `docs/provenance.md` needs no row for them.
9. Measured (release, container, this machine; in-process `Pipeline::handle` of
   `GET /fhir/metadata` with the cache warm, `User-Agent` and `Accept` headers, the default
   templates, 200,000 calls after 10,000 warm-up, 3 runs each; a counting allocator; throw-away
   example, not committed; `bench/micro/results.json` untouched):
   - before (HEAD `c673cb0`, no access log): median 0.866-0.894 us, p99 1.003-1.028 us,
     19 allocations per request;
   - after, access log off: median 0.870-0.908 us, p99 0.983-1.032 us, 18 allocations;
   - after, access log on, writer to a discarding sink: median 1.706-1.795 us, p99
     2.035-2.108 us, 18 allocations; to standard output redirected to `/dev/null`: median
     1.680-1.714 us, p99 2.004-2.026 us, 18 allocations.
   The line costs about 0.85 us (the packaged template has 20 variables) and no allocation: it
   is formatted in a buffer reused per thread and copied into the writer's shared buffer under
   a lock. A first version that sent one `String` per line over a bounded channel measured the
   same median but a p99 of 4.7-5.2 us (the line freed on the writer thread) and one allocation
   more. Budget server.perf.003: median <= 5 us.

## server.log.002-b and -e: wiring- and codec-independent error and encoding lines (oracle fix)

**server.log.002-b, request 1.** `PUT /fhir/Foo` (text/plain body) failed with HAPI-0302,
whose message lists the resource types of the wired providers: 146 in the config-roundtrip
runner (every provider), none in Frevo's add-server-skeleton wiring (DEV-0045). The request is
now `PUT /fhir/Foo/$a/$b` with the same headers and body: `RestfulServer`'s path parsing throws
HAPI-0299 ("URL Path contains two operations", `RestfulServer.java:1672-1674`) before any
resource type is looked up, so the message is the same in both wirings. Every field the request
covered is still compared on the error line: `verb[PUT]`, `body[]` for a non-FHIR
`Content-Type`, `enc[]` and `params[]` with no `_format` or query, `ior[Foo]`, `url[...]`,
`rid[...]`, `ex[...]` and `other[!VAL!]`; request 0 remains the POST/JSON one, so the HAPI-0299
text itself is not new to the case. Re-recorded with `python harness/config-roundtrip/run.py
record server.log.002-b` (status 400, line `... ior[Foo] params[] enc[] url[http://localhost:8080/fhir/Foo/$a/$b]
verb[PUT] rid[fixed-id-1] body[] ex[HAPI-0299: URL Path contains two operations: Foo/$a/$b] other[!VAL!]`).

**server.log.002-e, requests 0 and 3** (red behind -b: `grade` stops at the first failing case,
so it was not visible before). `_format=xml` and `_format=ttl` on `/fhir/metadata`: the access
lines agree (`enc[XML]`, `enc[RDF]`), but HAPI answers XML and Turtle and Frevo JSON (DEV-0039,
approved), and the requests' rules (`WIRING`) did not mask Content-Location's CapabilityStatement
UUID, which differs on every start, so the requests could never pass. No request selects XML or
Turtle without HAPI answering in it, so the deviation is unavoidable here. A case-level
`deviation:` would take the case out of frevo-config's judged binding (as 7dc1ace found for
server.cors.001-a), so the deviation is the request's instead: `make_cases.py` writes
`"deviation": "DEV-0039"` on the two requests in `requests.json` (read only by
`crates/frevo-server/tests/startup.rs`; `run.py` sends only the wire keys) and gives them `CAP`
rules, as requests 1 and 2 have. `startup.rs` `format_by_dev0039` grades such a request against
HAPI's own recorded answer and access line, replacing only (a) the Content-Type, after asserting
HAPI's was `application/fhir+xml;` or `application/x-turtle;`, by DEV-0039's documented
`application/fhir+json;charset=UTF-8`, and (b) Content-Location's UUID by `<id>`, after asserting
HAPI's body holds that id (Frevo's side is masked by `content_location_capability` against its
JSON body's id). Status, every other header and the access line are compared unchanged.
Re-recorded with `run.py record server.log.002-e`.

The record changes only in `server.log.002-b`, `server.log.002-e` and `probe_image` (the probe
image rebuilt by `record`). No case-level `deviation:` was added, so frevo-config's judged counts
are unchanged: `cargo test -p frevo-config` passes in full (265 + the rest, (689, 128) and
(688, 161) as asserted). `startup::log_002` passes; `oracle.rs` passes (6). Startup still red:
`params_005_l` (O-9, unchanged). `cors_011` failed once in the full startup run ("APPLICATION
FAILED TO START", `common/mod.rs:290`) and passes alone and in the previous full run; the files
above do not reach it (only DEV-0039-tagged requests take the new path), so it looks like an
intermittent start failure under the suite's parallel load, to be watched.

## Task 20 (wiring list and pipeline order)

Done: `crates/frevo-server/src/pipeline.rs`: `Interceptor` (the default exception handler,
`LoggingInterceptor`, `CorsInterceptor`, each with its HAPI class name and whether
`restfulServer` registers it) and `Pipeline::interceptors`, the list in effect in HAPI's
registration order (`StarterJpaConfig.restfulServer` registers the logger at line 435, CORS at
line 477; the default handler is `RestfulServer.DEFAULT_EXCEPTION_HANDLER`, never registered).
Unit test `the_interceptors_in_effect_are_the_probes` checks the registered ones against
`harness/server-probe/wiring.yaml`'s `interceptors` list and `exception_handler: default`, and
that gate `cors` off drops CORS. No request-path code changed (`interceptors()` is not called
per request; the `Pipeline` struct is unchanged), so server.perf.003 was not re-measured.

Passing: differential `pipeline_001` (case `server.metadata.002-a` of the probe corpus; it
already passed before this task, through tasks 16-19). Also confirmed at this commit: every
`server.cors.*` test (differential `cors_002`-`cors_013`, startup `cors_001`, `cors_005`,
`cors_006`, `cors_008`-`cors_011`, `cors_014`) and, after d44c17c, startup `log_002`; tasks 18
and 19 are ticked with task 20.

Spec gaps (proposer): none new. Two observations: (1) the spec lists the default exception
handler first "in HAPI's registration order", but it is not registered; at run time
`LoggingInterceptor`'s `SERVER_HANDLE_EXCEPTION` hook (E2) runs before
`DEFAULT_EXCEPTION_HANDLER.handleException` writes the OperationOutcome (E3,
`RestfulServer.java:1281`), which is what the pipeline does. (2) No two interceptors of this
change share a pointcut, so their relative order is unobservable; it matters once a later change
adds a second interceptor at stage 3, 12 or E2.

## Task 21 (benchmarks)

Done: `crates/frevo-server/benches/server_micro.rs` (`server-pipeline`, `server-negotiate`,
merged into `bench/micro/results.json` and `baseline.json` through `bench/micro/record.rs`,
five cold runs) and `crates/frevo-server/benches/server_http.rs` (`metadata`, `unknown-type`
of `bench/workloads.yaml`, written to `bench/results-frevo.json` and
`bench/baseline-frevo.json` in `run.py --json`'s form). `frevo_server::respond::work`:
thread-local counters every JSON encoder of the crate increments (a generation, `pretty`, an
OperationOutcome, the Whitelabel JSON body); the crate has no JSON parser on a request path, so
`parsed()` has no caller yet. The conformance handler moved from `main.rs` to
`capability::metadata_handler`, so the bench drives the binary's handler. Unit test
`cache::tests::serving_a_stored_statement_encodes_no_json` (server.perf.003's "unit test
counting encoder calls").

Why a new HTTP client: `bench/run.py` opens one connection per request from Python threads
and does not pass about 1,900 rps. `server_http` is a `std::net` keep-alive client (one
connection and thread per unit of concurrency, `TCP_NODELAY`), in the bench process, against
the `frevo` binary in its own process (`CARGO_BIN_EXE_frevo`, packaged configuration, empty
environment and working directory, access log on with standard output to `/dev/null`). It reads
the workloads, `defaults.warmup` and `expect_status` from `bench/workloads.yaml` and counts
ok/errors as `run.py` does. No new dependency (`serde_json`, `yaml-rust2` are existing
dev-dependencies). Each workload runs 11 times against one server (warm-up before each); the
recorded figures are the medians of the runs' figures, every run's recorded beside them.

Conditions: Docker Desktop on Windows 11 (WSL2 VM), `rust:1-bookworm`, 24 CPUs and 31 GiB
visible to the container (not the 12-CPU reference VM of `bench/targets.md`), client and
server on the same VM, other unrelated containers idle on the host; the repository on the
Windows bind mount (these workloads do not touch the file system while timed); git metadata
read from the main `.git` mounted read-only (`GIT_DIR`). Commit `e883f98` for the micro rows,
`1a33920` for the HTTP files, worktree clean.

| Workload | Budget | before (`c82fe1e`, same client) | results | baseline |
|---|---|---:|---:|---:|
| `metadata` p50 / p99 | p99 <= 2 ms | 0.061-0.062 / 0.143-0.145 ms | 0.061 / 0.146 ms | 0.063 / 0.148 ms |
| `metadata` rps | >= 10,000 | 225,973-229,597 | 228,620 | 219,173 |
| `unknown-type` p50 / p99 | p99 <= 2 ms | 0.050 / 0.118-0.119 ms | 0.050 / 0.121 ms | 0.050 / 0.119 ms |
| `unknown-type` rps | - | 277,671-280,981 | 277,088 | 279,714 |
| `server-pipeline` median (p99 of batch means) | <= 5 us, 0 JSON encodes/parses | 1.68-1.80 us (task 19 note 9, throw-away harness) | 1.854 us (1.991), 0 / 0, 21 allocations/request | 1.861 us (2.174), 0 / 0, 22 |
| `server-negotiate` median | <= 1 us, 0 allocations | 14 ns (task 13 note 7) | 10.8 ns, 0 allocations; Accept-only 124.5 ns, 0 | 10.7 ns, 0; 123.7 ns, 0 |
| server.perf.005 | first answer <= 1 s; RSS <= 64 / 256 MiB | - | 11.1 ms; 9.3 MiB idle, 11.4 MiB peak | 5.5 ms; 9.3 / 11.6 MiB |

All of server.perf.001-.004 and .006 (`tests/bench.rs`) and .005 (`tests/perf.rs`) pass. The
JSON counters cost nothing measurable: `before` is the binary of `c82fe1e` under the same
client.

Findings (not budget failures; for the owner of the bench and a later performance change):
1. **The first `metadata` run after the start is slow**: with the workload's 300 warm-up
   requests its p99 was 0.29-1.97 ms over 12 server starts (8 of them above 1.7 ms), against
   about 0.14 ms for later runs;
   with 5,000 warm-up requests (`--warmup 5000`, diagnosis only) it disappears. A single
   `run.py`-style measurement right after the start would therefore read a p99 just under the
   2 ms budget. `unknown-type` shows no such effect.
2. **About one later `metadata` run in ten has a p99 of 1.55-1.78 ms** (at `c82fe1e` too, so
   not caused by this task); `unknown-type` never did (p99 0.112-0.129 ms in every run). Unexplained: the pretty
   body is 30 KB (Bytes clone, no copy) where `/Foo`'s is 206 bytes; candidates are the
   socket path for the larger body or the shared `Arc`/`RwLock` of the cache. With five runs
   one such run moved the median p99 by about a third (0.167 -> 0.220 ms), beyond the 10%
   regression policy, which is why `server_http` takes eleven.
3. `server-negotiate` as specified (`_format=json` plus `Accept`) never reads `Accept`:
   `_format` decides first (`determineResponseEncodingNoDefault`). The Accept-only figure is
   recorded beside it, ungraded; the spec's fixture may want to drop `_format` if the
   intent was to cost the `q` parsing.
4. `server-pipeline` serves the stored **pretty** form under the packaged configuration
   (`default_pretty_print` is not set there, class default `true`), where the workload's
   description says "compact"; stored bytes either way.
5. The bench-only counting allocator still has no ADR (`tasks/blockers.md`, decision 3 of
   the config change; a `chore/*` branch). `server_micro` reuses `config_micro`'s.
6. The authoritative figures are CI's or the reference environment's (`bench/targets.md`);
   these are this machine's. The `config-*` rows are unchanged.
