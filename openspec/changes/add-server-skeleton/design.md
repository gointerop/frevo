# Design: add-server-skeleton

## 1. Context

`crates/frevo-server` is today a bootstrap binary: `/fhir/metadata` with a
hand-written CapabilityStatement, `/healthz`, port `FREVO_PORT`. This change
replaces it with the request path every later change plugs into. Two
constraints shape the design:

- **HAPI is the reference at the byte level.** HAPI's answers are the product
  of a servlet container (Tomcat), Spring Boot, `RestfulServer` and a set of
  interceptors. Frevo has one process and one HTTP stack (`axum` on `hyper`),
  so every observable effect of the Java stack is reproduced explicitly, as
  data and small functions, never by emulating the Java object model.
- **The read path must stay cheap** (constitution section 6). A request that
  returns something already encoded must not parse or re-serialise it, and
  everything that can be decided at start-up (templates, patterns, the
  CapabilityStatement's bytes) is decided then.

## 2. Crate layout

All in `crates/frevo-server/src/`, each module with the provenance header of
`docs/provenance.md` naming the upstream file it derives from:

| Module | Responsibility | Upstream |
|---|---|---|
| `main.rs` | process entry: `frevo-config` pipeline, start-up checks, listener, signals | `Application.java`, Spring Boot `SpringApplication` |
| `start/` | typed binding of `server.*` and `spring.main.*`; the owned start-up failures and their order (server.start.*) | `ServerProperties.java`, `ApplicationProperties.java`, `StarterJpaConfig.java` |
| `listen.rs` | socket binding, request-target checks (relaxed chars), context path, the non-FHIR 404, graceful shutdown | Spring Boot `TomcatWebServer`, recorded Tomcat behaviour |
| `pipeline.rs` | the stage sequence of section 4, the request context | `RestfulServer.handleRequest` |
| `route.rs` | path tokenizer, handler selection, routing errors | `RestfulServer`, `UrlPathTokenizer`, `ConformanceMethodBinding` |
| `params.rs` | query and form parsing, Java `HashMap` order | `UrlUtil.parseQueryString`, Tomcat `Parameters` (recorded) |
| `negotiate.rs` | encoding, legacy content type, pretty mode, gzip decision | `RestfulServerUtils`, `EncodingEnum`, `ResponseEncoding` |
| `respond.rs` | writing a resource or OperationOutcome: headers, pretty layout, gzip | `RestfulServerUtils.streamResponseAsResource`, `ServletRestfulResponse`, `JacksonWriter` |
| `error.rs` | error kinds, statuses, OperationOutcome construction | `ExceptionHandlingInterceptor`, `BaseServerResponseException` subclasses |
| `capability/` | wiring registry, CapabilityStatement generation, cache | `ServerCapabilityStatementProvider`, `JpaCapabilityStatementProvider`, `ConformanceMethodBinding` |
| `address.rs` | the three server-base strategies, forwarded headers | `*AddressStrategy.java`, Spring `ForwardedHeaderUtils` |
| `cors.rs` | origin patterns, preflight, rejection | `CorsInterceptor`, Spring `DefaultCorsProcessor`, `CorsConfiguration`, `CorsUtils` |
| `accesslog.rs` | template compilation and expansion, the console line, the writer thread | `LoggingInterceptor` |

`frevo-server` depends on `frevo-config` and `frevo-model` only (plus the
crates of section 12).

## 3. The HTTP stack

`axum` is used for the listener and the service plumbing only. No `axum`
`Router` path matching is used for FHIR paths: a single fallback service
receives every request with its **raw** request target, because HAPI's
messages quote the undecoded path (server.route.002), and axum's matcher
decodes and normalises. The context path and `/fhir` prefix are matched on
the raw path by `listen.rs`.

Tomcat behaviours with no HAPI or Spring source in `reference/` are
reproduced from the differential record:

- **Request-target characters.** `hyper` (through `httparse`) accepts
  most bytes Tomcat rejects in the path and query (`[\]^{|}`), and
  `listen.rs` applies Tomcat's rejection to them itself, with the
  characters of `server.tomcat.relaxed-query-chars` and
  `relaxed-path-chars` exempted (server.listen.006, .007). The rejection
  body is the recorded one, stored as a constant. `httparse` itself
  refuses `<`, `>` and `` ` `` in the path and `"`, `<`, `>` in the query
  (implementation-notes.md, task 7 item 3), so those requests never reach
  `listen.rs` and get `hyper`'s empty `400`: `DEV-0050`, approved by the
  owner on 2026-12-19 (register-entries.md section 5, item 1), graded per
  case (tasks.md task 34); no rejecting layer is put in front of
  `hyper`.
- **`TRACE`, `CONNECT` and unknown methods** (server.route.013): fixed
  answers taken from the record. Tomcat answers `CONNECT` with its own
  `501` page before any servlet (record `server.route.013-c`), so,
  although `RestfulServer.service` would send it to `handleRequest`,
  `CONNECT` is a container answer, not the FHIR pipeline. `TRACK` does run
  the FHIR pipeline like `GET`. `TRACE` is the servlet's `405` with
  `Allow` (record `-d`), an unknown method Spring's `501` document
  (record `-e`).
- **Encoded slashes, `%00`, `..`** (server.listen.008): Tomcat's decisions,
  from the record.
- **`Content-Type` spelling.** Tomcat writes `type;charset=UTF-8`; Frevo
  writes the same bytes (server.negotiate.009).
- **`server.server-header`** adds `Server: <value>` to every response the
  listener writes (server.listen.013), and **`redirect-context-root`**
  decides the answer to `GET <context-path>` without its slash
  (server.listen.014); both are honoured, from the record.
- **The forwarded-header valve** (server.address.007-.009): Tomcat's
  `RemoteIpValve` as Spring Boot installs it, with its activation rule
  (`remoteip.*` keys, `forward-headers-strategy: native`, or an active cloud
  platform) and its rewriting of remote address, scheme, port, server name
  and the `X-Forwarded-For`/`X-Forwarded-By` headers for internal- or
  trusted-proxy clients. The cloud platform comes from `frevo-config`'s
  existing `CloudPlatform` port, called with the full environment after
  config data (a new entry point there, not a second detection); the same
  port, called earlier with the sources present before any file, decides
  which `on-cloud-platform` documents apply (section 5, "Cloud-platform
  documents"). The
  rewrite runs in `listen.rs` before stage 1 of section 4, so every later
  stage sees the rewritten request. Its rules follow Tomcat 10.1.54's
  `RemoteIpValve.invoke`, read from the upstream tag (Tomcat is not in
  `reference/`; pinning it is not proposed), and the record confirms
  them. `use-relative-redirects`
  decides the context-root redirect's `Location` (server.listen.014).
  The context-root redirect is not rewritten by the valve: Tomcat sends it
  from `CoyoteAdapter.postParseRequest`, before the engine's valves run, so
  `listen.rs` answers it before the rewrite (record
  `server.listen.014-f`). The proxy patterns are Java regular expressions;
  only the `\p{…}` POSIX classes and possessive quantifiers are
  translated to the `regex` crate's syntax (server.address.008).
- **The Spring Boot error document** for paths outside the FHIR base
  (server.listen.003): `{"timestamp":…,"status":404,"error":"Not Found","path":…}`
  with the record's timestamp format, or the Whitelabel HTML.

Where `hyper` itself rejects a request before Frevo sees it (a malformed
request line, header bytes `httparse` refuses), the answer is `hyper`'s
`400`; any such case the corpus finds becomes a scenario, a
`docs/deviations.md` entry (constitution section 1) or, with the owner's
approval, a `docs/known-gaps.md` entry (section 3). The cases
found so far are `server.params.009-a` and `-b` (a raw `<` in the query),
recorded against `DEV-0050` (owner-approved 2026-12-19; register-entries.md section 5, item 1).

The FHIR request path is cut from the raw path by the lengths of the
context path and of `/fhir` (`RestfulServer.getRequestPath`), not by
re-matching segments, so `/ctx;x=1/fhir/metadata` and `/f%68ir/metadata`
reach HAPI's answers (server.route.018). A context path whose escaped
length differs from its length (a space) is not modelled.

## 4. The pipeline

Each FHIR request runs these stages, in this order, on one task. The
right-hand column is the HAPI pointcut at that point, which is how
`docs/inventory.md`'s pointcut rows are answered (section 11).

| # | Stage | HAPI pointcut | In this change |
|---|---|---|---|
| 1 | start time; request id (server.header.002-.003) | — | yes |
| 2 | parameter map (server.params.*) | — | yes |
| 3 | incoming-request pre-processing | `SERVER_INCOMING_REQUEST_PRE_PROCESSED` | CORS (server.cors.*) |
| 4 | path parsing (server.route.002-.005); server base (server.address.*) | — | yes |
| 5 | `Accept-Encoding` (server.negotiate.014) | — | yes |
| 6 | pre-handler selection | `SERVER_INCOMING_REQUEST_PRE_HANDLER_SELECTED` | nothing registered (`OpenApiInterceptor`, highlighter later) |
| 7 | request validation: `_elements` (server.params.008) | — | yes |
| 8 | handler selection (server.route.006-.011, .001) | `SERVER_PROVIDER_METHOD_BOUND` is a start-up pointcut | yes |
| 9 | post-processing | `SERVER_INCOMING_REQUEST_POST_PROCESSED` | nothing registered (authorization later) |
| 10 | pre-handled | `SERVER_INCOMING_REQUEST_PRE_HANDLED` | nothing registered |
| 11 | handler; for `/metadata`, the cache (server.metadata.015) and `SERVER_CAPABILITY_STATEMENT_GENERATED` | `SERVER_CAPABILITY_STATEMENT_GENERATED`, `SERVER_OUTGOING_RESPONSE`, `SERVER_OUTGOING_WRITER_CREATED` | nothing registered at the hooks |
| 12 | normal completion: access line (server.log.001) | `SERVER_PROCESSING_COMPLETED_NORMALLY` | yes |
| E1 | outgoing-exception pre-processing; then the default conversion (server.error.003) | `SERVER_PRE_PROCESS_OUTGOING_EXCEPTION` | default only |
| E2 | exception handling: access error line (server.log.004) | `SERVER_HANDLE_EXCEPTION` | yes |
| E3 | `_summary`/`_elements` dropped; OperationOutcome written, never gzip | `SERVER_OUTGOING_FAILURE_OPERATIONOUTCOME` | yes |
| 13 | completion | `SERVER_PROCESSING_COMPLETED` | nothing registered |

Request ids (stage 1) come from the operating system's random source
(`getrandom`, ADR 0008); should it fail, a clock-and-counter id of the
same 16-character form is generated instead, so a request is never
refused for it (server.header.003). ADR 0008 does not cover this fallback;
it is a design choice of this change.

The stages are a fixed sequence of function calls over a request context,
not a dynamic hook registry: a stage with nothing registered costs a
branch. Later changes add their interceptor at the stage HAPI runs it, in
`InterceptorOrders` order within a stage. `INTERCEPTOR_REGISTERED` has no
counterpart (`DEV-0042`): there is no run-time registration.

A stage stops processing by returning a written response (CORS preflight
and rejection), exactly where HAPI's hook returning `false` stops it, so
nothing after it runs (server.pipeline.002).

## 5. Start-up

`main` runs, in order (server.start.020):

1. `frevo-config`'s load and bind, unchanged; any failure exits through its
   renderer (server.start.001). A failure in its `Environment` stage
   (configuration data) exits here. A failure in its `Refresh` stage is
   held and reported in the phase of the context refresh where HAPI raises
   it (server.start.020): component scan (`AppProperties`, Elasticsearch,
   the strict reads naming a scanned class, then the strict read of
   `custom-bean-packages` in either of its two forms; after step 2b),
   import candidates (beside F-17 and the `cloud-platform` read, after the
   whole component scan), `onRefresh` (`scheduling_disabled`, beside the
   `server.*` binding of step 3) or singleton creation (the Cr, Cql and
   CDS Hooks property beans; after step 3 and before step 4). The phase of
   each failure is recorded (config.error.008's `WARN` exceptions), and
   the order across phases by cases `server.start.020-j` to `-p`,
   `server.start.008-f`, `.025-g`, `.025-h` (server.start.020). Today `start()`
   returns every `Refresh`-stage failure before steps 2 to 7 run
   (`crates/frevo-server/src/start/mod.rs:394-397`); task 31 changes that.
2. `spring.main.*` bound to an `ApplicationProperties` descriptor through
   `frevo-config`'s `bind::<T>` (design.md section 10 of
   `add-config-application-yaml`), in the environment-preparation stage, so
   a failure carries no process id and no `WARN`/`INFO` line
   (server.start.007); then `spring.main.sources` (server.start.024, context
   preparation), here called step 2b.
3. `server.*` bound to a `ServerProperties` descriptor tree in the
   context-refresh stage (server.start.002, .004, .006): type conversion
   only. `server.port` binds any Java `Integer`; its range is not checked
   here (an out-of-range port is step 7's failure, server.start.020). With
   `web-application-type: reactive`, an unconvertible `server.port` still
   renders F-17 here, with the recorded reactive `WARN` line (logger field
   `onfigReactiveWebServerApplicationContext`, Actuator's
   `ManagementContextAutoConfiguration$DifferentManagementContextConfiguration`
   condition; case `server.start.008-e`); every other check from here on is
   replaced by the recorded reactive failure, which HAPI raises in
   `ReactiveWebServerApplicationContext.onRefresh` before any bean is
   created (server.start.008, .020). The descriptor
   tables are written by hand from `ServerProperties.java` at `7d7b3ac1`
   (types, defaults, enum constants). They are unit-tested against the
   record's `ServerProperties` dump: the top-level `server_properties`
   member of `harness/config-roundtrip/hapi-8.12.0-results.json` (recorded
   by `harness/config-roundtrip/src/main/java/dev/frevo/harness/config/ServerDump.java`,
   commit 54882bd), which holds the value of every `server.*` property of
   HAPI's `ServerProperties` as bound with no configuration of its own
   (`server.address` `null`, `compression.min-response-size` `2048B`, …).
4. The context path rule (server.start.005).
5. The wiring checks HAPI's bean creation would hit, each a function of the
   effective configuration and gates that renders a recorded failure
   (server.start.016, .015, .018, .019, .012, .013); the cycle text's
   `<V>` table comes from the record.
6. Frevo's own refusals: unsupported version (`DEV-0041`), unimplemented
   transport settings (`DEV-0044`). Then `spring.lifecycle.*` binding
   (server.listen.009), which HAPI binds after `restfulServer`, so after
   every wiring failure (record `server.start.020-k`).
7. Start the connector: a port above `65535` renders server.start.003's
   `webServerStartStop` failure, then the listener is bound and a bind
   error renders server.listen.005; both come after every wiring failure
   and refusal, as HAPI raises them in `finishRefresh` (server.start.020).

With `spring.main.web-application-type: none`, HAPI 8.12.0 never starts
(oracle finding O-4): after step 2 and `spring.main.sources`, `main`
renders the recorded `AnnotationConfigApplicationContext` failure instead
of steps 3 to 7 (server.start.008, .025): the `VersionedUrlFallbackConfig`
failure when a version gate is on, the `entityManagerFactory` failure
when none is. It is one more failure template, selected by a function of
the effective configuration and gates, rendered in the same stage as the
wiring checks; it never binds a socket. `reactive` is placed at step 3
above. With `none` no `server.*` binding failure is rendered: an unconvertible
`server.port` gives the same `VersionedUrlFallbackConfig` lines (case
`server.start.025-f`), so the `none` path skips steps 3 to 7 entirely.
A negative `server.port` binds and opens no listener (server.start.003);
only a value above `65535` fails, with the `webServerStartStop` chain, at
step 7.

The failure texts are data: one template per failure group with the slots
the record shows varying (the class name, the version suffix, the port).
They are rendered by `frevo-config`'s `failure` module (`launch`,
`Failure`, `Stage`, `LogEvent`), so the line layout, application-name field
and masking are those of config.error.*. A new `Stage` value is added if
the record shows a stage that module does not model; that is a
`frevo-config` change made under this change id with its own unit tests.

Graceful shutdown (server.listen.009) uses `hyper`'s graceful shutdown with
`spring.lifecycle.timeout-per-shutdown-phase`; the exit status `143` is
returned explicitly after `SIGTERM` (`130` after `SIGINT`). An empty
timeout value keeps `LifecycleProperties`' `30s` default; the comment in
`crates/frevo-server/src/start/mod.rs` that attributes this default to
`DefaultLifecycleProcessor` is wrong and is corrected by the implementer
(register-entries.md section 5).

The `none` path never binds a socket and never reaches the listener: with
`web-application-type: none` HAPI 8.12.0 cannot start (oracle finding
O-4), so no "runs with no listener" branch exists in `main` for it; "no
listener" applies only to a negative `server.port`.

Values the configuration layer accepts and the starter's source suggested
its bean methods would reject are server.start.026's. The record settles
them: a blank `server_address` and `custom_interceptor_classes: [~]` fail
in `restfulServer` and are rendered as one more wiring check of step 5;
`logger: ~` is an `AppProperties` binding failure of the component scan
(step 1); `spring.main.sources: [""]` fails in context preparation (step
2b); a YAML `~` for the `Boolean`s, the encoding and an `allowed_methods`
element is the empty string, and HAPI starts.

### Cloud-platform documents (`frevo-config`, task 29)

Item (3) of `DEV-0031` is retired (owner decision of 2026-12-18), so
`frevo-config` activates `on-cloud-platform` documents for a real platform
as Spring Boot 3.5.14 does (config.profile.014, .028-.032). Nothing new is
detected: `frevo-config` already decides the platform for the `none`
document (config.profile.019), following
`ConfigDataActivationContext.deduceCloudPlatform`: first a
`spring.main.cloud-platform` value equal, ignoring case, to a constant's
name, bound from the initial sources and the plain documents loaded so far;
otherwise `CloudPlatform.getActive` over the sources present before any file
is read, in declaration order. The change is in the matching rule of a
document's `Activate`: a real platform now matches when it is the decided
platform, as `ConfigDataProperties.Activate.isActive` does, instead of never.

The order is Spring's `ConfigDataEnvironment.processAndApply`, which
`frevo-config` already follows: `processInitial` (no activation context, so
every document with a `spring.config.activate.*` key is inactive and its
imports wait), then the platform is decided once, then
`processWithoutProfiles` (activated documents, platform known), then the
profiles, then `processWithProfiles` (profile-specific files). The platform
is never revised, so `spring.main.cloud-platform` in a profile-specific file
does not change which documents apply (config.profile.031), while the
forwarded-header valve, evaluated by task 15's entry point over the full
environment after config data, does see it. The two evaluations are two
calls of one port with different environments, exactly as HAPI makes two
calls of `CloudPlatform` (`ConfigDataActivationContext` and
`TomcatWebServerFactoryCustomizer`).

Existing artefacts that encoded the deviation change with it: the
`config-roundtrip` cases `config.profile.014` to `-d` drop `deviation:
DEV-0031` (regenerated by `make_cases.py`, oracle-builder) and are graded by
equality against their records, which already show `7`; the unit test
`the_deviation_cases_follow_their_entries` in
`crates/frevo-config/src/binder/tests.rs`, which asserts `20` for
`config.profile.014`, is rewritten to assert HAPI's `7` (the spec changed,
not the oracle; this follows the scenario, it does not relax it).

Performance: the platform is decided once per start-up, as it is today;
matching a document adds one comparison. The budget is the existing
config.perf.001 (`config-load-packaged` in `bench/micro/workloads.yaml`,
median ≤ 5 ms) and config.perf.003 (no regression over 10%); no new
workload.

## 6. Routing and parameters

The tokenizer and the selection order are ported line by line from
`populateRequestDetailsFromRequestPath` and `determineResourceMethod`
(server.route.*). Handler selection consults the wiring registry
(section 8): a resource type is "known" when a binding exists for it; the
type list in HAPI-0302 lists resource *providers* only, which is why it is
`[]` while `OperationDefinition` has a binding (server.route.008, .010).

Parameters (server.params.*) are held in order of first arrival together
with each name's Java `String.hashCode`; iteration in Java 21 `HashMap`
order is a sort by bucket index for the final table size, with a tie-break
inside a bucket that depends on how HAPI built the map (server.params.004):

| Construction path | Table size | Order inside a bucket |
|---|---|---|
| HAPI's parser, `GET`/`POST` with a non-blank query (`UrlUtil.parseQueryString(s)`: `computeIfAbsent`, then `toQueryStringMap`'s `put` copy) | grown by insertion from 16 | reverse first arrival |
| sanitised rebuild (`Collectors.toMap`, server.params.009) | grown by insertion from 16 | iteration order of the map rebuilt |
| container's map (`new HashMap<>(getParameterMap())`, server.params.005) | `tableSizeFor(ceil(n / 0.75))` at once (Java 21 `putMapEntries`) | first arrival |

