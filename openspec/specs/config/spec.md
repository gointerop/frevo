# config Specification

## Purpose

Reads the HAPI FHIR JPA Server Starter 8.12.0 configuration (`application.yaml`,
profile files, environment variables, command-line arguments) with the same
`hapi.fhir.*` key names, defaults, binding rules and failure behaviour as the
starter running on Spring Boot 3.5.14, and exposes the result as one effective
configuration.

## Requirements

### Requirement: Effective configuration document

`frevo-config` SHALL provide a command, `frevo-config effective`, that loads the
configuration exactly as startup does and prints the result as one JSON
document, so that every scenario in this capability is observable without a
running server and can be compared with the HAPI side of the `config-roundtrip`
oracle.

#### Scenario: [config.dump.001] a valid configuration prints one document and exits 0

- **WHEN** `frevo-config effective` runs in an empty working directory
- **THEN** it exits `0`
- **AND** standard output is exactly one JSON object with the members
  `profiles`, `properties`, `reads` and `gates`, and no other member
- **AND** `profiles` is an object with `active` (array of strings, in
  activation order) and `default` (array of strings)

#### Scenario: [config.dump.002] properties are reported under the starter's nine bean prefixes

- **WHEN** the effective configuration is printed
- **THEN** `properties` has exactly these nine members, one per starter
  properties class: `hapi.fhir` (`AppProperties`), `hapi.fhir.cdshooks`
  (`CdsHooksProperties`), `hapi.fhir.cr` (`CrProperties`),
  `hapi.fhir.cr.caregaps` (`CareGapsProperties`), `hapi.fhir.cr.cql`
  (`CqlProperties`), `hapi.fhir.cr.cql.compiler` (`CqlCompilerProperties`),
  `hapi.fhir.cr.cql.runtime` (`CqlRuntimeProperties`),
  `hapi.fhir.cr.cql.terminology` (`CqlTerminologyProperties`) and
  `hapi.fhir.cr.cql.data` (`CqlData`)
- **AND** where two classes bind the same key (for example
  `hapi.fhir.cr.cql.compiler.validate-units`, bound by `CrProperties`,
  `CqlProperties` and `CqlCompilerProperties`), every class reports the same
  value

#### Scenario: [config.dump.003] property paths are canonical whatever spelling was written

- **WHEN** `./application.yaml` contains `hapi: { fhir: { defaultPageSize: 6 } }`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `6`
- **AND** no path `defaultPageSize` or `default_page_size` appears in the document

#### Scenario: [config.dump.004] values are typed as the starter's property types

- **WHEN** the effective configuration is printed with no external file
- **THEN** a `Boolean`/`boolean` property is a JSON boolean, an
  `Integer`/`Long`/`int`/`long` property is a JSON integer, a `String` is a
  JSON string, an enum is the constant's name as a string (for example
  `hapi.fhir.fhir-version` = `"R4"`), a `List` is an array in binding order,
  a `Set` is an array sorted by code point, a `Map` is an object whose keys are
  the map keys verbatim, and an absent value or object is `null`
- **AND** `hapi.fhir.max-page-size` = `2147483647` and
  `hapi.fhir.retain-cached-searches-mins` = `60`

#### Scenario: [config.dump.005] the e-mail password is redacted

- **WHEN** `hapi.fhir.subscription.email.password` is set to `s3cret`
- **THEN** the effective configuration reports
  `hapi.fhir.subscription.email.password` = `"******"`
- **AND** when it is set to an empty value it reports `""`

#### Scenario: [config.dump.006] a failure prints no document

- **WHEN** `./application.yaml` contains `hapi.fhir.default_page_size: abc`
- **THEN** `frevo-config effective` exits `1`
- **AND** standard output carries the startup-failure output of
  config.error.002 for an `AppProperties` binding failure, exactly as a
  failing Frevo server start writes it (the `WARN` line of config.error.008,
  no `INFO` line, then the failure-analysis block), and no JSON document
- **AND** nothing else is written to standard error (only the JVM-option
  notices of config.source.023, when those variables are set), as HAPI's
  logback console appender targets standard output
- **AND** Frevo writes none of logback's own status lines (lines of the form
  `HH:MM:SS,mmm |-<LEVEL> in …`, for example the `|-WARN in
  …ConfigurationModelHandlerFull - Missing watchable .xml or .properties
  files.` and `Watching .xml files requires …` pair), because the packaged
  `logback.xml` sets `scan="true"` inside a jar. HAPI prints them on standard
  output on every run (57 lines in each of the record's 419 runs) and on
  standard error on every run except the 23 that fail while the environment
  is prepared, before the application context exists (config.error.008's
  pre-context failures: 2 lines in each of the other 396). The oracle strips
  and counts them on the HAPI side (config.oracle.003, `DEV-0033`)

#### Scenario: [config.dump.007] logging settings do not change Frevo's console output

- **WHEN** a source sets `logging.pattern.console`, `logging.pattern.level`,
  `logging.pattern.dateformat`, `logging.pattern.correlation`,
  `logging.threshold.console`, `logging.charset.console`, `logging.level.*`
  or `logging.config`, or `JAVA_TOOL_OPTIONS` defines their system-property
  forms (`-DCONSOLE_LOG_PATTERN=…`, `-DLOG_LEVEL_PATTERN=…`, …), or `debug:
  true` or `--debug` is given
- **THEN** Frevo's output, whether it starts or fails, is the output it writes
  without them: the console form of config.error.008, the `INFO` line where
  config.error.008's table has one, and nothing silenced (`DEV-0035`: HAPI's
  lines take the configured pattern, `logging.level.root: off` silences the
  failure report, an invalid level or a missing `logging.config` file fails
  the start, and `debug` prints the condition-evaluation report in place of
  the `INFO` line)
- **AND** for example config.gate.005's configuration with `logging.level.root:
  off` prints config.gate.005's lines and exits `1`, where HAPI exits `1` with
  no failure report
- **AND** oracle: `config-roundtrip`, recordable; the case records HAPI's
  result and asserts Frevo's documented output instead of equality
  (`DEV-0035`)

### Requirement: Configuration sources and locations

`frevo-config` SHALL load configuration files from the same locations, with the
same file names, in the same order of precedence, and with the same handling of
missing and optional locations as Spring Boot 3.5.14 does for the starter,
treating the starter's packaged files as the `classpath:` location.

#### Scenario: [config.source.001] the starter's packaged files are built in

- **WHEN** the Frevo build is inspected
- **THEN** it carries the starter's `application.yaml`, `application-cds.yaml`
  and `application-elastic.yaml` from
  `hapi-fhir-jpaserver-starter@377e6eba:src/main/resources/`, after the
  starter's Maven resource filtering (delimiter `@`), so that
  `spring.application.name` reads `hapi-fhir-jpaserver-starter`
- **AND** each is byte-identical to the same path under `WEB-INF/classes/` in
  the pinned image `hapiproject/hapi:v8.12.0-2@sha256:0ff86aac…`

#### Scenario: [config.source.002] with no external file the packaged application.yaml applies

- **WHEN** Frevo starts in an empty working directory
- **THEN** the effective configuration reports `hapi.fhir.openapi-enabled` =
  `true`, `hapi.fhir.narrative-enabled` = `false`,
  `hapi.fhir.fhir-version` = `"R4"`, `hapi.fhir.ig-runtime-upload-enabled` =
  `false`, `hapi.fhir.mdm-enabled` = `false`,
  `hapi.fhir.mdm-rules-json-location` = `"mdm-rules.json"`,
  `hapi.fhir.bulk-export-file-retention-period-hours` = `2`,
  `hapi.fhir.binary-storage-minimum-binary-size` = `4000`,
  `hapi.fhir.search-prefetch-thresholds` = `[13, 503, 2003, -1]`,
  `hapi.fhir.cors.allowed-origin` = `["*"]`, and
  `hapi.fhir.logical-urls` = the eight `http(s)://` patterns of the packaged
  file, sorted
- **AND** `hapi.fhir.tester` = `{"home": {"name": "Local Tester",
  "server-address": "http://localhost:8080/fhir",
  "refuse-to-fetch-third-party-urls": false, "fhir-version": "R4"}}`
- **AND** `hapi.fhir.cr.enabled` = `false`, `hapi.fhir.cdshooks.enabled` =
  `false`, `hapi.fhir.cdshooks.client-id-header-name` = `"client_id"`

#### Scenario: [config.source.003] default locations are searched in Spring Boot order

- **WHEN** `./application.yaml` sets `hapi.fhir.default_page_size: 1` and
  `hapi.fhir.max_page_size: 1`, `./config/application.yaml` sets both to `2`,
  and `./config/sub/application.yaml` sets only `default_page_size: 3`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` =
  `3` and `hapi.fhir.max-page-size` = `2`
- **AND** the order, lowest to highest, is the packaged files, `./`,
  `./config/`, then each immediate subdirectory of `./config/`

#### Scenario: [config.source.004] config subdirectories apply in name order

- **WHEN** `./config/a/application.yaml` sets `hapi.fhir.max_page_size: 21` and
  `./config/b/application.yaml` sets it to `22`
- **THEN** the effective configuration reports `hapi.fhir.max-page-size` = `22`

#### Scenario: [config.source.005] within one location .properties beats .yml beats .yaml

- **WHEN** `./application.properties` sets `hapi.fhir.default_page_size=4`,
  `./application.yml` sets it to `6` and `./application.yaml` sets it to `1`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `4`
- **AND** with `./application.properties` removed it reports `6`

#### Scenario: [config.source.006] absent default locations are not an error

- **WHEN** neither `./`, `./config/` nor any `./config/*/` holds an application file
- **THEN** Frevo starts and the packaged defaults of config.source.002 apply

#### Scenario: [config.source.007] spring.config.location replaces the default locations entirely

- **WHEN** Frevo is started with `--spring.config.location=file:./other/x.yaml`
  and `./other/x.yaml` sets `hapi.fhir.default_page_size: 5`
- **THEN** Frevo fails to start as config.gate.005 does: the packaged
  `application.yaml`, which sets `hapi.fhir.fhir_version`, is not loaded, and
  no other source sets it
- **AND** with `--hapi.fhir.fhir_version=R4` added it starts and the effective
  configuration reports `hapi.fhir.default-page-size` = `5`
- **AND** in that run the packaged `application.yaml` is not loaded: it reports
  `hapi.fhir.openapi-enabled` = `false`, `hapi.fhir.tester` = `null`,
  `hapi.fhir.cors` = `null`, `hapi.fhir.narrative-enabled` = `true` (the class
  defaults)
- **AND** `./application.yaml`, if present, is not loaded either

#### Scenario: [config.source.008] a missing mandatory location fails to start

- **WHEN** Frevo is started with `--spring.config.location=file:./nope.yaml` and
  the file does not exist
- **THEN** Frevo fails to start
- **AND** the report's description is `Config data resource 'file [nope.yaml]'
  via location 'file:./nope.yaml' does not exist`
- **AND** its action is `Check that the value 'file:./nope.yaml' is correct, or
  prefix it with 'optional:'`

#### Scenario: [config.source.009] an optional: location may be missing

- **WHEN** Frevo is started with `--spring.config.location=optional:file:./nope.yaml`
  and `./nope.yaml` does not exist
- **THEN** the missing location is not an error, and Frevo fails to start as
  config.gate.005 does, because no source sets `hapi.fhir.fhir_version`
- **AND** with `--hapi.fhir.fhir_version=R4` added it starts and every
  property has its class default (config.key.001)

#### Scenario: [config.source.010] a location ending in / is a directory

- **WHEN** Frevo is started with `--spring.config.location=file:./dir/` and
  `./dir/application.yaml` sets `hapi.fhir.default_page_size: 33`
- **THEN** Frevo fails to start as config.gate.005 does, because no source
  sets `hapi.fhir.fhir_version`
- **AND** with `--hapi.fhir.fhir_version=R4` added it starts and the
  effective configuration reports `hapi.fhir.default-page-size` = `33`
- **AND** `application-<profile>.yaml` files in `./dir/` apply for active
  profiles: with `SPRING_PROFILES_ACTIVE=p` as well and
  `./dir/application-p.yaml` setting `hapi.fhir.max_page_size: 34`, it
  reports `hapi.fhir.default-page-size` = `33` and `hapi.fhir.max-page-size`
  = `34`

#### Scenario: [config.source.011] spring.config.name changes the file base name

- **WHEN** Frevo is started with `--spring.config.location=file:./dir/
  --spring.config.name=frevo --hapi.fhir.fhir_version=R4` and
  `./dir/frevo.yaml` sets `hapi.fhir.max_page_size: 44` while
  `./dir/application.yaml` sets `default_page_size: 33`
- **THEN** the effective configuration reports `hapi.fhir.max-page-size` = `44`
  and `hapi.fhir.default-page-size` = `20`
- **AND** without `--hapi.fhir.fhir_version=R4` no source sets the version,
  and Frevo fails to start as config.gate.005 does (the oracle records only
  the version-set form of this case)

#### Scenario: [config.source.012] spring.config.additional-location layers over the defaults

- **WHEN** Frevo is started with
  `--spring.config.additional-location=file:./other/x.yaml`, `./other/x.yaml`
  sets `hapi.fhir.default_page_size: 5` and `./application.yaml` sets
  `default_page_size: 1` and `max_page_size: 2`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` =
  `5`, `hapi.fhir.max-page-size` = `2` and `hapi.fhir.openapi-enabled` = `true`

#### Scenario: [config.source.013] in a location list later entries win

- **WHEN** Frevo is started with
  `--spring.config.location=file:./l/1.yaml,file:./l/2.yaml
  --hapi.fhir.fhir_version=R4`, the files setting
  `hapi.fhir.default_page_size` to `31` and `32`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `32`
- **AND** without `--hapi.fhir.fhir_version=R4` no source sets the version,
  and Frevo fails to start as config.gate.005 does (the oracle records only
  the version-set form of this case)

#### Scenario: [config.source.014] SPRING_CONFIG_IMPORT imports a plain path over the defaults

- **WHEN** the environment has `SPRING_CONFIG_IMPORT=/app/config/application-extra.yaml`
  (the form the starter's Helm chart sets, no `file:` prefix), that file sets
  `hapi.fhir.default_page_size: 5`, and `./application.yaml` sets it to `1`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `5`
- **AND** a relative path in `SPRING_CONFIG_IMPORT` resolves against the working directory

#### Scenario: [config.source.015] spring.config.import in a file resolves relative to that file and overrides it

- **WHEN** `./config/application.yaml` contains `spring.config.import:
  extra/x.yaml`, `hapi.fhir.default_page_size: 1` and `hapi.fhir.max_page_size:
  1`, and `./config/extra/x.yaml` sets `default_page_size: 2`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` =
  `2` and `hapi.fhir.max-page-size` = `1`

#### Scenario: [config.source.016] a missing mandatory import fails; an optional one does not

- **WHEN** `./config/application.yaml` contains
  `spring.config.import: optional:nope.yaml,missing.yaml` and neither file exists
- **THEN** Frevo fails to start
- **AND** the description names `missing.yaml` resolved against `./config/`
  (`Config data resource 'file [config/missing.yaml]' via location
  'missing.yaml' does not exist`) and does not name `nope.yaml`
- **AND** its action names the import's origin: `Check that the value
  'missing.yaml' at URL [file:config/application.yaml] - 1:23 is correct, or
  prefix it with 'optional:'`

#### Scenario: [config.source.017] classpath: resolves to the packaged files, then /app/extra-classes/

- **WHEN** Frevo is started with `--spring.config.location=classpath:/application-cds.yaml`
- **THEN** only the packaged `application-cds.yaml` is loaded and
  `hapi.fhir.cr.enabled` = `true`
- **AND** a `classpath:` resource the packaged files do not provide is looked
  up in the directory `/app/extra-classes/`, the last entry of the image's
  `-Dloader.path=main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes`
  (`Dockerfile:51`); a fixed path, not a setting: with
  `--spring.config.location=classpath:/another.application.yaml` and
  `/app/extra-classes/another.application.yaml` setting
  `hapi.fhir.default_page_size: 9`, `default-page-size` = `9`
- **AND** when neither provides it, Frevo fails to start with the `does not
  exist` report of config.source.008
- **AND** a name the packaged files provide resolves to the packaged file even
  when `/app/extra-classes/` also has one (class-path order: the first match
  wins, `WEB-INF/classes` precedes `/app/extra-classes`); the oracle, running
  the image's own launcher, confirms the order

#### Scenario: [config.source.018] file: URLs with an authority-less absolute path are accepted

- **WHEN** Frevo is started with
  `--spring.config.location=file:///configs/another.application.yaml` (the
  starter README's form) and that file sets `hapi.fhir.default_page_size: 9`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `9`

#### Scenario: [config.source.019] precedence across source kinds

- **WHEN** `./application.yaml` sets `hapi.fhir.default_page_size`,
  `max_page_size`, `expunge_thread_count` and `reindex_thread_count` to `1`;
  the environment has `HAPI_FHIR_DEFAULT_PAGE_SIZE=2`,
  `HAPI_FHIR_MAX_PAGE_SIZE=2`, `HAPI_FHIR_EXPUNGE_THREAD_COUNT=2` and
  `SPRING_APPLICATION_JSON={"hapi":{"fhir":{"default_page_size":3,"max_page_size":3}}}`;
  and Frevo is started with `--hapi.fhir.default_page_size=4
  --hapi.fhir.reindex-thread-count=4`
- **THEN** the effective configuration reports `default-page-size` = `4`,
  `max-page-size` = `3`, `expunge-thread-count` = `2` and
  `reindex-thread-count` = `4`
- **AND** so the order, highest first, is command-line arguments,
  `SPRING_APPLICATION_JSON`, Java system properties (config.source.023),
  environment variables, configuration files, class defaults

#### Scenario: [config.source.020] unsupported location kinds fail loudly

- **WHEN** `spring.config.import` names `configtree:./tree/` or a location with
  an `.xml` extension
- **THEN** Frevo fails to start with the run-failed output of config.error.007,
  naming the location and stating that the location kind is not supported
  (`DEV-0031`: HAPI loads both)
- **AND** a location no loader recognises fails to start in both, with the
  run-failed output of config.error.007, and starts when prefixed
  `optional:`. For `SPRING_CONFIG_IMPORT=configserver:` the exception lines
  are `java.lang.IllegalStateException: Unable to load config data from
  'configserver:'` and `Caused by: java.lang.IllegalStateException: Incorrect
  ConfigDataLocationResolver chosen or file extension is not known to any
  PropertySourceLoader. If the location is meant to reference a directory, it
  must end in '/' or File.separator. The location is being resolved using the
  StandardConfigDataLocationResolver, check the location prefix if a
  different resolver is expected` (one line). For a file name with an
  extension other than `.properties`, `.xml`, `.yml` and `.yaml`
  (`SPRING_CONFIG_IMPORT=x.txt`, the file present) they are
  `java.lang.IllegalStateException: Unable to load config data from 'x.txt'`
  and `Caused by: java.lang.IllegalStateException: File extension is not
  known to any PropertySourceLoader. If the location is meant to reference a
  directory, it must end in '/' or File.separator`, as in config.source.027
- **AND** these two location kinds are now the whole of `DEV-0031`: a
  document holding `spring.config.activate.on-cloud-platform` is loaded from
  any supported location and activated as HAPI activates it
  (config.profile.014; item (3) of `DEV-0031` retired by the owner on
  2026-12-18)

#### Scenario: [config.source.021] an empty or comment-only file contributes nothing

- **WHEN** `./application.yaml` is empty or holds only comments
- **THEN** Frevo starts and the effective configuration equals config.source.002's

#### Scenario: [config.source.022] the active sources are reported

- **WHEN** the effective configuration is printed with `./application.yaml`
  present and `HAPI_FHIR_DEFAULT_PAGE_SIZE` set
- **THEN** the document's `profiles.active` is `[]` and its `profiles.default`
  is `["default"]`

#### Scenario: [config.source.023] -D tokens in JAVA_TOOL_OPTIONS and JDK_JAVA_OPTIONS are system properties

- **WHEN** `JAVA_TOOL_OPTIONS=-Xmx3g -Dhapi.fhir.default_page_size=6
  -XX:+UseG1GC`, `HAPI_FHIR_DEFAULT_PAGE_SIZE=2` and `./application.yaml`
  sets `default_page_size: 1`
- **THEN** `hapi.fhir.default-page-size` = `6`, because the JVM turns the
  `-D` token into a Java system property, which ranks above environment
  variables and below `SPRING_APPLICATION_JSON`
- **AND** with `JAVA_TOOL_OPTIONS=-Dhapi.fhir.default_page_size=6` and
  `JDK_JAVA_OPTIONS=-Dhapi.fhir.default_page_size=9` it is `9`
  (`JDK_JAVA_OPTIONS` wins), and with
  `JAVA_TOOL_OPTIONS=-Dhapi.fhir.default_page_size=6 -Dhapi.fhir.default_page_size=7`
  it is `7` (within one variable the last definition wins)
- **AND** system-property names bind with relaxed matching like arguments
  (`-Dhapi.fhir.default-page-size=6` also works), and an invalid value reports
  `Origin: "hapi.fhir.default_page_size" from property source "systemProperties"`
- **AND** standard error starts with `NOTE: Picked up JDK_JAVA_OPTIONS: <value>`
  when that variable is set and then `Picked up JAVA_TOOL_OPTIONS: <value>`
  when that one is, each value verbatim, as the JVM prints them

#### Scenario: [config.source.024] only -D tokens are read from the JVM option variables, with the JVM's quoting

- **WHEN** `JAVA_TOOL_OPTIONS=-Xmx3g -XX:+UseG1GC -Dhapi.fhir.server_address`
- **THEN** Frevo starts, `hapi.fhir.server-address` = `""` (a `-D` token with
  no `=` defines the empty string), and every other token changes nothing
- **AND** tokens are separated by whitespace outside quotes; a run in double
  or single quotes is part of the token with the quotes removed, wherever it
  starts: `JAVA_TOOL_OPTIONS=-Dhapi.fhir.server_address="a b"
  -Dhapi.fhir.custom_content_path='c d'` gives `server-address` = `"a b"` and
  `custom-content-path` = `"c d"`, and `-Dhapi.fhir.server_address=a"b c"d`
  gives `"ab cd"`
- **AND** so double quotes inside a value need single quotes around them: an
  unquoted `-Dspring.application.json={"hapi":…}` loses its double quotes
  (config.args.009)

#### Scenario: [config.source.025] JDK_JAVA_OPTIONS has the same quoting

- **WHEN** `JDK_JAVA_OPTIONS=-Dhapi.fhir.server_address="x y"`
- **THEN** `hapi.fhir.server-address` = `"x y"`

#### Scenario: [config.source.026] a named file location or import also loads its profile variants

- **WHEN** `SPRING_PROFILES_ACTIVE=p`, `SPRING_CONFIG_IMPORT=conf/extra.yaml`,
  `./conf/extra.yaml` sets `hapi.fhir.default_page_size: 5` and
  `./conf/extra-p.yaml` sets it to `6`
- **THEN** `hapi.fhir.default-page-size` = `6`
- **AND** the same holds for `spring.config.location` and
  `spring.config.additional-location` naming a file, so the Helm chart's
  `SPRING_CONFIG_IMPORT=/app/config/application-extra.yaml` with profile `p`
  also loads `/app/config/application-extra-p.yaml`

#### Scenario: [config.source.027] an extension hint

- **WHEN** `SPRING_CONFIG_IMPORT=conf/noext[.yaml]` and `./conf/noext` (no
  extension) sets `hapi.fhir.max_page_size: 7`
- **THEN** `hapi.fhir.max-page-size` = `7`
- **AND** without the hint, `SPRING_CONFIG_IMPORT=conf/noext` fails to start
  with the run-failed output of config.error.007 whose exception lines are
  `java.lang.IllegalStateException: Unable to load config data from
  'conf/noext'` and `Caused by: java.lang.IllegalStateException: File extension
  is not known to any PropertySourceLoader. If the location is meant to
  reference a directory, it must end in '/' or File.separator`

#### Scenario: [config.source.028] a directory import

- **WHEN** `SPRING_PROFILES_ACTIVE=p`, `SPRING_CONFIG_IMPORT=conf/`,
  `./conf/application.yaml` sets `hapi.fhir.max_page_size: 8` and
  `./conf/application-p.yaml` sets `default_page_size: 9`
- **THEN** `max-page-size` = `8` and `default-page-size` = `9`
- **AND** a directory holding only `x.yaml` contributes nothing and starts
- **AND** a missing directory fails to start with the failure-analysis output
  of config.error.002 whose description is `Config data location 'conf/' does
  not exist`

#### Scenario: [config.source.029] one wildcard in a user location

- **WHEN** Frevo is started with
  `--spring.config.additional-location=file:./conf/*/` and
  `./conf/a/application.yaml` and `./conf/b/application.yaml` set
  `hapi.fhir.max_page_size` to `11` and `12`
- **THEN** `max-page-size` = `12` (subdirectories in name order, later wins)
- **AND** `file:./conf/*/x.yaml` with `./conf/a/x.yaml` = `13` and
  `./conf/b/x.yaml` = `14` gives `14`
- **AND** `file:./conf/*/*/` fails to start with the run-failed output of
  config.error.007 whose exception line is `java.lang.IllegalStateException:
  Location 'file:./conf/*/*/application.yaml' cannot contain multiple
  wildcards`

#### Scenario: [config.source.030] the default classpath locations include /app/extra-classes/

- **WHEN** `/app/extra-classes/application.properties` sets
  `hapi.fhir.default_page_size=41`, `/app/extra-classes/config/application.yaml`
  sets `hapi.fhir.max_page_size: 42`, `/app/extra-classes/application-foo.yaml`
  sets `hapi.fhir.server_address: foo`, `/app/extra-classes/application.yaml`
  sets `hapi.fhir.openapi_enabled: false`, and `SPRING_PROFILES_ACTIVE=foo`
- **THEN** `default-page-size` = `41` (a `.properties` file outranks the
  packaged `.yaml` at `classpath:/`), `max-page-size` = `42` (from
  `classpath:/config/`), `server-address` = `"foo"`, and
  `openapi-enabled` = `true`: `classpath:/application.yaml` is the packaged
  file, which shadows the one in `/app/extra-classes/`
- **AND** all of these rank below `file:./` and `file:./config/`
  (config.source.003); the oracle, running the image's launcher, confirms the
  class-path order

#### Scenario: [config.source.031] URL locations other than file: and classpath: are refused

- **WHEN** a location or import is a URL with another protocol the JVM knows
  (`--spring.config.import=http://host/a.yaml`, or `https:`, `jar:`, `ftp:`,
  `nested:`), with or without `optional:`
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception lines end with `java.lang.IllegalStateException: Config data
  resource 'URL [http://host/a.yaml]' is not supported: Frevo reads file: and
  classpath: resources only` (`DEV-0034`: HAPI fetches the resource, and skips
  a missing one when the location is optional or a directory)
- **AND** oracle: `config-roundtrip`, recordable; the case records HAPI's
  result and asserts Frevo's documented failure instead of equality
  (`DEV-0034`)

#### Scenario: [config.source.032] env: locations load a variable's content

- **WHEN** `SPRING_CONFIG_IMPORT=env:EXTRA` and `EXTRA` holds the text
  `hapi.fhir.default_page_size=5`
