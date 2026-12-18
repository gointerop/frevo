# Tasks — `add-config-application-yaml`

Ordered. Each is roughly half a day and independently verifiable. Every task
that changes behaviour names the scenario IDs it satisfies, per
`openspec/config.yaml` `rules.tasks`.

**Role boundaries.** Tasks 1 to 3 are `oracle-builder` work (tests and
`harness/**`). Tasks marked **[chore]** cannot be done on this branch: they
touch `reference/**`, `harness/scripts/**` or `docs/adr/**` on a `chore/*`
branch, and each is an owner checkpoint. Tasks 7 onward are `implementer`
work in `crates/frevo-config/**`. No task after 3 starts before its scenarios
have failing tests, and no file under `crates/` is edited before `review.md`
reads `APPROVED`.

**Decisions.** Every question of the first draft was decided on 2026-11-22
(proposal.md, "Decisions"); no task waits on one.

---

## Phase A — the oracle and the failing tests

- [x] **1. Build the `config-roundtrip` HAPI side.** `harness/config-roundtrip/`
  per design.md section 7: the probe, compiled with `javac` in a Docker build
  stage against the image's own `WEB-INF/lib` and `WEB-INF/classes` (no Maven
  `pom.xml`; owner ruling of 2026-11-22), with the getter-to-path
  dumper of config.dump.002 (including the derived-getter exclusions and the
  `CqlTerminologyProperties` flattening of design.md section 8, and the
  password redaction of config.dump.005), the starter's condition classes
  evaluated as the gates of config.gate.001, and the named reads of
  config.read.001. Build it into a container `FROM
  hapiproject/hapi:v8.12.0-2@sha256:0ff86aac…`, with its classes in
  `/app/extra-classes/`, and run it with the image's own launcher
  (`PropertiesLauncher`, the ENTRYPOINT's `-Dloader.path`) so the class path,
  its order, `/app/extra-classes/` and the packaged `logback.xml` are HAPI's
  (config.oracle.001); capture standard output and standard error
  separately; record `System.getProperties()` for design.md section 3.6;
  assert that no `WEB-INF/lib` jar carries
  `application*.{properties,xml,yml,yaml}` or `config/application*`; fail the
  build if
  `spring-boot`, `spring-core` or `snakeyaml` in that directory is not
  3.5.14, 6.2.19, 2.4 (proposal Risk 1; Spring Framework 6.2.19 is the
  reference by the owner's ruling of 2026-11-22). Extract the three packaged YAML files
  from the war and assert them byte-equal to the copies Frevo embeds
  (config.source.001). Self-test: two runs, identical output
  (config.oracle.001, .002).
- [x] **2. Write the case corpus and record HAPI's results.** One case
  directory per scenario with a configuration (`files/`, `env`, `args`,
  `covers:` tags), including the fixture `config.yaml.016.yaml` and the
  `requestVerb` case; generate `all-keys.yaml`, `all-keys.env` and
  `all-keys-kebab.yaml` from `keys.md` (config.key.005-.007) with a
  non-default value for every bound key and every generic map-entry field;
  add the cases whose recorded HAPI result settles a clause: lower-case and
  mixed-case environment names on Linux (config.env.004), an environment
  variable named `--spring.config.location` (config.env.014), and the
  `JAVA_TOOL_OPTIONS`/`JDK_JAVA_OPTIONS` precedence (config.source.023), the
  `/app/extra-classes/` class-path order (config.source.017, .030), and every
  failure output of config.error.002 and .007-.010 with its exact log lines.
  The fixtures in `probe/fixtures/` are copied verbatim. Record
  `hapi-8.12.0-results.json` with the image digest. Implement the comparison
  of config.oracle.003 and .004, and the coverage check of config.oracle.005.
  Any recorded HAPI result that contradicts a THEN clause in the spec delta
  is written to `tasks/blockers.md` and the delta is corrected before task 3
  (findings O-1 to O-13 of 2026-11-22, folded into the delta the same day;
  proposal.md, "Oracle findings of 2026-11-22 and the owner's rulings").
  Every case the probe fails is recorded from the unchanged image's own
  `Application` (config.oracle.001, two runners; done, and folded into the
  delta after the fourth review). After the fifth review every case also
  runs on the real `Application` (the `application` member and
  `application_failures`, config.oracle.001; the 66 failures are classified
  in design.md section 7, all out of scope), the logger field is kept in
  `config_lines`, and the 26 owed cases are recorded (21
  `config.error.008-*`, five `config.read.007-*`) and stated in
  config.error.008 and config.read.007 (`tasks/blockers.md`, entry of
  2026-11-23). The sixth review found the `custom-bean-packages` and
  `scheduling_disabled` outputs of config.read.007 version-dependent; the
  eight cases `config.read.007-{e,f}-{dstu2,dstu3,r4b,r5}` were recorded on
  2026-12-16 (453 cases, `self_test` 0 differing; `tasks/blockers.md`, entry
  "the eight read.007 version cases are recorded") and are stated in
  config.read.007 and config.error.008 as `FhirServerConfig<V>` and
  `mySystemDao<V>`. With them, every case the delta states is recorded, and
  that entry's scan found no other configuration-dependent text fixed in
  the delta; no record gap is known to remain. What is still owed is in `crates/frevo-config/tests/`, which the hook locks while
  `review.md` reads `CHANGES_REQUESTED`, and moves to task 3: items 1 to 5
  of the 2026-11-22 entry and item 6 of the 2026-11-23 entry.
- [x] **3. Write the failing Rust tests.** `crates/frevo-config/tests/`, one
  file per area, every scenario tagged `// covers: config.<area>.<nnn>`:
  each config case runs `frevo-config effective` in a temporary directory
  with the case's files, a cleared environment plus the case's variables
  and `FREVO_CONFIG_TEST_ROOT` (design.md section 11), and its arguments,
  and compares the document (or the failure report and exit
  status) with the recorded HAPI result. Scenarios with no HAPI counterpart
  (config.dump.*, config.unknown.007, config.perf.*) assert the spec text
  directly. `harness/scripts/scenario-coverage.sh --change
  add-config-application-yaml` reports 0 uncovered. The test edits the
  oracle-builder could not make while `review.md` read `CHANGES_REQUESTED`
  (`tasks/blockers.md`, entry "re-recorded from HAPI's real `Application`",
  items 1 to 5: the tab-led frame rule in `tests/common/mod.rs` and
  `tests/error.rs`, the config.oracle.003 sample, the config.oracle.001
  runner assertions, and the THEN-clause tests; and entry "every case on
  HAPI's real `Application`", item 6: `config_lines` keeps the `WARN`/`INFO`
  logger field on the Frevo side, per config.oracle.003) are part of this
  task, together with tests for the extended config.error.008 (the 21
  `config.error.008-*` cases), the rewritten config.read.007 (the five
  `config.read.007-*` cases and the eight version cases
  `config.read.007-{e,f}-{dstu2,dstu3,r4b,r5}`, each asserting its
  `FhirServerConfig<V>` or `mySystemDao<V>` name) and config.oracle.001's `application` member
  and `application_failures`. Item 7 of the 2026-11-23 entry needs no test
  change: no probe-passing scenario was rewritten to a HAPI failure, so
  every such case is still graded on the probe's document.
  Done on 2026-12-16 after `review.md` read APPROVED: every test fails
  against the unimplemented crate except the three record checks
  (config.oracle.002, .005, key.011's inventory check), and under the replay
  stand-in only the eight tests with no HAPI counterpart fail (source.001,
  placeholder.012, profile.014, relaxed.007, source.020, config.perf.*);
  `tasks/blockers.md`, entry "RESUME POINT step 4 done".

## Phase B — prerequisites outside this branch

- [x] **4. [chore] ADR 0007.** Accepted by the owner on 2026-11-22 (option
  A). The owner moves
  [`adr-0007-yaml-event-parser.md`](adr-0007-yaml-event-parser.md) to
  `docs/adr/0007-yaml-event-parser.md`; add `yaml-rust2` to
  `[workspace.dependencies]`, remove `serde_yaml_ng`, and confirm
  `cargo deny check` passes. Blocks task 7.
  Done: the ADR is at `docs/adr/0007-yaml-event-parser.md` (#39);
  `yaml-rust2 0.13.2` (`default-features = false`) is in
  `[workspace.dependencies]`; `serde_yaml_ng` was never added; `cargo deny
  check` reports advisories, bans, licenses and sources ok, after `serde`
  1.0.229 (yanked), `serde_json` 1.0.154 (RUSTSEC-2026-0649, -0650, -0659)
  and `pin-project-lite` 0.2.17 (yanked) were updated in `Cargo.lock`.
- [x] **5. [chore] Pin the Spring sources** — `spring-projects/spring-boot`
  `v3.5.14`, `spring-projects/spring-framework` `v6.2.19`, SnakeYAML
  `snakeyaml-2.4` — in `reference/PINS.md` and `reference/clone.sh`, on a
  `chore/*` branch (ruling of 2026-11-22). #38 pinned Spring Boot, SnakeYAML
  and Spring Framework at `v6.2.18`; the owner ruled on 2026-11-22 that the
  reference is 6.2.19, the version the pinned image ships, and #40 moved the
  Spring Framework pin to `v6.2.19` (`6214eae8…`). Done; a prerequisite
  recorded here, not work of this change.
- [x] **6. [chore] Correct the inventory.** Fix
  `harness/scripts/gen-inventory.py` to read bean properties (getters and
  setters) instead of fields, to see `TerminologyServerClientSettings` and
  `PackageInstallationSpec`, and to stop reading YAML comments and splitting
  list values; regenerate `docs/inventory.md` and `docs/inventory-totals.json`;
  the result must match `keys.md` sections 5 to 7 (ruling of 2026-11-22: a
  `chore/*` branch before archive). Blocks archiving, not implementation.
  #39 corrected `docs/inventory.md` and `docs/inventory-totals.json` by hand
  (220 configuration rows, config.key.011); the generator fix is still owed.

## Phase C — implementation

- [x] **7. YAML events, YAML 1.1 resolution and flattening.** Event adapter
  over the ADR 0007 parser; node tree with anchors, aliases and `<<` merge;
  duplicate-key rejection with both positions; the SnakeYAML 2.4 resolver
  table without timestamps; Spring `YamlProcessor` flattening; value origins.
  Satisfies config.yaml.001-.016.
  Done in `crates/frevo-config/src/yaml/` (`frevo_config::yaml::load`), with
  unit tests per scenario; every YAML file of the `config-roundtrip` corpus
  loads, and the two YAML failures (config.yaml.003, .016) print HAPI's
  recorded lines. The scenario tests in `tests/yaml.rs` run through the
  `frevo-config effective` binary and pass once task 20 exists. Residual
  scanner differences (yaml-rust2 scans YAML 1.2) are listed in
  `src/yaml/events.rs` for the oracle.
- [x] **8. Java number and boolean text.** Rendering of YAML ints, big ints,
  floats (JDK 21 `Double.toString` layout over shortest digits) and booleans
  as `String` values. Satisfies config.yaml.004-.006, config.coerce.013,
  config.coerce.023.
  Done in `src/java_text.rs` (`double_to_string`) and `src/value.rs`
  (`JavaValue::to_java_string`), with unit tests per scenario in
  `src/yaml/mod.rs` and `src/java_text.rs`. Checked against JDK 21.0.13's
  `Double.toString` over 633,073 doubles (random bit patterns, every binade
  edge, powers of ten and their neighbours, small decimals): 0 differ. The
  check found that Rust's shortest digits break a tie between two shortest
  candidates upwards where Java takes the even digit (121 of the 633,073,
  for example `-2.1198642986157812E11`); the digits are now rounded half to
  even from the exact expansion.
- [x] **9. Properties files.** `OriginTrackedPropertiesLoader` syntax:
  separators, comments, escapes, continuation, `#---` documents, origins.
  Satisfies config.properties.001-.007.
  Done in `src/properties.rs` (`frevo_config::properties::load`), with unit
  tests per scenario; the scenario tests in `tests/properties.rs` run through
  the `frevo-config effective` binary and pass once task 20 exists. Ported as
  Spring Boot 3.5.14 reads it, including what the delta does not state: `!---`
  also separates documents, a separator right after a comment line with the
  same prefix is a comment, a comment right after a separator reopens the
  document before it, `name[]=a,b` expands to `name[0]`, `name[1]`, the file
  is read as ISO-8859-1, and a malformed `\u` escape (also one read by the
  separator check in a comment's first characters) fails with
  `IllegalStateException: Malformed \uxxxx encoding.`
- [x] **10. Property sources and name mappers.** Command-line arguments
  (repeats joined, bare `--name`), `SPRING_APPLICATION_JSON`, the environment
  with both mappers on a case-sensitive environment, the uniform-form name
  model, kebab-first lookup within a source, the ambiguity failure of
  config.relaxed.007 (`DEV-0032`), the system-properties source (the JVM's
  own properties per design.md 3.6, then the `-D` tokens of
  `JAVA_TOOL_OPTIONS` and `JDK_JAVA_OPTIONS` with the JVM's quoting, and the
  JVM's notices), `spring.application.json` from any source, and the
  argument parser's `--=x`, `--` and `a=b` rules. Satisfies
  config.env.001-.014, config.args.001-.012, config.relaxed.001-.003,
  .005-.008, config.source.023-.025.
  Done in `src/name.rs` (`ConfigurationPropertyName`) and `src/sources/`:
  - `args.rs`: the arguments;
  - `json.rs`: Jackson 2.21.6 and Spring's flattening;
  - `jvm.rs`: system properties, JVM options and notices;
  - `mapped.rs`: the mappers, relaxed lookup and `DEV-0032`;
  - `java_hash.rs`: Java `HashMap` name order;
  - `mod.rs`: `assemble`.

  Unit tests check recordings of Jackson, Spring's mappers and `System.getenv()`
  (`src/sources/testdata/`) and the record's system properties. The scenario
  tests pass once task 20 exists; config.env.013 is integration-only. HAPI
  behaviour the delta does not state is listed in `tasks/blockers.md` (task 10
  findings): relaxed `spring.application.json`, `_JAVA_OPTIONS`, JSON ranked
  below the arguments, and `HashMap` name order.
- [x] **11. Config data locations and imports.** Default locations and
  wildcard subdirectories, `location`, `additional-location`, `import` (from
  sources and from documents, relative resolution), `name`, `optional:`,
  extension precedence, `classpath:` as the embedded files (from
  `crates/frevo-config/packaged/`, byte-identical to
  `harness/config-roundtrip/packaged/`) then `/app/extra-classes/`, absolute
  paths beneath `FREVO_CONFIG_TEST_ROOT` when it is set (design.md section
  11), profile variants of named files, extension hints,
  directory imports, one-level wildcards, the not-found and
  unsupported-location failures including `configtree:` and `.xml`
  (`DEV-0031`). Satisfies config.source.001-.022, .026-.030.
  Done in `src/config_data/` (`frevo_config::config_data::load`), a port of
  Spring Boot 3.5.14's `ConfigDataEnvironment` with its contributor tree,
  importer, resolvers and loaders. The packaged files are in
  `crates/frevo-config/packaged/` (`-text`). Unit tests load every
  `config.source.*` case of the record and compare the result with HAPI's: the
  raw values and profiles against its document, and the description, action or
  exception lines against its failure. The two `DEV-0031` cases are checked
  against that entry. The scenario tests in `tests/source.rs` need the
  `frevo-config effective` binary and pass once task 20 exists; config.source.001
  passes now.
  - Profiles are only `active` and `default`, which is what the profile variants
    need. Task 12 extends `src/config_data/profiles.rs`.
  - Placeholders in `spring.config.*` are task 13's (`src/config_data/bind.rs`).
  - HAPI behaviour the spec does not state, and three owner decisions, are in
    `tasks/blockers.md` ("findings from task 11").
- [x] **12. Profiles.** `active`, `include`, `group`, `default`; profile files
  and `on-profile` documents with `!`, `&`, `|` expressions; ordering; the
  invalid-in-profile-resource failure; `on-cloud-platform` never matching
  (`DEV-0031`); profile-name validation and `spring.profiles.validate`; the
  legacy `spring.profiles` key; profile-control keys in profile-specific
  files. Satisfies config.profile.001-.018.
  Done in `src/config_data/profiles.rs` (`Profiles`, `ProfilesValidator`,
  `CloudPlatform`, `Activate`, the `ProfilesParser` port) and
  `src/config_data/mod.rs` (included profiles, cloud-platform deduction), with
  unit tests; `src/config_data/tests.rs` loads every `config.profile.*` case
  of the record and agrees with HAPI's profiles, values and failure lines
  (config.profile.014 against `DEV-0031`). Validation runs before any
  profile-specific file is resolved. `on-cloud-platform: none` activates when
  no platform is detected, as HAPI does, by the owner's standing rule; the
  narrowing of `DEV-0031` and config.profile.014 it needs, and the HAPI
  behaviour the delta does not state, are in `tasks/blockers.md` ("findings
  from task 12"). The scenario tests in `tests/profile.rs` need the
  `frevo-config effective` binary and pass once task 20 exists.
- [x] **13. Placeholders.** Lenient and strict resolution, defaults, nesting,
  escaping, circular detection, `random.*`, the JVM's system properties.
  Satisfies config.placeholder.001-.013.
  Done in `src/placeholder/` (`parser.rs`: Spring Framework 6.2.19's
  `PlaceholderParser` and `PlaceholderResolutionException`; `random.rs`:
  `RandomValuePropertySource`; `mod.rs`: `PropertySources`, with the binder's
  lenient `resolve_placeholders` and the environment's strict `get_property`),
  and in `src/config_data/` (`bind.rs` resolves every `spring.config.*` and
  `spring.profiles.*` value before converting or splitting it; `mod.rs` ports
  `ConfigDataEnvironmentContributorPlaceholdersResolver`; `profiles.rs` reads
  `spring.profiles.active` and `.default` through the strict environment).
  Unit tests in `src/placeholder/tests.rs` load every `config.placeholder.*`
  case of the record and agree with HAPI's bound values, reasons, failure
  lines and named reads; config.placeholder.012 and .013 against the record's
  system properties. The scenario tests in `tests/placeholder.rs` need the
  binder, conversion, failure output and the `frevo-config effective` binary
  (tasks 14 to 20). HAPI behaviour the delta does not state is in
  `tasks/blockers.md` ("findings from task 13").
- [x] **14. Conversion.** Boolean, Integer, Long, String, enum (exact,
  lenient, boolean-to-`ON`/`OFF`, ordinal), comma lists, sets, empty handling,
  and every failure text the spec quotes, verbatim with Java type names.
  Satisfies
  config.coerce.001-.027.
  Done in `src/convert/` (`frevo_config::convert::convert`, `JavaType`,
  `Converted`, `ConversionError::reason` and `valid_values`; `number.rs`,
  `duration.rs`), with unit tests:
  - a recording of Spring Boot 3.5.14's own `Binder` over the pinned image's jars on
    JDK 21, 422 rows, all of which agree (`src/convert/testdata/`);
  - every `config.coerce.*` case of the record, its value or its `Reason:` and valid
    values.

  `src/descriptor.rs` holds the descriptor types for tasks 15 and 16 and the binder's
  contract for task 17. Task 13's question C was a real defect: profile names are now
  checked when they are applied to the environment (`Profiles::apply_to_environment`).
  The scenario tests in `tests/coerce.rs` need the binder and the `frevo-config
  effective` binary (tasks 17 and 20). HAPI behaviour the delta does not state, including
  the empty-value failure of primitive properties, is in `tasks/blockers.md` ("findings
  from task 14").
- [x] **15. Descriptor tables for `AppProperties`.** Every property, nested
  class and quirk of design.md section 5.1, with a provenance header naming
  `AppProperties.java` at `377e6eba` and stating it was modified. Satisfies
  config.key.001, .002, .008, .010 (the `AppProperties` part),
  config.collection.006, config.unknown.006.
  Done in `src/descriptor/app_properties.rs` (`APP_PROPERTIES` and the ten nested
  classes, the eight enum types), in `JavaBeanBinder`'s order, with
  `Quirk::ZeroIsNull`, the five getter-only collections, and the new
  `Quirk::ReportedAs` for `getRemoteTerminologyServicesMap`, which returns the
  field of the setter-only `remote-terminology-service`. Unit tests in
  `src/descriptor/tests.rs` compare the tables with
  `harness/config-roundtrip/schema.tsv` and with the record's class-default
  documents (`config.key.001-v`, `config.key.002`); all agree.
  `implementation-guides` refers to `src/descriptor/package_installation_spec.rs`,
  which has no properties until task 16. HAPI behaviour the delta does not state
  is in `tasks/blockers.md` ("findings from task 15").
- [x] **16. Descriptor tables for the other eight classes.** `CdsHooksProperties`,
  `CrProperties` (with `TerminologyServerClientSettings` from
  clinical-reasoning `ccba474a`), `CareGapsProperties`, `CqlProperties`,
  `CqlCompilerProperties`, `CqlRuntimeProperties`,
  `CqlTerminologyProperties`, `CqlData`, and `PackageInstallationSpec` from
  `hapi-fhir` `7ab4c7c7` (with `packageContents`), Spring Boot 3.5.14's
  `ElasticsearchProperties` with `Duration` conversion, the setter-less
  derived getters; enum constant lists for every enum-typed property.
  Satisfies config.key.003, .009, .010, .012, config.relaxed.004,
  config.unknown.005, .008, config.gate.024.
  Done in `src/descriptor/`: `cds_hooks.rs`, `cr.rs` (the seven `cr/` classes),
  `clinical_reasoning.rs` (`TerminologyServerClientSettings`, `RetrieveSettings`,
  `TerminologySettings`), `cql_translator.rs` (the three translator enums),
  `package_installation_spec.rs` (now with its thirteen properties) and `elasticsearch.rs`,
  each with its provenance header; `PROPERTIES_BEANS` and `ELASTICSEARCH_BEAN` in
  `src/descriptor.rs` name the beans and prefixes, and the new `Quirk::Flattens` reports
  `CqlTerminologyProperties`' four modes in place of its setter-only properties (design.md
  section 8). Unit tests in `src/descriptor/tests.rs` compare the tables with
  `harness/config-roundtrip/schema.tsv` and with the record's documents (`config.key.001-v`
  for all eight beans, `config.key.009`, `config.key.012`); all agree. HAPI behaviour the
  delta does not state is in `tasks/blockers.md` ("findings from task 16").
- [x] **17. The binder.** Design.md section 5.2: lookup, collections whole
  from one source, maps merged, objects created only when something beneath
  binds, scalar-for-object handling, setter-less check, index gaps, two beans
  on overlapping prefixes. Satisfies config.collection.001-.005,
  config.object.001-.005, config.unknown.001-.004, config.key.004-.007,
  config.dump.002.
  Done in `src/binder/`: `mod.rs` ports Spring Boot 3.5.14's `Binder`, `JavaBeanBinder`,
  `IndexedElementsBinder`, `CollectionBinder`, `ArrayBinder`, `MapBinder` and the two bind
  handlers the starter uses; `error.rs` holds `BindException`, `BindFailureAnalyzer`'s and
  `UnboundConfigurationPropertyFailureAnalyzer`'s analyses; `value.rs` holds the bound value
  tree and the document's `properties` member, with the password redaction of
  config.dump.005. `bind_all` binds `AppProperties` and `ElasticsearchProperties` as the
  starter's conditions do (no bind handler), then the other eight beans as
  `ConfigurationPropertiesBinder` does, in HAPI's creation order. Unit tests in
  `src/binder/tests.rs` bind every case of the record: all 335 cases HAPI starts that no
  deviation decides agree with HAPI's `properties` member by member, and all 63 that fail
  binding a properties object print HAPI's failure analysis line for line and fail in
  HAPI's bean; the five deviation cases follow `DEV-0031` and `DEV-0032`. Binding the
  packaged files plus `all-keys.yaml` takes a median of 1.2 ms (release build), within
  config.perf.001's 5 ms for load and bind; task 22 measures the workload. The scenario
  tests need the `frevo-config effective` binary (task 20). `src/config_data/bind.rs`
  still binds `spring.config.*` and `spring.profiles.*` while config data loads, before
  the sources are final. HAPI behaviour the delta does not state is in
  `tasks/blockers.md` ("findings from task 17").
- [x] **18. Named reads and gates.** The thirteen reads with their lookup
  rules and strict placeholders; the twenty-five gates with the starter's and
  HAPI's predicates, including `forVersionString`, the raw tester prefix scan
  over every enumerable source (system properties included), the
  `ElasticsearchProperties` bind and `scheduling_disabled`'s case-sensitive
  test. Satisfies config.read.001-.008, config.gate.001-.024,
  config.placeholder.011.
  Done in `src/startup/` (`frevo_config::startup::start`, `Reads`, `Gates`,
  `StartupFailure`; `conditions.rs`), with HAPI's startup order: the component
  scan's conditions by class path (strict reads, the `NullPointerException` of
  a missing version, `AppProperties` at `PartitionModeConfigurer`,
  `ElasticsearchProperties` at `ElasticsearchBootSvcImpl`), the custom bean
  packages inside `FhirServerConfig<V>`'s import, the binary-storage bean
  conditions, the eight properties beans, then `scheduling_disabled` with
  `mySystemDao<V>`; each failure carries HAPI's `WARN` exception and whether
  the `INFO` line follows. `src/binder/mod.rs` now binds in these steps
  (`bind_app_condition`, `bind_elasticsearch_condition`,
  `bind_properties_beans`), and `src/placeholder/mod.rs` adds
  `contains_property` and the environment's lenient resolution. Unit tests in
  `src/startup/tests.rs` agree with all 335 probe-started cases no deviation
  decides (`reads` and `gates`) and with all 90 refresh failures of the real
  `Application` (the `WARN` exception, the `INFO` line, and the exception lines
  or failure analysis). The scenario tests in `tests/read.rs`, `tests/gate.rs`
  and `tests/placeholder.rs` need the `frevo-config effective` binary (task
  20). HAPI behaviour the delta does not state is in `tasks/blockers.md`
  ("findings from task 18").
- [x] **19. Failure output and early exit.** Design.md section 6a: standard
  output, the logback console line form, the failure-analysis and run-failed
  forms per failure kind, the preceding `WARN` line with HAPI's exception
  text and the `INFO` line for exactly the kinds of config.error.008's table,
  no stack frames,
  no logback status line and no non-config log line (`DEV-0033`, approved by the owner on 2026-11-22), origins, exit status `1`, nothing
  started before configuration succeeds. Satisfies config.error.001-.010,
  config.dump.006.
- [x] **20. `frevo-config effective`.** The binary target, named
  `frevo-config` (the tests use `CARGO_BIN_EXE_frevo-config`, design.md
  section 11), the document of config.dump.001-.006, redaction of the e-mail
  password.
- [x] **21. Silent acceptance of keys this build does not act on.** A test
  over every `bound` key of `keys.md` set to a non-default value asserts that
  startup writes nothing about it, as HAPI writes nothing. Satisfies
  config.unknown.007.
- [x] **22. Benchmarks.** Add `config-load-packaged` and `config-get` to
  `bench/micro/workloads.yaml` with the fixture
  `bench/micro/fixtures/config-all-keys.yaml`; record results and baseline.
  Satisfies config.perf.001-.003.

## Phase D — records

- [x] **23. Registers.** The coordinator appends
  [`register-entries.md`](register-entries.md) — `DEV-0031`, `DEV-0032` (its
  extension to config.args.014 approved by the owner on 2026-12-18) to
  `docs/deviations.md` and `DEBT-0022` to `DEBT-0026` to `docs/tech-debt.md`;
  every test of a scenario that cites one also carries the entry's ID in a
  comment; `harness/scripts/check-registries.sh` passes.
  Done: the entries were already in `docs/deviations.md` and `docs/tech-debt.md`,
  identical to `register-entries.md` (`DEV-0033` included); ID comments added to
  every test in `crates/frevo-config/` tagged with a scenario that cites an entry;
  `check-registries.sh` passes.
- [x] **24. Provenance and notices.** A `docs/provenance.md` row per ported
  starter, hapi-fhir and clinical-reasoning file and for the three packaged
  YAML files; confirm `NOTICE` already carries the starter's Apache-2.0
  notice.
  Done: per-file rows in `docs/provenance.md`, "Derived `frevo-config` files", next
  to the crate row; `NOTICE` carries the starter's Apache-2.0 notice. The packaged
  files match the starter sources at the pin, except the one value Maven filters.
- [x] **25. Inventory and capability docs.** After task 6: point every
  configuration row of `docs/inventory.md` at its scenario IDs and set the
  status of the rows this change completes; answer the two open questions in
  `docs/capabilities/config.md` with links to this change. Unless the lead's
  chore PR has already done it (`tasks/blockers.md`, RESUME POINT of
  2026-11-24, step 5), add to the `tasks/graph.yaml` notes of each owning
  change the start-up failure it now owes, per design.md section 7 (F-1 to
  F-20: `add-server-skeleton`, `add-store-transactions`,
  `add-subscriptions-resthook`, `add-store-binary-and-offload`,
  `add-search-fulltext`, `add-search-core`, `add-tester-ui`,
  `add-package-install`, `add-store-schema`, `add-mdm`, `add-mcp`,
  `add-cds-hooks`), citing the owner rule of 2026-11-23 as recorded in
  `tasks/blockers.md` (entry of 2026-12-16, "the owner rule of 2026-11-23,
  recorded").
  Done: the two questions of `docs/capabilities/config.md` are answered and
  the `tasks/graph.yaml` notes of the twelve owning changes are added. After the
  generator fix (#47), `harness/scripts/inventory-config-map.json` carries the
  scenario IDs of all 220 configuration rows, and the 14 rows this change
  completes (keys.md section 5, "Wired to behaviour by" `none`: the seven
  `bound, never read` rows, the `bound, setter-less`
  `cr.cql.runtime.enable_validation`, and the six `not bound` rows of
  config.unknown.002 and .003) read `done (<scenario ids>)`; the other 206
  stay `in progress (add-config-application-yaml)` because a later change wires
  them to behaviour. `docs/inventory.md` and the README parity table are
  regenerated from it.
- [x] **26. Keep `keys.md` reachable after archiving.** `config.key.001`
  links `../../keys.md`, which stops resolving when the delta is promoted to
  `openspec/specs/config/spec.md`. Before `openspec archive`, rewrite that
  link to the archived path
  (`openspec/changes/archive/<date>-add-config-application-yaml/keys.md`) so
  the normative tables stay one click from the settled spec. Do the same for
  every pointer into this change's `design.md` in the delta (the notation
  comment's "design.md section 2" and "section 7", config.oracle.001's
  "design.md section 7", and the "design.md section 3.4" and "3.6"
  references): rewrite each as a link to
  `openspec/changes/archive/<date>-add-config-application-yaml/design.md`
  with its section, so the classification of the 66 start-up failures (F-1
  to F-20) and the measured version names stay reachable from
  `openspec/specs/config/spec.md`. `grep -n 'design\.md\|keys\.md'
  openspec/specs/config/spec.md` after the archive lists no bare relative
  reference.
  Done: all 18 references in `specs/config/spec.md` now link to the archive path of 2026-12-18, `../../changes/archive/2026-12-18-add-config-application-yaml/{design,keys}.md`, relative to `openspec/specs/config/spec.md`.

## Phase E — behaviour specified after implementation (revision of 2026-12-16)

The delta now states the HAPI behaviour that tasks 7 and 9 to 19 implemented
without a scenario (`tasks/blockers.md`, entries "findings from task 7" to
"findings from task 19"), the five owner-approved deviations `DEV-0034` to
`DEV-0038`, and three YAML differences that are fixed rather than
registered. Task 27 is `oracle-builder` work and comes first; tasks 28 to 31
are `implementer` work.

- [x] **27. Record the new cases and write their tests.** One
  `harness/config-roundtrip/cases/` case per new scenario with a
  configuration (several where a scenario groups variants, suffixed `-b`,
  `-c`, …), recorded on both runners as task 2's are: config.dump.007;
  config.source.031-.041 (for .041: `./application.xml`, `./config/application.xml`, a profile `.xml`, `optional:x.xml`, and `conf/application.xml` under a mandatory `file:./conf/`); config.yaml.017-.025; config.properties.008-.012;
  config.profile.019-.027 (for .019 also: `spring.main.cloud-platform: none` in `./application.yaml` on Kubernetes, `foo` there on Kubernetes, `--spring.main.cloud-platform=foo` on Kubernetes, and `--DYNO=1`); config.env.016 (config.env.015 is source-derived:
  its test checks `src/sources/testdata/getenv-order.jsonl`); config.args.013
  -.015; config.placeholder.014-.020; config.coerce.028-.037;
  config.collection.007, .008; config.object.006; config.unknown.009;
  config.error.011-.013; config.gate.025-.027; and the new clauses of
  config.profile.014, config.gate.002 and config.relaxed.007. The cases of
  config.dump.007, config.source.031, config.unknown.009, config.args.013
  and config.yaml.017 record HAPI's result and assert the documented Frevo
  result (`DEV-0035`, `DEV-0034`, `DEV-0036`, `DEV-0037`, `DEV-0038`), each
  test carrying the entry's ID. Tests in `crates/frevo-config/tests/`, one
  `// covers:` tag per scenario. Any record that contradicts a THEN clause
  goes to `tasks/blockers.md` and the delta is corrected before task 31.
- [x] **28. Refuse tabs as SnakeYAML does.** In the event adapter, fail with
  SnakeYAML's `while scanning for the next token` / `found character '\t(TAB)'
  that cannot start any token. (Do not use \t(TAB) for indentation)` and the
  tab's mark wherever SnakeYAML skips only spaces and yaml-rust2 accepts the
  tab: before the first key of a line at column 1 (`<TAB>key: 1`), after a
  quoted scalar, after a flow indicator. Remove the tab item from the
  `events.rs` module documentation. Satisfies config.yaml.018.
- [x] **29. Accept a comment directly after a quoted scalar.** `'a'#c` and
  `"a"#c` parse as the scalar `a` and a comment, as SnakeYAML scans them.
  Satisfies config.yaml.019.
- [x] **30. Refuse the escape `\/`.** A double-quoted scalar holding `\/` fails
  with `while scanning a double-quoted scalar`, `found unknown escape
  character /(47)` and SnakeYAML's two marks; the accepted escapes are
  exactly SnakeYAML's `ESCAPE_REPLACEMENTS` and `ESCAPE_CODES`, so `\<TAB>`,
  which yaml-rust2 accepts, is refused too, with `found unknown escape
  character <TAB>(9)` (a literal tab) and the tab's mark. Satisfies
  config.yaml.020.
- [x] **31. Reconcile with the records.** Make every test of task 27 pass.
  Known points to check against the record: the JVM's text of the
  `ClassCastException` and `NullPointerException` of config.yaml.022 (Frevo
  writes `class <K> cannot be cast to class java.lang.String` with no module
  clause, and an empty NPE message); the output form of the escape-character
  failures of config.placeholder.018, which HAPI throws before logging is
  configured; the `StackOverflowError` of config.placeholder.016 (its case
  `016-d` is `GAP-0001`, approved by the owner on 2026-12-18: the
  config.oracle.002 self-test names it as the one accepted differing case); the
  failure texts of config.error.011, config.gate.026 and config.profile.026,
  which were read from the sources and not recorded. Also fix `BEAN_ORDER` in `crates/frevo-config/src/binder/mod.rs`: `cqlProperties`
  binds before `cqlTerminologyProperties`, as the record of config.error.012
  shows (`tests/error.rs` `which_properties_bean_fails_first`). Satisfies the scenarios
  of task 27.
- [x] **32. Re-read per condition; skip `scheduling_disabled` with no version gate.**
  Record the cases of config.read.009 and .010 (oracle-builder, with tests
  first), then change `src/startup/` so that each condition reads its key
  again, as HAPI does (`random.*` drawn afresh per condition), and so that with
  every version gate off `scheduling_disabled` is not read, as HAPI's real
  `Application` does not read it, while `hapi.fhir.custom-bean-packages` is
  still resolved and fails with config.gate.026's no-version-gate output
  (`tasks/blockers.md`, task 18 items 5 and 9, and "task 27 findings" item
  12). Satisfies config.read.009, .010.
- [x] **33. `spring.main.cloud-platform` as HAPI binds it.** Already implemented, nothing to change: `crates/frevo-config/src/config_data/mod.rs` runs `process_imports(None)` (`processInitial`) and then binds `spring.main.cloud-platform` over every contributor with the inactive-source check, and the detection fallback reads the initial sources only; `src/config_data/profiles.rs` (`CloudPlatform::deduce`, `is_detected`) ports `deduceCloudPlatform` and `getActive`. Its tests are task 27's config.profile.019 cases, which pass. The original text follows. After the tests of
  task 27: bind `spring.main.cloud-platform` for the activation context after
  the default locations and their imports are processed, over every
  contributor (`ConfigDataEnvironment.processInitial`, then
  `createActivationContext` with `FAIL_ON_BIND_TO_INACTIVE_SOURCE`), so that a
  constant set in a plain document of a loaded file is enforced; keep the
  detection fallback on the initial sources only, so that an unrecognised
  value turns detection off only when an initial source sets it; detect Cloud
  Foundry, Heroku, SAP, Nomad and Azure from every initial source and
  Kubernetes from the environment only. Satisfies config.profile.019.