Treeified buckets (eight or more colliding names, or the resize that
replaces treeification below 64 slots) are out of reach of any realistic
request and are not graded; the rest is unit-tested against the probe's
JVM-generated table up to 64 names, whose `GET`/`POST` column must be built
HAPI's way (`computeIfAbsent` then the `put` copy), not by plain `put`.
Which parser builds the map follows `handleRequest` exactly: HAPI's
(`UrlUtil`) only for a `GET` or `POST` with a non-blank query (plus the
body of such a `POST` whose `Content-Type` starts with
`application/x-www-form-urlencoded`, decoded by `StringUtil.toUtf8String`,
which drops a leading UTF-8 byte-order mark; one leading `?` of the query
and of the body is dropped; no size or count limit); else the query alone
when `Content-Encoding` is set; else a copy of the container's map, whose
observable behaviour is ported from the record (server.params.001,
.005-.007): Tomcat's decoding of the query, a form body parsed for `POST`
only. Only `PUT` is recorded (`server.params.005-b`: its form body adds
nothing); `PATCH` and `DELETE` are owed (`005-j`, `-k`). The cause is
unexplained, as the sources predict that Spring Boot's
`OrderedFormContentFilter` adds such bodies. The likely cause, UNVERIFIED,
is that the starter's `FhirTesterConfig` (active when any
`hapi.fhir.tester*` key is set) imports `FhirTesterMvcConfig` with
`@EnableWebMvc`, so `WebMvcAutoConfiguration` and its form filter back off.
Case `005-l` repeats `005-b` without the tester keys and shows that the
behaviour depends on them (below). There is also no
multipart parsing (the servlet registration sets no multipart
configuration). Tomcat's 2 MB / 10000-parameter defaults apply
(`DEV-0047`), as recorded (`005-f`, `-f-at`, `-g`, `-g-at`: the excess is
dropped silently, no error).