- **THEN** `default-page-size` = `5`: the content is read as a `.properties`
  document (`SystemEnvironmentConfigDataLocationResolver`)
- **AND** with `SPRING_CONFIG_IMPORT=env:EXTRA[.yaml]` and `EXTRA` holding
  `hapi.fhir.default_page_size: 6` it is `6`
- **AND** with `EXTRA` unset Frevo fails to start with the failure-analysis
  output of config.error.002 whose description is `Config data location
  'env:EXTRA' does not exist`, and `optional:env:EXTRA` starts
- **AND** `env:EXTRA[.txt]` fails with the run-failed output of
  config.error.007 whose exception lines end with
  `java.lang.IllegalStateException: File extension 'txt' is not known to any
  PropertySourceLoader`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.033] spring.config.on-not-found

- **WHEN** `--spring.config.on-not-found=ignore` (matched leniently, so
  `IGNORE` and `Ignore` too) and a mandatory location, import or directory is
  missing (config.source.008, .016, .028)
- **THEN** Frevo starts, each missing location or resource being a no-op as
  if it were `optional:`
- **AND** `fail` is the default behaviour; any other value
  (`--spring.config.on-not-found=maybe`) fails to start with the
  failure-analysis output of config.error.002: `Failed to bind properties
  under 'spring.config.on-not-found' to
  org.springframework.boot.context.config.ConfigDataNotFoundAction:`,
  `Value: "maybe"`, `Origin: "spring.config.on-not-found" from property source
  "commandLineArgs"`, a `Reason:` that is the enum conversion failure of
  config.coerce.018 for that type, and the enum action listing `FAIL` and
  `IGNORE`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.034] the file extension is matched case-insensitively, without a check for the dot

- **WHEN** `SPRING_CONFIG_IMPORT` is `x.YAML`, `conf/fooyaml` or `yaml`
- **THEN** `x.YAML` loads `./x.yaml`, and `conf/fooyaml` loads
  `./conf/fo.yaml` (the loader's extension and one more character are cut
  off, then `.yaml` appended)
- **AND** `yaml` fails to start with the run-failed output of config.error.007
  whose exception lines are `java.lang.IllegalStateException: Unable to load
  config data from 'yaml'` and `Caused by:
  java.lang.StringIndexOutOfBoundsException: Range [0, -1) out of bounds for
  length 4`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.035] a location with an unknown scheme is a relative file name

- **WHEN** `SPRING_CONFIG_IMPORT=foo:bar.yaml` and `./foo:bar.yaml` sets
  `hapi.fhir.max_page_size: 7`
- **THEN** `max-page-size` = `7`: only `classpath:` and the JVM's own URL
  protocols are URLs (`file:`, and those of config.source.031)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.036] empty elements of a location list

- **WHEN** `--spring.config.location=a.yaml,` (an initial location list with an
  empty element)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose only exception line is `java.lang.NullPointerException`
- **AND** in a document's `spring.config.import: a.yaml,` the empty element is
  dropped and `a.yaml` is imported
- **AND** an empty `--spring.config.location=` binds an empty list: no
  location at all, not the defaults, so the packaged files are not loaded and
  Frevo fails to start as config.gate.005 does
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.037] invalid and empty spring.config.name

- **WHEN** `--spring.config.name=a*`
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception lines are `java.lang.IllegalArgumentException: Unable to
  instantiate factory class
  [org.springframework.boot.context.config.StandardConfigDataLocationResolver]
  for factory type
  [org.springframework.boot.context.config.ConfigDataLocationResolver]`,
  `Caused by: java.lang.reflect.InvocationTargetException` and `Caused by:
  java.lang.IllegalStateException: Config name 'a*' cannot contain '*'`
- **AND** with an empty `--spring.config.name=` a directory location matches
  no file: `./application.yaml` is not loaded
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.038] wildcard location rules

- **WHEN** a location of config.source.029's form is used
- **THEN** subdirectories whose names start with `..` are skipped, and those
  starting with one `.` (`.hidden`) are listed
- **AND** a wildcard location that is not `optional:` and matches no
  subdirectory fails to start with the failure-analysis output of
  config.error.002 whose description is `Config data location '<location>'
  does not exist`
- **AND** a `classpath*:` location fails with the run-failed output of
  config.error.007 whose exception line names the derived resource location,
  not the location as written: `classpath*:/conf/` fails with
  `java.lang.IllegalStateException: Location
  'classpath*:/conf/application.yaml' cannot use classpath wildcards`, and a
  pattern that does not end in `*/` (`file:./conf/*x/`) with
  `java.lang.IllegalStateException: Location
  'file:./conf/*x/application.yaml' must end with '*/'`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.039] the same resource named twice loads at its last position

- **WHEN** `--spring.config.location=file:./a.yaml,file:./b.yaml,file:./a.yaml
  --hapi.fhir.fhir_version=R4`, `a.yaml` setting `default_page_size: 1` and
  `b.yaml` setting it to `2`
- **THEN** `default-page-size` = `1`: the resource is loaded once, at the last
  position it is named, so the later `file:./a.yaml` wins over `b.yaml`
- **AND** resources are equal by their underlying file, so with
  `/app/extra-classes/x.yaml` present `classpath:/x.yaml` and
  `file:/app/extra-classes/x.yaml` are the same resource, and the later of
  the two names decides its position (`x.yaml` setting `9` over a file
  between them setting `2` gives `9`)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.040] _JAVA_OPTIONS and the JVM option variables' edge cases

- **WHEN** `_JAVA_OPTIONS=-Dhapi.fhir.default_page_size=8` with the variables of
  config.source.023 also defining it
- **THEN** `default-page-size` = `8`: the JVM reads `_JAVA_OPTIONS` after
  `JDK_JAVA_OPTIONS`, `JAVA_TOOL_OPTIONS` and the ENTRYPOINT's own `-D`
  options, so it wins over all three, and standard error ends with `Picked up
  _JAVA_OPTIONS: <value>` after the notices of config.source.023
- **AND** the ENTRYPOINT's `-Dloader.path` and the JVM's `java.class.path`
  override a definition of either name in `JAVA_TOOL_OPTIONS` or
  `JDK_JAVA_OPTIONS` (config.placeholder.012, .013)
- **AND** a variable set to the empty string still prints its notice; `-D=v`
  defines the empty name; tokens are separated by C `isspace` characters,
  `\v` and `\f` included
- **AND** an unmatched quote stops the start with exit status `1`: in
  `JAVA_TOOL_OPTIONS` or `_JAVA_OPTIONS` standard error has `Unmatched quote in
  <NAME>`, then the two `Error: …` lines the JVM prints; in `JDK_JAVA_OPTIONS`
  it has `Error: Unmatched quote in environment variable JDK_JAVA_OPTIONS`
  and no later notice
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.source.041] .xml files reached through optional and directory locations

- **WHEN** `./application.xml`, `./config/application.xml` or
  `./application-p.xml` with `SPRING_PROFILES_ACTIVE=p` exists (reached through
  the default locations, which are all `optional:`), or
  `SPRING_CONFIG_IMPORT=optional:x.xml` names an existing file, each in
  `Properties.loadFromXML` form setting `hapi.fhir.default_page_size` to `5`
- **THEN** Frevo starts and ignores the file: `default-page-size` = `20`
  (`DEV-0031`: HAPI loads each of them, and reports `5`; the hazard is
  `DEBT-0027`)
- **AND** an `.xml` file found by a mandatory location fails to start, named
  (config.source.020) or found in a directory: with
  `--spring.config.location=file:./conf/` and `./conf/application.xml`
  present, the run-failed output of config.error.007 whose exception lines are
  `java.lang.IllegalStateException: Unable to load config data from
  'file:./conf/'` and `Caused by: java.lang.IllegalStateException: Config data
  resource 'file [conf/application.xml]' is not supported: .xml files are not
  supported (DEV-0031); the supported kinds are file: and classpath:
  locations of .properties, .yml and .yaml files` (HAPI loads it)
- **AND** oracle: `config-roundtrip`, recordable; each case records HAPI's
  result and asserts Frevo's documented one instead of equality (`DEV-0031`);
  cases owed (task 27)

### Requirement: YAML documents

`frevo-config` SHALL read YAML with the document structure and the YAML 1.1
scalar resolution that SnakeYAML 2.4 applies under Spring Boot 3.5.14's
`OriginTrackedYamlLoader` (timestamps not resolved, duplicate keys rejected),
and SHALL flatten it into properties the way Spring's `YamlProcessor` does.

#### Scenario: [config.yaml.001] nested mappings and dotted keys are equivalent

- **WHEN** one file holds `hapi.fhir.default_page_size: 3` and another run holds
  `hapi: { fhir: { default_page_size: 3 } }` or `hapi.fhir: { default_page_size: 3 }`
- **THEN** every run reports `hapi.fhir.default-page-size` = `3`

#### Scenario: [config.yaml.002] multiple documents in one file apply in order

- **WHEN** `./application.yaml` holds two documents separated by `---`, the first
  setting `hapi.fhir.default_page_size: 1` and the second `default_page_size: 2`
  with no `spring.config.activate.*` key
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` = `2`

#### Scenario: [config.yaml.003] a duplicate key in one mapping fails to start

- **WHEN** `./application.yaml` is `hapi:`, `  fhir:`,
  `    default_page_size: 3`, `    default_page_size: 4` (one mapping holding
  the key twice, on lines 3 and 4, at column 5)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose lines after `Application run failed` and its blank line are exactly
  these, as HAPI's run prints them: SnakeYAML's message lines with no
  exception class prefix and no `Caused by:`, each echoed source line
  indented by four spaces plus its own indentation, each caret line four
  spaces plus (column - 1) spaces before the `^`, and a final blank line:

  ```text
  while constructing a mapping
   in 'reader', line 3, column 5:
          default_page_size: 3
          ^
  found duplicate key default_page_size
   in 'reader', line 4, column 5:
          default_page_size: 4
          ^

  ```

#### Scenario: [config.yaml.004] YAML 1.1 booleans

- **WHEN** a plain scalar is one of `true True TRUE false False FALSE yes Yes
  YES no No NO on On ON off Off OFF`
- **THEN** it is a boolean (and binds to a `String` property as `"true"` or
  `"false"`, config.coerce.013)
- **AND** `y`, `Y`, `n`, `tRUE` are strings

#### Scenario: [config.yaml.005] YAML 1.1 integers

- **WHEN** plain scalars `0x1F`, `010`, `0777`, `0b101`, `1_000` and `190:20:30`
  bind to a `String` list
- **THEN** they read `"31"`, `"8"`, `"511"`, `"5"`, `"1000"` and `"685230"`
- **AND** `09` and `0o17` are strings, `"09"` and `"0o17"`

#### Scenario: [config.yaml.006] YAML 1.1 floats render as Java doubles

- **WHEN** plain scalars `1.10`, `1.0`, `.5`, `+.5`, `1_0.5`, `1e3`, `1.0e+3`,
  `-.inf` and `.NaN` bind to a `String` list
- **THEN** they read `"1.1"`, `"1.0"`, `"0.5"`, `"0.5"`, `"10.5"`, `"1000.0"`,
  `"1000.0"`, `"-Infinity"` and `"NaN"`, which is Java's `Double.toString`
  (so a value of 1e7 or more, or below 1e-3, reads in `E` notation, for example
  `1e7` reads `"1.0E7"`)

#### Scenario: [config.yaml.007] timestamps, quoted scalars and !!str stay text

- **WHEN** plain scalars `2026-01-02` and `2026-01-02T10:00:00Z`, the quoted
  scalars `"010"` and `'yes'`, and `!!str 010` bind to `String` properties
- **THEN** they read `"2026-01-02"`, `"2026-01-02T10:00:00Z"`, `"010"`,
  `"yes"` and `"010"`

#### Scenario: [config.yaml.008] null, ~ and an absent value are the empty string

- **WHEN** a key is written as `key:`, `key: ~`, `key: null`, `key: Null` or
  `key: NULL`
- **THEN** its value is the empty string, with the binding consequences of
  config.coerce.005, .011, .012, .014, .020 and .025

#### Scenario: [config.yaml.009] anchors, aliases and merge keys

- **WHEN** `./application.yaml` holds `base: &b { default_page_size: 5 }` and
  `hapi: { fhir: { <<: *b, max_page_size: 9 } }`
- **THEN** the effective configuration reports `hapi.fhir.default-page-size` =
  `5` and `hapi.fhir.max-page-size` = `9`

#### Scenario: [config.yaml.010] an empty sequence is a value, an empty mapping is nothing

- **WHEN** a file holds `hapi.fhir.cors.allowed_origin: []` and
  `hapi.fhir.partitioning: {}`
- **THEN** `hapi.fhir.cors.allowed-origin` = `[]` (config.coerce.025) and
  `hapi.fhir.partitioning` = `null` (config.object.001)

#### Scenario: [config.yaml.011] a sequence flattens to indexed elements

- **WHEN** a file holds `supported_resource_types: [Patient, Observation]` under
  `hapi.fhir`
- **THEN** the file contributes `hapi.fhir.supported_resource_types[0]` and
  `[1]`, and the effective configuration reports
  `hapi.fhir.supported-resource-types` = `["Patient", "Observation"]`

#### Scenario: [config.yaml.012] non-string mapping keys take their resolved text

- **WHEN** `hapi.fhir.implementationguides` holds an entry whose key is the
  plain scalar `no`
- **THEN** the implementation guide's map key is `"false"`

#### Scenario: [config.yaml.013] bracketed keys keep their dots

- **WHEN** `hapi.fhir.implementationguides` holds the key `"[a.b]"` with
  `name: e`
- **THEN** `hapi.fhir.implementation-guides[a.b].name` = `"e"`

#### Scenario: [config.yaml.014] block scalars fold as YAML specifies

- **WHEN** `hapi.fhir.logger.format` is written as the `>-` folded block of the
  starter's commented example (four lines)
- **THEN** `hapi.fhir.logger.format` is the four lines joined by single spaces
  with no trailing newline

#### Scenario: [config.yaml.015] commented examples in the packaged file have no effect

- **WHEN** the packaged `application.yaml` is loaded
- **THEN** none of its commented keys (for example `# max_page_size: 200`,
  `# server_address: http://hapi.fhir.org/baseR4`) appears in the effective
  configuration with the commented value

#### Scenario: [config.yaml.016] a YAML syntax error fails to start with its position

- **WHEN** `./application.yaml` is exactly these five lines (the fixture
  `probe/fixtures/config.yaml.016.yaml` in this change):

  ```yaml
  hapi:
    fhir:
      server_address: http://x/fhir
      upliftedRefchains_enabled: false
      supported_resource_types: [${nope3}]
  ```

- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose lines after `Application run failed` and its blank line are exactly
  these, in the form of config.yaml.003 (no exception class prefix, source
  lines indented four spaces plus their own indentation, a caret under the
  `[` at column 31 and under the `{` at column 33, a final blank line):

  ```text
  while parsing a flow sequence
   in 'reader', line 5, column 31:
          supported_resource_types: [${nope3}]
                                    ^
  expected ',' or ']', but got {
   in 'reader', line 5, column 33:
          supported_resource_types: [${nope3}]
                                      ^

  ```

#### Scenario: [config.yaml.017] residual differences from SnakeYAML's YAML 1.1 scanner

- **WHEN** a plain scalar holds U+0085, U+2028 or U+2029; or a YAML syntax
  error falls on a line longer than SnakeYAML's 1023-character reader window
- **THEN** Frevo scans these characters by YAML 1.2's rules (not as line
  breaks) and cuts the error snippet only by the 75-character rule
  (`DEV-0038`: SnakeYAML breaks lines at the three characters and cuts the
  snippet at its window)
- **AND** the tab, comment and `\/` cases of config.yaml.018 to .020 are not
  part of this: they match SnakeYAML
- **AND** oracle: `config-roundtrip`, recordable; the case records HAPI's
  result and asserts Frevo's documented one instead of equality (`DEV-0038`)

#### Scenario: [config.yaml.018] a tab where SnakeYAML looks for the next token is refused

- **WHEN** a tab stands where SnakeYAML's scanner skips only spaces: before
  the first token of a line (`<TAB>hapi:` at column 1, or tab indentation),
  after `:` (`key:<TAB>value`), after a quoted scalar (`a: 'x'<TAB>`), or after
  a flow indicator (`[<TAB>a]`, `{a: 1,<TAB>b: 2}`)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose lines after `Application run failed` and its blank line are, in the
  form of config.yaml.003, `while scanning for the next token`, `found
  character '\t(TAB)' that cannot start any token. (Do not use \t(TAB) for
  indentation)` (a literal backslash and `t`), the mark line ` in 'reader',
  line L, column C:` of the tab, the echoed source line, the caret line and a
  final blank line
- **AND** a tab inside or after a plain scalar, inside a quoted scalar, in a
  comment or in a block scalar's content is accepted, as in SnakeYAML
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.yaml.019] a comment directly after a quoted scalar is accepted

- **WHEN** `./application.yaml` holds `hapi.fhir.server_address: 'a'#c` (or
  `"a"#c`), with no space before `#`
- **THEN** Frevo starts and `hapi.fhir.server-address` = `"a"`
- **AND** oracle: `config-roundtrip`, recordable; case owed (task 27)

#### Scenario: [config.yaml.020] the escape \/ is refused

- **WHEN** `./application.yaml` holds `hapi.fhir.server_address: "a\/b"`
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose lines are, in the form of config.yaml.003, `while scanning a
  double-quoted scalar`, the mark of the opening `"`, `found unknown escape
  character /(47)`, the mark of the `/`, and a final blank line
- **AND** the escapes SnakeYAML accepts are `0 a b t n v f r e <SPACE> " \ N _
  L P`, `x` with two, `u` with four and `U` with eight hexadecimal digits, and
  an escaped line break; every other escaped character is refused the same
  way, including a tab (`"a\<TAB>b"`, which YAML 1.2 accepts): `found unknown
  escape character <TAB>(9)`, with a literal tab, and the mark of the tab
- **AND** oracle: `config-roundtrip`, recordable; case owed (task 27)

#### Scenario: [config.yaml.021] keys of an inline merge source are origin-tracked

- **WHEN** a mapping merges an inline mapping (`m: {a: 2, <<: {a: 1}}`), as
  opposed to an alias (config.yaml.009)
- **THEN** the merged key `a` is never equal to the mapping's own key `a`
  (it keeps its origin, the own key does not), so both entries are kept and
  the later one wins when flattened: `m.a` is `1` for `{a: 2, <<: {a: 1}}`
  and `2` for `{<<: {a: 1}, a: 2}`
- **AND** with aliases the merge follows `SafeConstructor`: own keys win over
  merged ones, earlier sources over later ones (`<<: [*a, *b]`)
- **AND** a merge value that is a scalar fails with `expected a mapping or list
  of mappings for merging, but found scalar`, and a sequence element that is
  not a mapping with `expected a mapping for merging, but found sequence`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.yaml.022] a mapping inside a sequence needs text keys

- **WHEN** a mapping that is an element of a sequence has a key that is not a
  `java.lang.String` after construction: an integer or a boolean
  (`l: [{1: a}]`), or a key merged in from an inline source
  (`l: [{<<: {a: 1}}]`, config.yaml.021)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is the `java.lang.ClassCastException` that Spring's
  flattening throws: `class <key class> cannot be cast to class
  java.lang.String`, followed by the module clause the JVM appends, as the
  record shows it
- **AND** a `null` key there (`l: [{~: a}]`) fails with a
  `java.lang.NullPointerException` line, as the record shows it
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27); the
  exact JVM texts are taken from the record

#### Scenario: [config.yaml.023] empty and whitespace-only keys contribute no prefix

- **WHEN** a key is empty or only whitespace (`"": {hapi.fhir.max_page_size: 3}`,
  `" ": {…}`)
- **THEN** it adds no element to the names beneath it (`StringUtils.hasText`),
  so `max-page-size` = `3`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.yaml.024] explicit tags

- **WHEN** a value carries `!!binary`, `!!set`, `!!omap`, `!!pairs` or
  `!!timestamp`
- **THEN** it is constructed as SafeConstructor constructs it (`byte[]`, a
  `LinkedHashSet`, a `LinkedHashMap`, a list of pairs, a `java.util.Date`), and
  binds as config.coerce.037 states; a malformed one fails in the form of
  config.yaml.003 with SnakeYAML's construction message
- **AND** a local tag (`!foo x`) fails with `could not determine a constructor
  for the tag !foo`, and a global tag under `tag:yaml.org,2002:` that
  SnakeYAML does not define (`!!foo x`) with `Global tag is not allowed:
  tag:yaml.org,2002:foo`, each with its mark lines, as config.yaml.003 lays
  them out
- **AND** the non-specific tag `!` resolves the scalar implicitly, even when
  it is quoted: `- ! 010` and `- ! '010'` are both the integer `8`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.yaml.025] nesting deeper than 50 fails

- **WHEN** a document has a chain of nested nodes (collections, keys and
  scalars alike, each node counting once) longer than 51
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception message is `Nesting Depth exceeded max 50`: SnakeYAML
  refuses to compose a node that has more than 50 open ancestors
  (`Composer.increaseNestingDepth`)
- **AND** so 51 nested flow sequences whose innermost is `[]` (51 nodes) load,
  and 52 fail; 51 nested mappings fail, the 51st mapping's key being node 52,
  while 50 nested mappings whose innermost holds `a: 1` (51 nodes) load
- **AND** oracle: `config-roundtrip`, recordable; case owed (task 27)

### Requirement: Properties files

`frevo-config` SHALL read `.properties` configuration files with Spring Boot
3.5.14's `OriginTrackedPropertiesLoader` syntax.

#### Scenario: [config.properties.001] the three separators

- **WHEN** `./application.properties` holds
  `hapi.fhir.server_address = http://a`, `hapi.fhir.mdm_rules_json_location: x`
  and `hapi.fhir.custom_content_path abc`
- **THEN** the three properties read `"http://a"`, `"x"` and `"abc"`

#### Scenario: [config.properties.002] comments

- **WHEN** lines start with `#` or `!` (other than the `#---` separator)
- **THEN** they contribute nothing

#### Scenario: [config.properties.003] trailing whitespace is kept, leading whitespace is not

- **WHEN** the line is `hapi.fhir.server_address = http://a   `
- **THEN** `hapi.fhir.server-address` = `"http://a   "`

#### Scenario: [config.properties.004] unicode escapes, character escapes and line continuation

- **WHEN** `./application.properties` is the fixture
  `probe/fixtures/config.properties.004.properties` in this change, whose
  first line is `hapi.fhir.custom_content_path \u0041bc` (a backslash, `u`,
  then the four hex digits `0041`), whose second and third lines are
  `hapi.fhir.mdm_rules_json_location = a\` (ending in one backslash) and
  `    b`, and whose fourth line is `hapi.fhir.server_address = x\ty`
- **THEN** `hapi.fhir.custom-content-path` = `"Abc"`,
  `hapi.fhir.mdm-rules-json-location` = `"ab"` (the continuation line's
  leading whitespace removed) and `hapi.fhir.server-address` = `"x<TAB>y"`
  with a real tab character

#### Scenario: [config.properties.005] #--- separates documents

- **WHEN** the file holds `hapi.fhir.default_page_size=5`, a `#---` line,
  `spring.config.activate.on-profile=p` and `hapi.fhir.default_page_size=6`
- **THEN** with no profile active `default-page-size` = `5`, and with profile
  `p` active it is `6`

#### Scenario: [config.properties.006] every value is text

- **WHEN** `./application.properties` holds `hapi.fhir.graphql_enabled=1`
- **THEN** `hapi.fhir.graphql-enabled` = `true` (the string `"1"`,
  config.coerce.002), unlike the YAML integer `1` of config.coerce.004

#### Scenario: [config.properties.007] an empty value is the empty string

- **WHEN** the line is `hapi.fhir.app_content_path=`
- **THEN** `hapi.fhir.app-content-path` = `""`

#### Scenario: [config.properties.008] document separators and comment prefixes

- **WHEN** `./application.properties` is these five lines, with no profile
  active: `spring.config.activate.on-profile=p`,
  `hapi.fhir.default_page_size=5`, `! c`, a separator line `S`, and
  `hapi.fhir.max_page_size=7`
- **THEN** with `S` = `#---` the file is two documents (a separator after a
  comment with the other prefix separates), the second applies and
  `max-page-size` = `7`
- **AND** with `S` = `!---` it is one document, activated only for `p`, and
  `max-page-size` = `2147483647`: `!---` separates documents as `#---` does,
  except straight after a comment line with the same prefix, where it is a
  comment (likewise `#---` straight after a `#` comment)
- **AND** a separator is exactly three `-` after `#` or `!` at column 1,
  optionally followed by whitespace; `  #---`, `#----`, `#--- x` and `#--` are
  comments
- **AND** a comment line straight after a separator reopens the document
  before it: `spring.config.activate.on-profile=p`, `#---`, `# c`,
  `hapi.fhir.max_page_size=7` is one document, so `max-page-size` =
  `2147483647` with no profile active; empty documents are dropped
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.properties.009] a key ending [] expands to indexed elements

- **WHEN** `./application.properties` holds
  `hapi.fhir.supported_resource_types[]=Patient, Obs ,a\,b,,`
- **THEN** `supported-resource-types` = `["Patient", "Obs ", "a,b", ""]`: the
  value is split at unescaped commas into `[0]`, `[1]`, …, each element's
  leading whitespace skipped and its trailing whitespace kept, and a final
  empty element after the last comma dropped
- **AND** `hapi.fhir.supported_resource_types[]=` gives `[""]`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.properties.010] a properties file is read as ISO-8859-1

- **WHEN** `./application.properties` holds `hapi.fhir.server_address=café`
  encoded in UTF-8
- **THEN** `server-address` = `"cafÃ©"` (each byte one character), while
  `hapi.fhir.server_address=café` gives `"café"`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.properties.011] a malformed \u escape fails to start

- **WHEN** a key or value holds `\u` not followed by four hexadecimal digits
  (`hapi.fhir.server_address=\u00g1`, `a=\u12`), or the first characters of a
  comment line after its prefix and whitespace do (`# \uxyzw`), which Spring
  reads to test for a separator
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is `java.lang.IllegalStateException: Malformed \uxxxx
  encoding.`
- **AND** `#  x \uxyzw` (the escape later on the comment line) is skipped
  unread and starts
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.properties.012] origin columns follow Spring's count

- **WHEN** a bound value from a `.properties` file fails to convert
- **THEN** its `Origin:` column counts an escape sequence as one column and the
  four digits of a `\uXXXX` escape as none:
  `hapi.fhir.search_prefetch_thresholds[]=12,x` reports the `x` at
  `1:43`
- **AND** an empty value's origin is the next line at column `0`: line 1
  `hapi.fhir.cr.cql.compiler.verify_only=` (a `boolean`, config.coerce.028)
  reports `Origin: URL [file:application.properties] - 2:0`; at the end of a
  file with no final line break the line is counted once more
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Profiles

`frevo-config` SHALL activate profiles and load profile-specific files and
documents as Spring Boot 3.5.14 does, including the starter's packaged `cds` and
`elastic` profiles, and SHALL activate `spring.config.activate.on-cloud-platform`
documents against the cloud platform Spring Boot 3.5.14 decides, detected from
the environment or enforced by `spring.main.cloud-platform`, as HAPI 8.12.0
does.

