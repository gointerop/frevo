# add-server-skeleton

## Why

Every FHIR interaction Frevo will ever serve passes through one place: HAPI's
`RestfulServer`, as the starter wires it in `StarterJpaConfig.restfulServer`
and mounts it at `/fhir/*` in `Application.hapiServletRegistration`. Before a
single resource can be read (`add-store-crud`), the server has to accept the
starter's listener settings, parse the request path and parameters the way
`RestfulServer` does, choose the response encoding the way
`RestfulServerUtils` does, run the interceptors the starter registers in the
order HAPI runs them, answer every request no provider handles with HAPI's
error, and describe itself with the CapabilityStatement HAPI's
`JpaCapabilityStatementProvider` generates for what is actually wired. Each
later change then adds providers and interceptors to this pipeline instead of
re-deciding any of it.

The node also carries debts. `add-config-application-yaml` loads `server.*`
and `spring.main.*` but binds neither (config.unknown.004), and it leaves five
start-up failures of HAPI's real `Application` to this change (F-1, F-3, F-17,
F-18, F-20; that change's design.md section 7, owner rule of 2026-11-23,
`tasks/blockers.md` entry of 2026-12-16), plus `spring.main.*` binding
failures (`tasks/blockers.md`, owner item 5 of 2026-12-16). The bootstrap
binary's `FREVO_PORT`, `/healthz` and hand-written CapabilityStatement are
not HAPI behaviour and are replaced.

## What changes

`crates/frevo-server` (the `frevo` binary) gains:

1. **Start-up** (server.start.*). `frevo` runs `frevo-config`'s pipeline
   unchanged (every config.error.* output stays as it is), then binds
   `server.*` (Spring Boot 3.5.14's `ServerProperties`) and `spring.main.*`
   (`ApplicationProperties`) with `frevo-config`'s binder and HAPI's failure
   output, then reproduces, in HAPI's order, the wiring failures of HAPI's
   real `Application` that this node owes: `server.port` conversion (F-17),
   no `FhirContext` without a version gate (F-18), the bean cycle without
   `spring.main.allow-circular-references: true` (F-20), an empty
   `logger.name` and blank logger formats (F-3), and any
   `custom_interceptor_classes` or `custom_provider_classes` entry (F-1),
   each verbatim as the `config-roundtrip` record holds it.
2. **The listener** (server.listen.*). `server.port`, `server.address`,
   `server.servlet.context-path`, `server.tomcat.relaxed-query-chars` and
   `relaxed-path-chars`, `server.shutdown`; the FHIR base at
   `<context-path>/fhir`; the port-in-use failure; graceful shutdown; the
   404 HAPI's Spring Boot gives a path no component serves.
3. **Routing** (server.route.*, server.params.*). `RestfulServer`'s path
   tokenizer (resource type, id, `_history`, version, operation, compartment,
   secondary operation, sanitisation), its query-string parser and parameter
   map (including Java `HashMap` iteration order, which HAPI's messages and
   access log expose), method dispatch, the `/metadata` method rules,
   `_elements` validation, and HAPI's errors for every request no wired
   provider handles.
4. **Content negotiation** (server.negotiate.*). `_format`, `Accept` with q
   values, the request `Content-Type` fallback, legacy and current FHIR
   media types, `hapi.fhir.default_encoding`, `_pretty`, `pretty=true` in
   `Accept`, `hapi.fhir.default_pretty_print`, HAPI's exact pretty-printed
   JSON layout, the `Content-Type` and charset, and `Accept-Encoding: gzip`.
5. **The interceptor pipeline** (server.error.*, server.header.*,
   server.cors.*, server.log.*). HAPI's request stages in HAPI's order, with
   the starter's interceptors that have an effect in this change: the
   default exception handler (OperationOutcome errors), `X-Powered-By` and
   `X-Request-ID`, `CorsInterceptor` from `hapi.fhir.cors.*` through Spring
   Framework 6.2.19's `DefaultCorsProcessor`, and `LoggingInterceptor` from
   `hapi.fhir.logger.*`.
6. **The CapabilityStatement** (server.metadata.003 onward). Generated from
   the wiring, as `JpaCapabilityStatementProvider` generates it: id, name,
   text, publisher, date, fhirVersion, implementation (with the server base
   from `hapi.fhir.server_address`, `use_apache_address_strategy` and
   `use_apache_address_strategy_https`, server.address.*), kind, software,
   format, patchFormat, `rest[0]` with the one resource binding HAPI's
   conformance provider always contributes (`OperationDefinition` read), its
   60-second cache and `Cache-Control: no-cache`, `HEAD` and `OPTIONS`.
7. **Performance budget** (server.perf.*) for the serve path every later read
   inherits, and **the oracles** (server.oracle.*).

`crates/frevo-config` gains:

8. **Cloud-platform documents** (config delta,
   [`specs/config/spec.md`](specs/config/spec.md)). By the owner decision of
   2026-12-18, item (3) of `DEV-0031` is retired:
   `spring.config.activate.on-cloud-platform` documents for a real platform
   (`cloud_foundry`, `heroku`, `sap`, `nomad`, `kubernetes`,
   `azure_app_service`) activate as HAPI activates them, when Spring Boot
   3.5.14's `CloudPlatform` detection finds the platform or
   `spring.main.cloud-platform` enforces it. The detection is the one
   `frevo-config` already runs for `on-cloud-platform: none`
   (config.profile.019), the same port task 15 exposes to the
   forwarded-header valve; nothing is detected twice. MODIFIED:
   config.source.020, config.profile.014, config.profile.019; new:
   config.profile.028 to .032 (detection per platform, declaration-order
   precedence, enforcement, when the platform is decided relative to file
   loading, and the interaction with the `none` document).

Scenario count: **166** across 15 areas (including the two existing
server.metadata scenarios, of which .002 is MODIFIED to state HAPI's behaviour) (see
[`specs/server/spec.md`](specs/server/spec.md)); the two existing
`server.metadata.001` keeps its text (it gains an oracle clause) and
`server.metadata.002` is MODIFIED to state HAPI's behaviour (the one
`OperationDefinition` entry); both keep their IDs. The `config` delta
restates two requirements whole (sources and locations; profiles), changes
three scenarios and adds five (item 8).