**Correction (oracle finding O-9, record `server.params.005-l`).** The
paragraph above describes the packaged configuration. With gate `tester`
off, HAPI adds a `PUT`, `PATCH` or `DELETE` form body to the container's
map after the query's parameters, as Spring's form filter would; so the
container-map path parses a form body for `POST` always and for `PUT`,
`PATCH` and `DELETE` exactly when gate `tester` is off (server.params.005).
The mechanism (`@EnableWebMvc` in `FhirTesterMvcConfig`) stays
UNVERIFIED, though record `server.params.005-m`'s stack names
`FormContentFilter`; the gate is the rule because the record shows the
dependency on it. With it off, the body is decoded by that filter
(records `005-m` to `-p`, server.params.005), and Spring's error document
carries an ISO-8601 timestamp (record `005-l`, `GET /nope`).
The id and version tokens are decoded a second time,
as HAPI does (server.route.017).

## 7. Negotiation and response writing

`negotiate.rs` returns `(encoding, legacy: bool, pretty: bool, gzip: bool)`
from the request context with no allocation (server.perf.004): the
`EncodingEnum` table is a `match` on the trimmed media type.

Under `DEV-0039` (proposed) an encoding other than JSON is answered as JSON
with the non-legacy JSON content type; the negotiated encoding is still
computed, because `${responseEncodingNoDefault}` prints it (server.log.002).

