# config spec delta

## Purpose

Retires item (3) of `DEV-0031` (owner decision of 2026-12-18):
`spring.config.activate.on-cloud-platform` documents for a real platform
activate as HAPI 8.12.0 activates them, from Spring Boot 3.5.14's
`CloudPlatform` detection or from `spring.main.cloud-platform`, reusing the
detection `frevo-config` already runs for `on-cloud-platform: none`. The first two
requirements below are restated whole; only config.source.020,
config.profile.014 and config.profile.019 change, and config.profile.028 to
.032 are new.

The third, the config-roundtrip oracle, is restated whole because recording
this change's cases found one documented runner disagreement
(`server.start.008-c`, oracle finding O-5): only config.oracle.001 changes,
and only in what it says about `runner_disagreements`.

## MODIFIED Requirements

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
  real `Application` does not start (138 cases in the record of 1025,
  against 583 whose `"application"` member started), and [design.md](../../changes/archive/2026-12-18-add-config-application-yaml/design.md) section 7 classifies each `config.*` group,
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