## Upstream module and pinned SHA for each piece

| Piece | Upstream repo | Upstream path | Pinned SHA | Relationship |
|---|---|---|---|---|
| Servlet mount, server wiring, interceptor registration order, custom classes, logging and CORS beans, conformance provider choice | `hapifhir/hapi-fhir-jpaserver-starter` | `src/main/java/ca/uhn/fhir/jpa/starter/Application.java`, `common/StarterJpaConfig.java` (`corsInterceptor`, `loggingInterceptor`, `restfulServer`, `registerCustomInterceptors`, `registerCustomProviders`, `calculateConformanceProvider`), `annotations/OnCorsPresent.java`, `AppProperties.java` (`Cors`, `Logger`) | `377e6eba316920082e6a90551b488e4599a71eb8` | **derived** — provenance header required |
| Request handling, path parsing, dispatch, routing errors, response headers | `hapifhir/hapi-fhir` | `hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/RestfulServer.java`, `RestfulServerUtils.java`, `ServletRequestTracing.java`, `servlet/ServletRestfulResponse.java`, `method/ConformanceMethodBinding.java` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | **derived** |
| Encodings and media types | same | `hapi-fhir-base/src/main/java/ca/uhn/fhir/rest/api/EncodingEnum.java`, `Constants.java`, `CacheControlDirective.java`; `hapi-fhir-base/.../util/UrlUtil.java`, `UrlPathTokenizer.java`; `hapi-fhir-base/.../parser/json/jackson/JacksonWriter.java` (pretty layout) | same | **derived** |
| Messages | same | `hapi-fhir-base/src/main/resources/ca/uhn/fhir/i18n/hapi-messages.properties` (`RestfulServer.unknownMethod`, `.rootRequest`) | same | **derived** (strings) |
| Interceptors | same | `hapi-fhir-server/.../interceptor/ExceptionHandlingInterceptor.java`, `CorsInterceptor.java`, `LoggingInterceptor.java`, `InterceptorOrders.java`; `hapi-fhir-base/.../interceptor/api/Pointcut.java` | same | **derived** |
| CapabilityStatement | same | `hapi-fhir-server/.../provider/ServerCapabilityStatementProvider.java`, `RestfulServerConfiguration.java`; `hapi-fhir-jpaserver-base/.../jpa/provider/JpaCapabilityStatementProvider.java` | same | **derived** |
| Server base strategies | same | `hapi-fhir-server/.../IncomingRequestAddressStrategy.java`, `ApacheProxyAddressStrategy.java`, `HardcodedServerAddressStrategy.java` | same | **derived** |
| CORS processing and forwarded headers | `spring-projects/spring-framework` | `spring-web/src/main/java/org/springframework/web/cors/CorsConfiguration.java`, `DefaultCorsProcessor.java`, `CorsUtils.java`; `spring-web/.../web/util/ForwardedHeaderUtils.java` | `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` (`v6.2.19`, already pinned) | **derived** |
| `server.*` and `spring.main.*` binding targets, context-path rule, shutdown | `spring-projects/spring-boot` | `spring-boot-autoconfigure/.../autoconfigure/web/ServerProperties.java`; `spring-boot/.../boot/ApplicationProperties.java`, `SpringApplication.java` (`bindToSpringApplication`), `web/servlet/server/AbstractServletWebServerFactory.java` (`checkContextPath`), `web/server/Shutdown.java` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` (`v3.5.14`, already pinned) | **derived** (descriptor tables) |
| Cloud-platform detection and `on-cloud-platform` activation (item 8) | `spring-projects/spring-boot` | `spring-boot/src/main/java/org/springframework/boot/cloud/CloudPlatform.java`; `.../boot/context/config/ConfigDataActivationContext.java` (`deduceCloudPlatform`), `ConfigDataProperties.java` (`Activate.isActive`), `ConfigDataEnvironment.java` (`processAndApply`: `processInitial`, `createActivationContext`, `processWithoutProfiles`, `withProfiles`, `getIncludedProfiles`), `ConfigDataEnvironmentContributors.java` (`getBinder`, `InactiveSourceChecker`) | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` (`v3.5.14`, already pinned) | **derived** — already ported in `crates/frevo-config/src/config_data/profiles.rs`, whose header names them |
| Embedded Tomcat behaviour (invalid request-target characters, TRACE, unknown methods, paths outside the context) | Apache Tomcat as shipped in the pinned image | not under `reference/` | — | **measured only**: the `differential` record of the pinned image is the standard (proposal "Prerequisites", item 3) |