A CapabilityStatement response also carries
`Content-Location: <this request's base>/CapabilityStatement/<id>`
(`isAddContentLocationHeader()` defaults to `true` for the conformance
binding); the base is computed per request, not cached (server.header.006).
Internal errors write the exception's message as diagnostics, or none when
it has none (server.error.003, .007). A Rust panic in a handler stands for
a Java exception that is not a HAPI error: it becomes an internal error
whose message is the panic payload when that is a string (`&str` or
`String`) and none otherwise. This is a design choice with no HAPI
counterpart (Java has no panics); it is what makes server.error.007
testable in-process. A parser error is the exception to the internal-error
rule: it is a `400` (server.error.008).

`HEAD` with `Accept-Encoding: gzip` sends `Content-Encoding: gzip` and no
body (record `server.negotiate.014-h-p`). Only `2xx` answers are
compressed; HAPI decides per call site for answers that are neither a
success nor an error, which no handler of this change writes.

A request for `Binary` reads `Accept` and `Content-Type` through the strict
table (server.negotiate.018); a failure while the parameter map is built
is negotiated with an empty map (server.negotiate.017).

Bodies are produced by `frevo-model`'s JSON encoder in compact form. The
pretty form is a byte-level re-indentation of compact JSON into HAPI's
Jackson layout (server.negotiate.012), string-aware and allocation-light; it
is unit-tested against HAPI-encoded fixtures from the probe. gzip uses
`flate2` (section 12) at its default level; byte equality of the compressed
stream with Java's `GZIPOutputStream` is not required (the oracle compares
after decompression, server.negotiate.014).

