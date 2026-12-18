# add-config-application-yaml

## Why

The constitution's first promise to an operator is that an existing HAPI FHIR
JPA Server Starter deployment can switch to Frevo **without changing its
configuration** (`openspec/config.yaml`, "Configuration compatibility is a hard
requirement"). That promise is not about key names alone. The starter's
configuration is whatever Spring Boot 3.5.14 makes of `application.yaml`,
profile files, imports, environment variables and arguments, bound into nine
`@ConfigurationProperties` classes and read a second time, by exact name, by
roughly twenty bean conditions. An operator who wrote
`HAPI_FHIR_CORS_ALLOW_CREDENTIALS=true`, `mdm-enabled: true`,
`allowed_bundle_types: COLLECTION,DOCUMENT`, `profile_mode: OFF` or
`SPRING_CONFIG_IMPORT=/app/config/application-extra.yaml` (the starter's own
Helm chart) gets a specific, measurable result from HAPI, and has to get the
same one from Frevo.

`frevo-config` is also the first thing every later change reads. Every
`hapi.fhir.*` scenario in phases 2 to 9 starts with "with key K set to V"; if
the binding of V is wrong, every one of those scenarios is graded against the
wrong input. So this change specifies the loading and binding pipeline in full,
and leaves what each key *does* to the change that implements the behaviour
(`keys.md`, column "Wired to behaviour by").

## What changes

`crates/frevo-config` gains:

1. **A configuration loader** with Spring Boot 3.5.14's sources and order:
   the starter's packaged `application.yaml`, `application-cds.yaml` and
   `application-elastic.yaml` as the `classpath:` location; `./`, `./config/`
   and `./config/*/`; `spring.config.location`, `additional-location`,
   `import` and `name`; `optional:`; profiles, profile files, multi-document
   files, `on-profile` expressions, `include`, `group` and `default`;
   `.properties`, `.yml` and `.yaml`; environment variables with both of
   Spring's name mappers; `--name=value` arguments; `SPRING_APPLICATION_JSON`;
   Java system properties — the JVM's own (`user.dir`, `java.io.tmpdir`,
   `PID`, the image's `loader.path`, …) and the `-D` tokens of
   `JAVA_TOOL_OPTIONS` and `JDK_JAVA_OPTIONS` with the JVM's quoting;
   `spring.application.json` from any source; the image's
   `/app/extra-classes/` as part of `classpath:`;
   `${...}` placeholders, lenient for binding and strict for named reads,
   including `random.*` (config.source, .yaml, .properties, .profile, .env,
   .args, .placeholder).
2. **A binder** for the starter's nine properties classes with Spring's
   relaxed names (per element, case- and separator-insensitive, against bean
   property names, not field names), its conversion rules (YAML 1.1 typing,
   lenient enums, comma lists, hex and whitespace in numbers, empty keeps the
   default), its object, list, set and map semantics across sources, and its
   failures (setter-less properties, index gaps, unconvertible values)
   (config.relaxed, .coerce, .collection, .object, .unknown, .key).
3. **The named reads and the gates.** The starter decides whether to load the
   FHIR servlet, clinical reasoning, CDS Hooks, MDM, IPS, binary storage,
   CORS, partitioning, the tester and others from `Environment.getProperty`
   and from its `Condition` classes, not from the bound properties. Those
   reads are exact-name for names containing `_`, so they can disagree with
   the binding: `mdm-enabled: true` binds `true` while the MDM gate reads the
   packaged `false`; `cr.enabled: "yes"` (quoted, so the read is the text
   `yes`) binds `true` while `Boolean.parseBoolean` turns the CR gate off; `fhir_version: ""` keeps
   `R4` bound and turns on the **DSTU2** gate. This change computes every gate
   with HAPI's own predicate (config.read, .gate), so later changes wire
   features from the answer HAPI reaches.
4. **Failure output** as HAPI writes it: on standard output through the
   starter's logback console format, either Spring Boot's failure analysis
   (`APPLICATION FAILED TO START`, verbatim including Java type names) or
   `Application run failed` with the exception chain, by failure kind; exit
   status `1`, before anything else starts (config.error). Java stack frames
   and the non-config log lines (startup info, Tomcat, servlet context, HAPI
   components) are not reproduced (`DEV-0033`, approved by the owner on
   2026-11-22, scope extended the same day).
5. **`frevo-config effective`**, a command that prints the effective
   configuration as JSON (`profiles`, `properties` per bean prefix, `reads`,
   `gates`). It is the observable surface for every scenario here and the
   Frevo side of the `config-roundtrip` oracle (config.dump).

Scenario count: **232** across 19 areas (see [`spec.md`](spec.md)).

### How the behaviour was established

Not from memory of Spring Boot and not from the starter's comments. A probe —
the starter's nine properties classes compiled from the pinned commit, booted
by Spring Boot 3.5.14 with the HAPI 8.12.0, clinical-reasoning 4.13.0 and CQL
5.4.0 jars, dumping every getter — was run against about 150 configurations,
and every value, message and line:column in a THEN clause is what it printed
([`design.md`](design.md) section 2). The `config-roundtrip` oracle re-runs the
same cases against the jars inside the pinned image on Linux; it, not this
text, is the standard. Its first full run (419 cases) produced thirteen
findings against the first draft; the owner ruled on 2026-11-22 that the
recorded HAPI behaviour wins, and the delta now quotes the record
(design.md section 2, "Oracle findings of 2026-11-22"). Since the fourth
review, every case that fails is recorded from the image's own
`ca.uhn.fhir.jpa.starter.Application`, not from the probe, so the failure
output the delta quotes is what HAPI's real application context prints
(design.md section 2, "Re-record from HAPI's real `Application`").

The probe found that the configuration surface is not what the inventory says:

- **`hapi.fhir.cr.cql.compiler.error_level` binds nothing.** The property is
  `errorSeverityLevel`; the packaged `error_level: Info` is a no-op, and
  `error_level: Error` silently stays `Info` (config.relaxed.004).
- **`hapi.fhir.cr.cql.runtime.enable_validation: true` fails to start**:
  `CqlRuntimeProperties` has `EnableValidation(boolean)`, which is not a setter
  (config.unknown.005).
- **`hapi.fhir.search-coord-*`, the packaged file's three "Search
  Orchestration" keys, are read by nothing** in the starter or in HAPI
  8.12.0 (config.unknown.002).
- **Seven bound keys are read by nothing** (`cr_enabled`,
  `install_additional_resources_from_ig_folders`, three `subscription.email.*`,
  `cr.cql.compiler.translator_format`, `cr.cql.use_embedded_libraries`)
  (config.key.010).
- **Five `terminologyServerClientSettings` keys, six `implementationguides`
  fields and `normalized_quantity_search_level` bind but are not in the
  inventory**, and three inventory rows are not keys at all (`keys.md`
  sections 6 and 7).

## Upstream module and pinned SHA for each piece

Pins are from [`reference/PINS.md`](../../../reference/PINS.md).

| Piece | Upstream repo | Upstream path | Pinned SHA | Relationship |
|---|---|---|---|---|
| Key names, types, defaults and quirks of the nine properties classes | `hapifhir/hapi-fhir-jpaserver-starter` | `src/main/java/ca/uhn/fhir/jpa/starter/AppProperties.java`, `cdshooks/CdsHooksProperties.java`, `cr/CrProperties.java`, `cr/CareGapsProperties.java`, `cr/CqlProperties.java`, `cr/CqlCompilerProperties.java`, `cr/CqlRuntimeProperties.java`, `cr/CqlTerminologyProperties.java`, `cr/CqlData.java` | `377e6eba316920082e6a90551b488e4599a71eb8` | **derived** — descriptor tables, provenance header required |
| Packaged configuration | same | `src/main/resources/application.yaml`, `application-cds.yaml`, `application-elastic.yaml`, after the `pom.xml:463-468,513-522` resource filtering | same | **vendored data**, byte-identical to the pinned image's `WEB-INF/classes/` (config.source.001) |
| Named reads and gates | same | `annotations/On{DSTU2,DSTU3,R4,R4B,R5}Condition.java`, `OnEitherVersion.java`, `OnCorsPresent.java`, `OnImplementationGuidesPresent.java`, `common/OnPartitionModeEnabled.java`, `common/FhirTesterConfigCondition.java`, `common/validation/OnRemoteTerminologyPresent.java`, `cr/CrConfigCondition.java`, `cdshooks/CdsHooksConfigCondition.java`, `elastic/ElasticConfigCondition.java`, `util/EnvironmentHelper.java`, and the `@ConditionalOnProperty` sites in `FhirServerConfigCommon.java:371,393`, `StarterJpaConfig.java:109,247`, `ig/ImplementationGuideR{4,5}OperationProvider.java:17`, `ips/StarterIpsConfig.java:14`, `mcp/McpServerConfig.java:30,53`, `mdm/MdmConfig.java:23`, `web/CustomContentFilesConfigurer.java:14`, `web/WebAppFilesConfigurer.java:17` | same | **derived** |
| Version gate predicate | `hapifhir/hapi-fhir` | `hapi-fhir-base/src/main/java/ca/uhn/fhir/context/FhirVersionEnum.java:283-315` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | **derived** |
| Implementation-guide entry fields | same | `hapi-fhir-storage/src/main/java/ca/uhn/fhir/jpa/packages/PackageInstallationSpec.java` | same | **derived** (descriptor) |
| Enum domains for lenient conversion | same; `hapifhir/org.hl7.fhir.core`; `cqframework/clinical-reasoning`; `cqframework/clinical_quality_language` | `JpaStorageSettings` (`ClientIdStrategyEnum`, `IdStrategyEnum`, `StoreMetaSourceInformationEnum`), `NormalizedQuantitySearchLevel`, `EncodingEnum`, `FhirVersionEnum`; `org.hl7.fhir.r4.model.Bundle.BundleType`; `RetrieveSettings`, `TerminologySettings`, `TerminologyServerClientSettings` (cqf-fhir-cql, cqf-fhir-utility); `CqlCompilerException.ErrorSeverity`, `LibraryBuilder.SignatureLevel`, `CqlTranslator.Format` | `7ab4c7c7…`, `73c432b5…`, `ccba474a…`, `c41c21f5…` | **derived** (constant lists) |
| Loading, binding, conversion and YAML resolution rules | `spring-projects/spring-boot` 3.5.14, `spring-projects/spring-framework` 6.2.19 (what the pinned image ships; owner ruling of 2026-11-22), `snakeyaml` 2.4 | `ConfigDataEnvironment`, `StandardConfigDataLocationResolver`, `OriginTrackedYamlLoader`, `OriginTrackedPropertiesLoader`, `Binder`, `JavaBeanBinder`, `MapBinder`, `IndexedElementsBinder`, `ConfigurationPropertyName`, `SystemEnvironmentPropertyMapper`, `DefaultPropertyMapper`, `LenientStringToEnumConverterFactory`, `BindFailureAnalyzer`; Spring's `YamlProcessor`, `SystemEnvironmentPropertySource`, `PropertyPlaceholderHelper`, `NumberUtils`, `StringToBooleanConverter`; SnakeYAML's `Resolver` | `reference/PINS.md` pins `v3.5.14` and `snakeyaml-2.4` (#38) and, for Spring Framework, `v6.2.19` (`6214eae8…`, #40, re-pinned from #38's `v6.2.18`; task 5 done) | **derived behaviour** — measured by the probe, judged by the oracle; no source is ported |

## Oracles

| Scenario group | Oracle | Case selector |
|---|---|---|
| `config.source.*`, `.yaml.*`, `.properties.*`, `.profile.*`, `.env.*`, `.args.*`, `.placeholder.*`, `.relaxed.*`, `.coerce.*`, `.collection.*`, `.object.*`, `.unknown.*` (except `.007`), `.read.*`, `.gate.*`, `.key.*` | **`config-roundtrip`** — new, `harness/config-roundtrip/` (design.md section 7): each case run by Spring Boot 3.5.14 with the starter's classes and conditions, using the jars inside `hapiproject/hapi:v8.12.0-2@sha256:0ff86aac…`, on Linux; documents compared member for member | every case under `harness/config-roundtrip/cases/` tagged `covers: <id>`; `config.oracle.005` requires one per scenario with a configuration |
| `config.key.005`, `.006`, `.007` | `config-roundtrip` | the three whole-surface cases `all-keys.yaml`, `all-keys.env`, `all-keys-kebab.yaml` |
| `config.key.002` (CORS defaults) | `config-roundtrip`, plus HAPI's JUnit `AppPropertiesCorsDefaultsTest` (starter `src/test/java/ca/uhn/fhir/jpa/starter/`) for the defaults the class declares | `defaultCorsHeadersIncludeFhirOptimisticLockingHeaders`, `nullCorsListsFallBackToDefaults` |
| `config.error.*` | `config-roundtrip` failure comparison (`config.oracle.003`); the config-related lines compared verbatim, the rest stripped (owner rulings of 2026-11-22, `DEV-0033`) | cases whose HAPI run fails |
| `config.source.001` | **self-checking** against the pinned image: the three packaged files extracted from `/app/main.war!/WEB-INF/classes/` | byte comparison |
| `config.dump.*`, `config.unknown.007` | **Frevo-only surface**, tested directly; the document's shape is what the oracle's HAPI side emits | — |
| `config.oracle.*` | the harness's own self-test | `GAP-0001` (`config.placeholder.016-d`, the one case whose record differs between runs; approved by the owner on 2026-12-18) |
| `config.perf.*` | `bench/micro/` workloads `config-load-packaged`, `config-get` (new) | — |

No vendored HL7 suite covers configuration; the gate is the differential one.
There is no HL7 suite pass rate to meet for this change.

## Prerequisites this change does not create

1. **`config-roundtrip` is a new oracle.** It does not exist in
   `oracles/PINS.md` and needs no new pin: its HAPI side is the already-pinned
   image. It lives in `harness/` (oracle-builder), not `oracles/`.
2. **The Spring sources in `reference/`** (task 5). Pinning
   `spring-projects/spring-boot@v3.5.14`, `spring-framework` and
   `snakeyaml@snakeyaml-2.4` is a `chore/*` branch and an owner decision,
   because it adds to what "correct" refers to. Ruled 2026-11-22: it happens
   on a `chore/*` branch, not in this change, and does not block it. #38
   pinned Spring Framework `v6.2.18`; the owner ruled on 2026-11-22 that the
   reference is **6.2.19**, the version the pinned image ships, and #40
   re-pinned `reference/PINS.md` and `reference/clone.sh` to `v6.2.19`.
   Done.
3. **`docs/inventory.md` needs correcting** (`keys.md` section 7) on a
   `chore/*` branch: `harness/scripts/gen-inventory.py` is not this branch's to
   edit.
4. **ADR 0007** (the YAML parser dependency) was accepted by the owner on
   2026-11-22 (option A). It stays at
   [`adr-0007-yaml-event-parser.md`](adr-0007-yaml-event-parser.md) until the
   owner moves it to `docs/adr/`.

## Out of scope

| Out of scope | Why | Covered by |
|---|---|---|
| What each `hapi.fhir.*` key does | this change binds, validates, reports and gates; behaviour belongs to the feature | the change named per key in `keys.md` section 5 |
| Typed binding of `spring.datasource.*`, `spring.jpa.*`, `server.*` (port, context path, `tomcat.relaxed-query-chars`), `management.*`, `spring.flyway.*`, `spring.main.*`, `spring.ai.mcp.server.*` other than `enabled`, `logging.*` | their meaning is the consumer's; this change loads them through the same pipeline and makes them available to reads (config.unknown.004); ruled 2026-11-22 | `add-server-skeleton` (`server.*`, `spring.main.*`), `add-store-schema` (`spring.datasource.*` and the JDBC URL form), `add-observability` (`management.*`, `logging.*`), `add-mcp` |
| Loading `custom_interceptor_classes`, `custom_provider_classes`, `custom-bean-packages` | they name Java classes and packages; this change binds the lists and the read. HAPI fails to start on a class not on its class path (`StarterJpaConfig.java:572-577`), which is what Frevo's empty class path will give | `add-server-skeleton` |
| `/actuator/configprops`, `/actuator/env` | not exposed by the packaged `management.*` settings; the document of config.dump is the diagnostic | `add-observability` |
| Loading `configtree:` imports and `.xml` properties files; activating `spring.config.activate.on-cloud-platform` documents for a real platform (`none` matches HAPI, config.profile.019); `classpath:` resources inside `WEB-INF/lib` jars | HAPI supports them; Frevo fails loudly on the first two and never activates the third (config.source.020, config.profile.014), recorded as `DEV-0031`; the oracle asserts that no jar in the pinned image carries an application file, so the fourth cannot differ | none until a deployment needs one (`DEV-0031`'s revisit condition) |
| Typed binding of Spring Boot's own auto-configuration properties (`server.port`, `spring.datasource.*`, …) | HAPI's auto-configuration binds them at startup, so an invalid `server.port` fails HAPI; here they are loaded and exposed only (config.unknown.004), except `spring.elasticsearch.*`, which a starter condition binds (config.gate.024) | each consuming change, with this change's binder |
| HAPI's startup failures after the configuration layer accepts a case: the record's 89 `application_failures` of 799 cases, all but F-24 (config.gate.026-c, -d, in scope) (a `null` search prefetch threshold, a custom content path that is not a valid URI, Actuator's strict read of `spring.main.cloud-platform`, an e-mail sender without a host, Elasticsearch unreachable or without hosts, a blank package id or version at IG load, no `FhirContext` without a version gate, `mcpCdsBridge` without a CDS Hooks registry, the bean cycle without `spring.main.allow-circular-references: true`, a class not on the class path, an invalid auto-version path, a non-positive page size, a missing binary-storage directory or bean, a blank tester base URL, the MDM provider without the MDM gate, `server.port` conversion, an unreachable database) | they arise from wiring or an external subsystem, not from the configuration layer (owner ruling of 2026-11-23); `frevo-config effective` reports the configuration layer's result for them, which is the probe's record | the change named per group in design.md section 7 (`add-server-skeleton`, `add-store-transactions`, `add-subscriptions-resthook`, `add-store-binary-and-offload`, `add-search-fulltext`, `add-search-core`, `add-tester-ui`, `add-package-install`, `add-store-schema`, `add-mdm`, `add-mcp`, and, as proposed for the owner, `add-observability` for F-23) |
| The Tomcat variant of the image (`catalina.properties`, `server.xml`, JNDI, servlet init parameters) | a deployment form, not a configuration source of the default (distroless) image the harness pins | none |
| Re-reading configuration while running | Spring Boot does not reload `@ConfigurationProperties` in the starter either | none |

## Target crate

`frevo-config` only, the crate `tasks/graph.yaml` names for this change. The
`frevo-config effective` binary lives in it. `harness/config-roundtrip/` is
test infrastructure. No PostgreSQL schema change.

## Risks

1. **The probe's jars were not the image's.** Spring Boot's binder and
   SnakeYAML's resolver define most of the behaviour. The probe used jars from
   a local Maven cache whose versions follow the starter's `pom.xml`
   (`spring_boot_version` 3.5.14, `pom.xml:22`; the parent's 3.5.15 is
   overridden), with the Spring Framework 6.2.18 that Boot 3.5.14's BOM
   declares. Task 1 read the versions out of the image: `spring-boot` 3.5.14
   and `snakeyaml` 2.4 as expected, but `spring-core`, `-beans`, `-context`,
   `-aop` and `-expression` **6.2.19**, `slf4j-api` 2.0.16 (not 2.0.17) and
   no `spring-jcl` jar. The owner ruled on 2026-11-22 that **Spring
   Framework 6.2.19 is the reference**, because it is what HAPI 8.12.0's image
   runs; Spring Boot 3.5.14 and SnakeYAML 2.4 are unchanged. The residual
   risk is a 6.2.18-to-6.2.19 difference the cache probe could not show: the
   oracle's record, taken against 6.2.19, is the standard, so any such
   difference already shows up as a recorded result, and `reference/` was
   re-pinned to `v6.2.19` in #40 (task 5).
2. **The probe ran on Windows.** Environment-variable names are
   case-insensitive there. The first draft expected the lower-case
   `hapi_fhir_default_page_size` not to bind on Linux; the oracle's Linux run
   shows that it does, because Spring Boot 3.5.14 looks up lower-case
   environment forms too, and only mixed case does not bind (config.env.004,
   finding O-2). Linux semantics, as ruled, are therefore HAPI's recorded
   ones.
3. **Faithful parity reproduces hazards.** The split between named reads and
   binding (config.read.005, config.gate.003, .006, .007), request-logger
   templates expanded from the environment (config.placeholder.009), and a
   silently ignored `error_level` are HAPI's behaviour and the constitution
   says to match it. Each is a `DEBT` entry, not a flag (`DEBT-0022` to
   `DEBT-0026`, [`register-entries.md`](register-entries.md)).
4. **This is a small Spring Boot.** The binder's rules are many and
   individually odd (an empty value keeps an `Integer`'s default but empties a
   `List`; a scalar where an object is expected is ignored only if some other
   source has keys beneath it). The descriptor tables and the probe's case
   list are what keep it honest; the whole-surface round-trips
   (config.key.005-.007) are what catch a missed key.
5. **The parity denominator moves** (`keys.md` section 7); the inventory is
   corrected on a `chore/*` branch before this change archives (task 6).

## Decisions

Every question the first draft left open was decided on 2026-11-22, either
explicitly by the owner or by the standing rulings (HAPI's behaviour wins; no
speculative flag; no `DEV` entry for matching HAPI). No open question remains.
The numbers are those of the first draft, kept so that review history stays
readable.

| # | Question | Decision | Source | Scenarios | Register |
|---|---|---|---|---|---|
| 1 | Observable surface | `frevo-config effective` prints the effective configuration as JSON; `hapi.fhir.subscription.email.password` is redacted | owner | config.dump.001-.006 | none (a diagnostic command, not a configuration key) |
| 2 | Non-packaged `classpath:` locations | first ruled "fail loudly"; revised by the coordinator's direction after review finding 8 to match HAPI: `classpath:` is the packaged files, then the image's fixed `/app/extra-classes/` directory, no setting; a resource in neither fails with the `does not exist` report | owner, then coordinator direction 2026-11-22 | config.source.017, .030 | none (HAPI-matching) |
| 3 | Hazards that parity reproduces | reproduce them exactly | standing ruling | config.read.005, config.gate.003, .006, .007, config.placeholder.009, config.relaxed.004, config.unknown.005 | `DEBT-0022` to `DEBT-0026` |
| 4 | Keys this build does not act on yet | silent, exactly as HAPI: bound and reported, no warning | standing ruling | config.unknown.007 | none |
| 5 | Pinning the Spring sources | on a `chore/*` branch, as a prerequisite task, not in this change | standing ruling | — | none |
| 6 | Java system properties | honour `-D` tokens of `JAVA_TOOL_OPTIONS` and `JDK_JAVA_OPTIONS` with the JVM's quoting, and provide the JVM's own system properties with the image's values | standing ruling, coordinator direction | config.source.019, .023-.025, config.placeholder.012, .013 | none |
| 7 | `configtree:`, `.xml`, `on-cloud-platform` | fail loudly on `configtree:` and `.xml`; `on-cloud-platform` documents for a real platform never activate (`none` matches HAPI since 2026-12-16) | owner | config.source.020, config.profile.014 | `DEV-0031` (the same entry as 2) |
| 8 | Environment-variable case | Linux semantics as the oracle records them: all-lower-case names bind, mixed case does not (finding O-2) | standing ruling; owner ruling 2026-11-22 on O-2 | config.env.004 | none |
| 9 | Failure report text | HAPI's failure output verbatim for the analysis block or exception chain (Java type names included) and the config-related `WARN`/`INFO` lines, on standard output; no Java stack frames, no logback status line and no other log line (startup info, Tomcat, servlet context, components) | standing ruling; owner ruling 2026-11-22 (`DEV-0033` approved, scope extended the same day, and to logback's status lines on O-1) | config.error.002, .007-.010, config.dump.006, config.oracle.003 | `DEV-0033` |
| 10 | Two non-kebab spellings in one source | fail to start, naming both spellings and their origins | owner (2026-11-22; extended to named reads, gate conditions and the `spring.application.json` lookup, approved 2026-12-18) | config.relaxed.007, config.args.014 | `DEV-0032` |
| 11 | Inventory denominator | corrected on a `chore/*` branch before archiving, as a prerequisite task | standing ruling | config.key.011 | none |
| 12 | Non-`hapi.fhir` keys | loaded through the same pipeline and exposed to reads; typed binding left to the consuming changes | standing ruling | config.unknown.004 | none |
| 13 | YAML parser | ADR 0007 option A: `yaml-rust2` event parser plus Frevo's own SnakeYAML 1.1 resolver; the unused `serde_yaml_ng` workspace entry is dropped | owner (ADR accepted 2026-11-22) | config.yaml.* | ADR 0007 |
| 14 | README's `-e "--spring.config.location=…"` | match HAPI as the oracle records it: the variable is applied as the location (finding O-3; the first draft's "ignored" was wrong) | standing ruling; owner ruling 2026-11-22 on O-3 | config.env.014 | none |

### Review of 2026-11-22 (13 findings) and the coordinator's direction

| Finding | Resolution | Scenarios |
|---|---|---|
| 1 `scheduling_disabled` | added as the thirteenth read and a case-sensitive gate; wired by `add-jobs-engine` and `add-subscriptions-resthook` | config.read.001, .008, config.gate.001, .021 |
| 2 JVM system properties | the JVM's standard properties, `PID` and the image's `loader.path` are a source and resolve in placeholders, with the image's values as the oracle records them; they count for the tester gate | config.placeholder.012, .013, config.gate.022 |
| 3 `spring.application.json` | as an argument and as a system property, with rank and origin | config.args.008, .009 |
| 4 JVM option quoting | the JVM's quoting, and its stderr notices | config.source.023, .024, .025 |
| 5 profile validation and keys | measured messages and forms | config.profile.015-.018 |
| 6 `--=x`, `--`, `a=b` | measured | config.args.010-.012 |
| 7 location syntax | profile variants of named files, `[.ext]` hints, directory imports, wildcards | config.source.026-.029 |
| 8 `/app/extra-classes/` | part of `classpath:` as in HAPI (fixed path, no setting); `DEV-0031` narrowed; the oracle runs the image's launcher | config.source.017 (rewritten), .030, config.oracle.001 |
| 9 setter-less derived properties, `packageContents` | bound as HAPI binds them | config.unknown.008, config.key.009, .012 |
| 10 `ElasticsearchProperties` | a tenth descriptor, with `Duration` | config.gate.020 (rewritten), .024, config.unknown.004 |
| 11 `cr.enabled: yes` | corrected: the quoted text turns the gate off, the YAML boolean turns it on | config.gate.006 (rewritten), .023; `DEBT-0022` replacement text |
| 12 failure output | measured with the starter's `logback.xml`: standard output, log header lines, failure analysis or `Application run failed` by kind; `config.gate.005` is HAPI's `NullPointerException` (since the re-record, wrapped in the component scan's `BeanDefinitionStoreException`); `config.placeholder.011` is the condition's own failure for three keys and a binding failure for five | config.error.002 (rewritten), .007-.010, config.dump.006, config.gate.005, config.placeholder.011, config.yaml.003, .016, config.args.007, config.profile.012 (rewritten) |
| 13 untestable text | the escape and the fixture are in the change | config.properties.004, config.yaml.016 (rewritten), `probe/fixtures/` |

### Oracle findings of 2026-11-22 and the owner's rulings

The oracle-builder's first full `config-roundtrip` run raised thirteen
findings (O-1 to O-13) and three test contracts (`tasks/blockers.md`, entry
of 2026-11-22). The owner ruled the same day:

| Item | Ruling | Scenarios and text |
|---|---|---|
| Recording blocked by Spring Framework 6.2.19 | 6.2.19 is the reference; Boot 3.5.14 and SnakeYAML 2.4 unchanged | Risk 1, design.md section 2, oracle.001, task 5 |
| Probe build | compiled with `javac` in a Docker build stage against the image's own `WEB-INF/lib` and classes; no Maven `pom.xml` | design.md section 7, task 1 |
| O-1 logback status lines | stripped and counted by the harness; Frevo writes none; `DEV-0033` extended | config.dump.006, .error.007, .error.009, .oracle.003; `register-entries.md` |
| O-2, O-3 | follow HAPI: lower-case names bind on Linux; a variable named `--spring.config.location` is applied | config.env.004, .014; design.md section 3.4 |
| O-4, O-5 | quote the recorded Jackson cause lines and the unprefixed, indented SnakeYAML lines | config.args.007, .009, config.yaml.003, .016, config.error.007 |
| O-6 | state the no-version failure and the version-set variant, as recorded | config.source.007, .009, .010, .011, .013, config.key.001, .003 |
| O-7 | the gate site names were the probe's choice; superseded: the real `Application` is now recorded (below) | config.placeholder.011; design.md section 7 |
| O-8 | the identity hash of `Bindable@<hex>` is masked on both sides | config.collection.002, config.oracle.002, .003 |
| O-9 | compared the bean-creation wrapper only through `Error creating bean with name`; superseded: HAPI's bean names are now recorded and compared in full (below) | config.unknown.005, .008, config.oracle.003 |
| O-10 | reworded: `4.0`/`4.0.1` fail to bind first | config.gate.002 |
| O-11 | 220 inventory rows | config.key.011 |
| O-12, O-13 | clarifying notes | config.relaxed.007, config.key.007 |
| Test contracts | accepted: `FREVO_CONFIG_TEST_ROOT` (test-only), embedded copies in `crates/frevo-config/packaged/`, binary target `frevo-config` | design.md section 11 |

No scenario was added or removed; the count stays 232.

### Fourth review (`831c5ba`) and the re-record from HAPI's real `Application`

The review found that refresh-time failures in the record were the probe's,
not HAPI's (finding 1), that Jackson's location line was dropped as a frame
(finding 2), and that `DEV-0033`'s status-line extension was not yet in
`docs/deviations.md` (finding 3). The lead ruled on 2026-11-22 that the HAPI
reference is the image's real `Application`, with no `DEV` entry; the
oracle-builder re-recorded (`tasks/blockers.md`, entry "re-recorded from
HAPI's real `Application`"), and the delta was rewritten to the record:

| Item | Resolution | Scenarios and text |
|---|---|---|
| Finding 1a, `AppProperties` binding | the `WARN` exception is the component scan's `BeanDefinitionStoreException` naming `PartitionModeConfigurer.class`; no `INFO` line | config.error.008 (per-kind table), config.error.002, config.dump.006, config.collection.002 |
| Finding 1b, no version | `WARN` and first exception line name `FhirServerConfigDstu2.class`, then `Caused by:` the `NullPointerException`; no `INFO` line; "fails as config.gate.005 does" redefined | config.gate.005, the notation comment, config.source.007, .009, .010, config.key.001, config.env.014 |
| Finding 1c, strict placeholders | three keys fail strictly with a three-line chain and the `INFO` line; five fail the lenient binding first, as config.error.002 | config.placeholder.011, config.read.007 |
| Finding 1d, 1e, CQL beans | bean names `cqlProperties`, `cqlData`, `cqlTerminologyProperties`; descriptions with `$$SpringCGLIB$$0`; `INFO` line present; the delta's `CrProperties` wrapper removed | config.unknown.005, .008 |
| `spring.elasticsearch.*` | `WARN` naming `ElasticsearchBootSvcImpl.class`, then the `INFO` line | config.gate.024 |
| Finding 2 | Jackson's ` at [Source: …]` line quoted; a frame is tab-led only, including `\t... N common frames omitted` | config.args.007, .009, config.error.007, .009, config.oracle.003 |
| Comparison rules without a cause | the `WARN`/`INFO` logger field is compared; the bean-creation wrapper is compared in full; the `Bindable@<hex>` mask stays | config.oracle.003 |
| Two runners | stated, with the record's `runner` fields | config.oracle.001 |
| Not in the record | a binding failure of `CrProperties`, `CareGapsProperties`, `CqlCompilerProperties`, `CdsHooksProperties`; an unresolvable placeholder in the five other reads; the order of several refresh-time failures in one configuration | owed by task 2 before task 3; recorded on 2026-11-23 and stated in config.error.008 and config.read.007 (below) |
| Also corrected | the `x.txt` cause of config.source.020; the action line of config.source.016; the full reason of config.placeholder.007; the status-line counts (23 of 419 runs have none on standard error); the notation comment's list of how each location-replacing case sets the version | config.source.020, .016, config.placeholder.007, config.dump.006, the notation comment |
| Finding 3 | the `DEV-0033` replacement text in `register-entries.md` is updated (frames, Jackson line, logger field, status-line counts); appending it to `docs/deviations.md` is the coordinator's | `register-entries.md` |

No scenario was added or removed; the count stays 232.

### Fifth review (`71965e8`): every case on the real `Application`

The review found that the record measured only one direction (finding 1: a
probe exit 0 was labelled HAPI's result without checking that HAPI starts)
and that config.read.007 sent five reads out of scope while every other
artifact said they were owed (finding 2). The oracle-builder ran every case
on both runners and recorded task 2's owed cases (`tasks/blockers.md`, entry
of 2026-11-23); 445 cases, 66 of them in the new `application_failures`.
The owner ruled on 2026-11-23 how to classify them: failures in the
configuration layer are in scope, failures of wiring or of an external
subsystem after the configuration layer accepts are owed by the subsystem's
change.

| Item | Resolution | Scenarios and text |
|---|---|---|
| Finding 1, meaning of a probe exit 0 | the configuration layer accepts the case; it says nothing about whether HAPI starts; the `application` member and `application_failures` are described | config.oracle.001, the notation comment, design.md section 7 |
| Finding 1, the 66 cases (F-1 to F-20) | each group classified with its owning change; every group is a wiring or subsystem failure, so all are out of scope and the scenarios keep the configuration layer's THEN clauses | design.md section 7, "Cases the probe passes and the real `Application` does not start"; "Out of scope" below |
| F-20, the bean cycle without the packaged file | the class-default THEN clauses are the binder's output for sources that do not set `spring.main.allow-circular-references: true`, not the configuration of a running HAPI server; `add-server-skeleton` decides whether Frevo's server refuses to start the same way | the notation comment, design.md section 7 |
| Finding 2, the five other reads | recorded: each fails strictly, never the lenient binding, with the `WARN` and `INFO` lines as recorded; `scheduling_disabled` fails after HAPI's JPA layer starts, and is still in scope because the probe rejects it too | config.read.007, config.error.008, config.error.007 |
| The four other properties beans | `crProperties`, `careGapsProperties`, `cqlCompilerProperties`, `cdsHooksProperties` in the `WARN` line, the `INFO` line present, no CGLIB suffix; `hapi.fhir.cr.caregaps: abc` does not fail | config.error.008 |
| Failure order | no version, then `AppProperties` binding, then `spring.elasticsearch.*` binding, then strict placeholders, then properties-bean binding; file order irrelevant; only recorded pairs stated | config.error.008, design.md section 6a |
| Review note, logger field | the record keeps it (`run.py` `mask`); config.oracle.003 unchanged; the Rust tests' mask is fixed in task 3 | config.oracle.003, design.md section 7, tasks.md task 3 |

No scenario was added or removed; the count stays 232. Every new case maps
to an existing ID: the 21 `config.error.008-*` cases cover config.error.008
and the five `config.read.007-*` cases cover config.read.007.

### Sixth review (`c74a00c`): the version suffix

The review's one finding: config.read.007 and config.error.008 fixed the
`custom-bean-packages: ${nope}` and `scheduling_disabled: ${nope}` outputs as
`R4` text, while HAPI names the active version's classes. The oracle-builder
recorded the eight cases `config.read.007-{e,f}-{dstu2,dstu3,r4b,r5}` on the
real `Application` (`tasks/blockers.md`, entry of 2026-12-16); the record has
453 cases, `application_failures` unchanged at 66, `runner_disagreements`
`[]`, `self_test` 0 differing.

| Item | Resolution | Scenarios and text |
|---|---|---|
| Finding 1, version-dependent names | `FhirServerConfig<V>` (`WARN` line, first exception line) and `'mySystemDao<V>'` (three `Caused by:` lines), `<V>` = `Dstu2`, `Dstu3`, `R4`, `R4B`, `R5` for the read `DSTU2`, `DSTU3`, `R4`, `R4B`, `R5`, each quoted from the record; every other line is the same at every version; the WHEN names the version cases | config.read.007, config.error.008 (custom-bean-packages row), design.md section 2 ("The version suffix …") and section 6a |
| Finding 1, task 2's statement | taken back and restated: the eight cases are recorded, and the oracle-builder's scan found no other configuration-dependent fixed text | tasks.md task 2 (not ticked) |
| Note, the 2026-11-23 owner rule only in this change's prose | recorded in `tasks/blockers.md` (entry of 2026-12-16, "the owner rule of 2026-11-23, recorded"), with each group's owing change; the graph notes are added by the lead's chore PR or, failing that, task 25 | `tasks/blockers.md`; tasks.md task 25 |
| Note, `DEBT-0022` | its cost now names F-15 (`add-mdm`) and F-16 (`add-store-binary-and-offload`) as start-up failures of the split; "HAPI starts in every one of these cases" becomes "HAPI's configuration layer accepts" | `docs/tech-debt.md` and `register-entries.md` (same text) |
| Note, "design.md section 7" after archive | every pointer into `design.md` in the delta is rewritten to the archived path, as task 26 already does for `keys.md` | tasks.md task 26 |
| Note, unrecorded combinations | unchanged: config.error.006 requires naming at least one failure; only recorded cases are graded | none |
| Record count | config.oracle.001's "66 cases in the record of 445" is now "of 453" | config.oracle.001 |

No scenario was added or removed; the count stays 232. The eight new cases
cover config.read.007.

## Registers this change touches

The append-ready text is in [`register-entries.md`](register-entries.md); the
coordinator appends it, because the proposer writes nothing outside this
directory.

- `docs/deviations.md`: `DEV-0031` (unsupported configuration location kinds
  and `on-cloud-platform`; **replacement text** in `register-entries.md`,
  narrowed after finding 8), `DEV-0032` (two non-kebab spellings of one
  property in one source; extended to named reads, gate conditions and the
  `spring.application.json` lookup, approved by the owner on 2026-12-18 and
  applied), and `DEV-0033` (failure output keeps
  only the config-related lines; approved by the owner on 2026-11-22 and
  registered; **replacement text** in `register-entries.md` for the scope
  extended the same day, now also covering logback's status lines, O-1).
- `docs/tech-debt.md`: `DEBT-0022` (**replacement text**, finding 11) and
  `DEBT-0023` to `DEBT-0026` (unchanged).
- `docs/provenance.md`: one row per ported starter, hapi-fhir and
  clinical-reasoning file and for the three packaged YAML files (task 24).