#### Scenario: [config.profile.001] the packaged cds profile

- **WHEN** `SPRING_PROFILES_ACTIVE=cds`
- **THEN** `profiles.active` = `["cds"]`
- **AND** `hapi.fhir.cr.enabled` = `true`, `hapi.fhir.cdshooks.enabled` =
  `true`, `hapi.fhir.allow-external-references` = `true`,
  `hapi.fhir.cr.cql.terminology.valueset-pre-expansion-mode` = `"REQUIRE"`,
  `hapi.fhir.cr.cql.terminology.code-lookup-mode` = `"USE_CODESYSTEM_URL"`,
  `hapi.fhir.cr.cql.namespaces` = `{"hl7.fhir.uv.cql":
  "http://hl7.org/fhir/uv/cql", "hl7.fhir.us.cql": "http://hl7.org/fhir/us/cql"}`
- **AND** `hapi.fhir.implementation-guides` has the entries `cql`
  (`hl7.fhir.uv.cql` `2.0.0`) and `uscql` (`hl7.fhir.us.cql` `1.0.0`), each
  with `install-mode` = `"STORE_AND_INSTALL"` and the eight
  `install-resource-types` of the packaged file
- **AND** keys the profile file does not set keep their packaged
  `application.yaml` value, so `hapi.fhir.tester.home.name` = `"Local Tester"`

#### Scenario: [config.profile.002] the packaged elastic profile

- **WHEN** `SPRING_PROFILES_ACTIVE=elastic`
- **THEN** `hapi.fhir.advanced-lucene-indexing` = `true` and
  `hapi.fhir.search-index-full-text-enabled` = `true`
- **AND** gate `elasticsearch` is on (config.gate.020)

#### Scenario: [config.profile.003] external base files beat packaged profile files

- **WHEN** `SPRING_PROFILES_ACTIVE=cds` and `./application.yaml` sets
  `hapi.fhir.cdshooks.enabled: false`
- **THEN** `hapi.fhir.cdshooks.enabled` = `false`
- **AND** the order, lowest first, is packaged base, packaged profile, external
  base, external profile

#### Scenario: [config.profile.004] the last active profile wins

- **WHEN** `./application-a.yaml` sets `hapi.fhir.default_page_size: 11` and
  `./application-b.yaml` sets it to `12`
- **THEN** with `--spring.profiles.active=a,b` it is `12`, and with
  `--spring.profiles.active=b,a` it is `11`

#### Scenario: [config.profile.005] a profile-specific file beats a profile document in a base file

- **WHEN** `./application.yaml` has a document with
  `spring.config.activate.on-profile: a` setting `default_page_size: 2`, and
  `./application-b.yaml` sets it to `10`
- **THEN** with profiles `a,b` and with `b,a` it is `10`

#### Scenario: [config.profile.006] on-profile documents, negation and expressions

- **WHEN** `./application.yaml` holds a plain document setting
  `default_page_size: 1`, a document `on-profile: a` setting
  `default_page_size: 2` and `max_page_size: 2`, a document `on-profile: "!a"`
  setting `max_page_size: 3`, and a document `on-profile: a & b` setting
  `server_address: a-and-b`
- **THEN** with no profile: `default-page-size` = `1`, `max-page-size` = `3`,
  `server-address` = `null`
- **AND** with profile `a`: `2`, `2`, `null`
- **AND** with profiles `a,b`: `max-page-size` = `2` and `server-address` = `"a-and-b"`

#### Scenario: [config.profile.007] the default profile

- **WHEN** no profile is active and `./application-default.yaml` sets
  `hapi.fhir.server_address: default-profile`
- **THEN** `hapi.fhir.server-address` = `"default-profile"` and
  `profiles.active` = `[]`
- **AND** with any profile active `application-default.yaml` is not loaded

#### Scenario: [config.profile.008] spring.profiles.default renames the default profile

- **WHEN** Frevo is started with `--spring.profiles.default=dd` and
  `./application-dd.yaml` sets `hapi.fhir.server_address: dflt`
- **THEN** `hapi.fhir.server-address` = `"dflt"` and `profiles.default` = `["dd"]`

#### Scenario: [config.profile.009] spring.profiles.include adds profiles ahead of the active ones

- **WHEN** `./application.yaml` holds `spring.profiles.include: b` and
  `SPRING_PROFILES_ACTIVE=cds`
- **THEN** `profiles.active` = `["b", "cds"]` and `./application-b.yaml` applies

#### Scenario: [config.profile.010] spring.profiles.active set in a file activates profiles

- **WHEN** `./application.yaml` holds `spring.profiles.active: cds`
- **THEN** `profiles.active` = `["cds"]` and the packaged `application-cds.yaml` applies

#### Scenario: [config.profile.011] profile groups expand in place

- **WHEN** `./application.yaml` holds `spring.profiles.group.g: b,a`, the profile
  files of config.profile.004 exist, and `--spring.profiles.active=g`
- **THEN** `profiles.active` = `["g", "b", "a"]` and `default-page-size` = `11`

#### Scenario: [config.profile.012] spring.profiles.active in a profile-specific file fails to start

- **WHEN** `SPRING_PROFILES_ACTIVE=q` and `./application-q.yaml` holds
  `spring.profiles.active: x`
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is
  `org.springframework.boot.context.config.InvalidConfigDataPropertyException:
  Property 'spring.profiles.active' imported from location 'file
  [application-q.yaml]' is invalid in a profile specific resource [origin: URL
  [file:application-q.yaml] - 1:25]`

#### Scenario: [config.profile.013] spring.profiles.active in an on-profile document is ignored

- **WHEN** `./application.yaml` has a document `on-profile: q` holding
  `spring.profiles.active: r`, and `SPRING_PROFILES_ACTIVE=q`
- **THEN** Frevo starts and `profiles.active` = `["q"]`

#### Scenario: [config.profile.014] on-cloud-platform documents for a real platform never activate

The title is the archived one, kept because `openspec` matches a MODIFIED
requirement's scenarios by title and cannot rename one. It no longer
describes the behaviour: since the owner decision of 2026-12-18 these
documents activate when their platform is active, as below.

- **WHEN** `./application.yaml` has a plain document setting
  `hapi.fhir.max_page_size: 1` and a document with
  `spring.config.activate.on-cloud-platform: kubernetes` setting
  `hapi.fhir.default_page_size: 7`, and the environment has
  `KUBERNETES_SERVICE_HOST` and `KUBERNETES_SERVICE_PORT` set
- **THEN** Frevo starts with `default-page-size` = `7` and `max-page-size` =
  `1`, as HAPI does
- **AND** with no platform variable the same document applies when
  `--spring.main.cloud-platform=kubernetes` is given, or when the plain
  document of `./application.yaml` holds `spring.main.cloud-platform:
  kubernetes`; an `on-cloud-platform: heroku` document applies with `DYNO=1`
- **AND** with no platform detected or enforced it does not apply:
  `default-page-size` = `20`
- **AND** a document for a real platform (`cloud_foundry`, `heroku`, `sap`,
  `nomad`, `kubernetes`, `azure_app_service`) applies exactly when the
  platform decided as config.profile.028 to .031 state is that platform; the
  `none` document follows config.profile.019 and never applies together with
  a real platform's document (config.profile.032)
- **AND** Frevo does not differ from HAPI here: item (3) of `DEV-0031` ("a
  document for a real platform never activates") was retired by the owner on
  2026-12-18
- **AND** oracle: `config-roundtrip`, probe runner, recorded: cases
  `config.profile.014` (the Kubernetes variables), `-b` (the argument), `-c`
  (`DYNO=1` and a `heroku` document) and `-d` (the property in
  `./application.yaml`), for each of which HAPI reports `default-page-size` =
  `7`; they are graded by equality, no longer as `deviation: DEV-0031` cases;
  the no-platform case is owed (add-server-skeleton task 29)

#### Scenario: [config.profile.015] profile names are validated

- **WHEN** `SPRING_PROFILES_ACTIVE` is `a b`
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002 with `Property: spring.profiles.active`, `Value: "a b"`,
  `Origin: System Environment Property "SPRING_PROFILES_ACTIVE"` and
  `Reason: java.lang.IllegalStateException: Profile 'a b' must contain a
  letter, digit or allowed char ('-', '_', '.', '+', '@')`
- **AND** `-x`, `a/b`, `x!` and `a,,b` fail with the run-failed output of
  config.error.007 whose exception lines are
  `java.lang.IllegalStateException: Invalid profile property value found in
  Environment under 'spring.profiles.active'` and, respectively, `Caused by:
  java.lang.IllegalStateException: Profile '-x' must start and end with a
  letter or digit`, `… Profile 'a/b' must contain a letter, digit or allowed
  char ('-', '_', '.', '+', '@')`, `… Profile 'x!' must contain …` and `…
  Invalid empty profile`
- **AND** `a.b+c@d_e` is accepted, and ` a , b ` gives `profiles.active` =
  `["a", "b"]`

#### Scenario: [config.profile.016] spring.profiles.validate=false turns validation off

- **WHEN** `SPRING_PROFILES_ACTIVE=-x` and `--spring.profiles.validate=false`
- **THEN** Frevo starts and `profiles.active` = `["-x"]`

#### Scenario: [config.profile.017] the legacy spring.profiles key fails to start

- **WHEN** `./application.yaml` holds `spring.profiles: dev` (the Boot 2.3
  form of `spring.config.activate.on-profile`)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is
  `org.springframework.boot.context.config.InvalidConfigDataPropertyException:
  Property 'spring.profiles' imported from location 'file [application.yaml]'
  is invalid and should be replaced with 'spring.config.activate.on-profile'
  [origin: URL [file:application.yaml] - 1:18]`

#### Scenario: [config.profile.018] include and default are invalid in a profile-specific file; group is not

- **WHEN** `SPRING_PROFILES_ACTIVE=q` and `./application-q.yaml` holds
  `spring.profiles.include: x`, or in a second run `spring.profiles.default: x`
- **THEN** Frevo fails to start as config.profile.012 does, with `Property
  'spring.profiles.include'` (or `'spring.profiles.default'`) `imported from
  location 'file [application-q.yaml]' is invalid in a profile specific
  resource [origin: URL [file:application-q.yaml] - 1:26]`
- **AND** `spring.profiles.group.g: x` there starts, with `profiles.active` =
  `["q"]`

#### Scenario: [config.profile.019] on-cloud-platform: none applies when no platform is detected

- **WHEN** `./application.yaml` has a document with
  `spring.config.activate.on-cloud-platform: none` (any case) setting
  `hapi.fhir.default_page_size: 7`
- **THEN** with no platform detected it applies: `default-page-size` = `7`
- **AND** it does not apply (`20`) when a platform is detected from the
  sources present before any file is read: `VCAP_APPLICATION` or
  `VCAP_SERVICES` (Cloud Foundry), `DYNO` (Heroku), `HC_LANDSCAPE` (SAP),
  `NOMAD_ALLOC_ID` (Nomad), `KUBERNETES_SERVICE_HOST` with
  `KUBERNETES_SERVICE_PORT`, or any `<X>_SERVICE_HOST` with `<X>_SERVICE_PORT`,
  in the environment (Kubernetes), or all four of `WEBSITE_SITE_NAME`,
  `WEBSITE_INSTANCE_ID`, `WEBSITE_RESOURCE_GROUP` and `WEBSITE_SKU` (Azure App
  Service)
- **AND** the detection reads the sources present before any file is read:
  the Cloud Foundry, Heroku, SAP, Nomad and Azure checks look in every one of
  them (so `--DYNO=1` or `JAVA_TOOL_OPTIONS=-DDYNO=1` detects Heroku), the
  Kubernetes check in the environment only
- **AND** `spring.main.cloud-platform` decides instead of detection when it
  names a `CloudPlatform` constant, ignoring case. It is bound after the
  default locations and their imports are loaded, so it is enforced from an
  initial source or from a document with no `spring.config.activate.*`: with
  `KUBERNETES_SERVICE_HOST` and `_PORT` set, `spring.main.cloud-platform:
  none` in a plain document of `./application.yaml` applies the `none`
  document, and `kubernetes` there (or as an argument) does not apply it
- **AND** a value that names no constant (`foo`) turns detection off only when
  an initial source sets it, because detection reads the environment before
  any configuration file is in it: on Kubernetes,
  `--spring.main.cloud-platform=foo` applies the `none` document, while `foo`
  in `./application.yaml` leaves Kubernetes detected and does not apply it
- **AND** the platform decided here is the one every `on-cloud-platform`
  document is matched against: a document for a real platform applies when
  it names that platform (config.profile.014, .028 to .031), and never
  together with the `none` document (config.profile.032)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.020] invalid on-cloud-platform and spring.profiles.validate values

- **WHEN** a document has `spring.config.activate.on-cloud-platform: k8s` (a
  value that matches no `CloudPlatform` constant leniently; `kubernetes` and
  `Cloud-Foundry` do match)
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002: `Failed to bind properties under
  'spring.config.activate.on-cloud-platform' to
  org.springframework.boot.cloud.CloudPlatform:`, `Value: "k8s"`, its origin,
  the enum conversion `Reason:` of config.coerce.018 for that type, and the
  enum action listing `AZURE_APP_SERVICE`, `CLOUD_FOUNDRY`, `HEROKU`,
  `KUBERNETES`, `NOMAD`, `NONE`, `SAP`
- **AND** `spring.profiles.validate` converts as config.coerce.002 does (`true`,
  `on`, `yes`, `1`, `false`, `off`, `no`, `0`, trimmed, any case; blank is
  unset); another value (`--spring.profiles.validate=maybe`) fails with the
  failure-analysis output `Failed to bind properties under
  'spring.profiles.validate' to java.lang.Boolean:` and config.coerce.003's
  `Reason:`
- **AND** in both, `Reason:` is the conversion failure of the value after
  placeholder resolution (config.placeholder.014) and `Value:` the raw value
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.021] profile properties in documents that are not active

- **WHEN** `./application.yaml` has a document `on-profile: q` holding
  `spring.profiles.active: r`, no other source sets profiles, and `q` is not
  active
- **THEN** `profiles.active` = `["r"]`: while profiles are computed, the
  binding of `spring.profiles.active` and `spring.profiles.default` sees
  documents that are not active (config.profile.013 holds because a higher
  source sets the profiles there)
- **AND** `spring.main.cloud-platform` or `spring.profiles.validate` set in
  such a document fails to start with the run-failed output of
  config.error.007 whose exception line is
  `org.springframework.boot.context.config.InactiveConfigDataAccessException:
  Inactive property source '<source>' imported from location '<location>'
  cannot contain property '<name>' [origin: <origin>]`
- **AND** `spring.profiles.include` (or `spring.profiles.include[0]`) in such a
  document fails the same way
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.022] malformed profile expressions

- **WHEN** an `on-profile` value is `a & b | c` (operators mixed without
  parentheses), `()`, or blank (`" "`)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is `java.lang.IllegalArgumentException: Malformed
  profile expression [a & b | c]` (or `[()]`), or `Invalid profile expression
  []: must contain text` (the expression trimmed)
- **AND** it fails only once the profiles are known, only for a document whose
  cloud-platform condition passes, and every expression of a document is
  parsed before any is matched
- **AND** `(a)(b)` means `a | b`, and a trailing `a &` means `a`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.023] includes come from every document, each validated by its own setting

- **WHEN** `spring.profiles.include` is set in more than one document or source
- **THEN** every active contributor's includes are added, in precedence order,
  not only the first source's
- **AND** each is validated with the `spring.profiles.validate` of its own
  document, so `--spring.profiles.validate=false` does not exempt
  `spring.profiles.include: -x` written in `application.yaml`, which fails with
  the failure-analysis output `Failed to bind properties under
  'spring.profiles.include' to java.util.List<java.lang.String>:`
- **AND** an include its own document exempts (`spring.profiles.validate:
  false` beside `spring.profiles.include: -x`) is accepted: Frevo starts with
  `profiles.active` = `["-x"]`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.024] an invalid element of an indexed profile list

- **WHEN** `--spring.profiles.active[0]=a --spring.profiles.active[1]=-x`
- **THEN** Frevo fails to start with the failure-analysis output whose
  description is `Failed to bind properties under 'spring.profiles.active[1]'
  to java.lang.String:` and `Property: spring.profiles.active[1]`, with
  config.profile.015's `Reason:` for `-x`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.025] the environment refuses empty and negated names when profiles are applied

- **WHEN** `--spring.profiles.validate=false` and the final active or default
  profiles hold an empty name (`spring.profiles.active: a,,b` in
  `application.yaml`, or `--spring.profiles.default=,`) or a name starting
  with `!` (`!x`)
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception line is `java.lang.IllegalArgumentException: Invalid profile
  []: must contain text` or `java.lang.IllegalArgumentException: Invalid
  profile [!x]: must not begin with ! operator`
- **AND** the check runs after the config data is loaded and every mandatory
  location checked, default profiles before active ones, so a missing
  mandatory location is reported first
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.026] group expansion

- **WHEN** profile groups are defined in several sources and refer to each
  other
- **THEN** a group's members come from the highest-ranked source that names
  the group; groups expand recursively, depth first, each name once (so a
  cycle ends), and the default profiles are expanded too
- **AND** a value on `spring.profiles.group` itself, with no source holding a
  name beneath it, fails with the failure-analysis output `Failed to bind
  properties under 'spring.profiles.group' to
  org.springframework.util.MultiValueMap<java.lang.String,
  java.lang.String>:` and `Reason:
  org.springframework.core.convert.ConverterNotFoundException: No converter
  found capable of converting from type [java.lang.String] to type
  [org.springframework.util.MultiValueMap<java.lang.String,
  java.lang.String>]`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27); the
  failure text is derived from `Profiles.java` and the binder, not yet recorded

#### Scenario: [config.profile.027] profile-name characters are Java letters and digits

- **WHEN** a profile name holds letters or decimal digits of any script
  (`prüfung`, `٥`)
- **THEN** it is accepted (`Character.isLetterOrDigit` over UTF-16 units)
- **AND** a name holding a supplementary character (`a😀`) fails as
  config.profile.015 does, the check failing on its low surrogate
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.profile.028] each real platform is detected from its own variables

- **WHEN** no source sets `spring.main.cloud-platform`, `./application.yaml`
  has a plain document setting `hapi.fhir.max_page_size: 1` and a document
  with `spring.config.activate.on-cloud-platform: <platform>` setting
  `hapi.fhir.default_page_size: 7`, and the environment holds the variables
  of one row:
  - `cloud_foundry`: `VCAP_APPLICATION`, or `VCAP_SERVICES`
  - `heroku`: `DYNO`
  - `sap`: `HC_LANDSCAPE`
  - `nomad`: `NOMAD_ALLOC_ID`
  - `kubernetes`: `KUBERNETES_SERVICE_HOST` with `KUBERNETES_SERVICE_PORT`,
    or any pair `<X>_SERVICE_HOST` with `<X>_SERVICE_PORT`
    (`FOO_SERVICE_HOST=10.0.0.2` with `FOO_SERVICE_PORT=80`)
  - `azure_app_service`: all four of `WEBSITE_SITE_NAME`,
    `WEBSITE_INSTANCE_ID`, `WEBSITE_RESOURCE_GROUP` and `WEBSITE_SKU`
- **THEN** Frevo starts with `default-page-size` = `7`
- **AND** a variable's presence counts, not its value: one set to the empty
  string detects (`DYNO=` gives Heroku)
- **AND** an incomplete set detects nothing and the document does not apply
  (`default-page-size` = `20`): `KUBERNETES_SERVICE_HOST` alone,
  `FOO_SERVICE_HOST` alone, or three of the four Azure variables
- **AND** a document naming another platform does not apply: with the
  Kubernetes variables set, an `on-cloud-platform: heroku` document gives
  `20`
- **AND** the `on-cloud-platform` value names its platform leniently, as
  config.profile.020 binds it: `KUBERNETES`, `Cloud-Foundry` and
  `azure-app-service` each name theirs
- **AND** detection reads only the sources present before any configuration
  file is read (config.profile.019): the Cloud Foundry, Heroku, SAP, Nomad and
  Azure checks look in each of them (`--DYNO=1`,
  `JAVA_TOOL_OPTIONS=-DDYNO=1` and `SPRING_APPLICATION_JSON={"DYNO":"1"}`
  each give Heroku), the Kubernetes check in the process environment only
  (`--KUBERNETES_SERVICE_HOST=10.0.0.1 --KUBERNETES_SERVICE_PORT=443` gives
  nothing)
- **AND** a variable written in a configuration file never detects: `DYNO: 1`
  in `./application.yaml` leaves the `heroku` document unapplied, although
  the forwarded-header valve, which reads the full environment, sees Heroku
  (server.address.007)
- **AND** oracle: `config-roundtrip`, probe runner; recorded for
  `kubernetes` and `heroku` (config.profile.014, `-c`); the other rows and
  clauses are recordable, cases owed (add-server-skeleton task 29)

#### Scenario: [config.profile.029] when several platforms are detected the first in declaration order is active

- **WHEN** no source sets `spring.main.cloud-platform`, the environment holds
  `DYNO=1` and the Kubernetes variables, and `./application.yaml` has a plain
  document setting `hapi.fhir.max_page_size: 1`, an `on-cloud-platform:
  heroku` document setting `hapi.fhir.default_page_size: 7` and an
  `on-cloud-platform: kubernetes` document setting `hapi.fhir.max_page_size:
  8`
- **THEN** `default-page-size` = `7` and `max-page-size` = `1`: only the
  Heroku document applies
- **AND** one platform at most is active: the first detected in
  `CloudPlatform`'s declaration order, `cloud_foundry`, `heroku`, `sap`,
  `nomad`, `kubernetes`, `azure_app_service`; so `VCAP_SERVICES` with the
  four Azure variables is Cloud Foundry, and the Kubernetes variables with
  the four Azure variables are Kubernetes
- **AND** oracle: `config-roundtrip`, probe runner, recordable; cases owed
  (add-server-skeleton task 29)

#### Scenario: [config.profile.030] spring.main.cloud-platform enforces a platform

- **WHEN** no platform variable is set, `./application.yaml` has an
  `on-cloud-platform: heroku` document setting
  `hapi.fhir.default_page_size: 7`, and Frevo is started with
  `--spring.main.cloud-platform=heroku`
- **THEN** `default-page-size` = `7`
- **AND** an enforced platform replaces detection: with the Kubernetes
  variables set, `--spring.main.cloud-platform=heroku` applies the `heroku`
  document and not an `on-cloud-platform: kubernetes` one, and
  `--spring.main.cloud-platform=none` applies neither (only an
  `on-cloud-platform: none` document, config.profile.019)