## 8. The CapabilityStatement

**Wiring registry.** A start-up list of bindings (resource type, interaction
kind, operation name, conditional flags) that each change appends to; this
change registers only the conformance provider's `OperationDefinition`
read. The registry is the single source for routing (section 6) and for
the CapabilityStatement, so the statement cannot claim what is not served.

**Generation** ports `ServerCapabilityStatementProvider.getServerConformance`
and `JpaCapabilityStatementProvider.postProcess`/`postProcessRestResource`
(server.metadata.003-.014). The R4 inputs come from generated tables:

- search parameters: `frevo-model`'s generated search-parameter table, which
  gains a `description` column (generator change in `frevo-codegen`,
  regenerated, constitution section 4);
- supported profiles: a new generated table of the R4 core package's
  resource-kind StructureDefinitions whose base is not `DomainResource` or
  `Resource`, keyed by type (same generator, same rule as HAPI's
  `getSupportedProfileMultimap`).

The `searchParam` list is exactly the JPA registry's active parameters for
the type; with no search binding wired, HAPI's gap-fill of `_` parameters
from search bindings (where `_filter` and `filter_search_enabled` act) adds
nothing (server.metadata.014). Which parameters the registry holds is taken
from the probe's record in task 2 and encoded as rules over the generated
table; a row HAPI reports that the package does not define, or a
description HAPI writes differently, becomes either a generator rule or a
proposed deviation in the task that finds it. Task 6 found none for
`OperationDefinition`: its 28 descriptions equal the record after
`transformRelativeUrls`. The rule for membership is "the rows that declare
an expression" (so `_text`, `_content`, `_query` are out) and the
insertion order is modelled on `ReadOnlySearchParamCache` reading
`sp/search-parameters.json` (server.metadata.014); both are UNVERIFIED
beyond `OperationDefinition`. Their order is the iteration
order of `new HashMap<>(registryMap)` (`ResourceSearchParams.makeCopy`),
computed with the copy rule of section 6; the registry map itself is
pre-sized (`new HashMap<>(myMap.size())`, `ResourceSearchParams.java:66`),
not grown by insertion from 16, and with nothing filtered out its table
equals the copy's. `supportedProfile` comes from the
validation-support chain; the member is omitted when the list is empty,
which it is for `OperationDefinition` (server.metadata.014, oracle finding
O-2), so in this change the core-profile table contributes no entry to the
statement. This section first assumed that the core package gives other
types a `supportedProfile`; that is UNVERIFIED: the core bundle strategy's
`fetchAllNonBaseStructureDefinitions` returns `null`
(`DefaultProfileValidationSupportBundleStrategy.java:175-177`) and
`ValidationSupportChain` is not in `reference/`. A later change that wires
another type records its `supportedProfile` first; if HAPI lists none from
the core package, the table is not used for it.

