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
| spec correction of 2026-12-19: known-gap, deviation and debt candidates, reviewer and oracle-builder items | section 5 (`DEV-0048`, `DEV-0049`, `DEV-0050` owner-approved 2026-12-19 and in `docs/deviations.md`; `DEBT-0039` to `DEBT-0043` proposed) |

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

## 5. Itens para o dono (items for the owner) — spec correction after tasks 4 to 21

Raised by the spec correction of 2026-12-19 from `implementation-notes.md`
and the gap report, and extended by the later rounds. The owner approved
`DEV-0048`, `DEV-0049` and `DEV-0050` on 2026-12-19 and they are in
`docs/deviations.md` (commits 26b2073, 8e89cd1); every other item below is
a proposal awaiting the owner (or, where marked, the spec-reviewer or the
oracle-builder) and is not in `docs/`: `DEBT-0039` (item 7) and
`DEBT-0040` to `DEBT-0043` (item 10). `GAP-0002` is withdrawn. Entry
numbers still proposed are provisional; the coordinator renumbers them if
others land first.

### 1. Decided: `DEV-0050` — `hyper` refuses some request-target bytes before Frevo sees them

- **Decision (owner, 2026-12-19):** option (e), a deviation with a
  per-case grader, `DEV-0050`. Discarded: the known gap `GAP-0002` (a),
  the rejecting layer in front of `hyper` (b), the patched `http` crate
  (c) and a replacement HTTP/1 server (d); the tasks of (b) (former tasks
  35 and 36) are cancelled. The entry text below is final and ready for
  `docs/deviations.md`; the coordinator applies it (tasks.md task 33).
  The options as they were put to the owner are kept in the history of
  this file (commit `e4a6f39`).
- **Suite:** differential (`harness/corpus/server-probe.yaml`;
  `crates/frevo-server/tests/differential.rs` `params_009`, `error_003`)
- **Cases:** `server.params.009-a` (`GET /fhir/OperationDefinition?a<b=1&c=2`),
  `server.params.009-b` (`GET /fhir/OperationDefinition?a<=1&a%26lt;=2`);
  any request whose path holds `<`, `>` or `` ` `` or whose query holds
  `"`, `<` or `>` (server.listen.006).
- **Observed:** HAPI (Tomcat) answers `400` with its HTML page,
  `Content-Type: text/html;charset=utf-8`, `Content-Language: en`,
  `Content-Length`, `Connection: close` (and `Server` when
  `server.server-header` is set). Frevo answers `400` with an empty body,
  no `Content-Type` and no `Server` header. Status and "no FHIR processing,
  no access line" agree.