- **AND** the value enforces a platform only when it equals a
  `CloudPlatform` constant's name ignoring case (`HEROKU`, `Heroku`,
  `cloud_foundry`, `azure_app_service`); unlike `on-cloud-platform` it is not
  matched leniently, so `cloud-foundry`, `azure-app-service` and `k8s`
  enforce nothing, and given in an initial source they also turn detection
  off (config.profile.019's `foo`): with `VCAP_APPLICATION` set,
  `--spring.main.cloud-platform=cloud-foundry` applies an `on-cloud-platform:
  none` document and not an `on-cloud-platform: cloud_foundry` one
- **AND** every initial source and environment spelling sets it:
  `SPRING_MAIN_CLOUDPLATFORM=heroku`, `SPRING_MAIN_CLOUD_PLATFORM=heroku`,
  `JAVA_TOOL_OPTIONS=-Dspring.main.cloud-platform=heroku` and
  `SPRING_APPLICATION_JSON={"spring":{"main":{"cloud-platform":"heroku"}}}`
  each apply the `heroku` document
- **AND** a higher-ranked source wins (config.source.019):
  `--spring.main.cloud-platform=heroku` with `spring.main.cloud-platform:
  kubernetes` in the plain document of `./application.yaml` applies the
  `heroku` document and not the `kubernetes` one, with or without the
  Kubernetes variables
- **AND** oracle: `config-roundtrip`, probe runner; enforcement of
  `kubernetes` by an argument and by `./application.yaml` is recorded
  (config.profile.014 `-b`, `-d`); the other clauses are recordable, cases
  owed (add-server-skeleton task 29)

#### Scenario: [config.profile.031] the platform is decided once, before any activated document is read

- **WHEN** Frevo loads its configuration
- **THEN** the cloud platform is decided once: after the initial sources, the
  files of the default or configured locations, the files an initial source's
  `spring.config.import` names, and every file imported from a document with
  no `spring.config.activate.*` key are loaded, and before any
  document with a `spring.config.activate.*` key, any profile-specific file
  and any file imported from an activated document is considered; it is not
  revised afterwards
- **AND** `spring.main.cloud-platform` is read for enforcement from the
  initial sources and those plain documents, in precedence order, with
  placeholders resolved as config.placeholder.014 states: with
  `spring.config.import: platform.yaml` in the plain document of
  `./application.yaml` and `spring.main.cloud-platform: heroku` in
  `./platform.yaml`, the `heroku` document of `./application.yaml` applies
- **AND** it enforces nothing from a profile-specific file or from a file
  imported by an activated document: with `SPRING_PROFILES_ACTIVE=p` and no
  platform variable, `spring.main.cloud-platform: heroku` in
  `./application-p.yaml` leaves the `heroku` document of `./application.yaml`
  unapplied (`default-page-size` = `20`), although the forwarded-header valve
  sees it (server.address.007)
- **AND** `spring.main.cloud-platform` written in any document with a
  `spring.config.activate.*` key, an `on-profile` document or an
  `on-cloud-platform` document alike, and whether or not that document would
  apply, fails to start with the `InactiveConfigDataAccessException` output
  of config.profile.021, naming that document's source and location
- **AND** the decided platform holds for every document loaded after it: an
  `on-cloud-platform: kubernetes` document in `./application-p.yaml`
  (profile `p` active) or in a file imported from a plain document applies
  when the Kubernetes variables are set, and not otherwise
- **AND** an unresolvable placeholder in an initial source's value
  (`--spring.main.cloud-platform=${nope}`, no source setting `nope`) fails to
  start before any document is activated, in the run-failed form of
  config.error.007 with no process id, whose one exception line is
  `org.springframework.util.PlaceholderResolutionException: Could not resolve
  placeholder 'nope' in value "${nope}"`; the same value in a configuration
  file stays text and enforces nothing (config.placeholder.017)
- **AND** oracle: `config-roundtrip`, probe runner, recordable; cases owed
  (add-server-skeleton task 29); the placeholder failure is derived from
  `CloudPlatform.isActive`'s strict `Environment.getProperty` read, not yet
  recorded

#### Scenario: [config.profile.032] the none document and a real platform's documents never apply together

- **WHEN** `./application.yaml` has an `on-cloud-platform: none` document
  setting `hapi.fhir.default_page_size: 7` and an `on-cloud-platform:
  kubernetes` document setting `hapi.fhir.default_page_size: 8`
- **THEN** `default-page-size` is `8` with the Kubernetes variables set and
  `7` without them
- **AND** with the Kubernetes variables set it is `7` under
  `--spring.main.cloud-platform=none` or `--spring.main.cloud-platform=foo`
  (detection turned off), `8` under `spring.main.cloud-platform: foo` in the
  plain document of `./application.yaml` (detection still on), and `20`
  under `--spring.main.cloud-platform=heroku` (neither document)
- **AND** a document holding both `on-cloud-platform` and `on-profile`
  applies only when both hold; its profile expression is parsed only when its
  platform condition passes (config.profile.022)
- **AND** a real platform's document may hold what a plain document may: its
  `spring.config.import` is loaded only when the document applies (a missing
  mandatory import in a `kubernetes` document fails to start only when
  Kubernetes is the platform);
  its `spring.profiles.include` adds profiles when it applies and fails as
  config.profile.021 states when it does not; its `spring.profiles.active` is
  bound whether or not it applies (config.profile.021)
- **AND** oracle: `config-roundtrip`, probe runner, recordable; cases owed
  (add-server-skeleton task 29)

### Requirement: Environment variables

`frevo-config` SHALL map environment variables onto configuration properties
with Spring Boot 3.5.14's `SystemEnvironmentPropertyMapper` and
`DefaultPropertyMapper` on a case-sensitive (Linux) environment.

#### Scenario: [config.env.001] the upper-case underscore form

- **WHEN** `HAPI_FHIR_DEFAULT_PAGE_SIZE=11`
- **THEN** `hapi.fhir.default-page-size` = `11`

#### Scenario: [config.env.002] the upper-case form with the property's separators removed

- **WHEN** `HAPI_FHIR_DEFAULTPAGESIZE=12`
- **THEN** `hapi.fhir.default-page-size` = `12`

#### Scenario: [config.env.003] dotted variable names bind with relaxed matching

- **WHEN** one of `hapi.fhir.default_page_size=13`,
  `hapi.fhir.default-page-size=14` or `hapi.fhir.defaultPageSize=17` is set
  (the starter README's `-e hapi.fhir.default_encoding=xml` form and the Helm
  chart's `spring.jpa.properties.hibernate.dialect` form)
- **THEN** `hapi.fhir.default-page-size` is `13`, `14` or `17` respectively

#### Scenario: [config.env.004] forms that do not bind

- **WHEN** `HAPI_FHIR__DEFAULT_PAGE_SIZE=18` is set
- **THEN** `hapi.fhir.default-page-size` = `20`
- **AND** on Linux, where variable names are case-sensitive and where HAPI
  runs, the mixed-case `Hapi_Fhir_Default_Page_Size=16` does not bind either
  (`20`)
- **AND** the all-lower-case `hapi_fhir_default_page_size=15` does bind, on
  Linux too (`15`), as the oracle's Linux run records: Spring Boot 3.5.14's
  `SystemEnvironmentPropertyMapper` looks a property up under its upper-case
  and its lower-case environment forms ([design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 3.4); likewise the
  exact read `hapi.fhir.ips_enabled` sees `hapi_fhir_ips_enabled=true`
  (config.read.004)

#### Scenario: [config.env.005] nested properties and camelCase upstream names

- **WHEN** `HAPI_FHIR_CORS_ALLOW_CREDENTIALS=true`
- **THEN** `hapi.fhir.cors.allow-credentials` = `true`

#### Scenario: [config.env.006] list elements by index

- **WHEN** `HAPI_FHIR_SUPPORTEDRESOURCETYPES_0=Patient` and
  `HAPI_FHIR_SUPPORTEDRESOURCETYPES_1=Obs`
- **THEN** `hapi.fhir.supported-resource-types` = `["Patient", "Obs"]`
- **AND** `HAPI_FHIR_SUPPORTED_RESOURCE_TYPES_0=Patient` alone gives `["Patient"]`
- **AND** `HAPI_FHIR_SUPPORTED_RESOURCE_TYPES_0_=Patient` binds nothing

#### Scenario: [config.env.007] an indexed variable replaces the whole collection

- **WHEN** `HAPI_FHIR_LOGICAL_URLS_0=x`
- **THEN** `hapi.fhir.logical-urls` = `["x"]`, discarding the packaged eight

#### Scenario: [config.env.008] comma-separated values

- **WHEN** `HAPI_FHIR_SEARCH_PREFETCH_THRESHOLDS=1,2`
- **THEN** `hapi.fhir.search-prefetch-thresholds` = `[1, 2]`

#### Scenario: [config.env.009] map entries through the upper-case form are lower-cased

- **WHEN** `HAPI_FHIR_IMPLEMENTATIONGUIDES_SWISS_NAME=swiss.x` and
  `HAPI_FHIR_CR_CQL_NAMESPACES_FOO=http://foo`
- **THEN** `hapi.fhir.implementation-guides.swiss.name` = `"swiss.x"` and
  `hapi.fhir.cr.cql.namespaces.foo` = `"http://foo"`
- **AND** `hapi.fhir.implementationguides.someIg.name=com.org.something` (the
  README's dotted form) creates the entry `someIg` with its case kept

#### Scenario: [config.env.010] map entry fields merge with lower sources

- **WHEN** `HAPI_FHIR_TESTER_HOME_NAME=EnvTester`
- **THEN** `hapi.fhir.tester.home.name` = `"EnvTester"` and
  `hapi.fhir.tester.home.server-address` = `"http://localhost:8080/fhir"`
  (from the packaged file)

#### Scenario: [config.env.011] a map key with digits or underscores cannot be addressed in upper-case form

- **WHEN** `HAPI_FHIR_IMPLEMENTATIONGUIDES_IPS_1_0_0_NAME=ips.x` is the only
  implementation-guide setting
- **THEN** `hapi.fhir.implementation-guides` = `null`

#### Scenario: [config.env.012] variable values are text

- **WHEN** `HAPI_FHIR_GRAPHQL_ENABLED=1`
- **THEN** `hapi.fhir.graphql-enabled` = `true`

#### Scenario: [config.env.013] the oracle's own environment binds

- **WHEN** Frevo is given exactly the `hapi` service environment of
  `harness/docker-compose.yml`
- **THEN** every `HAPI_FHIR_*` variable there that names a bound property takes
  effect, and `HAPI_FHIR_ALLOW_PLACEHOLDER_REFERENCES` (no such property)
  changes nothing (config.unknown.001)

#### Scenario: [config.env.014] a variable named like an argument is not an argument

- **WHEN** the environment has a variable whose name is
  `--spring.config.location` and whose value is `file:///configs/x.yaml` (the
  starter README's `docker run -e "--spring.config.location=…"` form), and
  `/configs/x.yaml` sets only `hapi.fhir.default_page_size: 61`
- **THEN** the variable is applied as `spring.config.location`, as the
  oracle's recorded HAPI run shows: under the dotted-name mapper the element
  `--spring` has the uniform form `spring` (dashes are not significant,
  [design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 3.4), so the name equals `spring.config.location`
- **AND** so the default locations and the packaged files are not loaded and
  `/configs/x.yaml` is (a missing mandatory location would fail with
  config.source.008's report instead), and because nothing then sets
  `hapi.fhir.fhir_version`, Frevo fails to start as config.gate.005 does,
  without the application-name field, since the packaged file that sets
  `spring.application.name` is not loaded (config.error.008)
- **AND** the recorded run shows only that the packaged files are not loaded:
  with this case's `x.yaml` both sides fail as config.gate.005 does before
  any value of `/configs/x.yaml` is observable, so that the file is loaded is
  stated, not compared

#### Scenario: [config.env.015] names are enumerated in Java HashMap order

- **WHEN** the binder or a raw name scan enumerates the arguments or the
  environment
- **THEN** it meets their names in Java `HashMap` order, as
  `CommandLineArgs.optionArgs` and `System.getenv()` hold them, not in the
  order given; for the environment the hash is `Arrays.hashCode` of the name's
  bytes and the map is filled from the last variable to the first, so of a
  variable defined twice the first definition wins
- **AND** oracle: source-derived from the JDK 21 `ProcessEnvironment` and
  recorded in the pinned image (`crates/frevo-config/src/sources/testdata/getenv-order.jsonl`);
  a duplicate variable cannot be set through the harness's container
  environment, so that clause is not differential

#### Scenario: [config.env.016] names with no element are never found

- **WHEN** the environment has variables named `_` or `__`, or an argument or
  system property has the empty name (`-D=v`)
- **THEN** they map to no property and change nothing
- **AND** a dotted variable name with a leading `--` is printed as set, both
  dashes kept, while it still names the property without them:
  `--hapi.fhir.default_page_size=abc` fails with `Property:
  hapi.fhir.default-page-size` and `Origin: System Environment Property
  "--hapi.fhir.default_page_size"` (for `--spring.config.location`,
  config.env.014, no report prints the variable's name)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Command-line arguments and SPRING_APPLICATION_JSON

`frevo-config` SHALL accept `--name=value` command-line arguments and a
`SPRING_APPLICATION_JSON` environment variable with Spring Boot 3.5.14's
semantics.

#### Scenario: [config.args.001] --name=value arguments override every other source

- **WHEN** Frevo is started with `--hapi.fhir.default_page_size=4`
- **THEN** `hapi.fhir.default-page-size` = `4` whatever the files and
  environment say (config.source.019)

#### Scenario: [config.args.002] argument names are relaxed

- **WHEN** Frevo is started with `--hapi.fhir.reindex-thread-count=4`
- **THEN** `hapi.fhir.reindex-thread-count` = `4`

#### Scenario: [config.args.003] other arguments are ignored

- **WHEN** Frevo is started with the extra arguments `notanoption` and `-x`
- **THEN** it starts and they change nothing

#### Scenario: [config.args.004] an argument with no value is the empty string

- **WHEN** Frevo is started with `--hapi.fhir.server_address`
- **THEN** `hapi.fhir.server-address` = `""`

#### Scenario: [config.args.005] a repeated argument joins its values with commas

- **WHEN** Frevo is started with `--hapi.fhir.supported_resource_types=A
  --hapi.fhir.supported_resource_types=B`
- **THEN** `hapi.fhir.supported-resource-types` = `["A", "B"]`

#### Scenario: [config.args.006] SPRING_APPLICATION_JSON is flattened like YAML

- **WHEN** `SPRING_APPLICATION_JSON={"hapi":{"fhir":{"server_address":"json"}}}`
- **THEN** `hapi.fhir.server-address` = `"json"`
- **AND** a JSON number or boolean binds as the YAML integer or boolean would

#### Scenario: [config.args.007] invalid SPRING_APPLICATION_JSON fails to start

- **WHEN** `SPRING_APPLICATION_JSON={bad`
- **THEN** Frevo fails to start with the run-failed output of config.error.007
  whose exception lines are exactly
  these three:

  ```text
  org.springframework.boot.json.JsonParseException: Cannot parse JSON
  Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character ('b' (code 98)): was expecting double-quote to start field name
   at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]
  ```

  (the image ships Jackson 2, `jackson-core` 2.21.6 in `WEB-INF/lib`
  beside Jackson 3's 3.1.6, so Spring Boot's
  `JsonParserFactory` parses with it; the quoted character and its decimal
  code are those of the first character Jackson rejects, and the third line
  is the second message line of Jackson's exception, led by one space, giving
  the 1-based line and column of that character)
- **AND** the third line is a message line, not a stack frame: it is not led
  by a tab (config.error.009)

#### Scenario: [config.args.008] spring.application.json as an argument

- **WHEN** Frevo is started with
  `--spring.application.json={"hapi":{"fhir":{"default_page_size":7}}}`
- **THEN** `hapi.fhir.default-page-size` = `7`
- **AND** with `SPRING_APPLICATION_JSON` setting `9` as well it is still `7`;
  with `--hapi.fhir.default_page_size=4` as well it is `4`
- **AND** an invalid value reports `Origin: "spring.application.json" from
  property source "commandLineArgs"`

#### Scenario: [config.args.009] spring.application.json as a system property

- **WHEN** `JAVA_TOOL_OPTIONS=-Dspring.application.json='{"hapi":{"fhir":{"default_page_size":8}}}'`
- **THEN** `hapi.fhir.default-page-size` = `8`, also with
  `SPRING_APPLICATION_JSON` setting `9`; with
  `--spring.application.json=…7…` as well it is `7`
- **AND** an invalid value reports `Origin: "spring.application.json" from
  property source "systemProperties"`
- **AND** without the single quotes the JVM strips the double quotes
  (config.source.024) and Frevo fails to start with the run-failed output of
  config.error.007 whose exception lines are exactly these three (Jackson, as
  in config.args.007; the column is again `2`):

  ```text
  org.springframework.boot.json.JsonParseException: Cannot parse JSON
  Caused by: com.fasterxml.jackson.core.JsonParseException: Unexpected character ('h' (code 104)): was expecting double-quote to start field name
   at [Source: REDACTED (`StreamReadFeature.INCLUDE_SOURCE_IN_LOCATION` disabled); line: 1, column: 2]
  ```

- **AND** an invalid value set this way fails during context refresh, so its
  failure analysis is preceded by the `WARN` line of config.error.008 and no
  `INFO` line, while the unquoted form fails before the context exists and
  has neither

#### Scenario: [config.args.010] --=x is invalid

- **WHEN** Frevo is started with the argument `--=x`
- **THEN** it fails to start with the run-failed output of config.error.007
  whose exception line is `java.lang.IllegalArgumentException: Invalid
  argument syntax: --=x`

#### Scenario: [config.args.011] -- ends option parsing

- **WHEN** Frevo is started with `-- --hapi.fhir.default_page_size=3`
- **THEN** it starts and `default-page-size` = `20`
- **AND** with `--hapi.fhir.default_page_size=3 -- --hapi.fhir.max_page_size=4`
  `default-page-size` = `3` and `max-page-size` = `2147483647`

#### Scenario: [config.args.012] the first = splits name from value

- **WHEN** Frevo is started with `--hapi.fhir.server_address=a=b`
- **THEN** `hapi.fhir.server-address` = `"a=b"`

#### Scenario: [config.args.013] JVM start refusals from the option variables are not reproduced

- **WHEN** `JDK_JAVA_OPTIONS=Main` (a main class), `JAVA_TOOL_OPTIONS=-Xbogus`
  (an option the JVM does not know), or `-Djava.home=/nonexist` in an option
  variable
- **THEN** Frevo reads only the `-D` tokens (config.source.024) and starts
  (`DEV-0037`: HAPI's JVM refuses to start with `Error: Cannot specify main
  class in environment variable JDK_JAVA_OPTIONS` or `Unrecognized option`,
  or, for `java.home`, with `java.lang.ExceptionInInitializerError` and
  `NoSuchFileException: /nonexist/lib/modules`)
- **AND** `-Djava.class.path=…` in either variable is not part of this: it
  does not break HAPI's JVM, the ENTRYPOINT's class path wins, and it is
  graded by equality under config.source.040
- **AND** an unmatched quote still fails as the JVM does (config.source.040)
- **AND** oracle: `config-roundtrip`, recordable; the case records HAPI's
  result and asserts Frevo's documented one instead of equality (`DEV-0037`)

#### Scenario: [config.args.014] spring.application.json is found by relaxed name first, and only the first is read

- **WHEN** the JSON is given as `--Spring.Application.Json=…`,
  `--spring.application.JSON=…` or the variable `Spring_Application_Json`
- **THEN** it is read, each with its own `Origin:`, because Spring first asks
  the relaxed view of every source for `spring.application.json`, then each
  source literally for `spring.application.json` and `SPRING_APPLICATION_JSON`
- **AND** `--spring.applicationJson`, `spring.application-json` and
  `SPRING_APPLICATIONJSON` are not read
- **AND** an empty first value passes the search on to the literal lookups
- **AND** only the first JSON found is parsed: a lower one is ignored even when
  it is malformed (`SPRING_APPLICATION_JSON={bad` with a valid
  `--spring.application.json=…` starts)
- **AND** the flattened JSON ranks below the arguments and above the system
  properties wherever it came from; an empty object adds no source
- **AND** two relaxed spellings in one source fail as config.relaxed.007 does,
  where HAPI starts with the spelling `HashSet` order puts first; this
  extension of `DEV-0032` was approved by the owner on 2026-12-18 and is in
  `docs/deviations.md`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.args.015] SPRING_APPLICATION_JSON is parsed as Jackson 2.21.6 parses it

- **WHEN** `SPRING_APPLICATION_JSON` is blank, `null`, `{}`, `[]`, a malformed
  text, a number of any size, or a valid object followed by other text
- **THEN** a parse failure prints Jackson's own message and ` at [Source: …]`
  location, as config.args.007; blank input fails with Jackson's `No content
  to map due to end-of-input`; `null` at the root fails with a
  `java.lang.NullPointerException` line not wrapped by Spring's
  `JsonParseException`
- **AND** an empty `{}` or `[]` below the root stays a value (an empty map or
  list, config.coerce.037); an integer is an `Integer`, `Long` or `BigInteger`
  by size; Jackson's stream limits apply (nesting depth 1000, number length
  1000, name length 50000); text after the root object is ignored; a lone
  surrogate escape prints as `?`
- **AND** oracle: `config-roundtrip`, recordable; differential beyond the
  recorded cases from `crates/frevo-config/src/sources/testdata/jackson-2.21.6.json`
  (about 240 inputs recorded from Jackson 2.21.6 on JDK 21); cases owed
  (task 27)

### Requirement: Placeholders

`frevo-config` SHALL resolve `${...}` placeholders in configuration values as
Spring Boot 3.5.14 does: leniently when binding a properties class, strictly
when the starter reads a key by name.

#### Scenario: [config.placeholder.001] a placeholder with a default

- **WHEN** `hapi.fhir.server_address: ${MY_BASE:http://fallback}/fhir`
- **THEN** with `MY_BASE` unset `server-address` = `"http://fallback/fhir"`, and
  with `MY_BASE=http://env` it is `"http://env/fhir"`

#### Scenario: [config.placeholder.002] nested defaults

- **WHEN** `hapi.fhir.mdm_rules_json_location: ${MDMX:${MDMY:nested}}`
- **THEN** it is `"nested"`, and `"y"` with `MDMY=y`

#### Scenario: [config.placeholder.003] a placeholder names another property by any spelling

- **WHEN** `hapi.fhir.custom_content_path: ${hapi.fhir.mdm-rules-json-location}`
  and `mdm_rules_json_location` is written in snake case with the value of
  config.placeholder.002
- **THEN** `hapi.fhir.custom-content-path` = `"nested"` (the referenced value
  after its own resolution)

#### Scenario: [config.placeholder.004] an unresolvable placeholder in a bound string stays literal

- **WHEN** `hapi.fhir.supported_resource_types: ["${nope3}"]`
- **THEN** `hapi.fhir.supported-resource-types` = `["${nope3}"]`

#### Scenario: [config.placeholder.005] an unresolvable placeholder in a bound number fails conversion

- **WHEN** `hapi.fhir.default_page_size: ${NOPE}`
- **THEN** Frevo fails to start with `Property: hapi.fhir.default-page-size`,
  `Value: "${NOPE}"` and `Reason: failed to convert java.lang.String to
  java.lang.Integer (caused by java.lang.NumberFormatException: For input
  string: "${NOPE}")`

#### Scenario: [config.placeholder.006] an escaped placeholder is literal

- **WHEN** `hapi.fhir.logger.name: \${escaped}`
- **THEN** `hapi.fhir.logger.name` = `"${escaped}"`

#### Scenario: [config.placeholder.007] a circular reference fails to start

- **WHEN** `hapi.fhir.server_address: ${hapi.fhir.server_address}`
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002 for the binding of `hapi.fhir.server-address` to
  `java.lang.String`, whose reason line is `    Reason:
  org.springframework.util.PlaceholderResolutionException: Circular
  placeholder reference 'hapi.fhir.server_address' in value
  "${hapi.fhir.server_address}" <-- "${hapi.fhir.server_address}"` (one line)

#### Scenario: [config.placeholder.008] placeholders resolve before comma splitting

- **WHEN** `hapi.fhir.cors.allowed_origin: ${ORIGINS:a,b}`
- **THEN** it is `["a", "b"]`, and `["x", "y"]` with `ORIGINS=x, y`

#### Scenario: [config.placeholder.009] the request-logger templates are placeholders too

- **WHEN** `hapi.fhir.logger.error_format: "ERROR - ${requestVerb} ${requestUrl}"`
  and the environment has `requestVerb=GET`
- **THEN** `hapi.fhir.logger.error-format` = `"ERROR - GET ${requestUrl}"`
- **AND** without that variable it is the text as written (HAPI's behaviour,
  reproduced; the hazard is `DEBT-0024`)

#### Scenario: [config.placeholder.010] random values

- **WHEN** `hapi.fhir.server_address: ${random.int(10)}` and
  `hapi.fhir.default_page_size: ${random.int[5,6]}`
- **THEN** `server-address` is a decimal string of an integer in `[0, 10)` and
  `default-page-size` = `5`
- **AND** `${random.uuid}`, `${random.long}`, `${random.int}` and
  `${random.value}` resolve to a UUID, a long, an int and a 32-hex-digit string

#### Scenario: [config.placeholder.011] a key read by name resolves strictly

- **WHEN** `./application.yaml` is `hapi.fhir.app_content_path: ${nope}`
- **THEN** Frevo fails to start, because the starter's
  `@ConditionalOnProperty(prefix = "hapi.fhir", name = "app_content_path")`
  (`web/WebAppFilesConfigurer.java:17`) resolves the value strictly (gate
  `app-content`, config.gate.010), with these config-related lines:
  - the `WARN` line of config.error.008 whose exception is
    `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/web/WebAppFilesConfigurer.class]`;
  - the `INFO` line of config.error.008;
  - the run-failed output of config.error.007 whose exception lines are
    exactly these three:

    ```text
    org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/web/WebAppFilesConfigurer.class]
    Caused by: java.lang.IllegalStateException: Error processing condition on ca.uhn.fhir.jpa.starter.web.WebAppFilesConfigurer
    Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve placeholder 'nope' in value "${nope}"
    ```

- **AND** `hapi.fhir.custom_content_path: ${nope}` and
  `spring.ai.mcp.server.enabled: ${nope}` fail the same way, with the class
  file `ca/uhn/fhir/jpa/starter/web/CustomContentFilesConfigurer.class` or
  `ca/uhn/fhir/jpa/starter/mcp/McpServerConfig.class` in the `WARN` line and
  the first exception line, and the second exception line `Caused by:
  java.lang.IllegalStateException: Error processing condition on
  ca.uhn.fhir.jpa.starter.web.CustomContentFilesConfigurer` or `… on
  ca.uhn.fhir.jpa.starter.mcp.McpServerConfig`; the third line is the same
  `PlaceholderResolutionException` line
- **AND** for the five keys whose value `AppProperties` also binds, no gate is
  reached: `hapi.fhir.mdm_enabled`, `binary_storage_mode`,
  `enable_repository_validating_interceptor`, `ig_runtime_upload_enabled`
  and `ips_enabled` set to `${nope}` fail with the binding failure of
  config.error.002 instead, preceded by the `WARN` line of config.error.008
  that names `PartitionModeConfigurer.class` and no `INFO` line, because the
  lenient binding keeps `${nope}` as text and the text does not convert:
  - `mdm_enabled`: `Failed to bind properties under 'hapi.fhir.mdm-enabled'
    to java.lang.Boolean:`, `Property: hapi.fhir.mdm-enabled`, `Value:
    "${nope}"`, `Origin: URL [file:application.yaml] - 1:24`, `Reason:
    failed to convert java.lang.String to java.lang.Boolean (caused by
    java.lang.IllegalArgumentException: Invalid boolean value '${nope}')`;
  - `enable_repository_validating_interceptor`, `ig_runtime_upload_enabled`
    and `ips_enabled`: the same, under
    `hapi.fhir.enable-repository-validating-interceptor` (origin `1:53`),
    `hapi.fhir.ig-runtime-upload-enabled` (`1:38`) and
    `hapi.fhir.ips-enabled` (`1:24`);
  - `binary_storage_mode`: `Failed to bind properties under
    'hapi.fhir.binary-storage-mode' to
    ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode:`, origin `1:32`,
    `Reason: failed to convert java.lang.String to
    ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode (caused by
    java.lang.IllegalArgumentException: No enum constant
    ca.uhn.fhir.jpa.starter.AppProperties.BinaryStorageMode.${nope})`, and
    the enum action of config.error.002 listing `DATABASE` and `FILESYSTEM`
- **AND** in each case the key is the only line of `./application.yaml`,
  written as `hapi.fhir.<key>: ${nope}` (or `spring.ai.mcp.server.enabled:
  ${nope}`), so the origin column is the column of `$`

#### Scenario: [config.placeholder.012] the JVM's system properties resolve in placeholders

- **WHEN** `hapi.fhir.server_address:
  "${java.io.tmpdir}|${user.dir}|${PID:nopid}|${os.name}|${file.separator}|${loader.path:none}|${user.name}"`
  and Frevo runs in the pinned image's layout
- **THEN** each placeholder resolves to the value the HAPI process has there:
  `java.io.tmpdir` `/tmp`, `user.dir` the working directory, `PID` the
  process id, `os.name` `Linux`, `file.separator` `/`, `loader.path` the
  ENTRYPOINT's `main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes`,
  `user.name` the process user
- **AND** the set of names Frevo provides, and the value rule for each, is
  the set the oracle records from `System.getProperties()` in the pinned image
  ([design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 3.6); `user.dir`, `user.home`, `user.name` and `PID` take
  the running process's values, every other name the value recorded from the
  image

#### Scenario: [config.placeholder.013] JVM-identity properties resolve to the image's values

- **WHEN** a value holds `${java.version}`, `${java.vendor}`, `${java.home}`
  or `${java.class.path}`
- **THEN** each resolves to the value the oracle recorded for the pinned image
  (for example `java.class.path` `/app/main.war`), not to anything about
  Frevo's own build

#### Scenario: [config.placeholder.014] placeholders in spring.config.* and spring.profiles.* values

- **WHEN** `./application.yaml` holds `base: extra` and `spring.config.import:
  ${base}.yaml`, and `./extra.yaml` sets `hapi.fhir.max_page_size: 7`
- **THEN** `max-page-size` = `7`: placeholders in these values are resolved
  leniently before the value is converted or split
- **AND** `spring.config.location`, `.additional-location`, the initial
  `.import`, `.name` and `.on-not-found` resolve against the sources present
  before any file is read; a document's `spring.config.import` and
  `spring.config.activate.*`, the profile lists and groups,
  `spring.profiles.validate` and `spring.main.cloud-platform` resolve against
  the loaded documents: the relaxed view of the initial sources first, then
  each document's source literally, in precedence order, the first value
  winning, with `random.*` after the environment
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.placeholder.015] a placeholder resolved from a document that is not active fails

- **WHEN** `spring.config.import: ${x}.yaml` is resolved and `x` is set in a
  document that is not active (`on-profile: q`, `q` not active), wherever that
  document ranks
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002 for the property being bound: `Failed to bind properties
  under 'spring.config.import' to
  java.util.List<org.springframework.boot.context.config.ConfigDataLocation>:`
  and `Reason:
  org.springframework.boot.context.config.InactiveConfigDataAccessException:
  Inactive property source '<source>' imported from location '<location>'
  cannot contain property 'x' [origin: <origin>]`
- **AND** an import that is not yet bound is first bound with itself as the
  active document, to decide
- **AND** for `spring.main.cloud-platform` and the profile properties the
  `InactiveConfigDataAccessException` is unwrapped and printed in the
  run-failed form of config.error.007
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.placeholder.016] circular references and bad random ranges in configuration-data values

- **WHEN** a `spring.config.*` or `spring.profiles.*` value holds a circular
  placeholder or a malformed `random.*` range (config.placeholder.019)
- **THEN** Frevo fails to start with the failure-analysis output `Failed to
  bind properties under '<name>' to <type>:` (an indexed element named
  `<name>[i]` with its element type) whose `Reason:` is the root cause
  (config.placeholder.007's circular-reference text)
- **AND** two unbound documents whose `spring.config.*` placeholders each need
  the other bound fail with the run-failed output whose exception line is
  `java.lang.StackOverflowError` (HAPI recurses without bound)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27); the
  `StackOverflowError` case is `config.placeholder.016-d`: its config-related
  lines and exit status are compared, its standard error (the JVM's stack
  trace, which differs between runs) is not, and its record is the one
  accepted exception to config.oracle.002 (`GAP-0001` in
  `docs/known-gaps.md`, approved by the owner on 2026-12-18)

#### Scenario: [config.placeholder.017] unresolvable placeholders in the profile and cloud-platform values stay text

- **WHEN** `spring.profiles.active`, `spring.profiles.default` or
  `spring.main.cloud-platform` holds `${nope}` and no source sets `nope`
- **THEN** no `PlaceholderResolutionException` is raised: the profile lists
  keep the text `${nope}`, which profile validation rejects with the
  failure-analysis output of config.profile.015 (`Property:
  spring.profiles.active`, `Value: "${nope}"`, `Reason:
  java.lang.IllegalStateException: Profile '${nope}' must contain a letter,
  digit or allowed char ('-', '_', '.', '+', '@')`)
- **AND** with `--spring.profiles.validate=false` the text is itself the
  profile name: `profiles.active` = `["${nope}"]` (likewise `${my-profile}`
  and `${myProfile}`), or `profiles.default` = `["${nope}"]`
- **AND** `spring.main.cloud-platform: ${nope}` is accepted by the
  configuration layer (no platform is enforced)
- **AND** oracle: `config-roundtrip`, recorded

#### Scenario: [config.placeholder.018] the escape character system property

- **WHEN** `JAVA_TOOL_OPTIONS=-Dspring.placeholder.escapeCharacter.default=%`
  and a named read or gate value holds `%${x}`
- **THEN** the environment's strict resolution (named reads, gates, and the
  reads of config.placeholder.017) treats `%` as the escape, while the binder
  still uses `\` (config.placeholder.006)
- **AND** an empty value disables escaping; a value of two or more UTF-16
  units fails to start with `java.lang.IllegalArgumentException: Value [<v>]
  for property [spring.placeholder.escapeCharacter.default] must be a single
  character or an empty string`, in the run-failed form of config.error.007
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27). HAPI
  throws this while constructing its environment, before logging is
  configured; the output form is to be taken from the record

#### Scenario: [config.placeholder.019] random.* ranges and names

- **WHEN** a placeholder names `random.int<range>`, `random.long<range>` or
  another `random.<x>`
- **THEN** the range is whatever lies between the name plus one character and
  the last character (`random.int<1,5>` is `[1, 5)`); the bounds are parsed
  with no trimming, so `random.int[5, 6]` fails with
  `java.lang.NumberFormatException: For input string: " 6"`
- **AND** a bound of 0 or less fails with `java.lang.IllegalStateException:
  Bound must be positive.`, min >= max with `Lower bound must be less than upper
  bound.`, `random.int()` with `java.lang.ArrayIndexOutOfBoundsException: Index
  0 out of bounds for length 0`, and `random.integer` with
  `java.lang.NumberFormatException: For input string: "ge"`; each in the
  failure-analysis output of the property being bound
- **AND** any other `random.<x>` is 32 lower-case hexadecimal digits; each
  resolution draws a new value (config.placeholder.010-b)
- **AND** `random` ranks above every configuration file, so `random.x` set in
  `application.yaml` is never seen by a placeholder
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.placeholder.020] only text is resolved

- **WHEN** a YAML integer or boolean is bound (`hapi.fhir.default_page_size:
  5`), or a placeholder resolves to such a value
  (`hapi.fhir.server_address: x${hapi.fhir.default_page_size}` with
  `default_page_size: 5`)
- **THEN** a value that is not a `String` is never resolved, and a placeholder
  that resolves to one is replaced by its `String.valueOf` (`"x5"`)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Relaxed property names

`frevo-config` SHALL match a configured name to a starter property with Spring
Boot 3.5.14's relaxed rules: per dot-separated element, ignoring case and every
character that is not a letter or a digit, against the starter's Java bean
property names (not its field names).

#### Scenario: [config.relaxed.001] kebab, snake, camel and upper case all bind

- **WHEN** the key under `hapi.fhir` is written `default-page-size: 5`,
  `defaultPageSize: 6`, `DEFAULT_PAGE_SIZE: 7` (under `HAPI: FHIR:`) or
  `Default__Page--Size: 9`
- **THEN** `hapi.fhir.default-page-size` is `5`, `6`, `7` or `9`

#### Scenario: [config.relaxed.002] a dot is an element separator, not a word separator

- **WHEN** the key is written `hapi.fhir.default.page.size: 8`
- **THEN** `hapi.fhir.default-page-size` = `20`

#### Scenario: [config.relaxed.003] upstream camelCase names accept every spelling

- **WHEN** `uplifted_refchains_enabled: true`,
  `user-request-retry-version-conflicts-interceptor-enabled: true`,
  `cdshooks.client-id-header-name: x`, `cors.allow-credentials: true`,
  `cr.terminology_server_client_settings.max_retry_count: 5`,
  `implementationguides.a.install_mode: STORE_ONLY` and
  `subscription.email.start_tls_enable: true` are set under `hapi.fhir`
- **THEN** each binds to its property

#### Scenario: [config.relaxed.004] names follow the bean property, not the field

- **WHEN** `hapi.fhir.cr.cql.compiler.error_level: Error` is set
- **THEN** `hapi.fhir.cr.cql.compiler.error-severity-level` = `"Info"` (the
  key is unknown and ignored, as in HAPI; the hazard is `DEBT-0025`)
- **AND** `hapi.fhir.cr.cql.compiler.error_severity_level: error` gives `"Error"`

#### Scenario: [config.relaxed.005] a higher source overrides a lower source's other spelling

- **WHEN** the packaged file has `fhir_version: R4` and the environment has
  `hapi.fhir.fhir-version=R5`
- **THEN** `hapi.fhir.fhir-version` = `"R5"`

#### Scenario: [config.relaxed.006] two spellings in one source: kebab-case wins

- **WHEN** one mapping holds `default_page_size: 3` and then `default-page-size: 4`
- **THEN** Frevo starts and `default-page-size` = `4`

#### Scenario: [config.relaxed.007] two non-kebab spellings in one source

- **WHEN** one mapping holds `defaultPageSize: 4` and `default_page_size: 3`
- **THEN** Frevo fails to start with a report naming both spellings and their
  origins (`DEV-0032`: HAPI starts and picks `3` by `java.util.HashSet`
  iteration order; the same holds for `max_page_size` / `maxPageSize`, where it
  picks the snake-case spelling)
- **AND** the oracle records both HAPI runs (cases `config.relaxed.007` and
  `config.relaxed.007-b`, `3` both times) as `DEV-0032`'s evidence; they are
  not compared with Frevo's run, which fails by design
- **AND** the report is written in the run-failed form of config.error.007:
  the `ERROR … Application run failed` line, a blank line, and the report as
  the only exception lines, with no class name and no `WARN` or `INFO` line;
  the log line has the process id and application name when the ambiguity is
  met during context refresh and lacks them when it is met while the
  environment is prepared (config.error.008)
- **AND** Frevo fails the same way wherever a named read (config.read.*), a
  gate's condition or the `spring.application.json` lookup
  (config.args.014) meets two such spellings in one source. There HAPI
  starts: its relaxed lookup throws nothing, and
  `SpringIterableConfigurationPropertySource` returns the value of the
  spelling that `HashSet` iteration order puts first, as in binding; the
  oracle cases record HAPI's pick. This extension of `DEV-0032` was
  approved by the owner on 2026-12-18 and is in `docs/deviations.md`

#### Scenario: [config.relaxed.008] map keys are matched case-insensitively but kept verbatim

- **WHEN** `./application.yaml` holds `hapi.fhir.tester.Home.name: Upper` and
  the packaged file holds `tester.home`
- **THEN** `hapi.fhir.tester` has two entries, `Home` and `home`
- **AND** both have `name` = `"Upper"` and `server-address` =
  `"http://localhost:8080/fhir"`

### Requirement: Value conversion

`frevo-config` SHALL convert configured values to the starter's property types
with Spring Boot 3.5.14's conversion rules, and SHALL keep a property's
existing value when the configured value is empty and the type is not text, a
collection or a primitive (`boolean`, `int`, `long`: an empty value fails,
config.coerce.028).

#### Scenario: [config.coerce.001] YAML booleans bind to Boolean

- **WHEN** `hapi.fhir.graphql_enabled` is `yes`, `on`, `TRUE` or `Yes`
- **THEN** `hapi.fhir.graphql-enabled` = `true`

#### Scenario: [config.coerce.002] boolean text

- **WHEN** the value is the string `"yes"`, `"on"`, `"1"`, `"true "` (trailing
  space) or `"TRUE"`
- **THEN** it is `true`
- **AND** `"no"`, `"off"`, `"0"` and `"false"` are `false`

#### Scenario: [config.coerce.003] other boolean text fails

- **WHEN** the value is `"Y"` (or `"2"`)
- **THEN** Frevo fails to start with `Reason: failed to convert
  java.lang.String to java.lang.Boolean (caused by
  java.lang.IllegalArgumentException: Invalid boolean value 'Y')`

#### Scenario: [config.coerce.004] a YAML integer does not convert to Boolean

- **WHEN** `hapi.fhir.graphql_enabled: 1` (unquoted)
- **THEN** Frevo fails to start with `Value: "1"` and `Reason:
  org.springframework.core.convert.ConverterNotFoundException: No converter
  found capable of converting from type [java.lang.Integer] to type
  [java.lang.Boolean]`

#### Scenario: [config.coerce.005] an empty boolean keeps the existing value

- **WHEN** `hapi.fhir.etag_support_enabled` is `""`, `~` or `''`
- **THEN** `hapi.fhir.etag-support-enabled` = `true` (its default), not `false`

#### Scenario: [config.coerce.006] integer text: sign and whitespace

- **WHEN** `hapi.fhir.default_page_size` is `"+5"`, `" 5 "` or `"5 0"`
- **THEN** it is `5`, `5` or `50` (all whitespace is removed before parsing)

#### Scenario: [config.coerce.007] hexadecimal integer text

- **WHEN** the value is `"0x10"`, `"#10"` or `"-0x10"`
- **THEN** it is `16`, `16` or `-16`
- **AND** the string `"010"` is `10`, while the YAML scalar `010` is `8`
  (config.yaml.005)

#### Scenario: [config.coerce.008] underscores and decimals in integer text fail

- **WHEN** the value is `"1_000"` or `"5.0"`
- **THEN** Frevo fails to start with `Reason: failed to convert
  java.lang.String to java.lang.Integer (caused by
  java.lang.NumberFormatException: For input string: "1_000")` (or `"5.0"`)

#### Scenario: [config.coerce.009] YAML numbers convert to Integer by truncation

- **WHEN** the YAML scalar is `1_000`, `1:20`, `5.7`, `1e3` or `0x10`
- **THEN** `default-page-size` is `1000`, `80`, `5`, `1000` or `16`

#### Scenario: [config.coerce.010] out-of-range numbers fail

- **WHEN** `default_page_size` is the YAML scalar `99999999999` or `.inf`
- **THEN** Frevo fails to start with `Reason: failed to convert java.lang.Long
  to java.lang.Integer (caused by java.lang.IllegalArgumentException: Could not
  convert number [99999999999] of type [java.lang.Long] to target class
  [java.lang.Integer]: overflow)` (for `.inf`: `java.lang.Double`,
  `[Infinity]`)
- **AND** `retain_cached_searches_mins: 99999999999` (a `Long`) is accepted

#### Scenario: [config.coerce.011] an empty number keeps the existing value

- **WHEN** `default_page_size` and `max_binary_size` are `""` or `~`
- **THEN** `default-page-size` = `20` and `max-binary-size` = `null`

#### Scenario: [config.coerce.012] an empty value in an object property is skipped

- **WHEN** `hapi.fhir.subscription.email.port` is empty and
  `hapi.fhir.subscription.email.username` is empty
- **THEN** `email.port` = `25` (default kept) and `email.username` = `""`

#### Scenario: [config.coerce.013] YAML booleans and numbers bound to text

- **WHEN** `hapi.fhir.mdm_rules_json_location` is the plain scalar `off`, `yes`,
  `1.10`, `1.0`, `0.8.0`, `010`, `0x1F`, `1:20`, `.5` or `1e3`
- **THEN** it is `"false"`, `"true"`, `"1.1"`, `"1.0"`, `"0.8.0"`, `"8"`,
  `"31"`, `"80"`, `"0.5"` or `"1000.0"`

#### Scenario: [config.coerce.014] empty text is the empty string, not absent

- **WHEN** `hapi.fhir.server_address` is `""`, `~` or `null`
- **THEN** `hapi.fhir.server-address` = `""`

#### Scenario: [config.coerce.015] text is not trimmed

- **WHEN** `hapi.fhir.server_address: " http://x "` (quoted)
- **THEN** it is `" http://x "`

#### Scenario: [config.coerce.016] enums by exact name

- **WHEN** `hapi.fhir.fhir_version: R4B` or `DSTU2_HL7ORG`
- **THEN** `hapi.fhir.fhir-version` is `"R4B"` or `"DSTU2_HL7ORG"`

#### Scenario: [config.coerce.017] enums leniently: case, separators and whitespace

- **WHEN** the value is `r4`, `r-4`, `Dstu3` or `" R5 "` for `fhir_version`,
  `store-and-install` for `implementationguides.x.installMode`, or `en-forced`
  and `Declared` for `cr.cql.data.profile_mode`
- **THEN** they bind to `R4`, `R4`, `DSTU3`, `R5`, `STORE_AND_INSTALL`,
  `ENFORCED` and `DECLARED`

#### Scenario: [config.coerce.018] an unknown enum value fails

- **WHEN** `fhir_version` is `"4.0.1"` or `STU3`
- **THEN** Frevo fails to start with `Reason: failed to convert
  java.lang.String to ca.uhn.fhir.context.FhirVersionEnum (caused by
  java.lang.IllegalArgumentException: No enum constant
  ca.uhn.fhir.context.FhirVersionEnum.4.0.1)` (or `.STU3`)

#### Scenario: [config.coerce.019] a YAML boolean binds to an enum's ON or OFF

- **WHEN** `hapi.fhir.cr.cql.data.profile_mode` is the plain scalar `OFF`,
  `off` or `false`
- **THEN** `hapi.fhir.cr.cql.data.profile-mode` = `"OFF"`

#### Scenario: [config.coerce.020] an empty enum keeps the existing value

- **WHEN** `fhir_version: ""`
- **THEN** `hapi.fhir.fhir-version` = `"R4"` (but see config.gate.003)

#### Scenario: [config.coerce.021] comma-separated text becomes a list, trimmed, empties kept

- **WHEN** `supported_resource_types: " Patient , Observation,,Encounter "`
- **THEN** `hapi.fhir.supported-resource-types` = `["Patient", "Observation",
  "", "Encounter"]`

#### Scenario: [config.coerce.022] list elements convert individually

- **WHEN** `search_prefetch_thresholds: "13, 503 ,-1"` and
  `allowed_bundle_types: "collection, transaction-response"`
- **THEN** `search-prefetch-thresholds` = `[13, 503, -1]` and
  `allowed-bundle-types` = `["COLLECTION", "TRANSACTIONRESPONSE"]`

#### Scenario: [config.coerce.023] YAML sequence elements convert individually

- **WHEN** `supported_resource_types: [Patient, 1.10, yes, ~]`
- **THEN** it is `["Patient", "1.1", "true", ""]`

#### Scenario: [config.coerce.024] sets drop duplicates

- **WHEN** `implementationguides.x.additional_resource_folders: [ex1, ex1]`
- **THEN** `hapi.fhir.implementation-guides.x.additional-resource-folders` = `["ex1"]`

#### Scenario: [config.coerce.025] an empty collection value is an empty collection

- **WHEN** `hapi.fhir.cors.allowed_origin` is `[]` or empty, and
  `hapi.fhir.supported_resource_types` is empty
- **THEN** `cors.allowed-origin` = `[]` (not the packaged `["*"]` nor the class
  default `["*"]`) and `supported-resource-types` = `[]`
- **AND** the same holds for `cors.allowed-headers`, `exposed-headers` and
  `allowed-methods`: an empty value gives `[]`, not the class defaults of
  config.key.002

#### Scenario: [config.coerce.026] a YAML integer binds to an enum by ordinal

- **WHEN** `hapi.fhir.fhir_version: 6` and `hapi.fhir.binary_storage_mode: 1`
  (unquoted)
- **THEN** `hapi.fhir.fhir-version` = `"R5"` (the seventh constant of
  `FhirVersionEnum`) and `hapi.fhir.binary-storage-mode` = `"FILESYSTEM"`
- **AND** the reads are `"6"` and `"1"`, so every `fhir-*` gate is off and both
  binary-storage gates are off (config.gate.002, .009)
- **AND** the quoted string `"1"` for `client_id_strategy` fails as an unknown
  constant (config.coerce.018)

#### Scenario: [config.coerce.027] an out-of-range ordinal fails

- **WHEN** `hapi.fhir.binary_storage_mode: 7` (unquoted)
- **THEN** Frevo fails to start with `Value: "7"` and `Reason: failed to
  convert java.lang.Integer to
  ca.uhn.fhir.jpa.starter.AppProperties$BinaryStorageMode (caused by
  java.lang.ArrayIndexOutOfBoundsException: Index 7 out of bounds for length 2)`

#### Scenario: [config.coerce.028] an empty value for a primitive property fails

- **WHEN** a property whose bean type is `boolean`, `int` or `long` is set
  empty (`hapi.fhir.delete_enabled: ""`, `hapi.fhir.cdshooks.enabled:`,
  `hapi.fhir.cr.cql.compiler.verify_only:`), or to a JSON `[]`
- **THEN** Frevo fails to start with the failure-analysis output whose
  `Reason:` is `failed to convert java.lang.String to boolean (caused by
  java.lang.IllegalArgumentException: A null value cannot be assigned to a
  primitive type)` (`int`, `long`, and `java.util.ArrayList<?>` or `byte[]`
  as the source for a JSON `[]` or an empty `byte[]`)
- **AND** the type is the setter's parameter, not the getter's:
  `store-resource-in-lucene-index-enabled` and
  `mark-resources-for-reindexing-upon-search-parameter-change` have `boolean`
  getters and `Boolean` setters, so an empty value keeps their value
  (config.coerce.005) and a failure names `java.lang.Boolean`; every
  `CqlCompilerProperties` and `CqlRuntimeProperties` property, every
  `TerminologyServerClientSettings` `int`/`long` and the four
  `PackageInstallationSpec` booleans are primitive, while
  `cr.cql.use-embedded-libraries` is not
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27); the
  conversion texts are recorded from Spring Boot's `Binder` in
  `crates/frevo-config/src/convert/testdata/spring-conversions-3.5.14.tsv`

#### Scenario: [config.coerce.029] blank text is not empty for numbers

- **WHEN** an `Integer`, `Long` or `int` property is `"  "`
- **THEN** Frevo fails to start with `Reason: failed to convert
  java.lang.String to java.lang.Integer (caused by
  java.lang.NumberFormatException: For input string: "")`; only the empty
  string is `null` for these types
- **AND** for `Boolean`, enum and `Duration` properties blank text is `null`
  and keeps the value, as `""` does (config.coerce.005, .020)
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.030] integer text: Java whitespace, digits and hexadecimal

- **WHEN** an integer property's text holds U+2003, U+00A0 or U+2007, digits of
  another script, or hexadecimal edge cases
- **THEN** whitespace is `Character.isWhitespace`, so U+2003 is removed while
  U+00A0 and U+2007 are not (`For input string: " 5"`); digits are
  `Character.digit`, so `"٥٠"` is `50`, and hexadecimal accepts fullwidth
  letters
- **AND** `"0x80000000"` fails with `For input string: "80000000" under radix
  16`, `"0x-5"` with `Sign character in wrong position`, `"+0x10"` fails, and
  `"- 5"` is `-5`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.031] no number converts to Boolean

- **WHEN** a `Boolean` property is a YAML integer too large for `Integer`
  (`99999999999`), a float or a `BigInteger`
- **THEN** Frevo fails to start as config.coerce.004 does, the message naming
  the class (`[java.lang.Long] to type [java.lang.Boolean]`), or `[boolean]`
  for a primitive property
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.032] numbers to integer properties

- **WHEN** an `Integer` or `Long` property is a YAML float or big integer
- **THEN** `.nan` is `0`; `-.inf` and `1.0e10` overflow `Integer`
  (config.coerce.010's form); a float bound to `Long` saturates silently
  (`1e30` is `9223372036854775807`, Spring's behaviour); a big integer outside
  the `long` range overflows both
- **AND** the overflow message always names the boxed class (`to target class
  [java.lang.Integer]`), also for an `int` property
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.033] enum conversion details

- **WHEN** an enum property is the text `true` or `false` in any case, a YAML
  boolean, a YAML long or float, or a negative integer
- **THEN** `true` and `false` text also match the constants `ON` and `OFF`
  (`"false"`, `"FALSE"` and `off` are `OFF`); a YAML `true` for an enum
  without `ON` fails with `No enum constant <canonical name>.true`
- **AND** only a YAML `Integer` is an ordinal: a `Long` or `Double` fails with
  config.coerce.004's `ConverterNotFoundException` form, and `-1` fails with
  `Index -1 out of bounds for length N`
- **AND** the `No enum constant` message quotes the trimmed value
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.034] empty elements of a converted list

- **WHEN** `hapi.fhir.search_prefetch_thresholds: "1,,2"` (a `List<Integer>`),
  or an empty element in a list of an enum or a `byte[]`
- **THEN** `search-prefetch-thresholds` = `[1, null, 2]`; for an enum list the
  element is `null` too; for `byte[]` it fails with config.coerce.028's
  primitive failure naming `byte`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.035] byte[] text uses Byte.valueOf and Byte.decode

- **WHEN** `hapi.fhir.implementationguides.x.package_contents` (config.key.012)
  is `"0x7f,#10"`, `"300"` or `"0x80"`
- **THEN** `"0x7f,#10"` is `[127, 16]`; `"300"` fails with `Value out of range.
  Value:"300" Radix:10`, and `"0x80"` with `Value 128 out of range from input
  0x80`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.036] Duration failures report the root cause

- **WHEN** a `Duration` property (config.gate.024) is `5x`, `PT`, `P1DT`,
  `P9223372036854775807D`, `153722867280912931m`,
  `-PT-9223372036854775808S`, `PT99999999999999999999S`, a YAML integer or a
  YAML float
- **THEN** `Reason:` is the root cause: `Unknown unit 'x'`;
  `java.time.format.DateTimeParseException: Text cannot be parsed to a
  Duration` for `PT` and `P1DT`; `java.lang.ArithmeticException: long
  overflow` for the next two; `Exceeds capacity of Duration:
  9223372036854775808000000000`; `java.lang.NumberFormatException: Error at
  index 18 in: "99999999999999999999"`
- **AND** a YAML integer is milliseconds (`5` is 5 ms), and a YAML float
  fails as `'1.5' is not a valid duration`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.coerce.037] values that are neither text nor numbers

- **WHEN** a property is bound from a JSON `{}` or `[]`, or a YAML `!!binary` or
  `!!timestamp` value (config.args.015, config.yaml.024)
- **THEN** a JSON `{}` has no converter to anything but a map
  (`[java.util.LinkedHashMap<?, ?>]` in the `ConverterNotFoundException`
  form); a JSON `[]` is `""` as text, `[]` as a collection and `null`
  otherwise
- **AND** a `!!binary` value is its signed bytes joined with commas as text,
  and its first byte as a number; a `!!timestamp` is its `Date.toString()` as
  text and its epoch milliseconds as a `Long`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Collections and maps across sources

`frevo-config` SHALL merge collection and map properties across sources as
Spring Boot 3.5.14 does: a list or set comes whole from the highest source that
has any element; a map merges entry by entry.

#### Scenario: [config.collection.001] the highest source replaces a whole list

- **WHEN** `./application.yaml` holds only `hapi.fhir.logical_urls[0]: http://x/*`
- **THEN** `hapi.fhir.logical-urls` = `["http://x/*"]`

#### Scenario: [config.collection.002] an index gap fails to start

- **WHEN** `./application.yaml` holds `hapi.fhir.supported_resource_types[1]: Patient`
  and no `[0]`
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002 whose description line is `Binding to target
  [Bindable@<hex> type = java.util.List<java.lang.String>, value =
  'provided', annotations = array<Annotation>[[empty]], bindMethod = [null]]
  failed:` (one line), followed by `Property:
  hapi.fhir.supportedresourcetypes[1]`, `Value: "Patient"` and `Reason: The
  elements [hapi.fhir.supportedresourcetypes[1]] were left unbound.`
- **AND** it is preceded by the `WARN` line of config.error.008 that names
  `PartitionModeConfigurer.class`, and by no `INFO` line, as every
  `AppProperties` binding failure is
- **AND** `<hex>` is a Java identity hash that is not stable across HAPI
  processes (the record's run of the image's `Application` printed
  `Bindable@19b89d4`, the oracle's probe run of the same case
  `Bindable@15f47664`, and an earlier probe run `Bindable@e25951c`); Frevo
  writes a lower-case hexadecimal number there, and the oracle masks the
  number on both sides (config.oracle.003)

#### Scenario: [config.collection.003] maps merge entries across sources

- **WHEN** `./application.yaml` holds `hapi.fhir.tester.other.name: Other`
- **THEN** `hapi.fhir.tester` has `home` (from the packaged file) and `other`
- **AND** `tester.other.refuse-to-fetch-third-party-urls` = `true` and
  `tester.other.fhir-version` = `"R4"` (the `Tester` class defaults) and
  `tester.other.server-address` = `null`

#### Scenario: [config.collection.004] map keys are kept verbatim

- **WHEN** `hapi.fhir.implementationguides` has the keys `ips_1_0_0` and `Swiss`,
  and `hapi.fhir.cr.cql.namespaces` has `Mixed_Key`
- **THEN** those exact keys appear in the effective configuration

#### Scenario: [config.collection.005] a string map takes dotted keys whole

- **WHEN** `hapi.fhir.cr.cql.namespaces` holds `hl7.fhir.uv.cql:
  http://hl7.org/fhir/uv/cql` and `"[hl7.fhir.us.cql]": http://hl7.org/fhir/us/cql`
- **THEN** `namespaces` = `{"hl7.fhir.uv.cql": "http://hl7.org/fhir/uv/cql",
  "hl7.fhir.us.cql": "http://hl7.org/fhir/us/cql"}`

#### Scenario: [config.collection.006] collections with no setter still bind

- **WHEN** `hapi.fhir.custom_interceptor_classes: a.B`,
  `custom_provider_classes: c.D`, `local_base_urls: http://l` and
  `auto_version_reference_at_paths: "Device.patient, Observation.subject"` are set
- **THEN** `custom-interceptor-classes` = `["a.B"]`,
  `custom-provider-classes` = `["c.D"]`, `local-base-urls` = `["http://l"]` and
  `auto-version-reference-at-paths` = `["Device.patient", "Observation.subject"]`

#### Scenario: [config.collection.007] a map entry's fields bind from every source

- **WHEN** `./application.yaml` sets `hapi.fhir.tester.home.name: N` and the
  packaged file sets `tester.home.server_address`
- **THEN** the entry `home` has `name` = `"N"` and the packaged
  `server-address`: an entry's key is fixed by the first source that has a
  name beneath it, and the entry is then bound over every source
- **AND** an entry whose fields bind nothing is not added:
  `--spring.config.location=file:./x.yaml` with `x.yaml` setting
  `hapi.fhir.fhir_version: R4` and `hapi.fhir.tester.x.no_such: 1` leaves
  `hapi.fhir.tester` = `null`
- **AND** a JSON `{}` at a map property
  (`SPRING_APPLICATION_JSON={"hapi":{"fhir":{"tester":{}}}}` with that
  location) gives `hapi.fhir.tester` = `{}`, not `null`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.collection.008] empty values and null elements in lists

- **WHEN** a higher source sets a list property to an empty value at its own
  name (`hapi.fhir.logical_urls: ""` over the packaged list)
- **THEN** the list is `[]` and hides every lower source
- **AND** indexed elements stop at the first element that converts to `null`,
  and the elements after it fail as unbound, as after a gap
  (config.collection.002): `search_prefetch_thresholds[0]: 1`, an empty `[1]`
  and `[2]: 3` fail with `Reason: The elements
  [hapi.fhir.searchprefetchthresholds[1],hapi.fhir.searchprefetchthresholds[2]]
  were left unbound.`
- **AND** an unbound failure lists every unbound element of that source,
  sorted by name, each with its own `Property:`, `Value:`, `Origin:` and
  `Reason:` lines
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Nested objects

`frevo-config` SHALL create a nested properties object exactly when Spring Boot
3.5.14 would, and SHALL report the starter's `null` objects as `null`.

#### Scenario: [config.object.001] an object with nothing bound beneath it stays null

- **WHEN** `hapi.fhir.partitioning: {}`, or `partitioning:` with only
  `default_partition_id:` (empty) beneath it, or `subscription.email: {}`
- **THEN** `hapi.fhir.partitioning` = `null` and
  `hapi.fhir.subscription.email` = `null`

#### Scenario: [config.object.002] any bound value beneath creates the object with its defaults

- **WHEN** `hapi.fhir.subscription.email.username:` is empty
- **THEN** `hapi.fhir.subscription.email` is an object with `username` = `""`,
  `port` = `25`, `auth` = `false`, `start-tls-enable` = `false`,
  `start-tls-required` = `false`, `quit-wait` = `false`, and `from`, `host`,
  `password` = `null`

#### Scenario: [config.object.003] a scalar where an object is expected fails when nothing is beneath

- **WHEN** `hapi.fhir.partitioning:` is written with no value and no source has
  a `hapi.fhir.partitioning.*` key
- **THEN** Frevo fails to start with `Failed to bind properties under
  'hapi.fhir.partitioning' to ca.uhn.fhir.jpa.starter.AppProperties$Partitioning`
  and `Reason: org.springframework.core.convert.ConverterNotFoundException: No
  converter found capable of converting from type [java.lang.String] to type
  [ca.uhn.fhir.jpa.starter.AppProperties$Partitioning]`

#### Scenario: [config.object.004] a scalar where an object is expected is ignored when keys exist beneath

- **WHEN** `./application.yaml` holds `hapi.fhir.cors: true`
- **THEN** Frevo starts and `hapi.fhir.cors.allowed-origin` = `["*"]` (from
  the packaged file)

#### Scenario: [config.object.005] which objects exist by default

- **WHEN** no source configures them
- **THEN** `hapi.fhir.validation`, `logger`, `subscription` and `client` are
  objects with their class defaults
- **AND** `hapi.fhir.cors`, `partitioning`, `elasticsearch`,
  `subscription.email`, `tester`, `implementation-guides`,
  `remote-terminology-service` and `allowed-bundle-types` are `null`
  (with the packaged file, `cors` and `tester` exist: config.source.002)

#### Scenario: [config.object.006] a value at a bean's own prefix

- **WHEN** a source holds a scalar at a properties bean's own prefix and
  nothing else beneath it binds
- **THEN** for the eight beans bound by `ConfigurationPropertiesBinder`
  (`hapi.fhir.cr: x`, `hapi.fhir.cr.cql: x`, `hapi.fhir.cdshooks: x`, …) the
  value is ignored and Frevo starts (config.error.008's `hapi.fhir.cr.caregaps:
  abc`)
- **AND** for the two classes the starter's conditions bind, `AppProperties`
  and `ElasticsearchProperties`, it is converted and fails with
  `ConverterNotFoundException` when nothing binds beneath the prefix: recorded
  for `spring.elasticsearch:` (config.gate.024)
- **AND** `hapi.fhir: x` with `--spring.config.location` dropping the
  packaged file does not fail on the prefix: with no `fhir_version` it fails
  as config.gate.005 does, and with `--hapi.fhir.fhir_version=R4` the
  configuration layer accepts it
- **AND** oracle: `config-roundtrip`, recorded

### Requirement: Unknown, unbound and setter-less keys

`frevo-config` SHALL ignore configuration keys that no starter properties class
binds, exactly as the starter's `ignoreUnknownFields=true` binding does, and
SHALL fail on a key whose property has no setter exactly when the starter does.

#### Scenario: [config.unknown.001] unknown keys are ignored

- **WHEN** `hapi.fhir.no_such_key: 1`, `hapi.fhir.cors.no_such: x` and
  `hapi.fhir.default_page_size: 3` are set
- **THEN** Frevo starts, `default-page-size` = `3`, and nothing else differs
  from config.source.002

#### Scenario: [config.unknown.002] the packaged search-coord keys bind to nothing

- **WHEN** the packaged `application.yaml` sets
  `hapi.fhir.search-coord-core-pool-size: 20`,
  `search-coord-max-pool-size: 100` and `search-coord-queue-capacity: 200`
- **THEN** no property in `properties` carries them and no read or gate
  depends on them: neither the starter nor `hapi-fhir@7ab4c7c7`'s main sources
  read any of the three names (`SearchConfig.searchCoordinatorSvc()` takes no
  pool setting)
- **AND** setting them to any value, including `abc`, changes nothing and
  starts

#### Scenario: [config.unknown.003] keys documented at the wrong level bind to nothing

- **WHEN** `hapi.fhir.database_partition_mode_enabled: true`,
  `hapi.fhir.patient_id_partitioning_mode: true`,
  `hapi.fhir.request_tenant_partitioning_mode: false` and
  `hapi.fhir.additionalResourceFolders: [example]` are set (the packaged file's
  commented forms)
- **THEN** `hapi.fhir.partitioning` = `null` and
  `install-additional-resources-from-ig-folders` = `[]`
- **AND** the same three keys under `hapi.fhir.partitioning` do bind

#### Scenario: [config.unknown.004] keys outside hapi.fhir are kept for reads

- **WHEN** `spring.*`, `server.*` and `management.*` keys are set
- **THEN** they are loaded through the same sources, profiles, placeholders
  and name mapping as `hapi.fhir.*`, they do not appear under `properties`,
  their values are available to reads (config.read.*), and no type check is
  applied to them by this change; typed binding is the consuming change's
- **AND** the one exception is `spring.elasticsearch.*`, which the starter's
  `ElasticConfigCondition` binds to `ElasticsearchProperties` at startup; this
  change binds and type-checks it (config.gate.020, config.gate.024)

#### Scenario: [config.unknown.005] a setter-less property fails when set to a new value

- **WHEN** `hapi.fhir.cr.cql.runtime.enable_validation: true`
- **THEN** Frevo fails to start with `Failed to bind properties under
  'hapi.fhir.cr.cql.runtime' to ca.uhn.fhir.jpa.starter.cr.CqlRuntimeProperties`,
  `Property: hapi.fhir.cr.cql.runtime.enable-validation`, `Value: "true"` and
  `Reason: java.lang.IllegalStateException: No setter found for property:
  enable-validation`
- **AND** `enable_validation: false` (its current value) starts (HAPI's
  behaviour, reproduced; the hazard is `DEBT-0026`)
- **AND** the description line is exactly `Failed to bind properties under
  'hapi.fhir.cr.cql.runtime' to
  ca.uhn.fhir.jpa.starter.cr.CqlRuntimeProperties:` (no proxy suffix:
  `CqlRuntimeProperties` is a nested object of `CqlProperties`, not a bean of
  its own)
- **AND** the preceding `WARN` line of config.error.008 carries the
  bean-creation wrapper of the `CqlProperties` bean that holds it, exactly
  `org.springframework.boot.context.properties.ConfigurationPropertiesBindException: Error creating bean with name 'cqlProperties': Could not bind properties to 'CqlProperties' : prefix=hapi.fhir.cr.cql, ignoreInvalidFields=false, ignoreUnknownFields=true`
  (one line), and it is followed by the `INFO` line of config.error.008

#### Scenario: [config.unknown.006] the getter-only remote terminology map

- **WHEN** `hapi.fhir.remote_terminology_services_map.a.url: http://x`
- **THEN** Frevo fails to start with `Failed to bind properties under
  'hapi.fhir' to ca.uhn.fhir.jpa.starter.AppProperties` and `Reason:
  java.lang.IllegalStateException: No setter found for property:
  remote-terminology-services-map`
- **AND** `hapi.fhir.remote_terminology_service.a.url: http://x` binds

#### Scenario: [config.unknown.007] a set key that this build does not act on yet is accepted silently

- **WHEN** a bound key whose behaviour no merged change implements yet (for
  example `hapi.fhir.bulk_export_enabled: true`) is set by any source to a
  value other than its default
- **THEN** Frevo starts, the key is bound and reported in the effective
  configuration, and nothing about it is written to standard output or
  standard error, exactly as HAPI writes nothing about a key it binds

#### Scenario: [config.unknown.008] the setter-less derived properties fail when set

- **WHEN** `hapi.fhir.cr.cql.data.retrieve_settings.profile_mode: ENFORCED`
  (a valid value) is set
- **THEN** Frevo fails to start with the failure-analysis output of
  config.error.002 whose description line is exactly `Failed to bind
  properties under 'hapi.fhir.cr.cql.data' to
  ca.uhn.fhir.jpa.starter.cr.CqlData$$SpringCGLIB$$0:` (the type is the
  bean's CGLIB proxy class, as HAPI prints it), followed by a blank line,
  `    Reason: java.lang.IllegalStateException: No setter found for property:
  retrieve-settings` (no `Property:`, `Value:` or `Origin:` line), and the
  plain action `Update your application's configuration`, because
  `CqlData.getRetrieveSettings()` (`cr/CqlData.java:39`) returns a new object
  on every call
- **AND** `hapi.fhir.cr.cql.retrieve_settings.profile_mode: OFF` fails the same
  way with the description `Failed to bind properties under
  'hapi.fhir.cr.cql' to
  ca.uhn.fhir.jpa.starter.cr.CqlProperties$$SpringCGLIB$$0:`
  (`cr/CqlProperties.java:70`), and
  `hapi.fhir.cr.cql.terminology.terminology_settings.code_lookup_mode: AUTO`
  with `Failed to bind properties under 'hapi.fhir.cr.cql.terminology' to
  ca.uhn.fhir.jpa.starter.cr.CqlTerminologyProperties$$SpringCGLIB$$0:` and
  `Reason: java.lang.IllegalStateException: No setter found for property:
  terminology-settings` (`cr/CqlTerminologyProperties.java:35`)
- **AND** the preceding `WARN` line of config.error.008 carries the
  bean-creation wrapper
  `org.springframework.boot.context.properties.ConfigurationPropertiesBindException: Error creating bean with name '<bean>': Could not bind properties to '<Class>' : prefix=<prefix>, ignoreInvalidFields=false, ignoreUnknownFields=true`
  (one line) with, for the three runs, `<bean>` `cqlData`, `cqlProperties`
  and `cqlTerminologyProperties`, `<Class>` `CqlData`, `CqlProperties` and
  `CqlTerminologyProperties`, and `<prefix>` `hapi.fhir.cr.cql.data`,
  `hapi.fhir.cr.cql` and `hapi.fhir.cr.cql.terminology`; it is followed by
  the `INFO` line of config.error.008 in all three

#### Scenario: [config.unknown.009] names beneath a String property bind nothing

- **WHEN** `hapi.fhir.server_address.empty: true` or
  `hapi.fhir.server_address.bytes: 1` is set
- **THEN** Frevo starts and binds nothing beneath the `String` property
  (`DEV-0036`: HAPI treats `java.lang.String` as a JavaBean, binding
  `String.isEmpty()` as a setter-less property, and fails for `bytes` with
  `No setter found for property: bytes`)
- **AND** oracle: `config-roundtrip`, recordable; the case records HAPI's
  result and asserts Frevo's documented one instead of equality (`DEV-0036`)

### Requirement: Failure reporting

`frevo-config` SHALL refuse to start on an invalid configuration, before any
other component starts, and SHALL report the failure in the form the starter
prints.

#### Scenario: [config.error.001] an invalid configuration stops before anything else

- **WHEN** any scenario in this capability says Frevo fails to start
- **THEN** the process exits with status `1`
- **AND** no database connection is opened and no listening socket is bound

#### Scenario: [config.error.002] the failure-analysis output

- **WHEN** `./config/application.yaml` holds `hapi.fhir.graphql_enabled: "Y"`
  on line 3 with the value at column 22
- **THEN** standard output carries, after the config-related log lines of
  config.error.008 (and no other log line, config.error.009), one log line
  with level `ERROR` and logger `o.s.b.d.LoggingFailureAnalysisReporter`
  whose message is empty, followed by these lines verbatim: a blank line,
  `***************************`, `APPLICATION FAILED TO START`,
  `***************************`, a blank line, `Description:`, a blank line,
  `Failed to bind properties under 'hapi.fhir.graphql-enabled' to java.lang.Boolean:`,
  a blank line, `    Property: hapi.fhir.graphql-enabled`, `    Value: "Y"`,
  `    Origin: URL [file:config/application.yaml] - 3:22`,
  `    Reason: failed to convert java.lang.String to java.lang.Boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value 'Y')`,
  a blank line, `Action:`, a blank line, `Update your application's configuration`
- **AND** the Java type names are reproduced verbatim; they are fixed strings
  per property type and failure kind
- **AND** when the property is enum-typed (config.coerce.018, .026, .027),
  the action is instead `Update your application's configuration. The
  following values are valid:`, a blank line, and one line per enum
  constant, indented four spaces, sorted by name (for `FhirVersionEnum`:
  `DSTU2`, `DSTU2_1`, `DSTU2_HL7ORG`, `DSTU3`, `R4`, `R4B`, `R5`), as the
  oracle records
- **AND** this form is used for every failure to bind a property, every
  `Config data resource … does not exist` and `Config data location … does not
  exist`, and a profile name rejected while binding (config.profile.015's
  `a b`); every other startup failure uses config.error.007's form
- **AND** for this case, an `AppProperties` binding failure, the only
  config-related log line before the `ERROR` line is the `WARN` line of
  config.error.008 that names `PartitionModeConfigurer.class`; there is no
  `INFO` line

#### Scenario: [config.error.003] the property is named canonically whatever was written

- **WHEN** the invalid value was written as `graphqlEnabled`, `GRAPHQL_ENABLED`
  or `graphql-enabled`
- **THEN** the report's `Property:` line is `hapi.fhir.graphql-enabled`

#### Scenario: [config.error.004] the origin of an environment variable, an argument and SPRING_APPLICATION_JSON

- **WHEN** the invalid value `abc` for `default_page_size` comes from
  `HAPI_FHIR_DEFAULT_PAGE_SIZE`, from `--hapi.fhir.default_page_size=abc`, or
  from `SPRING_APPLICATION_JSON`
- **THEN** the `Origin:` line is `System Environment Property
  "HAPI_FHIR_DEFAULT_PAGE_SIZE"`, `"hapi.fhir.default_page_size" from property
  source "commandLineArgs"`, or `System Environment Property
  "SPRING_APPLICATION_JSON"`

#### Scenario: [config.error.005] the origin line and column are of the value

- **WHEN** the invalid value is on line `L` starting at column `C` (1-based) of a YAML file
- **THEN** the `Origin:` line ends ` - L:C`

#### Scenario: [config.error.006] several invalid values

- **WHEN** two different properties have invalid values
- **THEN** Frevo fails to start and the report names at least one of them; it
  never starts with either value defaulted

#### Scenario: [config.error.007] the run-failed output

- **WHEN** startup fails for any reason config.error.002 does not list
  (YAML syntax and duplicate keys, invalid JSON, an invalid profile name, an
  invalid profile property, `--=x`, an unsupported or unloadable location, a
  multiple-wildcard location, a strict placeholder in a gate or a named read
  (config.placeholder.011, config.read.007), the missing version of
  config.gate.005)
- **THEN** standard output carries one log line with level `ERROR`, logger
  `o.s.boot.SpringApplication` and message `Application run failed`, a blank
  line, and the exception chain: `<exception class>: <message>` and then one
  `Caused by: <exception class>: <message>` line per cause, each exception's
  message lines verbatim (SnakeYAML's position and caret lines and Jackson's
  ` at [Source: …]` location line included, config.args.007), with
  the class names HAPI's run prints; for a YAML syntax or duplicate-key error
  HAPI's run prints SnakeYAML's message lines with no class name, no
  `Caused by:` line and a trailing blank line (config.yaml.003, .016)
- **AND** nothing is written to standard error but the JVM-option notices of
  config.source.023 (Frevo writes no logback status line, config.dump.006)

#### Scenario: [config.error.008] the config-related log lines around a failure

- **WHEN** startup fails
- **THEN** each log line Frevo writes has the starter's logback console form
  (the packaged `logback.xml` with Spring Boot's `console-appender.xml`): an
  ISO-8601 timestamp with offset, the level right-aligned in five characters,
  the process id, ` --- `, `[<spring.application.name>] ` when the
  application name is known, the thread name right-aligned in fifteen
  characters in brackets (`[           main]`), the logger name abbreviated
  to forty characters, ` : ` and the message
- **AND** when the failure happens while the environment is prepared, before
  the application context exists, the process id and application name are
  absent, as in
  `ERROR  --- [           main] o.s.boot.SpringApplication               : Application run failed`,
  and the `ERROR` line is the only log line Frevo writes: no `WARN` and no
  `INFO` line. These are invalid JSON (config.args.007, .009's unquoted run),
  `--=x` (config.args.010), an invalid profile name or profile property
  (config.profile.012, .015, .017, .018), a missing location, import or
  directory (config.source.008, .016, .017, .028), an unloadable location
  (config.source.020, .027), a multiple-wildcard location
  (config.source.029) and YAML errors (config.yaml.003, .016)
- **AND** when it happens during context refresh, Frevo first writes HAPI's
  `WARN` line whose message is `Exception encountered during context
  initialization - cancelling refresh attempt: <exception class>:
  <message>` (one line), with the logger name
  `ConfigServletWebServerApplicationContext` (the last forty characters of
  `org.springframework.boot.web.servlet.context.AnnotationConfigServletWebServerApplicationContext`,
  as HAPI's run prints it in every refresh-time failure of the record), then
  the `INFO` line where the table below has one, then the `ERROR` line. The
  `INFO` line is the log line `.s.b.a.l.ConditionEvaluationReportLogger`
  with an empty message, followed by a blank line and `Error starting
  ApplicationContext. To display the condition evaluation report re-run your
  application with 'debug' enabled.`. Per failure kind, as the record of the
  image's `Application` shows:

  | Failure | `WARN` exception, after `cancelling refresh attempt: ` | `INFO` | `ERROR` form |
  |---|---|---|---|
  | binding `AppProperties` (any `hapi.fhir.*` key of `AppProperties`, including config.placeholder.011's five lenient keys) | `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/PartitionModeConfigurer.class]` | no | config.error.002 |
  | no `hapi.fhir.fhir_version` (config.gate.005) | the same, with `common/FhirServerConfigDstu2.class` | no | config.error.007 |
  | binding `ElasticsearchProperties` (config.gate.024) | the same, with `elastic/ElasticsearchBootSvcImpl.class` | yes | config.error.002 |
  | strict placeholder in `app_content_path`, `custom_content_path` or `spring.ai.mcp.server.enabled` (config.placeholder.011) | the same, with `web/WebAppFilesConfigurer.class`, `web/CustomContentFilesConfigurer.class` or `mcp/McpServerConfig.class` | yes | config.error.007 |
  | binding the `CqlProperties`, `CqlData` or `CqlTerminologyProperties` bean (config.unknown.005, .008) | `org.springframework.boot.context.properties.ConfigurationPropertiesBindException: Error creating bean with name '<bean>': Could not bind properties to '<Class>' : prefix=<prefix>, ignoreInvalidFields=false, ignoreUnknownFields=true` | yes | config.error.002 |
  | binding the `CrProperties`, `CareGapsProperties`, `CqlCompilerProperties` or `CdsHooksProperties` bean | the same `ConfigurationPropertiesBindException` line, with `<bean>` / `<Class>` / `<prefix>` = `crProperties` / `CrProperties` / `hapi.fhir.cr`, `careGapsProperties` / `CareGapsProperties` / `hapi.fhir.cr.caregaps`, `cqlCompilerProperties` / `CqlCompilerProperties` / `hapi.fhir.cr.cql.compiler`, or `cdsHooksProperties` / `CdsHooksProperties` / `hapi.fhir.cdshooks` | yes | config.error.002 |
  | strict placeholder in the read `hapi.fhir.fhir_version`, `hapi.fhir.cr.enabled` or `hapi.fhir.cdshooks.enabled` (config.read.007) | `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/<file>]`, with `<file>` = `common/FhirServerConfigDstu2.class`, `cr/CrCommonConfig.class` or `cdshooks/StarterCdsHooksConfig.class` | yes for `cr.enabled` only | config.error.007 |
  | strict placeholder in the read `hapi.fhir.custom-bean-packages` (config.read.007) | `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]: Could not resolve placeholder 'nope' in value "${nope}"`, with `<V>` the active version as in config.read.007 | yes | config.error.007 |
  | strict placeholder in the read `scheduling_disabled` (config.read.007) | `org.springframework.context.ApplicationContextException: Unable to start web server` | yes | config.error.007 |

- **AND** for a binding failure of `CrProperties`, `CareGapsProperties`,
  `CqlCompilerProperties` or `CdsHooksProperties`, the bean name in the
  `WARN` line is HAPI's (`crProperties`, `careGapsProperties`,
  `cqlCompilerProperties`, `cdsHooksProperties`), the `INFO` line is
  present, a key under `hapi.fhir.cr.caregaps` fails in `careGapsProperties`
  and one under `hapi.fhir.cr.cql.compiler` in `cqlCompilerProperties` (not
  in `crProperties` or `cqlProperties`, whose prefixes also contain them),
  and the failure analysis's
  description line names the bare class, with no `$$SpringCGLIB$$0` suffix,
  unlike config.unknown.008; as recorded:
  - `hapi.fhir.cr.enabled: maybe`: `Failed to bind properties under
    'hapi.fhir.cr.enabled' to java.lang.Boolean:`, `Value: "maybe"`,
    `Origin: URL [file:application.yaml] - 1:23`, `Reason: failed to convert
    java.lang.String to java.lang.Boolean (caused by
    java.lang.IllegalArgumentException: Invalid boolean value 'maybe')`;
  - `hapi.fhir.cr.terminology_server_client_settings.max_retry_count: abc`:
    the `crProperties` bean, `Failed to bind properties under
    'hapi.fhir.cr.terminology-server-client-settings.max-retry-count' to
    int:`, origin `1:66`, `Reason: failed to convert java.lang.String to int
    (caused by java.lang.NumberFormatException: For input string: "abc")`;
  - `hapi.fhir.cr.caregaps.reporter: ${hapi.fhir.cr.caregaps.reporter}`: the
    `careGapsProperties` bean (not `crProperties`), `Failed to bind
    properties under 'hapi.fhir.cr.caregaps.reporter' to java.lang.String:`,
    `Property: hapi.fhir.cr.caregaps.reporter`, origin `1:33`, and
    config.placeholder.007's `Reason: org.springframework.util.PlaceholderResolutionException: Circular placeholder reference 'hapi.fhir.cr.caregaps.reporter' in value "${hapi.fhir.cr.caregaps.reporter}" <-- "${hapi.fhir.cr.caregaps.reporter}"`;
  - `hapi.fhir.cr.cql.compiler.verify_only: maybe`: the
    `cqlCompilerProperties` bean, `… 'hapi.fhir.cr.cql.compiler.verify-only'
    to boolean:`, origin `1:40`, `Reason: failed to convert java.lang.String
    to boolean (caused by java.lang.IllegalArgumentException: Invalid boolean
    value 'maybe')`;
  - `hapi.fhir.cr.cql.compiler.error_severity_level: Bogus`: the
    `cqlCompilerProperties` bean (not `cqlProperties`), `…
    'hapi.fhir.cr.cql.compiler.error-severity-level' to
    org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity:`, origin
    `1:49`, `Reason: failed to convert java.lang.String to
    org.cqframework.cql.cql2elm.CqlCompilerException$ErrorSeverity (caused by
    java.lang.IllegalArgumentException: No enum constant
    org.cqframework.cql.cql2elm.CqlCompilerException.ErrorSeverity.Bogus)`,
    and config.error.002's enum action with the lines `    Error`,
    `    Info`, `    Warning`;
  - `hapi.fhir.cdshooks.enabled: maybe`: the `cdsHooksProperties` bean, `…
    'hapi.fhir.cdshooks.enabled' to boolean:`, origin `1:29`, the
    `Invalid boolean value 'maybe'` reason;
  - `hapi.fhir.cdshooks.client_id_header_name: ${hapi.fhir.cdshooks.client_id_header_name}`:
    the `cdsHooksProperties` bean, `…
    'hapi.fhir.cdshooks.client-id-header-name' to java.lang.String:`,
    `Value: "${hapi.fhir.cdshooks.client_id_header_name}"`, origin `1:43`,
    and the circular-reference reason naming
    `'hapi.fhir.cdshooks.client_id_header_name'`
- **AND** `./application.yaml` with `hapi.fhir.cr.caregaps: abc`, a scalar
  at `CareGapsProperties`' own prefix, does not fail: Frevo starts, as the
  probe does and as HAPI's real `Application` does (it starts the server)
- **AND** when one configuration has more than one of these failures, the
  one reported, with exactly its row's lines, is the first of: a missing
  `hapi.fhir.fhir_version`; an `AppProperties` binding failure; a
  `spring.elasticsearch.*` binding failure; a strict placeholder in
  `app_content_path`; a properties-bean binding failure (the CQL bean of
  config.unknown.005, `CdsHooksProperties`). This is recorded for these
  pairs: no version with each of the four other kinds (the version in
  `--spring.config.location=file:./x.yaml`'s `x.yaml` left out),
  `AppProperties` with each of the three kinds after it (the properties bean
  being the CQL bean and `CdsHooksProperties` in turn),
  `spring.elasticsearch.*` with each of the two kinds after it (likewise),
  and the strict placeholder with the CQL bean. The order of the lines in
  the file does not change the outcome: `hapi.fhir.default_page_size: abc`
  and `spring.elasticsearch.connection-timeout: abc` report the
  `AppProperties` failure in either order, its origin following the line
  (`1:30` or `2:30`). For a missing version the output is config.gate.005's
  (no application name, because the sources replace the packaged file); for
  every other recorded pair it is the reported kind's, with the application
  name. Strict placeholders in `custom_content_path` and
  `spring.ai.mcp.server.enabled` and the strict reads of config.read.007
  are not recorded in combination; a combination not in the record falls
  under config.error.006
- **AND** the class-file URLs are written exactly as above, with HAPI's
  `jar:file:/app/main.war!/WEB-INF/classes!/` prefix, wherever Frevo itself
  is installed
- **AND** these are the only log lines Frevo writes before the failure
  output: the config-related lines are the `WARN` line, the `INFO` line where
  the table has one, and the `ERROR` line of config.error.002 or .007
- **AND** the application-name field is written exactly when the effective
  configuration sets `spring.application.name` and the failure happens during
  context refresh; in the image `spring.application.name` is
  `hapi-fhir-jpaserver-starter` (config.source.001), so it is absent for the
  gate.005 family, whose sources replace the packaged file

#### Scenario: [config.error.009] stack frames and non-config log lines are not reproduced

- **WHEN** HAPI's failure output contains Java stack-frame lines, logback's
  own status lines (config.dump.006), or log lines that are not
  config-related. A stack-frame line is led by one or more tab characters
  followed by `at ` (`\tat <class>.<method>(<file>:<line>)`), by `... <N>
  more` (`\t... 12 more`) or by `... <N> common frames omitted` (`\t... 3
  common frames omitted`, which HAPI prints after a chain such as the Jackson
  one of config.args.007); a line led by a space, such as Jackson's ` at
  [Source: …]` line, is a message line, not a frame, and is reproduced. The
  log lines that are not config-related are the startup-info
  lines `Starting Application using Java … with PID …` and `No active profile
  set, falling back to 1 default profile: "default"` (or the `The following
  … profile(s) are active` variant), embedded Tomcat's lines, the servlet
  context's initialisation lines, any line a HAPI component, bean or library
  (Hibernate, Hikari, Quartz, Spring Data) logs before the failing one is
  created, with its continuation lines, and the shutdown lines those
  components log between the `WARN` and the `INFO` line (for example in
  config.unknown.005, whose CQL bean fails after the JPA layer has started)
- **THEN** Frevo's output has the lines of config.error.002 or .007 and the
  config-related lines of config.error.008, and none of those others, in
  any position (`DEV-0033`: a Rust process has no Java stack, no Tomcat and no
  HAPI beans, and reproducing their log lines would be fabrication)
- **AND** in particular Frevo writes no startup-info line, neither
  `Starting …` nor the active-profiles line, before a failure

#### Scenario: [config.error.010] the property line inside a map entry keeps the source spelling of its parents

- **WHEN** `hapi.fhir.implementationguides.x.package_contents: abc`
- **THEN** the failure-analysis output has `Property:
  hapi.fhir.implementationguides.x.package-contents`: the property itself in
  canonical form, the path down to the map entry as the source spelled it

#### Scenario: [config.error.011] the application name and group fields of a log line

- **WHEN** startup fails during context refresh
- **THEN** each log line carries `[<spring.application.name>] ` and then
  `[<spring.application.group>] ` when each is set (the console pattern
  `%esb(){APPLICATION_NAME}%esb{APPLICATION_GROUP}`), so `spring.application.group:
  g` adds `[g] ` after the name field
- **AND** both are read after the config data, leniently: `${nope}` prints
  `[${nope}] `; but the context-id step then reads `spring.application.name`
  strictly, so `spring.application.name: ${nope}` fails to start in the
  run-failed form before any other failure of the configuration (with
  `hapi.fhir.default_page_size: abc` beside it too), with the process id and
  the `[${nope}] ` field, no `WARN` or `INFO` line, and the one exception
  line `org.springframework.util.PlaceholderResolutionException: Could not
  resolve placeholder 'nope' in value "${nope}"` (case config.error.011-b);
  an empty value prints no field, and a YAML number prints its
  Java text; a circular reference fails before the context in the run-failed
  form with no process id: `org.springframework.util.PlaceholderResolutionException:
  Circular placeholder reference 'spring.application.name' …`
- **AND** `logging.include-application-name: false` or
  `logging.include-application-group: false` drops its field; each converts as
  config.coerce.002 does, default `true`, and a value that does not convert
  (`maybe`) fails before the context in the run-failed form with no process
  id, whose exception lines are
  `org.springframework.core.convert.ConversionFailedException: Failed to
  convert from type [java.lang.String] to type [java.lang.Boolean] for value
  [maybe]` and `Caused by: java.lang.IllegalArgumentException: Invalid boolean
  value 'maybe'`
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27); the
  texts are derived from Spring Boot 3.5.14's `LoggingSystemProperties` and
  `defaults.xml` (not in the `reference/` sparse checkout) and are to be
  confirmed by their record

#### Scenario: [config.error.012] which properties bean fails first

- **WHEN** several properties beans have invalid values
- **THEN** the failure reported is the first of `AppProperties`,
  `ElasticsearchProperties`, then `cdsHooksProperties`, `careGapsProperties`,
  `cqlCompilerProperties`, `cqlData`, `cqlProperties`,
  `cqlTerminologyProperties`, `cqlRuntimeProperties`, `crProperties`, which agrees with
  config.error.008's recorded pairs
- **AND** an invalid `hapi.fhir.cr.cql.terminology.code_lookup_mode: Bogus`,
  which `CqlTerminologyProperties`, `CqlProperties` and `CrProperties` all
  bind, fails in `cqlProperties` (the `WARN` line's bean name; the
  description is `Failed to bind properties under
  'hapi.fhir.cr.cql.terminology.code-lookup-mode' to
  org.opencds.cqf.fhir.cql.engine.terminology.TerminologySettings$CODE_LOOKUP_MODE:`)
- **AND** within `AppProperties.partitioning`, `request-tenant-partitioning-mode`
  binds first, so with it and `allow-references-across-partitions` both
  invalid the former is reported
- **AND** oracle: `config-roundtrip`, recordable; the `code_lookup_mode` and
  partitioning cases are owed (task 27)

#### Scenario: [config.error.013] when the INFO line is written

- **WHEN** startup fails during context refresh
- **THEN** the `INFO` line of config.error.008 is written exactly when some
  Spring Boot condition recorded an outcome before the failure; in the
  starter's component scan the first is the `@ConditionalOnProperty` of
  `common/validation/RepositoryValidationInterceptorFactoryDstu3`, after
  `common/PartitionModeConfigurer` and before `cr/`, which gives no line for
  the strict reads of `hapi.fhir.cdshooks.enabled` and
  `hapi.fhir.fhir_version` (config.read.007) and for an `AppProperties`
  binding failure, and a line for the strict read of `hapi.fhir.cr.enabled`
  and for a `CdsHooksProperties` binding failure (`hapi.fhir.cdshooks.enabled:
  maybe`, config.error.008), as the record shows
- **AND** oracle: `config-roundtrip`, the cases of config.error.008; the rule
  is derived from `ConditionEvaluationReportLogger` and the scan order

### Requirement: Keys the starter reads by name

`frevo-config` SHALL expose, as `reads`, the value of every key the starter
reads by name from the Spring `Environment` rather than through a properties
class, with that lookup's own matching rules: relaxed for a name in canonical
form, exact (plus the environment-variable variants) for a name that contains
`_` or upper case.

#### Scenario: [config.read.001] the reads reported

- **WHEN** the effective configuration is printed
- **THEN** `reads` has exactly the thirteen members `hapi.fhir.fhir_version`,
  `hapi.fhir.cr.enabled`, `hapi.fhir.cdshooks.enabled`, `hapi.fhir.mdm_enabled`,
  `hapi.fhir.ips_enabled`, `hapi.fhir.ig_runtime_upload_enabled`,
  `hapi.fhir.binary_storage_mode`, `hapi.fhir.custom_content_path`,
  `hapi.fhir.app_content_path`,
  `hapi.fhir.enable_repository_validating_interceptor`,
  `hapi.fhir.custom-bean-packages`, `spring.ai.mcp.server.enabled` and
  `scheduling_disabled`
- **AND** each is the text value or `null` when absent; with only the packaged
  file, `hapi.fhir.fhir_version` = `"R4"`, `hapi.fhir.cr.enabled` = `"false"`,
  `hapi.fhir.mdm_enabled` = `"false"`, `hapi.fhir.ips_enabled` = `null`,
  `spring.ai.mcp.server.enabled` = `"true"`, `scheduling_disabled` = `null`
- **AND** `scheduling_disabled` is read by HAPI itself, not the starter:
  `hapi-fhir-jpa/.../sched/BaseSchedulerServiceImpl.java:67,319` and
  `hapi-fhir-jpaserver-subscription/.../SubscriptionMatcherInterceptorConfig.java:47`

#### Scenario: [config.read.002] an underscore name is read exactly

- **WHEN** `./application.yaml` holds `hapi.fhir.mdm-enabled: true` and
  `IPS_ENABLED: "true"` under `hapi.fhir`
- **THEN** `hapi.fhir.mdm-enabled` = `true` and `hapi.fhir.ips-enabled` =
  `true` in `properties`
- **AND** the read `hapi.fhir.mdm_enabled` is `"false"` (the packaged spelling)
  and the read `hapi.fhir.ips_enabled` is `null` (`DEBT-0022`)

#### Scenario: [config.read.003] a canonical name is read relaxed

- **WHEN** `./application.yaml` holds `hapi.fhir.cr.Enabled: true` and
  `hapi.fhir.CdsHooks.enabled: true`
- **THEN** the reads `hapi.fhir.cr.enabled` and `hapi.fhir.cdshooks.enabled`
  are `"true"`
- **AND** the read `hapi.fhir.custom-bean-packages` is `"a.b"` for
  `customBeanPackages: a.b` under `hapi.fhir`

#### Scenario: [config.read.004] environment-variable variants for an exact read

- **WHEN** `HAPI_FHIR_MDM_ENABLED=true`
- **THEN** the read `hapi.fhir.mdm_enabled` is `"true"`
- **AND** with `HAPI_FHIR_IPSENABLED=true` the read `hapi.fhir.ips_enabled` is
  `null` while `hapi.fhir.ips-enabled` = `true`
- **AND** the variants looked up for an exact read of `n` are `n`, `n` with `.`
  replaced by `_`, `n` with `-` replaced by `_`, `n` with both replaced, and
  the upper-case form of each

#### Scenario: [config.read.005] a dashed spelling splits the read from the binding

- **WHEN** the environment has `hapi.fhir.fhir-version=R5`
- **THEN** `hapi.fhir.fhir-version` = `"R5"` while the read
  `hapi.fhir.fhir_version` is `"R4"` (HAPI's behaviour, reproduced; the hazard
  is `DEBT-0022`)

#### Scenario: [config.read.006] reads see YAML values as their text

- **WHEN** `hapi.fhir.mdm_enabled: yes` (a YAML boolean) or `mdm_enabled: ~`
- **THEN** the read `hapi.fhir.mdm_enabled` is `"true"` or `""`

#### Scenario: [config.read.007] reads resolve placeholders strictly

- **WHEN** `./application.yaml` sets one of the thirteen reads of
  config.read.001 to `${nope}`, with the packaged files present; for
  `hapi.fhir.custom-bean-packages` and `scheduling_disabled`, also with
  `./application.yaml` setting `hapi.fhir.fhir_version` to `DSTU2`, `DSTU3`,
  `R4B` or `R5`
- **THEN** Frevo fails to start, for every one of the thirteen
- **AND** for `hapi.fhir.app_content_path`, `hapi.fhir.custom_content_path`
  and `spring.ai.mcp.server.enabled` the failure is the strict resolution of
  config.placeholder.011's first form; for `hapi.fhir.mdm_enabled`,
  `binary_storage_mode`, `enable_repository_validating_interceptor`,
  `ig_runtime_upload_enabled` and `ips_enabled` it is the lenient binding's
  conversion failure that config.placeholder.011 quotes, which HAPI reaches
  first
- **AND** for the other five the read fails strictly, as the starter's
  component scan or a bean evaluates it, and never the lenient binding,
  even for `hapi.fhir.fhir_version` and `hapi.fhir.cr.enabled`, which
  `AppProperties` and `CrProperties` also bind: the strict read fails first.
  Each is the run-failed output of config.error.007 with the application
  name, preceded by the `WARN` line of config.error.008's matching row and by
  the `INFO` line where the record has one:

  | Read | `WARN` exception, after `cancelling refresh attempt: ` | `INFO` |
  |---|---|---|
  | `hapi.fhir.fhir_version` | `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/FhirServerConfigDstu2.class]` | no |
  | `hapi.fhir.cr.enabled` | the same, with `cr/CrCommonConfig.class` | yes |
  | `hapi.fhir.cdshooks.enabled` | the same, with `cdshooks/StarterCdsHooksConfig.class` | no |
  | `hapi.fhir.custom-bean-packages` | `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]: Could not resolve placeholder 'nope' in value "${nope}"`, with `<V>` as below | yes |
  | `scheduling_disabled` | `org.springframework.context.ApplicationContextException: Unable to start web server` | yes |

- **AND** for the first four the exception lines are exactly two: the `WARN`
  line's exception, then
  `Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve placeholder 'nope' in value "${nope}"`
- **AND** for `scheduling_disabled`, which HAPI reads only when its scheduler
  service initialises, after its JPA layer has started, the exception lines
  are exactly these ten, as HAPI's real `Application` prints them with the
  packaged files (version `R4`, so `<V>` is `R4`); Frevo writes them as
  fixed text except for `<V>`, and writes none of the log lines HAPI's JPA
  layer logs before them (config.error.009):

  ```text
  org.springframework.context.ApplicationContextException: Unable to start web server
  Caused by: org.springframework.boot.web.server.WebServerException: Unable to start embedded Tomcat
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'hapiServletRegistration' defined in ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method 'hapiServletRegistration' parameter 0: Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'restfulServer' parameter 1: Error creating bean with name 'mySystemDao<V>': Unsatisfied dependency expressed through field 'myExpungeService': Error creating bean with name 'expungeService': Unsatisfied dependency expressed through field 'myExpungeEverythingService': Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'restfulServer' parameter 1: Error creating bean with name 'mySystemDao<V>': Unsatisfied dependency expressed through field 'myExpungeService': Error creating bean with name 'expungeService': Unsatisfied dependency expressed through field 'myExpungeEverythingService': Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'mySystemDao<V>': Unsatisfied dependency expressed through field 'myExpungeService': Error creating bean with name 'expungeService': Unsatisfied dependency expressed through field 'myExpungeEverythingService': Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'expungeService': Unsatisfied dependency expressed through field 'myExpungeEverythingService': Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'expungeEverythingService': Unsatisfied dependency expressed through field 'myJobMaintenanceService': Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'batch2JobMaintenanceService' defined in ca.uhn.fhir.jpa.batch2.JpaBatch2Config: Unsatisfied dependency expressed through method 'batch2JobMaintenanceService' parameter 0: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.beans.factory.BeanCreationException: Error creating bean with name 'schedulerService': Invocation of init method failed
  Caused by: org.springframework.util.PlaceholderResolutionException: Could not resolve placeholder 'nope' in value "${nope}"
  ```

- **AND** these five are in scope although HAPI's oracle probe prints them
  differently (its `WARN` exception is the bare
  `PlaceholderResolutionException`, or absent for `custom-bean-packages`):
  the probe also fails all five, so HAPI's configuration layer rejects them,
  and the record is the real `Application`'s (config.oracle.001)
- **AND** `<V>`, in the `custom-bean-packages` `WARN` line and first
  exception line (`FhirServerConfig<V>`) and in the three `scheduling_disabled`
  exception lines that name the system DAO (`'mySystemDao<V>'`: the
  `hapiServletRegistration`, `restfulServer` and `mySystemDao<V>` lines), is
  the active FHIR version's class-name suffix, which follows the read
  `hapi.fhir.fhir_version`: `Dstu2`, `Dstu3`, `R4`, `R4B` or `R5` for the read
  `DSTU2`, `DSTU3`, `R4` (the packaged file), `R4B` or `R5`, as recorded for
  each of the five (config.read.007-e and -f, and their `-dstu2`, `-dstu3`,
  `-r4b` and `-r5` cases); every other line of the two outputs is the same
  at every version. No other configuration value is known to change either
  output: runs on the pinned image with one of the `cr`, `cdshooks`, `ips`,
  `mcp`, subscription, bulk-export, `lastn`, `openapi` or partitioning
  settings changed printed the `R4` lines unchanged (`tasks/blockers.md`,
  entry of 2026-12-16; unrecorded, so not graded)

#### Scenario: [config.read.008] scheduling_disabled is read by exact name

- **WHEN** `SCHEDULING_DISABLED=true`
- **THEN** the read `scheduling_disabled` is `"true"`
- **AND** `scheduling_disabled: TRUE` and `scheduling_disabled: yes` (YAML
  booleans) read `"true"`, the quoted `"TRUE"` reads `"TRUE"`, and
  `scheduling-disabled: true` reads `null` (an underscore name is exact,
  config.read.002)

#### Scenario: [config.read.009] each condition re-reads its key

- **WHEN** a read's key holds a `random.*` placeholder that two of the
  starter's conditions evaluate (for example `hapi.fhir.mdm_enabled:
  ${random.value}`, or `hapi.fhir.cdshooks.enabled: ${random.int(2)}`, read by
  gate `cdshooks` and gate `mcp-cdshooks`)
- **THEN** each condition reads the key again and resolves the placeholder
  afresh, as HAPI's conditions do, so two gates over one key may see
  different values; Frevo does not evaluate a read once and reuse its answer
- **AND** the `reads` member reports one such resolution
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 32); a
  random value is compared as config.oracle.002 marks it

#### Scenario: [config.read.010] with every version gate off scheduling_disabled is not read

- **WHEN** every version gate is off (config.gate.004: `fhir_version: r-4` or
  `DSTU2_HL7ORG`) and `hapi.fhir.custom-bean-packages` or
  `scheduling_disabled` is `${nope}` (config.read.007)
- **THEN** `scheduling_disabled` is not read: HAPI reads it only when its
  web server starts, which with no version gate on it does not reach, so the
  case fails as config.gate.004's configuration does in HAPI's real
  `Application` (the `WARN` exception `ApplicationContextException: Unable to
  start web server`, the `INFO` line and the failure-analysis output), not on
  the placeholder
- **AND** that failure is group F-18 ([design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 7), outside this
  change, so Frevo's configuration layer accepts the case and prints its
  document; in it the read `scheduling_disabled` is `null` and gate
  `scheduling-disabled` is `false`, because the read is not made. That
  document value is source-derived, not recorded: HAPI reads the key only in
  `BaseSchedulerServiceImpl` (`hapi-fhir-jpa/.../sched/BaseSchedulerServiceImpl.java:67,319`),
  a bean the real `Application` never creates without a version gate, and the
  oracle's probe, which evaluates every read, fails on the placeholder
  instead (`config.read.010-c`, `-d`), so no HAPI document exists for these
  cases
- **AND** `hapi.fhir.custom-bean-packages` is still resolved: `${nope}` fails
  with config.gate.026's no-version-gate output (`Failed to parse
  configuration class [ca.uhn.fhir.jpa.starter.Application]` and the `Caused
  by:` `PlaceholderResolutionException`)
- **AND** the outcome is the one the record of HAPI's real `Application`
  holds for the case (config.oracle.001); where that is a failure the
  configuration layer does not own ([design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 7), it is graded as
  config.oracle.001 grades `application_failures`
- **AND** oracle: `config-roundtrip`, recorded from the real `Application`
  (cases `config.read.010`, `-b`: `custom-bean-packages`; `-c`, `-d`:
  `scheduling_disabled`)

### Requirement: Starter gates

`frevo-config` SHALL compute, as `gates`, each condition the starter evaluates
to decide whether a feature's configuration is loaded, with the starter's exact
predicate, so that later changes decide wiring from the same answer HAPI
reaches, including where that answer disagrees with the bound property.

#### Scenario: [config.gate.001] the gates reported

- **WHEN** the effective configuration is printed
- **THEN** `gates` has exactly the boolean members `fhir-dstu2`, `fhir-dstu3`,
  `fhir-r4`, `fhir-r4b`, `fhir-r5`, `fhir-any`, `cr`, `cdshooks`, `mdm`,
  `ips`, `ig-runtime-upload`, `repository-validating-interceptor`,
  `binary-storage-filesystem`, `binary-storage-database`, `custom-content`,
  `app-content`, `mcp`, `mcp-cdshooks`, `cors`, `implementation-guides`,
  `partitioning`, `remote-terminology`, `tester`, `elasticsearch` and
  `scheduling-disabled`
- **AND** with only the packaged file the members that are `true` are
  `fhir-r4`, `fhir-any`, `binary-storage-database`, `mcp`, `cors` and `tester`
  (measured by evaluating the starter's own condition classes)

#### Scenario: [config.gate.002] the version gates follow FhirVersionEnum.forVersionString

- **WHEN** the read `hapi.fhir.fhir_version` is `R4`, `r4`, `R4B`, `R5`,
  `DSTU2`, `DSTU3` or `Dstu3`
- **THEN** exactly one of `fhir-r4`, `fhir-r4`, `fhir-r4b`, `fhir-r5`,
  `fhir-dstu2`, `fhir-dstu3`, `fhir-dstu3` is on, and `fhir-any` is on
- **AND** the read is upper-cased, then the first enum constant (in the order
  `DSTU2`, `DSTU2_HL7ORG`, `DSTU2_1`, `DSTU3`, `R4`, `R4B`, `R5`) whose FHIR
  version string (`1.0.2`, `1.0.2`, `1.4.0`, then each model's
  `Constants.VERSION` in the pinned image: `3.0.2`, `4.0.1`, `4.3.0`, `5.0.0`)
  starts with the read text cut before its second `.` is chosen, else the
  names `DSTU2`, `DSTU3`, `STU3`, `R4`, `R4B`, `R5` are tried
- **AND** by this rule `4.0` and `4.0.1` would select `R4`, but that is not
  observable through `frevo-config effective`: neither binds to
  `hapi.fhir.fhir-version` (config.coerce.018), so with `fhir_version: "4.0"`
  or `"4.0.1"` Frevo fails to start with that binding failure before any gate
  is reported, as HAPI does
- **AND** `fhir-r4b` alone does not use this rule: `OnR4BCondition` is
  `FhirVersionEnum.R4B.name().equals(read.toUpperCase())`, so only a read
  that upper-cases to `R4B` turns it on. A text that `forVersionString` maps
  to `R4B` without being `R4B` (`4.3`) does not bind to
  `hapi.fhir.fhir-version` either (config.coerce.018), so the difference is
  not observable; `fhir-r4b` is on for `R4B` and `r4b` and off otherwise

#### Scenario: [config.gate.003] an empty version turns on DSTU2

- **WHEN** `fhir_version: ""`
- **THEN** `hapi.fhir.fhir-version` = `"R4"` but gate `fhir-dstu2` is on and
  `fhir-r4` is off (every version string starts with the empty string; HAPI's
  behaviour, reproduced; the hazard is `DEBT-0023`)

#### Scenario: [config.gate.004] a version the gates do not know turns every version gate off

- **WHEN** `fhir_version` is `r-4` (binds `R4`) or `DSTU2_HL7ORG`
- **THEN** every `fhir-*` gate is off, including `fhir-any`

#### Scenario: [config.gate.005] no fhir_version anywhere fails to start as HAPI does

- **WHEN** Frevo is started with `--spring.config.location=file:./x.yaml` and no
  source sets `hapi.fhir.fhir_version` in a spelling the read sees
- **THEN** Frevo fails to start with exactly these config-related lines
  (timestamps and process id written as config.error.008 says; no
  application-name field, because the packaged file that sets
  `spring.application.name` is not loaded):
  - the `WARN` line of config.error.008 whose exception is
    `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/FhirServerConfigDstu2.class]`;
  - no `INFO` line;
  - the run-failed output of config.error.007 whose exception lines are
    exactly these two:

    ```text
    org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/common/FhirServerConfigDstu2.class]
    Caused by: java.lang.NullPointerException: Cannot invoke "String.toUpperCase()" because the return value of "org.springframework.core.env.Environment.getProperty(String)" is null
    ```

  (the cause is what HAPI's `On*Condition.matches` throws,
  `annotations/OnR4Condition.java:13`, evaluated while the component scan
  reads `FhirServerConfigDstu2`)
- **AND** no Frevo-specific message is added

#### Scenario: [config.gate.006] cr and cdshooks use Boolean.parseBoolean

- **WHEN** the read `hapi.fhir.cr.enabled` is `"true"`, `"TRUE"`, `"yes"`, `"1"`
  or absent
- **THEN** gate `cr` is on, on, off, off, off
- **AND** gate `cdshooks` applies the same rule to `hapi.fhir.cdshooks.enabled`
- **AND** so the quoted `hapi.fhir.cr.enabled: "yes"` (or
  `HAPI_FHIR_CR_ENABLED=yes`, or `hapi.fhir.cr.enabled=yes` in a
  `.properties` file) binds `true` while the read is `"yes"` and gate `cr` is
  off (HAPI's behaviour, reproduced; `DEBT-0022`); the unquoted YAML `yes` is
  a boolean and turns the gate on (config.gate.023)

#### Scenario: [config.gate.007] mdm is on for any present value but false

- **WHEN** the read `hapi.fhir.mdm_enabled` is `"true"`, `"no"`, `"0"`, `""`,
  `"FALSE"` or absent
- **THEN** gate `mdm` is on, on, on, on, off, off
- **AND** so `mdm_enabled: "no"` binds `false` while gate `mdm` is on
  (HAPI's behaviour, reproduced; `DEBT-0022`)

#### Scenario: [config.gate.008] having-value gates compare ignoring case

- **WHEN** the reads `hapi.fhir.ips_enabled`, `hapi.fhir.ig_runtime_upload_enabled`
  and `hapi.fhir.enable_repository_validating_interceptor` are `"TRUE"`, and
  in a second run `"yes"`
- **THEN** gates `ips`, `ig-runtime-upload` and
  `repository-validating-interceptor` are on in the first run and off in the second

#### Scenario: [config.gate.009] binary storage gates

- **WHEN** the read `hapi.fhir.binary_storage_mode` is absent, `"DATABASE"`,
  `"filesystem"` or `"file-system"`
- **THEN** (`binary-storage-database`, `binary-storage-filesystem`) is (on,
  off), (on, off), (off, on), (off, off)
- **AND** for `"file-system"` the property `hapi.fhir.binary-storage-mode` =
  `"FILESYSTEM"` (config.coerce.017)

#### Scenario: [config.gate.010] custom and app content gates

- **WHEN** the read `hapi.fhir.custom_content_path` is `"./custom"`, `""`,
  `"false"` or absent
- **THEN** gate `custom-content` is on, on, off, off
- **AND** gate `app-content` applies the same rule to `hapi.fhir.app_content_path`

#### Scenario: [config.gate.011] mcp gates

- **WHEN** the read `spring.ai.mcp.server.enabled` is `"true"` (packaged) or `"false"`
- **THEN** gate `mcp` is on or off
- **AND** gate `mcp-cdshooks` is on exactly when the read
  `hapi.fhir.cdshooks.enabled` equals `true` ignoring case

#### Scenario: [config.gate.012] the cors gate follows the bound object

- **WHEN** `hapi.fhir.cors` is non-null in `properties`
- **THEN** gate `cors` is on, whatever spelling configured it
- **AND** with `--spring.config.location=file:./x.yaml` and no cors key it is off

#### Scenario: [config.gate.013] the implementation-guides gate

- **WHEN** `hapi.fhir.implementation-guides` is `null`, has no entry, or has an entry
- **THEN** gate `implementation-guides` is off, off, on

#### Scenario: [config.gate.014] the partitioning gate

- **WHEN** `hapi.fhir.partitioning` is `null` (including config.object.001's
  cases) or an object
- **THEN** gate `partitioning` is off or on

#### Scenario: [config.gate.015] the remote-terminology gate

- **WHEN** `hapi.fhir.remote-terminology-service` is `null`, empty, or has an entry
- **THEN** gate `remote-terminology` is off, off, on

#### Scenario: [config.gate.016] the tester gate is a raw name-prefix test

- **WHEN** some source holds a property whose name, as that source spells it,
  starts with the text `hapi.fhir.tester`
- **THEN** gate `tester` is on (so `hapi.fhir.testerx: 1` also turns it on)
- **AND** `HAPI_FHIR_TESTER_HOME_NAME=x` alone, with
  `--spring.config.location=file:./x.yaml`, leaves it off while
  `hapi.fhir.tester.home.name` = `"x"`

#### Scenario: [config.gate.017] cds hooks need both gates

- **WHEN** gate `cdshooks` is on and gate `cr` is off
- **THEN** the document's `gates` reports `cdshooks` on and `cr` off; the
  combined condition of `StarterCdsHooksConfig` is their conjunction and is
  reported by no separate member

#### Scenario: [config.gate.018] gates are computed after every source is applied

- **WHEN** a gate's key is set in a profile file, an imported file, an
  environment variable or an argument
- **THEN** the gate reflects that highest-precedence value

#### Scenario: [config.gate.019] a failure while computing a gate fails to start

- **WHEN** binding `AppProperties` fails (for example config.unknown.006)
- **THEN** Frevo fails to start with the binding report, whether the failure
  surfaces first in a gate or in the properties

#### Scenario: [config.gate.020] the elasticsearch gate binds ElasticsearchProperties

- **WHEN** some source holds a `spring.elasticsearch.*` key that binds a
  property of Spring Boot 3.5.14's `ElasticsearchProperties` (config.gate.024):
  `spring.elasticsearch.uris=http://x`,
  `spring.elasticsearch.connection-timeout=5s`,
  `spring.elasticsearch.restclient.sniffer.interval: 10s`, or
  `spring.elasticsearch.uris: []`, or the packaged `elastic` profile
- **THEN** gate `elasticsearch` is on
- **AND** with only `spring.elasticsearch.foo=x`, or no such key, it is off

#### Scenario: [config.gate.021] the scheduling-disabled gate is case-sensitive

- **WHEN** the read `scheduling_disabled` is `"true"`, `"TRUE"`, `"yes"` or absent
- **THEN** gate `scheduling-disabled` is on, off, off, off
  (`"true".equals(...)`, `BaseSchedulerServiceImpl.java:319`)
- **AND** so the unquoted YAML `scheduling_disabled: TRUE` turns it on (the
  read is `"true"`), while `SCHEDULING_DISABLED=TRUE` turns it off

#### Scenario: [config.gate.022] system-property names count for the tester gate

- **WHEN** `JAVA_TOOL_OPTIONS=-Dhapi.fhir.testerx=1` and
  `--spring.config.location=file:./x.yaml` where `x.yaml` sets only
  `hapi.fhir.fhir_version: R4`
- **THEN** gate `tester` is on, because the system properties are an
  enumerable source whose names the raw prefix scan sees (config.gate.016)

#### Scenario: [config.gate.023] an unquoted YAML yes turns the cr gate on

- **WHEN** `hapi.fhir.cr.enabled: yes` (unquoted)
- **THEN** `hapi.fhir.cr.enabled` = `true`, the read is `"true"` and gate `cr`
  is on

#### Scenario: [config.gate.024] ElasticsearchProperties is bound and type-checked

- **WHEN** any `spring.elasticsearch.*` key is set
- **THEN** it is bound to `ElasticsearchProperties` with its properties and
  defaults: `uris` (`List<String>`, `["http://localhost:9200"]`), `username`
  and `password` (`String`, `null`), `connection-timeout` (`Duration`, `1s`),
  `socket-timeout` (`Duration`, `30s`), `socket-keep-alive` (`boolean`,
  `false`), `path-prefix` (`String`, `null`),
  `restclient.sniffer.interval` (`Duration`, `5m`),
  `restclient.sniffer.delay-after-failure` (`Duration`, `1m`) and
  `restclient.ssl.bundle` (`String`, `null`)
- **AND** a `Duration` accepts an ISO-8601 duration in any case (`PT5S`,
  `pt5s`) or an optionally signed integer with an optional unit `ns`, `us`,
  `ms`, `s`, `m`, `h`, `d` in any case, milliseconds when none (`10` is 10 ms,
  `-5s`, `5S`, `3d`); `5 s`, `1.5s` and `abc` are invalid
- **AND** `spring.elasticsearch.connection-timeout=abc` fails to start, even
  with Elasticsearch unused, with the failure-analysis output whose `Reason:`
  is `failed to convert java.lang.String to java.time.Duration (caused by
  java.lang.IllegalArgumentException: 'abc' is not a valid duration)`;
  `socket-keep-alive: maybe` fails with `failed to convert java.lang.String to
  boolean (caused by java.lang.IllegalArgumentException: Invalid boolean value
  'maybe')`; an empty `spring.elasticsearch:` fails with `No converter found
  capable of converting from type [java.lang.String] to type
  [org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties]`
  under the description `Failed to bind properties under
  'spring.elasticsearch' to
  org.springframework.boot.autoconfigure.elasticsearch.ElasticsearchProperties:`,
  with no `Property:`, `Value:` or `Origin:` line
- **AND** each of these failures is preceded by the `WARN` line of
  config.error.008 whose exception is
  `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to read candidate component class: URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/elastic/ElasticsearchBootSvcImpl.class]`
  and then by the `INFO` line of config.error.008, and the failure-analysis
  output of config.error.002 follows; the record shows this for
  `connection-timeout` `5 s`, `1.5s` and `abc` (in a file and as the
  environment variable `spring.elasticsearch.connection-timeout=abc`, origin
  `System Environment Property "spring.elasticsearch.connection-timeout"`),
  `socket-keep-alive: maybe` and the empty `spring.elasticsearch:`

#### Scenario: [config.gate.025] property conditions ask whether a source holds the name first

- **WHEN** `SPRING_APPLICATION_JSON={"hapi":{"fhir":{"mdm_enabled":null}}}`
  (a source that holds the name with no value)
- **THEN** `@ConditionalOnProperty` finds the name held and reads the value
  from the next source that has one; with none there is no value, so the
  gates without a `havingValue` (`mdm`, `custom-content`, `app-content`) are
  on
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

#### Scenario: [config.gate.026] hapi.fhir.custom-bean-packages is resolved twice

- **WHEN** `hapi.fhir.custom-bean-packages` holds `a.b; c.d` or an escaped
  `\${x}` with `x` set
- **THEN** the value is resolved leniently, split at `,`, `;`, space, tab and
  line feed and trimmed (`a.b`, `c.d`), and each package is then resolved
  strictly, so the escaped `${x}` left by the first pass is resolved in the
  second
- **AND** a package that does not resolve in the second pass (an escaped
  `\${nope}`) fails in the run-failed form, preceded by the `WARN` line whose
  exception is the first exception line and by the `INFO` line: with a
  version gate on (the packaged `R4`) the exception lines are config.read.007's
  `BeanDefinitionStoreException: Failed to process import candidates for
  configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]:
  Could not resolve placeholder 'nope' in value "${nope}"` and its `Caused
  by:`; with no version gate on (`fhir_version: r-4`) they are
  `org.springframework.beans.factory.BeanDefinitionStoreException: Failed to
  parse configuration class [ca.uhn.fhir.jpa.starter.Application]` and
  `Caused by: org.springframework.util.PlaceholderResolutionException: Could
  not resolve placeholder 'nope' in value "${nope}"`
- **AND** oracle: `config-roundtrip`, recorded from the real `Application`
  (the probe accepts both, so they are graded against the record's
  `application` member, config.oracle.001)

#### Scenario: [config.gate.027] case-insensitive gate comparisons fold Unicode

- **WHEN** a gate compares ignoring case (config.gate.007, .008, .010) and the
  read holds `falſe` (with U+017F LATIN SMALL LETTER LONG S), for example
  `hapi.fhir.custom_content_path: falſe`
- **THEN** it equals `false`, as Java's `equalsIgnoreCase` compares each pair
  of UTF-16 units by upper case, then by the lower case of the upper case, so
  gate `custom-content` is off
- **AND** oracle: `config-roundtrip`, recordable; cases owed (task 27)

### Requirement: Every starter key and its defaults

`frevo-config` SHALL bind every key of the starter's nine properties classes,
with the class defaults the starter declares, and SHALL report each in the
effective configuration.

#### Scenario: [config.key.001] AppProperties class defaults

- **WHEN** Frevo is started with `--spring.config.location=optional:file:./none.yaml`
  and `./none.yaml` does not exist
- **THEN** Frevo fails to start as config.gate.005 does, because no source
  sets `hapi.fhir.fhir_version`
- **AND** with `--hapi.fhir.fhir_version=R4` added it starts and every
  `hapi.fhir.*` property reports the class default listed in
  [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) section 1, including `openapi-enabled` = `false`,
  `narrative-enabled` = `true`, `default-page-size` = `20`, `max-page-size` =
  `2147483647`, `client-id-strategy` = `"ALPHANUMERIC"`,
  `server-id-strategy` = `null`, `default-encoding` = `"JSON"`,
  `normalized-quantity-search-level` =
  `"NORMALIZED_QUANTITY_SEARCH_NOT_SUPPORTED"`,
  `store-meta-source-information` = `"NONE"`, `binary-storage-mode` =
  `"DATABASE"`, `search-prefetch-thresholds` = `[]`,
  `reuse-cached-search-results-millis` = `60000`

#### Scenario: [config.key.002] nested class defaults

- **WHEN** each nested object is created with no keys beneath it set except one
- **THEN** `Cors` defaults are `allow-credentials` = `false`,
  `allowed-origin` = `["*"]`, `allowed-headers` = `["Origin", "Accept",
  "Content-Type", "Authorization", "Cache-Control", "If-Match",
  "If-None-Match", "x-fhir-starter", "X-Requested-With", "Prefer"]`,
  `exposed-headers` = `["Location", "Content-Location", "ETag", "Date",
  "Retry-After", "X-Correlation-Id", "X-Progress", "X-Request-Id"]`,
  `allowed-methods` = `["GET", "POST", "PUT", "DELETE", "OPTIONS", "PATCH",
  "HEAD"]` (HAPI's `AppPropertiesCorsDefaultsTest`)
- **AND** `Logger`: `name` `"fhirtest.access"`, `error-format` `"ERROR -
  ${requestVerb} ${requestUrl}"`, `format` the 407-character default of
  `AppProperties.java:970-971` verbatim (including its duplicated second half),
  `log-exceptions` `true`
- **AND** `Tester`: `refuse-to-fetch-third-party-urls` `true`, `fhir-version`
  `"R4"`; `Validation`: both `false`; `Partitioning`: all `false` except
  `request-tenant-partitioning-mode` `true`, `default-partition-id` `0`;
  `Subscription`: all `false`, `polling-interval-ms` `null`, `email` `null`;
  `Elasticsearch`: `index-prefix` `""`; `Client`: `socket-timeout`,
  `connect-timeout`, `connection-request-timeout` `10000`, `connection-ttl`
  `5000`, `pool-max-total` and `pool-max-per-route` `20`; `RemoteSystem`:
  `system` and `url` `null`

#### Scenario: [config.key.003] clinical reasoning and CDS Hooks class defaults

- **WHEN** Frevo is started as in config.key.001, with
  `--hapi.fhir.fhir_version=R4`
- **THEN** `hapi.fhir.cr.enabled` = `null`, `hapi.fhir.cdshooks.enabled` =
  `false`, `hapi.fhir.cdshooks.client-id-header-name` = `null`, and every
  `hapi.fhir.cr.*` property reports the default listed in [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) section 2,
  including `cr.terminology-server-client-settings` = `{"max-retry-count": 3,
  "retry-interval-millis": 1000, "timeout-seconds": 30, "socket-timeout": 60,
  "crmi-version": "1.0.0", "expansions-per-page": 1000,
  "max-expansion-pages": 1000, "tx-resource-mode": "AUTO",
  "max-tx-resource-code-system-concepts": 1000}`,
  `cr.cql.data.profile-mode` = `"OFF"`, `cr.cql.terminology.code-lookup-mode`
  = `"AUTO"`, `cr.cql.compiler.error-severity-level` = `"Info"`

#### Scenario: [config.key.004] the packaged application.yaml's differences from the class defaults

- **WHEN** Frevo starts with only the packaged files
- **THEN** the properties that differ from config.key.001 and .003 are exactly
  those listed in [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) section 3 (for example `openapi-enabled` `true`,
  `narrative-enabled` `false`, `cr.cql.data.profile-mode` `"DECLARED"`,
  `cr.cql.terminology.code-lookup-mode` `"USE_VALIDATE_CODE_OPERATION"`)

#### Scenario: [config.key.005] every bound key round-trips from YAML

- **WHEN** Frevo starts with `harness/config-roundtrip/cases/all-keys.yaml`,
  which sets every bound key of [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) to a non-default value in the
  spelling the packaged file or the starter documentation uses
- **THEN** the effective configuration equals the HAPI side's for the same
  case, member for member

#### Scenario: [config.key.006] every bound key round-trips from the environment

- **WHEN** Frevo starts with `harness/config-roundtrip/cases/all-keys.env`,
  the upper-case environment form of the same values where config.env.011
  allows one, and the dotted form otherwise
- **THEN** the effective configuration equals the HAPI side's for the same case

#### Scenario: [config.key.007] every bound key accepts its kebab-case spelling

- **WHEN** Frevo starts with `harness/config-roundtrip/cases/all-keys-kebab.yaml`
- **THEN** the `properties` member of the effective configuration equals the
  one for config.key.005
- **AND** the `reads` and `gates` members are not expected to equal
  config.key.005's, in HAPI either: the exact-name reads (`fhir_version`,
  `mdm_enabled`, …) do not see kebab-case spellings (config.read.002,
  `DEBT-0022`); like every case, they are compared with the HAPI side's
  record for this case

#### Scenario: [config.key.008] zero cache-reuse milliseconds means absent

- **WHEN** `hapi.fhir.reuse_cached_search_results_millis: 0`
- **THEN** `hapi.fhir.reuse-cached-search-results-millis` = `null`
- **AND** `1` gives `1`

#### Scenario: [config.key.009] implementation guide entries

- **WHEN** an implementation guide entry sets only `name`
- **THEN** it reports `name`, `package-url` `null`, `version` `null`,
  `install-mode` `null`, `install-resource-types` `[]`, `fetch-dependencies`
  `false`, `reload-existing` `true`, `dependency-excludes` `[]`,
  `additional-resource-folders` `[]`, `version-policy` `"MULTI_VERSION"`,
  `dry-run` `false`, `overwrite-content-not-present-code-systems` `false`,
  `package-contents` `null`
- **AND** `installResourceTypes: CodeSystem, ValueSet` and
  `fetch_dependencies: yes` and `reloadExisting: false` bind

#### Scenario: [config.key.010] bound keys the starter never reads

- **WHEN** `hapi.fhir.cr_enabled`, `install_additional_resources_from_ig_folders`,
  `subscription.email.auth`, `subscription.email.quitWait`,
  `subscription.email.startTlsRequired`, `cr.cql.compiler.translator_format`
  and `cr.cql.use_embedded_libraries` are set
- **THEN** they are bound and reported, and [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) records that HAPI 8.12.0
  reads none of them, so no later change wires them to behaviour

#### Scenario: [config.key.011] every inventory row is accounted for

- **WHEN** [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) is compared with the 220 configuration rows of
  `docs/inventory.md` (as corrected in #39, task 6: the 209 rows of
  [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) section 5 less the three `not a key` rows, plus the 14 bound keys
  of section 6)
- **THEN** every row appears in [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) section 5 or section 6 with one of
  the dispositions
  `bound`, `bound, never read`, `bound, setter-less`, `map entry`, `read only`,
  `not bound` or `not a key`, the scenarios that cover it, and the change that
  wires it to behaviour (or `none`)
- **AND** [`keys.md`](../../changes/archive/2026-12-18-add-config-application-yaml/keys.md) also lists the bound keys the inventory misses

#### Scenario: [config.key.012] packageContents binds bytes

- **WHEN** `hapi.fhir.implementationguides.x.packageContents: "65,66"`
- **THEN** `hapi.fhir.implementation-guides.x.package-contents` = `[65, 66]`
  (a comma-separated list of byte values) and gate `implementation-guides` is on
- **AND** `package_contents: abc`, or a Base64 text such as `QUI=`, fails to
  start with `Reason: failed to convert java.lang.String to byte (caused by
  java.lang.NumberFormatException: For input string: "abc")` (config.error.010)
- **AND** HAPI installs from those bytes instead of fetching
  (`JpaPackageCache.java:586,596`, `AdditionalResourcesParser.java:51`);
  `add-package-install` wires it

### Requirement: The config-roundtrip oracle

The `config-roundtrip` oracle SHALL run each case against Spring Boot 3.5.14
with the starter's nine properties classes and gates, on Linux, and produce the
same effective-configuration document, so that every `config.*` scenario with a
fixture is judged against HAPI rather than against this text.

#### Scenario: [config.oracle.001] the HAPI side is the starter's own classes in the image's launcher

- **WHEN** the HAPI side of a case runs
- **THEN** it runs inside the pinned image with the image's own launcher
  (`org.springframework.boot.loader.PropertiesLauncher` with the ENTRYPOINT's
  `-Dloader.path=main.war!/WEB-INF/classes/,main.war!/WEB-INF/,/app/extra-classes`),
  so the class path, its order and `/app/extra-classes/` are HAPI's, with the
  case's working directory (`/app`), environment and arguments, in one of two
  runners
- **AND** every case first runs the `probe` runner: a Spring Boot 3.5.14
  application (Spring Framework 6.2.19, SnakeYAML 2.4, as the image ships
  them) with `WebApplicationType.NONE`, the nine properties classes compiled
  from `hapi-fhir-jpaserver-starter@377e6eba`, the starter's condition
  classes, the packaged resources and the packaged `logback.xml`, started
  through `loader.main` from `/app/loader.properties`; a case the probe does
  not fail is recorded from it: its document, reads, gates and system
  properties
- **AND** every case is also run by the `application` runner: a fresh
  container of the **unchanged** pinned image with the same files,
  environment and arguments and no `loader.properties`, so the launcher
  starts the war's own `Start-Class`, `ca.uhn.fhir.jpa.starter.Application`
- **AND** for a case the probe fails, that run's exit status, standard
  output, standard error and config-related lines are the case's record, and
  the probe's run is kept beside it
- **AND** for a case the probe does not fail, the record stays the probe's,
  and the real `Application`'s outcome is kept beside it as the case's
  `"application"` member: `main`, `started`, `start_signal`, `exit` (`null`
  when started), `config_lines`, `stack_frame_lines`, `stderr`, and `stdout`
  for a failure. It has started when it prints Spring Boot's
  `Started Application in …` line and is still running 15 s later
  (`start_signal` `"start line"`), or is still running after 600 s
  (`"timeout"`); it is then stopped
- **AND** a probe exit status `0` means that HAPI's configuration layer
  accepts the case (its locations, parsing, binding, placeholders,
  conversion, reads and gates), not that HAPI starts: the record's
  `application_failures` member lists every case the probe passes and the
  real `Application` does not start (138 cases in the record of 1026,
  against 584 whose `"application"` member started), and [design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 7 classifies each `config.*` group,
  with the change that owes it. For a `config.*` case of a group that is a
  wiring or subsystem failure no change has yet taken on, Frevo is graded on
  the probe's document, and the `"application"` member is not compared with
  Frevo; the `config.*` group graded on the `"application"` member is F-24
  (config.gate.026-c and -d: a strict read of a configuration value that
  the probe does not make)
- **AND** every `server.*` case (add-server-skeleton) is graded on its
  `"application"` member, whether that member started or is listed in
  `application_failures` (among them server.start.003-d, .008-a and .025-a
  to -d): a failure on its config-related lines as config.oracle.003
  compares them, a start on its start outcome and recorded requests; a case
  of a scenario citing a `DEV-` entry is recorded on the HAPI side and
  graded as that scenario states. The F-1, F-3, F-17, F-18 and F-20 cases
  of `config.*` that add-server-skeleton's scenarios cite (server.start.002,
  .012, .015, .016, .018) are likewise graded on their failure lines
- **AND** each recorded case names its runner (`"runner": "probe"` or
  `"application"`, with `"application_main":
  "ca.uhn.fhir.jpa.starter.Application"` for the latter); every case whose
  exit status is not `0` has the runner `application`, except a runner
  disagreement; the record's `runners` member describes both, and its
  `runner_disagreements` member lists every case where the probe fails and
  the real `Application` starts the server instead
- **AND** that list is exactly `["server.start.008-c"]`
  (`spring.main.web-application-type: servlet`, add-server-skeleton): the
  setting makes the probe build a servlet context, and the probe has no
  servlet container, so it exits 1 with the description
  `Web application could not be started as there was no org.springframework.boot.web.servlet.server.ServletWebServerFactory bean defined in the context.`,
  while the `Application` starts normally. Such a case keeps `"runner":
  "probe"` with the probe's exit status and lines, is flagged
  `"application_started": true`, and carries the `Application`'s outcome
  under `"application"`; Frevo is graded on that member, not on the probe's
  failure. Any other case where the two runners disagree this way is a
  harness defect until it is added here with its cause
- **AND** its jar versions are those inside the pinned image (`spring-boot`
  3.5.14, `spring-core`, `-beans`, `-context`, `-aop` and `-expression`
  6.2.19, `snakeyaml` 2.4, `slf4j-api` 2.0.16, and no `spring-jcl` jar; the
  run refuses to record otherwise), the probe is compiled with `javac`
  against the image's own `WEB-INF/lib` and `WEB-INF/classes`, and no
  `WEB-INF/lib` jar carries `application*.{properties,xml,yml,yaml}` or
  `config/application*`

#### Scenario: [config.oracle.002] self-test

- **WHEN** the HAPI side runs the whole case corpus twice
- **THEN** both runs produce byte-identical documents, except for values a case
  marks as random (config.placeholder.010)
- **AND** for a failing case both runs produce identical compared lines after
  the masks of config.oracle.003, the `Bindable@<hex>` identity hash among
  them, which differs between HAPI runs when unmasked (config.collection.002)
- **AND** the one accepted exception is `config.placeholder.016-d`
  (`GAP-0001` in `docs/known-gaps.md`, approved by the owner on 2026-12-18):
  its standard error is the JVM's `StackOverflowError` trace, which differs
  between runs, so the self-test names that case, cites `GAP-0001`, and
  requires that it and only it differs

#### Scenario: [config.oracle.003] failures are compared on the config-related lines

- **WHEN** the HAPI side fails to start for a case
- **THEN** the case passes only if Frevo also fails to start and these lines
  of the two standard outputs are equal, in order:
  - the `ERROR` line of config.error.002 or .007 (level, logger, thread and
    message), and every line after it up to the end of output, with Java
    stack-frame lines removed (the analysis block, or the exception chain
    with each class, message, SnakeYAML position and caret line, Jackson's
    location line, and each `Caused by:` line);
  - the `WARN … cancelling refresh attempt` line and the
    `ConditionEvaluationReportLogger` `INFO` line with its message lines,
    when HAPI has them (level, application name, thread, logger and message
    compared: the record is HAPI's own `Application`, config.oracle.001, so
    the logger field is HAPI's, `ConfigServletWebServerApplicationContext`
    and `.s.b.a.l.ConditionEvaluationReportLogger`, as config.error.008
    states)
- **AND** a Java stack-frame line is exactly a line led by one or more tabs
  and then `at `, `... <N> more` or `... <N> common frames omitted`
  (config.error.009); a line led by a space is never a frame, so Jackson's
  ` at [Source: …]` line is compared
- **AND** in each compared log line the timestamp and the process id are
  masked; the application-name field is compared
- **AND** in every compared line the hexadecimal number of `Bindable@<hex>`
  is masked on both sides, because it is a Java identity hash that is not
  stable across HAPI processes (config.collection.002)
- **AND** nothing else is masked or shortened: the `WARN` line, including a
  bean-creation wrapper's bean name, class and prefix (config.unknown.005,
  .008), is compared in full
- **AND** logback's own status lines (`HH:MM:SS,mmm |-<LEVEL> in …`) are
  removed from both of HAPI's streams before anything is compared, and
  counted in the record (config.dump.006); Frevo writes none
- **AND** every other line of HAPI's output is stripped before comparing
  (config.error.009); Frevo's output must contain no line outside the
  compared set

#### Scenario: [config.oracle.004] nothing is normalised but set order

- **WHEN** two documents are compared
- **THEN** sets are compared as sorted arrays and object member order is
  ignored; every value, every `null` and every gate is compared exactly

#### Scenario: [config.oracle.005] the case corpus covers the scenarios

- **WHEN** the corpus under `harness/config-roundtrip/cases/` is listed
- **THEN** every scenario in this capability that states a configuration and
  its result has at least one case tagged `covers: <id>`

### Requirement: Configuration load performance

Loading configuration SHALL be a startup-only cost, and reading a bound value
after startup SHALL not parse or allocate.

#### Scenario: [config.perf.001] loading the packaged configuration is fast

- **WHEN** the `config-load-packaged` workload of `bench/micro/workloads.yaml`
  loads and binds the packaged files plus the 120-line
  `bench/micro/fixtures/config-all-keys.yaml`
- **THEN** its median is at most 5 ms in the bench profile on the CI runner

#### Scenario: [config.perf.002] reading a bound value costs a field read

- **WHEN** the `config-get` workload reads `hapi.fhir.default-page-size` from
  the loaded configuration
- **THEN** its median is at most 5 ns and it performs no allocation

#### Scenario: [config.perf.003] no regression against the baseline

- **WHEN** the two workloads run on a pull request
- **THEN** neither median exceeds its `bench/micro/baseline.json` value by more
  than 10%