`codegen.output.006` forbids the word `unsafe` in generated code; one R4
search-parameter description quotes the code `unsafe-physical-environment`,
so the generator writes that word inside string literals as `\u{75}nsafe`
(the value is unchanged). The spec-reviewer kept the escape and the
scenario as they are (review round 12, point 4): the test, which this
sentence describes, is stricter than the scenario, and that is allowed.

`date` is the constant `2026-10-02T19:32:18Z` (server.metadata.007, oracle
finding O-1): HAPI writes the `Build-Time` of the image's manifest, not the
generation instant, so Frevo writes that constant string and computes no
time for it.

**Cache** (server.metadata.015-.017). One slot holding the statement's
compact bytes, pretty bytes and lazily their gzip forms, plus its expiry.
A request reads the slot under a read lock; an expired slot is served and a
single regeneration is spawned on the runtime (`tokio::spawn`), guarded by
a compare-and-swap of the expiry so that one runs, for the base of the
request that won it, captured when it is spawned. HAPI's check and reset
are not atomic and its one-thread executor may run two regenerations
(server.metadata.015, UNVERIFIED); Frevo's single regeneration is the
observable result of HAPI's in the absence of concurrent stale requests
from different bases. `no-cache` generates on the request's task and
replaces the slot. The cache is the only shared mutable state of the
pipeline (server.pipeline.004).