`reference/clone.sh --sparse` was extended locally to materialise
`hapi-fhir-server/src/{main,test}`, `hapi-fhir-base/.../{rest,context,util,parser}`,
`hapi-fhir-structures-r4/src/test/.../rest/server`,
`hapi-fhir-jpaserver-base/.../jpa/provider`, `spring-web/.../web/{cors,util}`
and Spring Boot's `boot` and `autoconfigure/web` packages; every path is at
the pinned commit (`clone.sh` verified each SHA). No pin changes.

## Oracles

| Scenario group | Oracle | Case selector |
|---|---|---|
| server.start.* | **`config-roundtrip`**, `application` runner (the pinned image's own `Application`, config.oracle.001): the config-related lines of standard output, compared as config.oracle.003 compares them | cases `covers: server.start.<nnn>`; the existing cases of F-1, F-3, F-17, F-18, F-20 plus the cases this change owes (tasks.md task 2) |
| server.listen.*, server.route.*, server.params.*, server.negotiate.*, server.error.*, server.header.*, server.cors.* — where the outcome does not depend on which providers are registered | **`differential`** against live HAPI 8.12.0 (`harness/docker-compose.yml`), new corpus `harness/corpus/server-skeleton.yaml` | every case tagged `scenarios: [server.…]` |
| the same groups where the outcome depends on the registered providers, and the bodies of live cases marked `headers_only` (CapabilityStatement and HAPI-0302 answers) (unknown resource types, unknown methods, the `OperationDefinition` binding), server.metadata.003 onward and server.address.* (observable only through the CapabilityStatement) | **`server-probe`** — new, `harness/server-probe/` (design.md section 9): the pinned image's own `Application`, with one extra bean, loaded through `hapi.fhir.custom-bean-packages` from `/app/extra-classes/`, that removes from `RestfulServer` every provider and interceptor Frevo has not wired; requests compared as the `differential` compares them | corpus `harness/corpus/server-probe.yaml`, cases tagged `scenarios: [server.…]`; the probe's wiring list is `harness/server-probe/wiring.yaml` |
| server.log.* | **`access-log`** — new, part of the differential runner: the access-log line each server writes to standard output for a request, timestamps, process ids and thread names masked | cases of either corpus with `compare_access_log: true` |
| server.metadata.* member values HAPI's JUnit pins | HAPI's own tests, mined: `ServerMimetypeR4Test` (`testConformanceMetadataUsesNewMimetypes`, `testResponseContentTypesJson`, `testResponseContentTypesXml`, `testSearchWithFormat*`), `CapabilityStatementCacheR4Test`, `RestfulServerUtilsTest`, `CorsInterceptorTest` (`hapi-fhir-server/src/test`) | named tests, as cross-checks; the probe and differential records win where they disagree |
| server.perf.* | `bench/workloads.yaml` new workload `metadata`; `bench/micro/workloads.yaml` new workloads `server-pipeline`, `server-negotiate`, `server-pretty` | — |
| server.oracle.* | the harness's own self-test | — |
| config.source.020, config.profile.014, .019, .028-.032 (the `config` delta) | **`config-roundtrip`**, probe runner (config.oracle.001), effective configuration compared by equality | cases `covers: config.profile.<nnn>`; `config.profile.014`, `-b`, `-c`, `-d` and `config.profile.019` to `-u` are recorded (HAPI reports `default-page-size` = `7` for every 014 case); the cases task 29 owes are recordable |
| config.oracle.001 (the `config` delta, restated for oracle finding O-5) | the `config-roundtrip` record itself: its `runner_disagreements` member is exactly `["server.start.008-c"]` | the record file |

No vendored HL7 suite covers this surface (Inferno's kits need resources);
the gates are the differential ones. There is no HL7 suite pass rate to meet.

## Prerequisites this change does not create

1. **`server-probe` is a new oracle** on the already-pinned image; it needs no
   new pin. It lives in `harness/` (oracle-builder). It relies on
   `hapi.fhir.custom-bean-packages` scanning `/app/extra-classes/`, which
   config.gate.026 and config.source.017 establish HAPI does.
2. **The `differential` harness's policy on CapabilityStatement cases**
   (`harness/README.md`, "There is deliberately no CapabilityStatement
   case") changes: the live-HAPI corpus still compares no whole
   CapabilityStatement, but `server-probe` does, because the probe's wiring
   equals Frevo's by construction. The README edit is oracle-builder work
   (task 1).
3. **Tomcat is not in `reference/`.** Four behaviours belong to the embedded
   Tomcat of the image rather than to HAPI or Spring (invalid characters in
   the request target, `TRACE`, unknown methods, requests outside the
   servlet context). They are specified from the differential's record; no
   Tomcat source is ported. Pinning Tomcat's source is not proposed.
4. **The image's `spring-web` version** is assumed to be 6.2.19 like the
   other Spring Framework jars (add-config-application-yaml, Risk 1); task 1
   asserts it.
5. **Runner capabilities** that task 1 adds to `config-roundtrip`: a
   `requests:` list issued after start; holding a port before start
   (server.listen.005); sending `SIGTERM` with a request in flight and
   recording the exit status and that request's answer (server.listen.009);
   and a `running` outcome for a process that logs its start line and is
   still alive after 15 s with no readiness URL (server.start.003-c).
   Without them those cases are not recordable.
6. **ADR 0008** (two crates: `flate2` with its pure-Rust backend for gzip, and
   `getrandom` for request ids and CapabilityStatement ids) is proposed in
   [`docs/adr/0008-http-support-crates.md`](/docs/adr/0008-http-support-crates.md) for
   the owner.

## Out of scope

| Out of scope | Why | Covered by |
|---|---|---|
| Every resource and system provider: read, vread, create, update, patch, delete, history, search, transaction, batch, `$meta`, `$reindex`, `$diff`, `$expunge`, `$trigger-subscription`, terminology uploads, bulk data, GraphQL, IPS, MDM, binary access, and their CapabilityStatement entries | they are the store, search, jobs and feature changes; until each lands, Frevo answers its requests with HAPI's routing error for an unwired provider (server.route.008-.011), and the CapabilityStatement omits it (server.metadata.003) | `add-store-crud`, `add-store-history`, `add-store-transactions`, `add-store-patch`, `add-search-core`, `add-maintenance-jobs`, `add-subscriptions-resthook`, `add-terminology-store`, `add-bulk-export`, `add-bulk-import`, `add-graphql`, `add-ips`, `add-mdm`, `add-store-binary-and-offload` |
| `hapi.fhir.supported_resource_types` and `etag_support_enabled` | both act only on resource providers (`DaoRegistry.setSupportedResourceTypes`; ETags on read/vread/create/update), of which this change has none; `add-config-application-yaml`'s `keys.md` assigned them here | **`add-store-crud`** (proposed reassignment, register-entries.md section 4) |
| `hapi.fhir.fhirpath_interceptor_enabled` (`FhirPathFilterInterceptor`, `_fhirpath`) | a response interceptor whose use is on resource responses; on `/metadata` alone it is not worth a slice of its own here | proposed new node **`add-fhirpath-filter-interceptor`** (phase 2, after `add-store-crud`) |
| `_summary`, `_elements` (other than the `:` check of server.params.008), `_elements:exclude`, `_narrative`, `_count=0` on responses, and HAPI-0304 | they shape resource responses; HAPI applies them to the CapabilityStatement too, so until then Frevo's `/metadata` ignores them | `add-store-crud` |
| XML, RDF/Turtle and NDJSON response bodies, and the `ResponseHighlighterInterceptor` HTML page (`_format=html/*`, browsers) | needs an XML and a Turtle writer in `frevo-model` and an HTML renderer; until then Frevo answers such requests in JSON (`DEV-0039`, approved) | proposed new node **`add-xml-codec-r4`** (XML; phase 2, before `add-store-crud`); `add-tester-ui` (the highlighter, proposed); RDF has no node yet (`DEV-0039`) |
| Narrative on error OperationOutcomes when `hapi.fhir.narrative_enabled` is true | narrative generation | `add-narrative` |
| `OpenApiInterceptor` (`openapi_enabled`, `/fhir/api-docs`, `/fhir/swagger-ui/`, the browser redirect of `GET /fhir/`) | its own node | `add-openapi` |
| The web tester UI at `/`, `/content/**`, `/web/**`, and Spring MVC's handling of non-`GET` requests outside `/fhir` | the tester owns the MVC surface | `add-tester-ui` |
| `/actuator/**`, `management.*`, `logging.*`, start-up and runtime log lines other than the access log, Prometheus | observability | `add-observability` |
| MCP at `/mcp/messages`, CDS Hooks at `/cds-services` | own nodes | `add-mcp`, `add-cds-hooks` |
| `server.*` settings this change does not honour: `ssl.*`, `http2.*`, `compression.*`, `forward-headers-strategy: framework`, `max-http-request-header-size` (fail loudly, `DEV-0044`); `error.*`, `servlet.encoding.*`, `tomcat.uri-encoding`, `tomcat.max-http-form-post-size`, `tomcat.max-parameter-count` (no effect, `DEV-0047`); `servlet.session.*`, the remaining `tomcat.*` tuning (threads, accept count, timeouts, access log, `mbeanregistry`, `resource`), `jetty.*`, `netty.*`, `undertow.*`, `reactive.*` (no observable effect) | all bound and type-checked here (server.start.006); honoured here instead: `port`, `address`, `servlet.context-path`, `shutdown`, `server-header`, `forward-headers-strategy` `native`/`none`, `tomcat.relaxed-*-chars`, `tomcat.redirect-context-root`, `tomcat.use-relative-redirects`, `tomcat.remoteip.*` | proposed new node **`add-server-transport-options`** (phase 9) |
| Answering `_getpages` from stored searches | HAPI's starter sets a database paging provider; until search exists Frevo has none and answers as HAPI does with none, `HAPI-0416: This server does not support paging` (server.route.016, graded by the probe with its paging provider unset; the live difference is `DEV-0045`) | `add-search-core` |
| `FhirPathFilterInterceptor`'s `HAPI-0327`, `FhirPathR4`'s `HAPI-2409`/`HAPI-0255` wrapping, and the HTTP answer for an escaped engine `Error` (forward references in `tasks/blockers.md` of 2026-11-20 and 2026-11-21 naming this change) | they arise only inside the filter interceptor, which moves with `fhirpath_interceptor_enabled`; server.error.003 and .007 already fix the answer for any escaped exception (`500`, diagnostics the exception's message, none when it has no message) | `add-fhirpath-filter-interceptor` |
| Actuator's read of `spring.main.cloud-platform` (F-23) | the property also selects the cloud platform that activates the forwarded-header valve; that effect is in scope here (server.address.007), including the start-up failure an unresolvable `${nope}` value causes in the valve's check, not only in Actuator's read; the Actuator failure itself is not | `add-observability` (owner item 3 of 2026-12-16, still open) |
| Partitioning's tenant path segment (`request_tenant_partitioning_mode`) | changes the path tokenizer per tenant | `add-partitioning` |
| Request bodies of resource interactions: their `Content-Encoding` decompression, the `Prefer` header, `Content-Location` on `PUT` as the target of an update | only matter to interactions with a body; the bodies this change reads, a form `POST` with a query string (gunzipped, or HAPI-0308, as HAPI does, server.params.006), a `PUT`/`PATCH`/`DELETE` form body with gate `tester` off (server.params.005) and a FHIR body printed by `${requestBodyFhir}` (server.log.002), are in scope; so is the effect of a `PUT`'s `Content-Location` on the request id the access line prints (server.log.002) | `add-store-crud` |
| The database: Frevo still starts without PostgreSQL in this change | the schema and its connection are the store's (F-13) | `add-store-schema` |
| Interceptor pointcuts reachable only from custom Java interceptors (`INTERCEPTOR_REGISTERED`, `SERVER_PROVIDER_METHOD_BOUND`, `SERVER_OUTGOING_WRITER_CREATED`, `SERVER_INCOMING_REQUEST_PRE_HANDLED` and the hook-level contract of the others) | Frevo has no Java class path (`DEV-0042`, approved); the stages exist inside the pipeline (design.md section 4) for Frevo's own interceptors | `add-security-hooks` for the authorization and consent interceptors |

## Target crate

`frevo-server`. It uses `frevo-config` (loading, binding, the failure
renderer of config.error.*), `frevo-model` (the CapabilityStatement and
OperationOutcome types and the R4 search-parameter tables) and nothing else
of the workspace. `frevo-config` is changed too, for two related pieces of
one behaviour: the public entry point that evaluates its `CloudPlatform`
port against the full environment (task 15), and the activation of
`on-cloud-platform` documents for a real platform by the same port (item 8,
task 29). No PostgreSQL schema change. `harness/server-probe/`, the
corpora and the access-log comparison are test infrastructure.

## Risks

1. **The HTTP stack is not Tomcat.** HAPI's observable behaviour at the edges
   (which request-target characters are rejected, what `TRACE` and unknown
   methods return, `Content-Type` spelling, header framing) is Tomcat's. Each
   such behaviour is a scenario graded by the record, and hyper's own
   request-target validation must not reject what Tomcat accepts with the
   packaged `relaxed-query-chars: "|"` (design.md section 3).
2. **Java's iteration order leaks.** The parameter list in HAPI-0303 and the
   access log follow `HashMap<String, …>` iteration order; Frevo reproduces
   Java's `String.hashCode` bucketing, and the in-bucket order and table
   size of each way HAPI builds the map on Java 21 (server.params.004). A
   mistake there shows up only with three or more parameters or with names
   sharing a bucket, so the corpus carries such cases.
3. **The CapabilityStatement is cached per HAPI's rules**, including the base
   URL of whichever request generated it (`DEBT-0033`, approved). Matching it
   is a hazard behind a proxy, reproduced as HAPI behaves.
4. **`server-probe` is the authority for provider-dependent behaviour.** If
   removing a provider from HAPI's `RestfulServer` after construction does
   not reproduce what HAPI does with that provider absent from the start
   (for example a cached binding), the probe would grade against an artefact.
   Its self-test (server.oracle.003) compares the probe with zero removals
   against the unmodified image.
5. **Graceful shutdown and exit status** follow the JVM (`143` on `SIGTERM`);
   a container runtime that treats non-zero as failure sees HAPI's value.

## Decisions needed from the owner

None of these is decided here (constitution section 1: the proposer records,
the owner decides). Each has proposed text in
[`register-entries.md`](register-entries.md).

| # | Question | Proposal | Scenarios | Register |
|---|---|---|---|---|
| 1 | What Frevo answers when the negotiated encoding is XML, Turtle or NDJSON, or HAPI would serve the highlighter's HTML page, before an XML writer exists | JSON, labelled `application/fhir+json`, and a CapabilityStatement `format` listing only JSON forms; alternative: move an XML writer into this change | server.negotiate.015, .016, server.metadata.012 | `DEV-0039` |
| 2 | Identity strings: HAPI writes `HAPI FHIR` in `X-Powered-By`, `software.name`, `text.div` and `implementation.description` | write `Frevo` and Frevo's version in the same positions and forms (constitution section 10) | server.header.001, server.metadata.006, .009, .010 | `DEV-0040` |
| 3 | `hapi.fhir.fhir_version` DSTU2, DSTU3, R4B or R5 (and the empty value's DSTU2 gate), which HAPI serves | refuse to start with a stated message until `add-r4b-r5` and `add-dstu3-dstu2` | server.start.017 | `DEV-0041` |
| 4 | Java extension points (`custom_interceptor_classes`, `custom_provider_classes`, `custom-bean-packages`, `spring.main.sources`) naming classes or packages HAPI's image contains | fail to start for every class or source name; scan nothing | server.start.012-.014, .024, server.ext.001-.003 | `DEV-0042` |
| 5 | `spring.main.*` settings with no Frevo counterpart (`banner-mode` printing, `lazy-initialization`, `log-startup-info`, `keep-alive`, `register-shutdown-hook`, `allow-bean-definition-overriding`) | bind and type-check them as HAPI does; no other effect | server.start.007-.010 | `DEV-0043` |
| 6 | `server.*` transport settings Frevo does not yet implement (`ssl`, `http2`, `compression`, `forward-headers-strategy: framework`, `max-http-request-header-size`) | refuse to start when one is set to a value other than its default, rather than serve plain HTTP silently | server.start.011 | `DEV-0044` |
| 7a | Until each owning change lands, a request HAPI's starter answers with a provider, interceptor or response feature Frevo has not wired (resource providers, `_summary`/`_elements` on `/metadata`, error narratives, OpenAPI, the tester's paths) | answer as HAPI answers with that piece unwired (the `server-probe` answer) | server.route.008, server.route.016, server.listen.003, server.listen.014, server.error.006, server.metadata.019, server.pipeline.001 | `DEV-0045` |
| 7b | `Accept` media ranges with `q=0` are still selected, where HTTP says `q=0` means not acceptable | HAPI's behaviour | server.negotiate.006 | `DEV-0046` |
| 7c | The access logger ignores `logging.level.*` and the other `logging.*` settings (`DEBT-0029`'s trigger names this change) | extend `DEV-0035` to the access line; move `DEBT-0029`'s trigger to `add-observability` | server.log.007 | `DEV-0035`, `DEBT-0029` amendments |
| 6b | `server.*` keys that change HAPI's answers but have no Frevo effect yet (`server.error.*`, `server.servlet.encoding.*`, `server.tomcat.uri-encoding`, `max-http-form-post-size`, `max-parameter-count`) | bind and type-check, answer as with the default; alternative: refuse to start like `DEV-0044` | server.start.023 | `DEV-0047` |
| 6c | Frevo now detects the active cloud platform, as HAPI does, to decide the forwarded-header valve (server.address.007-.009); `DEV-0031` says `on-cloud-platform` documents never activate in Frevo | for consistency, retire `DEV-0031` item (3) and activate those documents as HAPI does. **Decided 2026-12-18 by the owner: retired**; the `config` delta of this change (item 8) carries it | server.address.007, config.profile.014, .019, .028-.032, config.source.020 | `DEV-0031` narrowed to items (1) and (2), `DEV-0044` narrowed |
| 7 | Hazards matched with no flag | record as debt | server.metadata.016, server.cors.011, server.params.003, server.start.015, server.address.004, server.log.009 | `DEBT-0033` to `DEBT-0038` |
| 8 | Graph edits: new nodes `add-xml-codec-r4`, `add-fhirpath-filter-interceptor`, `add-server-transport-options`; keys moved to `add-store-crud`; the highlighter to `add-tester-ui` | as proposed | — | register-entries.md section 4 |
| 9 | `FREVO_PORT` and `/healthz` (bootstrap) are not HAPI's: remove both; the image, compose and CI probe `GET /fhir/metadata` | a `chore/*` follow-up for `Dockerfile`, `docker-compose.yml` and `.github/workflows/ci.yml` | server.listen.012 | none (HAPI-matching) |
| 10 | ADR 0008, two crates | accept | — | ADR 0008 |
| 11 | The CapabilityStatement `date`: HAPI 8.12.0 writes the constant `2026-10-02T19:32:18Z`, the `Build-Time` of its image's manifest (oracle finding O-1), not the generation instant the proposal first assumed. Matching it means Frevo claims HAPI's build time; writing Frevo's own build time instead would be a new difference from HAPI, in the spirit of `DEV-0040` but not covered by it | match HAPI: write the constant (server.metadata.007 as now written); the alternative needs a new `DEV-` entry and a `capability_date` mask on case `server.metadata.007-a`, and is not proposed as a deviation here | server.metadata.007 | none unless the owner chooses the alternative |

Still open from `add-config-application-yaml` and not decided here: owner item
4 of 2026-12-16 (timestamps written in UTC where HAPI uses `TZ`), which now
also governs the access-log timestamp (server.log.001). It no longer governs
the CapabilityStatement `date` (server.metadata.007): the record shows a
constant written with `Z`, independent of the time zone (oracle finding O-1).

### Corrections from the HAPI 8.12.0 record (oracle findings O-1 to O-5)

`oracle-findings.md` lists five places where the record contradicted the
spec as first proposed; the spec now states what the record shows. For the
owner, the ones that change what Frevo does:

- **O-4, `spring.main.web-application-type: none`.** The proposal said
  Frevo would run with no listener; HAPI 8.12.0 cannot start this way with
  the packaged configuration (exit 1, `VersionedUrlFallbackConfig` needs a
  `ValidationSupportChain` bean), and with F-1, F-3 or F-20 it reports that
  same failure instead of the owned one, while F-18 gives an
  `entityManagerFactory` failure (server.start.008, .025). Frevo now
  reproduces these failures; no deviation. Task 2b's cases (oracle finding
  O-7) show the same failure with `none` and R5 (`server.start.025-e`) and
  with an unconvertible `server.port` (`-f`): with `none` no `server.*`
  failure is ever reported.
- **O-3, `server.port: -2`.** Every negative port starts with no listener,
  as `-1` does; only values above `65535` fail (server.start.003), and only
  when the connector starts, after every wiring failure (server.start.020;
  case `server.start.003-g`: `70000` with F-1 reports F-1).
- **`reactive`** fails before any bean is created, so before every wiring
  failure (server.start.008, .020; case `server.start.008-d`), except an
  unconvertible `server.port`, which reports F-17 first with a `WARN` line
  naming Spring Boot Actuator's management-context condition (oracle
  finding O-6, case `-e`).
- **O-8** and **O-11** update config.oracle.001's counts (138 of 1026, 584
  started; task 10a added case `server.params.005-l`, which starts).
- **O-1, the `date`.** Decision 11 above.
- **O-2, `supportedProfile`** is absent for `OperationDefinition`
  (server.metadata.014); **O-5** is a harness fact recorded in
  config.oracle.001 (the `config` delta).

None of these introduces a difference from HAPI; decision 11 asks whether
the owner wants one.

### Corrections from the implementation (implementation-notes.md, tasks 4 to 21)

The implementers compared the spec with the record and the pinned sources
and listed where it was wrong, incomplete or ambiguous. The spec now states
the record where one exists and marks the rest UNVERIFIED (notation comment
of the server delta), each with the owed case that decides it; no behaviour
is asserted from memory. The corrections that change a stated outcome:

- **`CONNECT`** never reaches the FHIR server: Tomcat answers its own `501`
  page (record `server.route.013-c`; server.route.001, .013, design.md
  section 3). `TRACE` and unknown methods are restated from the record.
- **Form bodies of `PUT`, `PATCH`, `DELETE`** are added to the parameters
  when gate `tester` is off (record `server.params.005-l`, oracle finding
  O-9) and not when it is on (records `005-b`, `-j`, `-k`); the form
  limits, the byte-order mark, the leading `?` and multipart are now
  recorded (server.params.005, .006; O-10, O-11).
- **server.params.009's cases `-a` and `-b`** send a raw `<`, which Tomcat
  rejects with its `400` page before HAPI; the duplicate-key `500` is
  unrecorded (owed `-d`).
- **server.log.009**: a failing normal-completion line is logged and
  swallowed by HAPI's interceptor service; no error handling and no access
  line (record `server.log.009-a`).
- **The context-root redirect** is sent before the forwarded-header valve
  runs (server.listen.014, server.address.008; UNVERIFIED, owed case).
- **`supportedProfile`** from the core package is UNVERIFIED
  (`fetchAllNonBaseStructureDefinitions` returns `null` in the core bundle
  strategy; server.metadata.014, design.md section 8).
- **The default exception handler** is not a registered interceptor
  (server.pipeline.001).
- **The order of the configuration layer's failures against
  `spring.main.*` binding** is the stage in which HAPI raises them
  (server.start.001, .020; UNVERIFIED, owed case `server.start.020-j`).

New scenarios: server.start.026 (values the wiring refuses),
server.route.019 (HAPI-0384), server.negotiate.018 (Binary's strict
tables), server.error.008 (a parser error is a `400`), server.log.010 (log
lines other than the access line). Items that need the owner are in
register-entries.md section 5; none is written to `docs/` by this round.
The owner decided item 1 on 2026-12-19: `DEV-0050` (a request target
`hyper` refuses gets an empty `400`), graded per case; the deviation and
the owner also approved `DEV-0048` and `DEV-0049` on 2026-12-19 (all
three are in `docs/deviations.md`); `DEBT-0039` is pending.

## Registers this change touches

Append-ready text in [`register-entries.md`](register-entries.md); the
proposer writes nothing outside this directory.

- `docs/deviations.md`: `DEV-0039` to `DEV-0047` (approved); `DEV-0035`
  extended to the access line (approved amendment); `DEV-0031` narrowed to
  `configtree:` and `.xml` (item (3) retired by the owner on 2026-12-18;
  replacement text in section 3 of `register-entries.md`).
- `docs/tech-debt.md`: `DEBT-0033` to `DEBT-0038` (approved); `DEBT-0029`
  and `DEBT-0024`, whose triggers name this change, answered (section 3 of
  `register-entries.md`).
- `docs/provenance.md`: one row per ported file (tasks.md task 22).
- `docs/inventory.md`: the rows of section 4 of `register-entries.md` (task 23).
- `tasks/graph.yaml`: section 4 of `register-entries.md` (coordinator).
