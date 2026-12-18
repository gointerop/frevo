# Register entries — `add-server-skeleton`

> **Owner decision 2026-12-18: every entry below is approved and has been applied to `docs/deviations.md`, `docs/tech-debt.md`, `docs/adr/0008-http-support-crates.md` and `tasks/graph.yaml`. The files in `docs/` are authoritative; this text is kept as the record of the proposal.**

Text for the coordinator, following the entry formats of `docs/deviations.md`
and `docs/tech-debt.md`. The proposer writes nothing outside this directory.
**Every entry is proposed and awaits the owner** (a new deviation is a
phase-boundary checkpoint); none is decided here. proposal.md "Decisions
needed from the owner" maps each to its question.

| Entry | Action |
|---|---|
| `DEV-0039` to `DEV-0047` | append to `docs/deviations.md` when decided |
| `DEV-0035` | amend: scope extended to the access line (section 3) |
| `DEBT-0033` to `DEBT-0038` | append to `docs/tech-debt.md` when decided |
| `DEBT-0029`, `DEBT-0024` | amend: their triggers name this change (section 3) |
| graph and inventory | section 4 |

`DEV-0046` is the only entry of the first kind (HAPI and the specification
disagree, HAPI chosen). The others are places where Frevo does not match
HAPI, each for a stated reason. The six `DEBT` entries carry no `DEV` entry
because each is HAPI's behaviour, matched (standing ruling).

---

## 1. `docs/deviations.md`

### DEV-0039 — responses are JSON until XML, Turtle and the HTML highlighter exist

- **Area:** server
- **Scenario IDs:** server.negotiate.015, server.negotiate.016,
  server.metadata.012
- **HAPI 8.12.0 behaviour:** HAPI writes XML for `_format=xml`,
  `Accept: application/fhir+xml` or `default_encoding: XML`; Turtle for
  `_format=ttl`; for `_format=ndjson` an XML body labelled
  `application/fhir+ndjson`; and for a browser `GET` (`Accept` led by
  `text/html`, no `X-Requested-With`, no `Origin`) or `_format=html/json`
  its response-highlighter HTML page. Its CapabilityStatement `format` lists
  the XML, JSON (and Turtle when supported) forms and the highlighter's
  `html/*` forms.
- **Specification requirement:** none violated by HAPI; the difference is
  Frevo's.
- **Chosen behaviour:** Frevo, interim. Until `add-xml-codec-r4` (XML),
  `add-tester-ui` (the highlighter) and an RDF node (none yet), Frevo writes
  JSON, labelled `application/fhir+json;charset=UTF-8`, with the same status
  and pretty mode, and lists only `application/fhir+json` and `json` in
  `format`. Alternative for the owner: an XML writer in this change.
- **Configuration flag:** none.
- **Debt:** none beyond the owning nodes.
- **Rationale:** the CapabilityStatement must declare only what is served;
  an XML writer is a model-wide piece of work (every resource) that belongs
  with the codec, not the router.
- **Normalizer impact:** cases selecting XML, Turtle, NDJSON or HTML record
  HAPI's answer and assert Frevo's documented one; the `format` member is
  compared against this entry's list.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0040 — Frevo names itself where HAPI writes "HAPI FHIR"

- **Area:** server
- **Scenario IDs:** server.header.001, server.metadata.006,
  server.metadata.009, server.metadata.010
- **HAPI 8.12.0 behaviour:** `X-Powered-By: HAPI FHIR 8.12.0 REST Server
  (FHIR Server; FHIR 4.0.1/R4)`; CapabilityStatement `software.name` and the
  `text.div` content `HAPI FHIR Server`, `software.version` `8.12.0`,
  `implementation.description` `HAPI FHIR R4 Server`.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo writes `Frevo <version> REST Server (FHIR
  Server; FHIR 4.0.1/R4)`, `Frevo`, the `frevo` package version and `Frevo
  R4 Server` in the same positions and forms.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** constitution section 10: product names never contain
  "HAPI", and claiming to be HAPI FHIR would misinform operators and tools
  that read these fields. The descriptive `FHIR Server` and `FHIR 4.0.1/R4`
  attributes are kept because they describe the standard, not the product.