## 9. Oracles

- **`harness/corpus/server-skeleton.yaml`** (live HAPI, packaged
  configuration). Cases that do not depend on wiring. The corpus format
  gains `root_path: true` (the path is relative to the listener root, for
  server.listen.*), `raw_target` (sent byte-for-byte, for the
  request-target cases), `compare_access_log`, and per-case `normalize`
  rules from this new narrow set: `request_id_generated`, `date_header`,
  `framing_headers`, `powered_by_dev0040`, `spring_error_timestamp`,
  `header_name_case`, `content_location_capability`, `headers_only`,
  and the existing `base_url` (each side's own base replaced in
  `implementation.url` and `Content-Location`; `Content-Location` and
  `Location` are always base-stripped by `normalize.py`). A case that
  grades the base sends a fixed `Host` instead and compares it exactly
  (server.oracle.002).
  `volatile_headers` is not used (server.oracle.001). A live case whose
  answer is a CapabilityStatement or HAPI-0302 compares status and headers
  only and has a twin in the probe corpus, which grades the body; layout
  cases use the wiring-independent path errors.
- **`harness/server-probe/`**: a Java class compiled against the pinned
  image's jars and mounted into `/app/extra-classes/`, a Spring
  `@Component` in a package named by `hapi.fhir.custom-bean-packages`,
  which on `ContextRefreshedEvent` unregisters from `RestfulServer` every
  provider and interceptor not in `wiring.yaml` and unsets the paging
  provider (`paging_provider: none`), so the always-registered `_getpages`
  binding answers HAPI-0416 as Frevo does (server.oracle.002,
  server.route.016). Its
  self-test (server.oracle.003) runs in CI. The probe also prints, once, the
  JVM's `HashMap` order for the name sets of the params unit tests
  (server.params.004), one column per construction path of section 6: the
  `GET`/`POST` column built as `UrlUtil` builds it (`computeIfAbsent`, then
  the `put` copy), the one-by-one `put` column (server.params.009) and the
  `copy` column (the container's map).
- **config-roundtrip**: new cases of tasks.md task 2; the runner gains an
  optional `requests:` list issued after a case starts, whose answers are
  recorded beside the start-up lines; a `hold_port` setting
  (server.listen.005); a `sigterm_during_request` step recording the exit
  status and the in-flight request's answer (server.listen.009); and a
  `running` outcome, the start line seen and the process alive after 15 s
  with no readiness URL (server.start.003-c), so configuration-dependent behaviour
  (CORS settings, logger formats, context path) is graded on HAPI's real
  `Application`.
- **access-log**: the runner captures each side's standard output around
  each request and extracts the access logger's lines (server.oracle.004).

## 10. Performance budget

Measured on the CI runner, access logging enabled, packaged configuration.

| Workload | Where | Budget | Scenario |
|---|---|---|---|
| `metadata`: `GET /metadata`, c=16, 5000 iterations | `bench/workloads.yaml` (new) | p99 ≤ 2 ms, ≥ 10,000 rps | server.perf.001 |
| `unknown-type`: `GET /Foo`, c=16, 5000 iterations | `bench/workloads.yaml` (new) | p99 ≤ 2 ms | server.perf.002 |
| `server-pipeline`: in-process, cached `/metadata` | `bench/micro/workloads.yaml` (new) | median ≤ 5 µs, zero JSON encode/parse | server.perf.003 |
| `server-negotiate`: `_format` + 3 `Accept` values + `_pretty` | `bench/micro/workloads.yaml` (new) | median ≤ 1 µs, no allocation | server.perf.004 |
| cold start to first `/metadata` | `bench/targets.md` | ≤ 1 s | server.perf.005 |
| RSS idle / under `metadata` | `bench/targets.md` | ≤ 64 MiB / ≤ 256 MiB | server.perf.005 |
| regression | all of the above | ≤ 10% against baseline | server.perf.006 |

The budget for `read-by-id` in `bench/targets.md` (p99 ≤ 5 ms) is
`add-store-crud`'s; this change's per-request overhead (server.perf.003) is
its leading indicator. The access line is formatted on the request task in a
buffer reused per thread and copied, under a lock, into the shared buffer
of a dedicated writer thread, so a slow standard output does not stall
request tasks and the line costs no allocation; lines keep
request-completion order. (A first version that sent one `String` per line
over a bounded channel had the same median and a p99 of 4.7-5.2 µs;
implementation-notes.md, task 19 item 9.)

Measurement notes from task 21 (implementation-notes.md): the
`server-pipeline` workload serves the stored **pretty** form under the
packaged configuration (`default_pretty_print` class default `true`), so
its description in `bench/micro/workloads.yaml` ("compact") is corrected on
a `chore/` branch; `server-negotiate` as specified never reads `Accept`
(`_format` decides first), and an `Accept`-only variant is recorded beside
it, ungraded. The first `metadata` run after a start is slow with the
workload's 300 warm-up requests (p99 0.29-1.97 ms over 12 starts) and about
one later run in ten has a p99 of 1.55-1.78 ms, unexplained; `server_http`
therefore takes the median of eleven runs. A single `run.py`-style
measurement right after start can read a p99 just under the 2 ms budget;
these are for the owner of the bench (register-entries.md section 5).

## 11. Pointcut triage (`docs/inventory.md`, known limit 5)

| Pointcut | Answer |
|---|---|
| `SERVER_INCOMING_REQUEST_PRE_PROCESSED` | stage 3; CORS here |
| `SERVER_INCOMING_REQUEST_PRE_HANDLER_SELECTED` | stage 6; OpenAPI and the highlighter later |
| `SERVER_INCOMING_REQUEST_POST_PROCESSED` | stage 9; authorization later (`add-security-hooks`) |
| `SERVER_INCOMING_REQUEST_PRE_HANDLED` | stage 10; consent/authorization later |
| `SERVER_CAPABILITY_STATEMENT_GENERATED` | stage 11; highlighter formats, OpenAPI later |
| `SERVER_OUTGOING_RESPONSE`, `SERVER_OUTGOING_WRITER_CREATED` | stage 11; response-shaping interceptors later |
| `SERVER_OUTGOING_FAILURE_OPERATIONOUTCOME` | stage E3 |
| `SERVER_PRE_PROCESS_OUTGOING_EXCEPTION`, `SERVER_HANDLE_EXCEPTION` | stages E1, E2 |
| `SERVER_PROCESSING_COMPLETED_NORMALLY`, `SERVER_PROCESSING_COMPLETED` | stages 12, 13 |
| `SERVER_PROVIDER_METHOD_BOUND`, `INTERCEPTOR_REGISTERED` | start-up only; reachable from custom Java only (`DEV-0042`); no counterpart |
| `SERVER_OUTGOING_GRAPHQL_RESPONSE` | `add-graphql` |

## 12. Dependencies

Two crates, proposed in [`docs/adr/0008-http-support-crates.md`](/docs/adr/0008-http-support-crates.md):

- `flate2` with the pure-Rust `miniz_oxide` backend (`default-features =
  false, features = ["rust_backend"]`): gzip responses
  (server.negotiate.014). Writing a deflate encoder is not justified.
- `getrandom`: the 16-character request id (server.header.003) and the
  version-4 UUID (server.metadata.005) from the operating system's source.
  A UUID is 16 random bytes with two fields fixed; no `uuid` or `rand`
  crate is needed.

Neither is a runtime service; PostgreSQL remains the only runtime
dependency. `regex` (already in the workspace) compiles the CORS origin
patterns at start-up.

## 13. Generated parts and schema

- `frevo-codegen` gains the `description` column of the search-parameter
  table and the core-profile table (section 8); outputs regenerated, never
  edited.
- No PostgreSQL schema change; Frevo still starts without a database.

## 14. Deviations and debt

Proposed in [`register-entries.md`](register-entries.md): `DEV-0039` (JSON
only), `DEV-0040` (identity strings), `DEV-0041` (non-R4 versions),
`DEV-0042` (no Java class path, `spring.main.sources` included),
`DEV-0043` (`spring.main` settings without effect), `DEV-0044`
(unimplemented transport settings), `DEV-0045` (unwired pieces answer as
HAPI does without them), `DEV-0046` (`q=0`), `DEV-0047` (`server.*` keys
that change HAPI's answers but have no Frevo effect yet); `DEV-0035`
extended; `DEBT-0033` to `DEBT-0038`; `DEBT-0029` and `DEBT-0024`
triggers answered. `DEV-0031` item (3) is retired by the owner's decision of
2026-12-18 (section 5, "Cloud-platform documents"); `DEV-0031` keeps items
(1) and (2), `configtree:` and `.xml` locations, and `DEBT-0027` is
unchanged because it covers only those two.

## 15. Why one change

The reviewer suggested splitting the start-up group (server.start.*,
server.ext.*) into its own change. It stays here: the start-up checks and the
listener share `main` and one ordering (server.start.020 ends with the port
in use, which needs the listener's binding; server.start.005's context path
decides the FHIR base and the server base of server.address.001); the
`config-roundtrip` runner capabilities serve both groups; and the graph node
already carries both. The split is preserved inside the change instead:
tasks.md phase B (start-up) depends on nothing in phase C and can be
implemented, gated and reviewed first.

## 16. What would make us revisit this

- The probe's self-test failing in a way that cannot be fixed by the probe:
  provider-dependent behaviour would then need the live image with a
  tailored `supported_resource_types`, or a known gap.
- `hyper` rejecting request targets Tomcat accepts in a way the corpus
  shows clients use.
- The cached-CapabilityStatement base-URL hazard (`DEBT-0033`) being hit
  behind a real proxy: the trigger in its entry.