- **HAPI 8.12.0 on the same cases:** passes (they are its record).
- **Cause:** `hyper` 1.12 turns the request target into an `http::Uri`
  while parsing the head and answers its own `400` when that fails; there is
  no hook to accept the bytes or to replace the answer. The asymmetry
  (path: `<`, `>`, `` ` ``; query: `"`, `<`, `>`) matches the byte tables of
  the `http` crate's `PathAndQuery` parser rather than `httparse`'s; this
  attribution is UNVERIFIED (to be confirmed by the implementer in the
  `http` 1.x source, `src/uri/path.rs`).
- **Entry text for `docs/deviations.md`** (append after `DEV-0049` if
  that lands first, else after `DEV-0047`; the number is the coordinator's
  to adjust):

```markdown
### DEV-0050 — a request target with bytes the HTTP layer refuses gets an empty 400, not Tomcat's page

- **Area:** server
- **Scenario IDs:** server.listen.006, server.params.009
- **HAPI 8.12.0 behaviour:** Tomcat refuses a request whose path holds
  `<`, `>` or `` ` `` or whose query holds `"`, `<` or `>` (unless
  `server.tomcat.relaxed-path-chars` / `relaxed-query-chars` allow it) with
  status `400` and its HTML error page: `Content-Type:
  text/html;charset=utf-8`, `Content-Language: en`, `Content-Length`,
  `Connection: close`, and `Server` when `server.server-header` is set; the
  request reaches no FHIR processing and writes no access line (records
  `server.params.009-a`, `-b`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo answers those requests with `hyper`'s own
  `400`: the same status, no FHIR processing and no access line, but an
  empty body, no `Content-Type` and no `Server` header. `hyper` 1.x turns
  the request target into an `http::Uri` while parsing the head and
  answers before Frevo sees the request; there is no hook to accept the
  bytes or replace the answer. It does so even when
  `relaxed-path-chars` or `relaxed-query-chars` lists the character, where
  HAPI processes the request (server.listen.006, .007). The other
  characters Tomcat refuses are refused by Frevo's listener with Tomcat's
  recorded page.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** matching the page needs either a second HTTP/1 framing
  parser in front of `hyper` on every connection (a request-smuggling
  surface and a per-request cost) or a fork of the `http` crate, to change
  the body of a rejection whose status and effect already match.
- **Normalizer impact:** the cases are recorded against this entry and
  graded per case, as `DEV-0039` is (`format_by_dev0039`,
  `crates/frevo-server/tests/startup.rs`): status from HAPI's record, no
  FHIR processing, no access line, an empty body and no `Content-Type` or
  `Server` header. Every other case is compared unchanged.
- **Reviewed:** 2026-12-19, owner: approved (option (e) of the
  `add-server-skeleton` spec correction).
```

- **Spec impact either way:** server.listen.006 states the difference now
  (spec delta); server.params.009's cases `-a`, `-b` grade server.listen.006
  (the oracle-builder re-tags them, tasks.md task 30).

### 2. Decided: `DEV-0048`: log lines other than the access line are not written

- **Area:** server
- **Scenario IDs:** server.log.010, server.log.009, server.params.005,
  server.cors.001, server.listen.009
- **HAPI 8.12.0 behaviour:** at run time HAPI writes, besides the access
  lines, `ExceptionHandlingInterceptor`'s `WARN`/`ERROR`
  `Failure during REST processing…` lines (with stack traces from `500`),
  `ResourceBinding`'s `WARN No methods exist for resource: null`, Tomcat's
  `org.apache.tomcat.util.http.Parameters` `INFO` lines (parameter limit,
  decoding failures; first occurrence only), the interceptor service's
  `ERROR` for a failing hook with its stack trace, the starter's
  `CORS is enabled on this server` / `CORS allows the following origins: *`
  start-up lines, and on `SIGTERM` Spring Boot's `GracefulShutdown` lines
  (`Commencing graceful shutdown. Waiting for active requests to
  complete`, `Graceful shutdown complete`) followed by the Quartz,
  scheduler, JPA `EntityManagerFactory` and Hikari shutdown lines (records
  `server.params.005-a`, `-c`, `-g`, `server.log.009-a`, and
  `server.listen.009-a`'s `application.stdout` for the start-up and
  shutdown lines).
  Exactly: `ExceptionHandlingInterceptor.createOperationOutcome` logs only
  when the exception carries no OperationOutcome (`:181`). For a HAPI error
  below `500` it writes `WARN Failure during REST processing: <toString>`
  (record `005-a`, HAPI-0302). From `500` it writes `WARN` with the stack
  trace. For a thrown `InternalErrorException` it writes
  `ERROR Failure during REST processing` with the trace (`:186`). For an
  exception that is not a HAPI error it writes
  `ERROR Failure during REST processing: <toString>` with the trace
  (`:207`). server.route.011's error carries its own OperationOutcome and
  writes none (record `005-c`). Tomcat also writes
  `INFO o.apache.coyote.http11.Http11Processor : Error parsing HTTP request header`,
  its "Note:" line, the `IllegalArgumentException: Invalid character found
  in the request target …` and a stack trace for a refused request target
  (record `server.params.009-a`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo writes the access lines and the start-up
  failure lines only (as `DEV-0033` does for start-up).
- **Options:** (a) this deviation; (b) leave it as proposal.md's
  out-of-scope row ("start-up and runtime log lines other than the access
  log", `add-observability`) with no entry. The constitution makes an
  undocumented difference a bug, and the lines are observable now, so (a)
  is recommended.
- **Normalizer impact:** none (server.oracle.004 compares the access logger
  only). server.log.010 and server.params.005 cite this entry as
  "`DEV-0048`, approved".
- **Decision:** approved by the owner 2026-12-19; in `docs/deviations.md`.

### 3. Decided: `DEV-0049`: response header names are written in lower case

- **Area:** server
- **Scenario IDs:** server.header.002, server.oracle.001 (`header_name_case`)
- **HAPI 8.12.0 behaviour:** Tomcat writes header names as set
  (`X-Powered-By`, `Content-Type`, `Content-Location`, …); an echoed request
  id is `x-request-id` (the request key as the container lowercases it), a
  generated one `X-Request-ID` (records `server.header.002-*`).
- **Specification requirement:** header names are case-insensitive (RFC 9110
  section 5.1).
- **Chosen behaviour:** Frevo writes every header name in lower case
  (`hyper`'s HTTP/1 encoder). `hyper`'s `title_case_headers` would write
  `X-Request-Id`, which is neither of HAPI's spellings; preserving per-header
  case needs `hyper` internals that are not public in 1.x (UNVERIFIED).
- **Normalizer impact:** the difference is hidden today by the
  `header_name_case` rule, which no `DEV-` entry cites. It is applied by
  every rule set of `harness/corpus/server-skeleton.yaml` (lines 22-26:
  `fhir`, `cap`, `wiring`, `spring`, `tomcat`),
  `harness/corpus/server-probe.yaml` (lines 22-24: `fhir`, `cap`,
  `capbase`) and `harness/config-roundtrip/make_cases.py` (lines
  1788-1794: `FHIR`, `SPRING`, `TOMCAT`), and by the inline `normalize:`
  lists that use no rule set: `harness/corpus/server-probe.yaml:59` and
  `harness/corpus/server-skeleton.yaml:337`, `:338`, `:346`, `:350`. It is
  implemented twice: in the harness, `harness/normalize.py` (the rule's
  description at lines 131-135, whose "which HTTP says is not
  significant" is the reason a `DEV-0049` citation would replace;
  `WIRE_RULES` at line 464; the lower-casing at line 565), and in the
  Rust grader, `crates/frevo-server/tests/common/wire.rs` (`WIRE_RULES`,
  line 366; the lower-cased name shown when the rule is on, line 522).
  Generated files carry it too: 102 of the 103
  `harness/config-roundtrip/cases/*/requests.json` (written by
  `make_cases.py`, so regenerated from it) and
  `harness/server-probe/probe-self-test.json`; the two records echo each
  case's rule list (`harness/config-roundtrip/hapi-8.12.0-results.json`,
  `harness/server-probe/hapi-8.12.0-results.json`), so a removal also
  re-records or regenerates them. The entry names `header_name_case` as
  its mechanism, and server.oracle.001 (which says "`DEV-0049`,
  approved") cites it as the rule's reason.
- **Decision:** approved by the owner 2026-12-19; in `docs/deviations.md`.
- **Recommendation:** accept as a deviation; no client is entitled to the
  case.

### 4. JDK behaviour approximated without an oracle (task 4 item 2)

The charset list (hand-written, not JDK 21 `availableCharsets()`),
`Map<Locale, Charset>` keys not validated as locales, `DataSize` overflow
messages, legacy IPv4 literal forms of `server.address`, and `server.port`
bound to a boolean (converter not found) not rendered as F-17. **Proposed:**
the oracle-builder records one config-roundtrip case each first; a case that
cannot match becomes a deviation candidate then. No entry now.

### 5. For the spec-reviewer: `codegen.output.006` and the escaped `unsafe`

`generated_code_contains_no_unsafe` rejects any `unsafe` substring; one R4
description quotes `unsafe-physical-environment`, so the generator writes the
word inside string literals as `\u{75}nsafe` (value unchanged; test not
edited). Either accept the escape as meeting the scenario's intent (no unsafe
code), or reword codegen.output.006 (an archived `codegen` scenario: a
MODIFIED delta in this change or a later one) to forbid the keyword outside
string literals.

**Closed by the spec-reviewer (review round 12, point 4).** Keep the escape
and do not reword the scenario. The test may be stricter than the scenario.
Rewording would loosen an archived oracle. The escape is a generator rule
with a unit test (`rustsrc.rs:242`). design.md's sentence describes the
test, not the scenario.

### 6. For the spec-reviewer: tests edited by implementers

Task 12 item 1 (server.error.007's test moved from the `app()` router seam to
`app_with`, assertions unchanged) and task 6 item 4 (above): confirm that
neither weakens an assertion (constitution section 3).

**Closed by the spec-reviewer (review round 12, point 5).** Nothing was
weakened, and neither were the oracle fixes `7dc1ace` and `d44c17c` or the
`format_by_dev0039` grader.

### 7. Benchmark fixture and stability (task 21)

`server-negotiate` never reads `Accept` because `_format` decides first;
choose whether the graded fixture drops `_format` (then it measures the `q`
parsing, about 124 ns) or keeps it with the `Accept`-only row informative.
The first `metadata` run after a start and about one later run in ten have a
p99 of 1.5-2.0 ms (budget 2 ms), unexplained; a one-shot CI measurement can
fail by noise. **Proposed debt** (`DEBT-0039`): "the `metadata` p99 is
unstable right after start", trigger: a CI failure of server.perf.001 or
`add-observability`.

### 8. Housekeeping

- `crates/frevo-server/src/start/mod.rs`: the comment on the empty
  `timeout-per-shutdown-phase` names `DefaultLifecycleProcessor`; the `30s`
  default is `LifecycleProperties`' (tasks.md task 31).
- `docs/provenance.md`: `frevo-server` is listed as independent while five
  of its files carry derived-file headers (tasks.md task 32).
- The spec still labels `DEV-0039` to `DEV-0047` and `DEBT-0033` to
  `DEBT-0038` "proposed"; they were approved on 2026-12-18 (banner above).
  Not changed in this round, to keep the diff to the corrections.
- Grader mechanism `format_by_dev0039` (per-request deviation, case
  `server.log.002-e`) and the re-recording of `server.cors.001-a` with
  `narrative_enabled: false` and `server.log.002-b` with a wiring-independent
  request are documented in server.negotiate.015, server.cors.001 and
  server.log.002; the reviewer confirms that none narrows an oracle.

### 9. For the oracle-builder: owed cases and tests

New scenarios, each needing a test with a `// covers:` tag:

| Scenario | What the test verifies |
|---|---|
| server.start.026 | for each value `-a` to `-i`, Frevo fails to start with the lines HAPI's record holds (once recorded), in the order of server.start.020 |
| server.route.019 | `GET /fhir/OperationDefinition/x?_count=1` and `?_COUNT=1&_sort=x` give `400` `HAPI-0384: Invalid query parameter(s) for this request: "[…]"`, names in map order |
| server.negotiate.018 | `/fhir/Binary` with `Accept: application/xml`, `Content-Type: text/json`, `_format=application/xml`: the strict tables (access line `ResponseEncoding[…]`) |
| server.error.008 | an injected handler failing with a parser error gives `400`, one issue `error`/`processing`, the parser message as diagnostics |
| server.log.010 | for the requests of `server.params.005-a`, `-c`, `-g`, `server.params.009-a` and `server.log.009-a`, and the start and `SIGTERM` of `server.listen.009-a`, Frevo's standard output holds the access lines only (HAPI's extra lines recorded) |

Owed cases named by the corrected spec (record on the HAPI side; any that
contradicts the spec goes back to the proposer): server.start.011-c,
.020-j, -k, -l, -m, .026-a to -i; server.listen.003-e, .005-b,
.006-f, .009-e, .011-b, -c, .014-f, -g; server.route.001-h, .010-g, .013-f,
-g, .018-c, -d, .019-a, -b; server.params.009-d; server.negotiate.004-h, -i,
.017-c, .018-a to -c; server.header.002-c; server.address.001-i, .003-h,
.008-j, -k; server.params.006-j; server.cors.004-d, .008-d, -e, .010-d, .013-b;
server.log.002-j, -k, .004-c. Added by the round 12 corrections:
server.params.005-m, -n, -o, -p (config-roundtrip, each with `005-l`'s
file) and a `GET /nope` request in `005-l`; server.start.020-n, -o;
server.listen.009-f; server.route.003-b, .013-h; server.negotiate.013-b;
server.address.006-c. Added by the round 13 corrections:
server.start.020-p (expected: the `custom-bean-packages` failure),
server.start.008-f, server.start.025-g; added by round 14,
server.start.025-h (`none` with `custom-bean-packages: ${nope}`) (and `-o`
redefined: `server.address: not a host` with `hapi.fhir.cr.enabled:
maybe`, expected server.start.004's failure; `-n` now expected to report
the `AppProperties` failure); server.params.006-k (two concatenated gzip
members), -l (a raw `0xFF` byte in a form body). Renamed in round 13
because the old ids are recorded cases: server.listen.009-c → `-e`
(`SIGINT`), .009-d → `-f` (an empty timeout), .006-e → `-f`,
server.cors.010-c → `-d`, server.route.001-g → `-h` (`/fhir//`); the
list above uses the new ids. The two readings of standard output once
owed for server.log.010 are withdrawn: the start-up `CORS` lines and the
`GracefulShutdown` and component shutdown lines are already in
`server.listen.009-a`'s `application.stdout`, and server.log.010 cites
them. Plus the harness and test fixes of tasks.md task 30.

Round 16 (the records of task 30, commits 2947bef, 6f9ef3e): every owed
case above is now recorded, and the spec states each record. Withdrawn:
server.start.015-e (not recordable: every version condition reads the one
`hapi.fhir.fhir_version`, so two version gates are never on at once).
New owed cases, each for a statement the records leave UNVERIFIED:
server.start.026-j (`use_apache_address_strategy_https: ~` with the
strategy `true`), -k (`logger.log_exceptions: ~`), -l
(`custom_provider_classes: [~]`), -m (`spring.main.sources: [~]`);
server.params.006-m (gzip members `b=2&` and `c=4`: whether the second
member is read); server.negotiate.013-c (`a%251F`: the case of the hex
digits); server.address.003-i (`Host: a..b`); server.cors.013-c
(`Origin: http://a:{1}`).

### 10. Debt candidates from the task 31 report (unrecorded combinations)

The implementer of task 31 found four places where Frevo's behaviour rests
on a combination no record holds. Each is peripheral: no owed case is added
for it, and the spec marks it UNVERIFIED and cites the candidate below.
Proposed for `docs/tech-debt.md`, numbers provisional; the owner decides.

#### DEBT-0040 — three start-up orders are derived, not recorded

- **Area:** server
- **Origin:** `add-server-skeleton` (server.start.020, .011), task 31
- **Owed:** record the pairs and follow them: a phase 4 bean-binding
  failure (`hapi.fhir.cr.*`) with a `restfulServer` wiring failure
  (`custom_interceptor_classes: a.B`); `server.ssl.protocol: TLS` alone
  with a wiring failure; a strict `scheduling_disabled` read with a
  phase 4 bean-binding failure.
- **Why deferred:** no configuration sets two such failures at once in
  practice; the source suggests the opposite of the spec for the first
  (the wiring failures are wrapped in `onRefresh`'s
  `Unable to start web server`), so the record may reorder it.
- **Cost if unpaid:** with two failures at once Frevo may report the other
  one first; it still fails to start.
- **Trigger:** a differential case that holds such a pair, or an operator
  report.
- **Size:** small.
- **Status:** open
- **Reviewed:** proposed 2026-12-19, awaiting the owner.

#### DEBT-0041 — the tester-off form decoding assumes UTF-8 and ASCII hex digits

- **Area:** server
- **Origin:** `add-server-skeleton` (server.params.005), task 31
- **Owed:** record a `PUT` form body with `Content-Type:
  application/x-www-form-urlencoded;charset=ISO-8859-1` and one whose
  escape uses non-ASCII digits, with gate `tester` off, and follow them.
- **Why deferred:** peripheral to the recorded decoding (`005-m` to `-p`).
- **Cost if unpaid:** such a body may print other names or values than
  HAPI's, or fail where HAPI does not.
- **Trigger:** an operator report, or a change that reads form bodies.
- **Size:** small.
- **Status:** open
- **Reviewed:** proposed 2026-12-19, awaiting the owner.

#### DEBT-0042 — the tester-off error-document form is applied beyond its records

- **Area:** server
- **Origin:** `add-server-skeleton` (server.params.005, server.listen.003),
  task 31
- **Owed:** record the other Spring Boot error documents with gate `tester`
  off (the `501` of a lower-case method, the Whitelabel page, the `500`s
  of server.log.002-k and .004-c) and follow them.
- **Why deferred:** the ISO-8601 timestamp and the three `Vary` headers are
  recorded for the `404` and the form `500` only; the implementation
  extends them to every document in that mode.
- **Cost if unpaid:** a timestamp format or `Vary` headers that differ from
  HAPI's on those answers.
- **Trigger:** a differential case with gate `tester` off on one of them.
- **Size:** small.
- **Status:** open
- **Reviewed:** proposed 2026-12-19, awaiting the owner.

#### DEBT-0043 — an invalid `Host` is recognised by its characters only

- **Area:** server
- **Origin:** `add-server-skeleton` (server.address.003), task 31
- **Owed:** record the owed case `server.address.003-i` (`Host: a..b`) and
  follow Tomcat's `Host` grammar beyond the character set.
- **Why deferred:** peripheral; `Host: a_b` is recorded and matched.
- **Cost if unpaid:** a `Host` Tomcat refuses may get a FHIR answer from
  Frevo instead of the `400` page.
- **Trigger:** the record of `server.address.003-i`, or an operator report.
- **Size:** small.
- **Status:** open
- **Reviewed:** proposed 2026-12-19, awaiting the owner.