- **Normalizer impact:** a substitution rule (`powered_by_dev0040` and the
  probe's CapabilityStatement comparison) maps HAPI's strings to Frevo's
  before comparing.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0041 — a FHIR version other than R4 refuses to start

- **Area:** server
- **Scenario IDs:** server.start.017
- **HAPI 8.12.0 behaviour:** with `hapi.fhir.fhir_version` `DSTU2`,
  `DSTU3`, `R4B` or `R5` (or empty, which selects DSTU2, `DEBT-0023`) HAPI
  starts and serves that version.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: fails to start with `The FHIR
  version selected by hapi.fhir.fhir_version is <V>; this build of Frevo
  serves R4 only.` until `add-r4b-r5` and `add-dstu3-dstu2`.
- **Configuration flag:** none.
- **Debt:** none beyond the owning nodes.
- **Rationale:** serving R4 under another version's configuration would
  return wrong answers; refusing is loud.
- **Normalizer impact:** the config-roundtrip cases record HAPI's start and
  assert Frevo's failure.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0042 — Frevo has no Java class path: custom classes and Spring sources fail, custom packages are not scanned, Java-only pointcuts have no counterpart

- **Area:** server
- **Scenario IDs:** server.start.012, server.start.013, server.start.014,
  server.start.024, server.ext.001
- **HAPI 8.12.0 behaviour:** `custom_interceptor_classes` and
  `custom_provider_classes` name classes HAPI loads and registers (a class
  absent from the class path fails to start, F-1);
  `custom-bean-packages` names packages Spring scans; custom Java code can
  hook every interceptor pointcut, among them `INTERCEPTOR_REGISTERED` and
  `SERVER_PROVIDER_METHOD_BOUND`. `spring.main.sources` entries are loaded
  as a class, a resource or a package; a name that is none of these fails
  to start with `IllegalArgumentException: Invalid source '<name>'`
  (`BeanDefinitionLoader.load`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo fails to start with HAPI's F-1 output (or its
  provider form) for every entry, including a class HAPI's image contains;
  fails with HAPI's `Invalid source` output for every `spring.main.sources`
  entry, including one HAPI can load; scans no package; and offers no
  run-time hook registration.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** Frevo cannot load Java classes; failing as HAPI does for a
  missing class is the closest observable behaviour and is loud.
- **Normalizer impact:** cases naming a class HAPI contains record HAPI's
  start and assert Frevo's failure.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0043 — `spring.main` settings with no Frevo counterpart bind and do nothing

- **Area:** server
- **Scenario IDs:** server.start.010
- **HAPI 8.12.0 behaviour:** `banner-mode: console` or `log` prints the
  Spring Boot banner; `lazy-initialization`, `log-startup-info`,
  `register-shutdown-hook`, `keep-alive` and
  `allow-bean-definition-overriding` change how Spring builds and runs the
  context. (`sources` is not here: Frevo fails on it as HAPI fails on an
  unloadable source, `DEV-0042`; `web-application-type` is honoured,
  server.start.008 and .025.)
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo binds and type-checks them as HAPI does
  (server.start.007) and ignores their values.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** they configure Spring's container, which Frevo does not
  have; the banner is HAPI's own artwork.
- **Normalizer impact:** cases record HAPI's result and assert Frevo's.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0044 — transport settings Frevo does not implement refuse to start

- **Area:** server
- **Scenario IDs:** server.start.011
- **HAPI 8.12.0 behaviour:** `server.ssl.*`, `server.http2.enabled`,
  `server.compression.enabled`, `server.forward-headers-strategy: framework`
  (Spring's `ForwardedHeaderFilter`) and
  `server.max-http-request-header-size` configure the embedded server.
  (`forward-headers-strategy` `native` and `none` are not in this entry:
  Frevo honours them with the forwarded-header valve, server.address.007.)
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: fails to start when one is set
  to a non-default value, until `add-server-transport-options`.
- **Configuration flag:** none.
- **Debt:** none beyond the owning node.
- **Rationale:** silently serving plain HTTP when TLS was configured is a
  security hazard; a loud failure is not.
- **Normalizer impact:** cases record HAPI's start and assert Frevo's
  failure.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0045 — pieces later changes own answer as HAPI does without them

- **Area:** server
- **Scenario IDs:** server.listen.003, server.listen.014, server.route.008,
  server.route.016,
  server.error.006, server.metadata.019, server.pipeline.001
- **HAPI 8.12.0 behaviour:** HAPI's starter registers every resource
  provider, the system providers, a database paging provider, the
  highlighter, `OpenApiInterceptor` (packaged `openapi_enabled: true`) and
  narrative generation (when enabled), and serves the tester's paths.
  `GET /fhir/Patient` returns a search Bundle; `/metadata?_summary=true`
  is summarised; `GET /fhir?_getpages=<id>` is answered by the database
  paging provider from stored searches; with a context path, `/ctx/` (and
  `/ctx` with `redirect-context-root: false`) is the web tester's page.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: until each owning change lands, a
  request is answered as HAPI answers it with that piece unwired, which is
  exactly what `server-probe` records (`GET /fhir/Patient` is `HAPI-0302`
  with `[]`; `GET /fhir?_getpages=abc` is `HAPI-0416: This server does not
  support paging`, because HAPI always registers the paging binding and the
  probe, like Frevo, has no paging provider; server.route.016).
- **Configuration flag:** none.
- **Debt:** none beyond the owning nodes.
- **Rationale:** a phased port; the differential cases of this change avoid
  wired pieces, and the probe grades the rest.
- **Normalizer impact:** live-HAPI cases that touch a piece not yet wired
  are recorded for visibility and not compared.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0046 — an `Accept` media range with `q=0` is still selected

- **Area:** server
- **Scenario IDs:** server.negotiate.006
- **HAPI 8.12.0 behaviour:** `Accept: application/fhir+json;q=0` selects
  JSON: HAPI keeps the best `q` starting from `-1`, so `0` beats nothing
  (`RestfulServerUtils.determineResponseEncodingNoDefault`); no `406` is
  ever returned for `Accept`.
- **Specification requirement:** RFC 9110 section 12.4.2: a `q` of `0`
  means "not acceptable".
- **Chosen behaviour:** HAPI.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** constitution section 1.
- **Normalizer impact:** none.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

### DEV-0047 — `server.*` keys that change HAPI's answers bind and do nothing

- **Area:** server
- **Scenario IDs:** server.start.023
- **HAPI 8.12.0 behaviour:** `server.error.*` (`include-message`,
  `include-path`, `include-exception`, `include-stacktrace`,
  `include-binding-errors`, `whitelabel.enabled`, `path`) changes the error
  document of a path outside the FHIR base; `server.servlet.encoding.*`
  (`charset`, `enabled`, `force`, `force-request`, `force-response`) changes
  the response charset and bytes; `server.tomcat.uri-encoding` changes how
  the container decodes query parameters; `server.tomcat.max-http-form-post-size`
  and `max-parameter-count` cap the form-parameter maps.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: binds and type-checks each key as
  HAPI does and answers as with its default (`server.server-header` and
  `server.tomcat.redirect-context-root` are not in this entry: Frevo
  honours them, server.listen.013, .014), until
  `add-server-transport-options`. Alternative for the owner: refuse to start
  when one is set to a non-default value, as `DEV-0044` does.
- **Configuration flag:** none.
- **Debt:** none beyond the owning node.
- **Rationale:** none of these is a security setting; failing to start on a
  cosmetic error-page setting would block deployments that set it.
- **Normalizer impact:** cases record HAPI's answer and assert Frevo's.
- **Reviewed:** proposed 2026-12-18, awaiting the owner.

## 2. `docs/tech-debt.md`

### DEBT-0033 — a cached CapabilityStatement carries the base URL of the request that generated it

- **Area:** server
- **Origin:** `add-server-skeleton` (server.metadata.016), matching HAPI 8.12.0
- **Owed:** a per-base cache, or `implementation.url` written per request.
- **Why deferred:** constitution section 1; HAPI's `ConformanceMethodBinding`
  caches one statement for 60 s.
- **Cost if unpaid:** behind a proxy serving several host names, or with
  the forwarded-header strategy, a client can read another host's base URL.
- **Trigger:** an operator report, or a multi-host deployment.
- **Size:** small.
- **Status:** proposed

### DEBT-0034 — `allow_Credentials` with origin `*` allows credentialed requests from every origin

- **Area:** server
- **Origin:** `add-server-skeleton` (server.cors.011), matching HAPI 8.12.0
- **Owed:** refuse that combination at start-up, as Spring does for
  `allowedOrigins` (but not for patterns, which the starter uses).
- **Why deferred:** constitution section 1.
- **Cost if unpaid:** any web page can make credentialed requests to the
  server and read the answers.
- **Trigger:** an operator report, or `add-security-hooks`.
- **Size:** small.
- **Status:** proposed

### DEBT-0035 — a malformed percent-escape in a `GET` or `POST` query is a 500

- **Area:** server
- **Origin:** `add-server-skeleton` (server.params.003), matching HAPI 8.12.0
- **Owed:** a `400` with a client-facing message.
- **Why deferred:** constitution section 1.
- **Cost if unpaid:** client errors are reported as server errors, counted
  as such by monitoring, and expose Java exception text.
- **Trigger:** an operator report, or `add-observability` alerting on 5xx.
- **Size:** small.
- **Status:** proposed

### DEBT-0036 — forwarded headers are trusted from every client

- **Area:** server
- **Origin:** `add-server-skeleton` (server.address.004), matching HAPI 8.12.0
- **Owed:** a trusted-proxy list for the forwarded-header strategy.
- **Why deferred:** constitution section 1.
- **Cost if unpaid:** a client can make the server publish base URLs of its
  choosing (in the CapabilityStatement now; in `Location` headers and
  Bundle links later), and through `DEBT-0033` to other clients.
- **Trigger:** `add-store-crud` (links in responses), or an operator report.
- **Size:** medium.
- **Status:** proposed

### DEBT-0037 — Frevo refuses to start without `spring.main.allow-circular-references`

- **Area:** server
- **Origin:** `add-server-skeleton` (server.start.015), matching HAPI 8.12.0
- **Owed:** nothing for parity; the failure describes a Java bean cycle
  Frevo does not have.
- **Why deferred:** constitution section 1 and the owner rule of
  2026-11-23 (wiring failures are reproduced).
- **Cost if unpaid:** an operator who replaces the packaged
  `application.yaml` gets a failure naming Java beans.
- **Trigger:** an operator report.
- **Size:** small.
- **Status:** proposed

### DEBT-0038 — request headers are expanded inside the access-log line

- **Area:** server
- **Origin:** `add-server-skeleton` (server.log.002, .009), matching HAPI 8.12.0
- **Owed:** substitute template keys without recursive expansion.
- **Why deferred:** constitution section 1; HAPI's `LoggingInterceptor`
  uses commons-text `StringSubstitutor` with its defaults.
- **Cost if unpaid:** a client controls part of the log line's content
  through `${…}` in a header (`UA[GET]` for `User-Agent: ${requestVerb}`),
  and a self-referencing value makes its request fail in the access-log
  hook.
- **Trigger:** an operator report, or `add-observability`.
- **Size:** small.
- **Status:** proposed

## 3. Amendments

**`DEV-0035`** (logging settings do not change Frevo's console output).
Add `server.log.007` to **Scenario IDs**; append to **HAPI 8.12.0
behaviour**: "`logging.level.fhirtest.access: off` (or the level of a
configured `hapi.fhir.logger.name`) silences the access lines of
`LoggingInterceptor`; `logging.pattern.console` reformats them."; append
to **Chosen behaviour**: "Frevo's access lines (server.log.*) are written
whatever these settings say." Proposed, awaiting the owner.

**`DEV-0031`** (`configtree:`, `.xml` and `on-cloud-platform`). This change
uses `frevo-config`'s existing cloud-platform detection (its port of
`CloudPlatform`, config.profile.019) to decide Tomcat's `RemoteIpValve` as
HAPI does (server.address.007-.009), evaluated against the full environment
after configuration files load, as Spring's customizer evaluates it. Item
(3) of `DEV-0031` ("an `on-cloud-platform` document for a real platform
never activates") is therefore no longer the only place where Frevo acts on
a detected platform: the same detection now changes the server base on
Kubernetes. Proposed, for the owner to decide: retire item (3) and activate
those documents as HAPI does, by reusing the detection frevo-config already
runs for `on-cloud-platform: none` (config.profile.019); a `config` delta
MODIFYING config.profile.014 and config.source.020 would then be added to
this change. Until the owner decides, `DEV-0031` stands unchanged.

*Decided 2026-12-18 by the owner: item (3) retired.* The `config` delta is
[`specs/config/spec.md`](specs/config/spec.md) (config.source.020,
config.profile.014 and .019 MODIFIED; config.profile.028 to .032 new; task
29). Replacement text for `DEV-0031`, for the commit that lands task 29:
title "`configtree:` and `.xml` configuration locations fail loudly";
**Scenario IDs** `config.source.020`, `config.source.041`; **HAPI 8.12.0
behaviour** keeps (1) and (2) and drops (3) and the `on-cloud-platform:
none` sentence; **Chosen behaviour** drops "An `on-cloud-platform` document
for a real platform never activates, whatever is detected or enforced.";
**Rationale** drops its last two sentences (the silent `on-cloud-platform`
case); **Normalizer impact** drops "(or, for `on-cloud-platform`, its
non-activation)"; **Reviewed** gains "2026-12-18, owner: item (3) retired;
`on-cloud-platform` documents activate as in HAPI (`add-server-skeleton`)".
The banner above the entry is removed with it. `DEBT-0027` is unchanged.

**`DEBT-0029`** (logging settings are not implemented). Its trigger names
"the change that introduces Frevo's server logging (`add-server-skeleton`)".
This change introduces the access line but not a logging system; proposed
new trigger: "`add-observability`, or an operator report".

**`DEBT-0024`** (placeholders expand inside the request-log templates). Its
trigger names `add-server-skeleton` "needing the tokens intact". This
change does not need them intact: it matches HAPI (server.log.003). Proposed:
trigger unchanged except the `add-server-skeleton` clause removed.

## 4. Graph and inventory

Proposed edits to `tasks/graph.yaml`:

- new node **`add-xml-codec-r4`** (phase 2, crate `frevo-model` and
  `frevo-server`, oracle `differential`, depends on `add-server-skeleton`,
  before `add-store-crud`): XML encoding and decoding, `DEV-0039`'s XML part.
- new node **`add-fhirpath-filter-interceptor`** (phase 2, `frevo-server`,
  depends on `add-store-crud`): `fhirpath_interceptor_enabled`, `_fhirpath`,
  `HAPI-0327`, and the forward references of `tasks/blockers.md` of
  2026-11-20 and 2026-11-21.
- new node **`add-server-transport-options`** (phase 9, `frevo-server`):
  `server.ssl.*`, `http2`, `compression`, `forward-headers-strategy`,
  `max-http-request-header-size`; retires `DEV-0044`.
- `add-store-crud` gains `hapi.fhir.supported_resource_types` and
  `etag_support_enabled` (from this node, per `keys.md` of
  `add-config-application-yaml`).
- `add-tester-ui` gains the response highlighter (`DEV-0039`'s HTML part).
- `add-search-core` notes `_getpages`.

`docs/inventory.md` (task 23): the config-key rows `cors.*`,
`custom_interceptor_classes`, `custom_provider_classes`, `logger.*`,
`server_address`, `use_apache_address_strategy(_https)`, `default_encoding`,
`default_pretty_print`, `fhir_version`, `custom-bean-packages`,
`server.*`, `spring.main.*` and the `capabilities` interaction row point to
this change's scenarios; the pointcut rows follow design.md section 11;
`server_id_strategy` (listed under `frevo-server` in the inventory) is a
store concern and is proposed for `add-store-crud`.
