# server spec delta

## Purpose

HTTP surface, interceptor pipeline and capability wiring: the `frevo` binary
starts from the starter's configuration as HAPI FHIR JPA Server Starter 8.12.0
does, serves the FHIR base at `<server.servlet.context-path>/fhir`, parses,
routes and negotiates every request as HAPI's `RestfulServer` does, runs the
starter's interceptors in HAPI's order, and describes itself with the
CapabilityStatement HAPI generates for what is wired.

## MODIFIED Requirements

### Requirement: Capability statement

The server SHALL respond to `GET /fhir/metadata` with a CapabilityStatement
describing only the capabilities it actually implements.

#### Scenario: [server.metadata.001] metadata returns a CapabilityStatement

- **WHEN** a client issues `GET /fhir/metadata`
- **THEN** the response is `200 OK` with content type `application/fhir+json`
- **AND** the body is a `CapabilityStatement` with `status` `active` and
  `fhirVersion` `4.0.1`
- **AND** oracle: differential (status and `Content-Type`, `headers_only`);
  server-probe (body)

#### Scenario: [server.metadata.002] no capability is advertised that is not implemented

- **WHEN** the server wires no resource provider, system provider or
  operation (this change's wiring)
- **THEN** `rest[0].resource` holds exactly one entry, `OperationDefinition`
  with the `read` interaction that HAPI's conformance provider always
  contributes (server.metadata.014), and nothing else is advertised: no
  other resource, no system interaction, no operation
- **AND** oracle: server-probe, case `server.metadata.002-a`

## ADDED Requirements

<!--
Notation used in every scenario below.

"Frevo starts" means the `frevo` binary binds its listener and answers
`GET <base>/metadata`. "Fails to start" means it exits with status 1 before
binding any socket and writes to standard output the failure output of
config.error.002 (the failure-analysis form) or config.error.007 (the
run-failed form), preceded by the config-related `WARN` and `INFO` lines of
config.error.008 and with the application-name field of config.error.011,
exactly as the `config-roundtrip` record of HAPI's real `Application` holds
them for the same configuration (its `application` member,
config.oracle.001); Java stack frames and every other log line are not
written (`DEV-0033`). "<ts>" and "<pid>" in quoted log lines are the
masked timestamp and process id of config.oracle.003.

"The base" is `http://localhost:8080/fhir` unless a scenario sets
`server.port`, `server.servlet.context-path`, `hapi.fhir.server_address` or
the address strategy. A path such as `/fhir/metadata` is relative to the
listener's root.

Unless a scenario says otherwise, the configuration is the starter's
packaged `application.yaml` (config.source.001) with no other source, so
`hapi.fhir.fhir_version` is `R4`, `spring.main.allow-circular-references`
is `true`, `hapi.fhir.cors.allowed_origin` is `["*"]` (gate `cors` on),
`hapi.fhir.default_pretty_print` is `true` and
`hapi.fhir.default_encoding` is `JSON` (class defaults), and
`hapi.fhir.logger.*` is at its class defaults.

"An OperationOutcome error E with status S" means: status S; body the
OperationOutcome `{"resourceType":"OperationOutcome","issue":[{"severity":"error","code":"processing","diagnostics":E}]}`
in the negotiated encoding and pretty mode (server.negotiate.017); headers of
server.error.004.

"Wired" means: in this change, the only resource binding is the
`OperationDefinition` read that HAPI's conformance provider contributes
(server.metadata.014); there are no other resource providers, no system
providers, no plain providers and no global operations. Each later change
adds to that list, and `harness/server-probe/wiring.yaml` mirrors it.

Every scenario ends with an "oracle:" clause. A "differential" case whose
answer is a CapabilityStatement, or an unknown-resource-type error, is
compared on status and headers only and is repeated in the probe corpus,
which compares its body (server.oracle.001). "differential" means the live
HAPI 8.12.0 corpus `harness/corpus/server-skeleton.yaml`; "server-probe"
means `harness/corpus/server-probe.yaml` against the probe of
server.oracle.002; "config-roundtrip" means a case of that oracle graded on
its `application` member; "access-log" means server.oracle.004. "Recordable"
means the case is owed (tasks.md task 2) and the value stated is derived
from the pinned sources; a record that disagrees corrects the scenario, as
the O-1 to O-13 findings of `add-config-application-yaml` did. A scenario
citing a `DEV-` entry asserts Frevo's documented result, and its case is
recorded on the HAPI side to keep the difference visible.

"UNVERIFIED" marks a statement that no record confirms: it is derived from
the pinned sources, from a library that is not in `reference/` (Tomcat,
`spring-web`'s `HttpHeaders` and `HttpMethod`, commons-text, logback, the
JDK), or from what the implementation chose where HAPI's behaviour was not
known. It is not an assertion of HAPI's behaviour. Each names the owed case
that decides it; when the record disagrees, the record wins and the
scenario is corrected, and Frevo follows the record. A scenario's "Frevo
currently ..." clause beside an UNVERIFIED statement describes the
implementation as it stands, not a decided difference from HAPI.
-->

### Requirement: Start-up from the starter's configuration

The `frevo` binary SHALL load the configuration exactly as `frevo-config`
does, SHALL bind `server.*` to Spring Boot 3.5.14's `ServerProperties` and
`spring.main.*` to its `ApplicationProperties` with the same binder and
failure output, and SHALL fail to start, with the output HAPI 8.12.0's real
`Application` prints, for every wiring failure this change owns, checked in
HAPI's order, before any socket is bound.

#### Scenario: [server.start.001] the configuration layer runs first and unchanged

- **WHEN** `frevo` is started with any configuration that `frevo-config
  effective` rejects (config.error.*)
- **THEN** `frevo` fails to start with exactly the output and exit status
  `frevo-config effective` produces for it, and none of the checks of
  server.start.002 onward runs
- **AND** when `frevo-config effective` accepts the configuration, `frevo`
  proceeds with the effective configuration it would print, including its
  reads and gates (config.read.*, config.gate.*)
- **AND** "first" holds for the configuration layer's failures that HAPI
  raises while the configuration data load (the `Environment` stage of
  `frevo-config`'s failure module: locations, parsing, imports, profile
  activation), which precede `spring.main.*` binding
  (`SpringApplication.prepareEnvironment`, `SpringApplication.java:347-358`:
  `listeners.environmentPrepared` loads the configuration data, then
  `bindToSpringApplication` binds `spring.main`)
- **AND** the configuration layer's `Refresh`-stage failures (the reads and
  bindings of the starter's classes) are raised by HAPI inside the context
  refresh (`SpringApplication.java:313-318`), so after `spring.main.*`
  binding (server.start.007) and `spring.main.sources` (server.start.024),
  in four phases that server.start.020 orders; Frevo currently reports
  every one of them before `spring.main.*` and `spring.main.sources`
  (`start()` returns `frevo-config`'s failure before its own checks run,
  `crates/frevo-server/src/start/mod.rs:394-397`), which is wrong for a pair
  such as `spring.main.banner-mode: bogus` with an unconvertible
  `hapi.fhir.default_page_size`, where HAPI reports the `spring.main`
  failure (record `server.start.020-j`; tasks.md task 31)
- **AND** oracle: config-roundtrip (every existing case whose `application`
  member fails in the configuration layer)

#### Scenario: [server.start.002] an unconvertible server.port fails as HAPI does (F-17)

- **WHEN** `./application.yaml` holds `server.port: not-a-number` on line 2
  with the value at column 14, beside the packaged file's `port: 8080`
- **THEN** Frevo fails to start; the config-related lines are, in order:
  `<ts>  WARN <pid> --- [hapi-fhir-jpaserver-starter] [           main] ConfigServletWebServerApplicationContext : Exception encountered during context initialization - cancelling refresh attempt: org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error processing condition on org.springdoc.webmvc.core.configuration.MultipleOpenApiSupportConfiguration$SpringDocWebMvcActuatorDifferentConfiguration`,
  the `INFO` line of config.error.013 (`.s.b.a.l.ConditionEvaluationReportLogger`,
  a blank line, `Error starting ApplicationContext. To display the condition evaluation report re-run your application with 'debug' enabled.`),
  then the failure-analysis output of config.error.002 whose description is
  `Invalid value 'not-a-number' for configuration property 'server.port' (originating from 'URL [file:application.yaml] - 2:14'). Validation failed for the following reason:`,
  a blank line, `Failed to convert to type java.lang.Integer`, a blank line,
  `Additionally, this property is also set in the following property source:`,
  a blank line,
  `\t- In 'Config resource 'class path resource [application.yaml]' via location 'optional:classpath:/'' with the value '8080' (originating from 'class path resource [application.yaml] - 8:9').`,
  two blank lines, `Action:`, a blank line and
  `Review the value of the property with the provided reason.`
- **AND** with `spring.main.web-application-type: reactive` the same
  failure analysis follows a different `WARN` line (server.start.020, case
  `server.start.008-e`)
- **AND** the value, its origin and the "Additionally" lines follow the
  source that set the value (config.error.004, .005): one "Additionally"
  line per other source holding `server.port`, none when no other source
  does
- **AND** oracle: config-roundtrip, case `config.unknown.004` (recorded,
  group F-17), and cases `server.start.002-b` (environment variable
  `SERVER_PORT=abc`) and `-c` (the packaged file replaced, so no
  "Additionally" line), recordable

#### Scenario: [server.start.003] server.port values that convert

- **WHEN** `server.port` is a value config.coerce.* converts to a Java
  `Integer` (for example `"0x1F90"`, `" 8080 "`)
- **THEN** it binds that integer: `0` listens on a free port the operating
  system assigns, `1` to `65535` listen on that port, and every negative
  value starts with no listener (the process keeps running and answers
  nothing), because Spring Boot starts the connector only when the port is
  not negative (`TomcatServletWebServerFactory.java:344,517`: the connector
  is initialised with `Math.max(port, 0)` and auto-start is `port >= 0`); so
  `-2` starts exactly as `-1` does, and no negative value fails
- **AND** an integer above `65535` fails to start in the run-failed form
  whose config-related lines are, in order, the `WARN` line of
  `ConfigServletWebServerApplicationContext` ending
  `cancelling refresh attempt: org.springframework.context.ApplicationContextException: Failed to start bean 'webServerStartStop'`,
  the `INFO` line of config.error.013, the `ERROR` line
  `o.s.boot.SpringApplication : Application run failed`, a blank line and
  the chain
  `org.springframework.context.ApplicationContextException: Failed to start bean 'webServerStartStop'`,
  `Caused by: org.springframework.boot.web.server.WebServerException: Unable to start embedded Tomcat server`,
  `Caused by: java.lang.IllegalArgumentException: standardService.connector.startFailed`,
  `Caused by: org.apache.catalina.LifecycleException: Protocol handler start failed`,
  `Caused by: java.lang.IllegalArgumentException: port out of range:<P>`,
  `<P>` the bound value (`70000` in the record)
- **AND** oracle: config-roundtrip, cases `server.start.003-a` (`0x1F90`,
  starts on 8080 and answers `GET /fhir/metadata`), `-b` (`0`, starts),
  `-c` (`-1`, starts; the request is refused, `start_signal` `running`),
  `-d` (`70000`, fails with the lines above), `-e` (`-2`, starts, as
  `-1`), `-f` (`" 8080 "`, starts and answers `GET /fhir/metadata`), all
  recorded; `-g` (`70000` with `custom_interceptor_classes: a.B`),
  recorded with server.start.012's failure, its lines identical to
  `server.start.012-a`'s, the port range being checked only at the
  connector's start (server.start.020); the
  "process keeps running" outcome of `-c` and `-e` is graded
  on the record's `application.started` member, and for `-c` Frevo must
  also refuse the connection

#### Scenario: [server.start.004] server.address binds as a java.net.InetAddress

- **WHEN** `server.address` is an IPv4 or IPv6 literal, or a host name that
  resolves
- **THEN** Frevo binds its listener to that address only
- **AND** when it does not convert (`server.address: not a host`) Frevo
  fails to start in the failure-analysis form of config.error.002 with
  `Failed to bind properties under 'server.address' to java.net.InetAddress:`,
  the `Property:`, `Value:`, `Origin:` lines and the `Reason:` line HAPI's
  record holds
- **AND** oracle: config-roundtrip, cases `server.start.004-a` (`127.0.0.1`),
  `-b` (`::1`), `-c` (`not a host`), recordable

#### Scenario: [server.start.005] server.servlet.context-path is cleaned, then validated, as Spring Boot does

- **WHEN** `server.servlet.context-path` is bound
- **THEN** it is first cleaned as `ServerProperties.Servlet.setContextPath`
  cleans it: a non-empty value is stripped of surrounding whitespace, and
  then one trailing `/` is removed if the result has text; so `/` becomes
  the empty string (the root context), `/x/` and ` /x ` become `/x`, `//`
  becomes `/` and `/x//` becomes `/x/`
- **AND** the cleaned value is then checked as
  `AbstractServletWebServerFactory.checkContextPath` checks it: `/` fails to
  start in the run-failed form whose last exception line is
  `Caused by: java.lang.IllegalArgumentException: Root ContextPath must be specified using an empty string`,
  and a non-empty value that does not start with `/` or that ends with `/`
  fails the same way with
  `Caused by: java.lang.IllegalArgumentException: ContextPath must start with '/' and not end with '/'`
- **AND** so `/`, `/x/` and ` /x ` start (root, `/x`, `/x`), while `x`, `//`
  and `/x//` fail; the empty string and an absent key mean the root context
- **AND** the exception lines before the last are those HAPI's record holds
- **AND** oracle: config-roundtrip, cases `server.start.005-a` (`/`,
  starts), `-b` (`x`, fails), `-c` (`/x/`, starts at `/x`), `-d` (`/x`,
  starts), `-e` (`//`, fails), `-f` (`/x//`, fails), `-g` (` /x `, starts),
  recordable; the starting cases issue `GET <context>/fhir/metadata`
  (server.oracle.005)

#### Scenario: [server.start.006] every server.* key is bound and type-checked

- **WHEN** any property of `ServerProperties` and its nested classes
  (`servlet`, `servlet.session`, `servlet.encoding`, `servlet.jsp`, `error`,
  `compression`, `http2`, `ssl`, `tomcat` and its `accesslog`, `threads`,
  `resource`, `mbeanregistry`, `remoteip`, `jetty`, `netty`, `undertow`,
  `reactive`) is set to a value that does not convert to its type
  (`server.tomcat.threads.max: abc`, `server.error.include-message: sometimes`,
  `server.max-http-request-header-size: 8XB`)
- **THEN** Frevo fails to start in the failure-analysis form with
  `Failed to bind properties under '<canonical name>' to <Java type>:` and,
  for an enum type, the action listing the valid constants sorted by name
  (config.error.002), for example `server.shutdown: bogus` lists `GRACEFUL`
  and `IMMEDIATE`
- **AND** the preceding config-related lines are those HAPI's record holds
  for a `ServerProperties` binding failure
- **AND** a key under `server.` that `ServerProperties` does not define is
  ignored, as config.unknown.001 ignores an unknown `hapi.fhir` key
- **AND** oracle: config-roundtrip, cases `server.start.006-a` to `-e` (the
  four values above and an unknown key), recordable; the descriptor table is
  derived from `ServerProperties.java` at `7d7b3ac1`

#### Scenario: [server.start.007] spring.main.* is bound to SpringApplication's properties

- **WHEN** `spring.main.banner-mode`, `web-application-type`,
  `allow-bean-definition-overriding`, `allow-circular-references`,
  `lazy-initialization`, `log-startup-info`, `register-shutdown-hook`,
  `keep-alive` or `sources` is set to a value that does not convert to its
  type (`Banner.Mode`, `WebApplicationType`, `boolean`, `Set<String>`)
- **THEN** Frevo fails to start before the application context, in the
  failure-analysis form HAPI's record holds; whether the lines carry a
  process id and any `WARN` or `INFO` line is not derived but taken from
  the record (the binding runs after `environmentPrepared`, which
  initialises logging, `SpringApplication.java:544-551`), for
  example `spring.main.banner-mode: bogus` with
  `Failed to bind properties under 'spring.main.banner-mode' to org.springframework.boot.Banner$Mode:`
  and the valid values `CONSOLE`, `LOG`, `OFF`
- **AND** the packaged `banner-mode: off`, which YAML 1.1 reads as the
  boolean `false`, binds `OFF` (config.coerce.* lenient enum conversion)
- **AND** a key under `spring.main.` that `ApplicationProperties` does not
  define is ignored, except `spring.main.cloud-platform`, which selects the
  active cloud platform (server.address.007) and which Actuator also reads
  (group F-23, owned by `add-observability`)
- **AND** oracle: config-roundtrip, cases `server.start.007-a`
  (`banner-mode: bogus`), `-b` (`web-application-type: bogus`), `-c`
  (`allow-circular-references: maybe`), `-d` (`lazy-initialization: 2`),
  recordable (owner item 5 of 2026-12-16)

#### Scenario: [server.start.008] spring.main.web-application-type decides the application context

- **WHEN** `spring.main.web-application-type: none` with the packaged
  configuration (a version gate on, `fhir-r4`)
- **THEN** Frevo fails to start, binding no socket, with the lines HAPI's
  record holds: HAPI builds a plain `AnnotationConfigApplicationContext`,
  in which the starter's unconditional `@Configuration`
  `VersionedUrlFallbackConfig` finds no `ValidationSupportChain` bean; the
  config-related lines are, in order, the `WARN` line of
  `s.c.a.AnnotationConfigApplicationContext`
  `Exception encountered during context initialization - cancelling refresh attempt: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'versionedUrlFallbackConfig' defined in URL [jar:file:/app/main.war!/WEB-INF/classes!/ca/uhn/fhir/jpa/starter/validation/VersionedUrlFallbackConfig.class]: Unsatisfied dependency expressed through constructor parameter 1: No qualifying bean of type 'org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain' available: expected at least 1 bean which qualifies as autowire candidate. Dependency annotations: {}`,
  the `INFO` line of config.error.013, the `ERROR` line of
  `o.s.b.d.LoggingFailureAnalysisReporter` and the failure analysis whose
  description is
  `Parameter 1 of constructor in ca.uhn.fhir.jpa.starter.validation.VersionedUrlFallbackConfig required a bean of type 'org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain' that could not be found.`,
  two blank lines, `Action:`, a blank line and
  `Consider defining a bean of type 'org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain' in your configuration.`
- **AND** there is no "runs with no listener" outcome for `none`: HAPI
  8.12.0 cannot start without a web server; the failure with other
  configurations is server.start.025's
- **WHEN** it is `reactive`
- **THEN** Frevo fails to start with the output HAPI's record holds: the
  `WARN` line whose logger field is `onfigReactiveWebServerApplicationContext`
  (the 40-character field of config.error.008), ending
  `org.springframework.context.ApplicationContextException: Unable to start reactive web server`,
  the `INFO` line, the `ERROR` line of
  `o.s.b.d.LoggingFailureAnalysisReporter` and the failure analysis whose
  description is
  `Web application could not be started as there was no org.springframework.boot.web.reactive.server.ReactiveWebServerFactory bean defined in the context.`
  and whose action is the two lines
  `Check your application's dependencies for a supported reactive web server.`
  and `Check the configured web application type.`
- **AND** `servlet` behaves as the absent key: Frevo starts and answers
  `GET /fhir/metadata` as with the packaged configuration
- **AND** oracle: config-roundtrip, cases `server.start.008-a` (`none`,
  recorded failure), `-b` (`reactive`, recorded failure), `-c` (`servlet`,
  recorded start and `200` answer), `-d` (`reactive` with
  `custom_interceptor_classes: a.B`, recorded with the reactive failure,
  its lines identical to `-b`'s) and `-e` (`reactive` with
  `server.port: not-a-number`, recorded with F-17 in its reactive form,
  server.start.020); `-c` is the one case the probe runner
  cannot run (it exits 1 with no servlet container) while the
  `Application` starts, so the record lists it in `runner_disagreements`
  with `application_started: true` and Frevo is graded on its
  `application` member (config.oracle.001 as modified by the `config`
  delta of this change); and `-f` (`reactive` with
  `hapi.fhir.default_page_size: abc`, server.start.020)

#### Scenario: [server.start.009] spring.main.allow-circular-references decides the bean-cycle failure

- **WHEN** `spring.main.allow-circular-references` is bound `true`
- **THEN** server.start.015's failure does not occur
- **WHEN** it is `false` or absent from every source
- **THEN** server.start.015 applies
- **AND** oracle: config-roundtrip, the F-20 cases (absent) and case
  `server.start.009-a` (`false` with the packaged file), recordable

#### Scenario: [server.start.010] spring.main settings with no Frevo counterpart have no effect

- **WHEN** `spring.main.banner-mode` is `console` or `log`, or
  `lazy-initialization`, `log-startup-info`, `keep-alive`,
  `register-shutdown-hook` or `allow-bean-definition-overriding` is set to a
  value that converts
- **THEN** Frevo starts exactly as without the key: it prints no banner, logs
  no start-up information line, and its request handling, shutdown and
  failure behaviour are unchanged (`DEV-0043`, approved)
- **AND** `spring.main.sources` is not among these (server.start.024)
- **AND** oracle: config-roundtrip, cases `server.start.010-a`
  (`banner-mode: console`) and `-b` (`lazy-initialization: true`) recorded
  on the HAPI side to keep `DEV-0043` visible

#### Scenario: [server.start.011] transport settings Frevo does not implement refuse to start

- **WHEN** one of these is in effect: SSL (`server.ssl.enabled` not bound
  `false`, its Spring Boot default being `true`, `Ssl.java:33`, and
  `server.ssl.key-store` or `server.ssl.certificate` holding a value),
  `server.http2.enabled: true`, `server.compression.enabled: true`,
  `server.forward-headers-strategy: framework`, or
  `server.max-http-request-header-size` other than its default `8KB`,
  compared by byte count (`8192B` is the default) (`forward-headers-strategy`
  `native` and `none` are honoured, server.address.007)
- **THEN** Frevo fails to start in the failure-analysis form with
  `Description:` `The configuration property '<canonical name>' is set to '<value>', which this build of Frevo does not implement.`
  and `Action:` `Remove the property, or use a build of Frevo that implements it.`
  (`DEV-0044`, approved)
- **AND** for SSL the property named is `server.ssl.enabled` when it is
  bound, else `server.ssl.key-store`, else `server.ssl.certificate`;
  `<value>` is the configured text after placeholder resolution and before
  conversion (`framework` as written, not `FRAMEWORK`); when several apply,
  the first in the order of the WHEN clause is reported
- **AND** HAPI applies SSL whenever a `server.ssl.*` key binds and
  `enabled` is not `false` (`Ssl.isEnabled`,
  `TomcatServletWebServerFactory.java:359`), so another `server.ssl.*` key
  without key material (`server.ssl.protocol: TLS` alone) makes HAPI try
  SSL and fail to start: `server.ssl.protocol: TLS` alone fails with the
  `WARN` `Unable to start web server` and the last cause
  `java.lang.IllegalStateException: SSL is enabled but no trust material is configured for the default host`
  in the run-failed form (record `server.start.011-c`); Frevo currently
  starts and ignores the key, and must fail with HAPI's lines (tasks.md
  task 31)
- **AND** each remaining `server.*` property except those of
  server.start.002-.005 and server.listen.006, .007, .009, .013 and .014
  binds; those that
  would change an answer this change specifies are server.start.023's, and
  the rest have no effect
- **AND** oracle: unit tests of `frevo`; config-roundtrip cases
  `server.start.011-a` (`server.ssl.enabled: true` with a key store) and
  `-b` (`server.compression.enabled: true`) recorded on the HAPI side;
  and `-c` (`server.ssl.protocol: TLS` alone), recorded

#### Scenario: [server.start.012] a custom interceptor class fails to start (F-1)

- **WHEN** `hapi.fhir.custom_interceptor_classes` holds one or more entries
  (config.collection.006: `a.B`)
- **THEN** Frevo fails to start; the config-related lines are the `WARN`
  line ending `org.springframework.context.ApplicationContextException: Unable to start web server`,
  the `INFO` line, the `ERROR` line `o.s.boot.SpringApplication : Application run failed`,
  a blank line and the chain
  `org.springframework.context.ApplicationContextException: Unable to start web server`,
  `Caused by: org.springframework.boot.web.server.WebServerException: Unable to start embedded Tomcat`,
  `Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'hapiServletRegistration' defined in ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method 'hapiServletRegistration' parameter 0: Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Failed to instantiate [ca.uhn.fhir.rest.server.RestfulServer]: Factory method 'restfulServer' threw exception with message: Interceptor class was not found on classpath: a.B`,
  `Caused by: org.springframework.beans.factory.BeanCreationException: Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Failed to instantiate [ca.uhn.fhir.rest.server.RestfulServer]: Factory method 'restfulServer' threw exception with message: Interceptor class was not found on classpath: a.B`,
  `Caused by: org.springframework.beans.BeanInstantiationException: Failed to instantiate [ca.uhn.fhir.rest.server.RestfulServer]: Factory method 'restfulServer' threw exception with message: Interceptor class was not found on classpath: a.B`,
  `Caused by: ca.uhn.fhir.context.ConfigurationException: Interceptor class was not found on classpath: a.B`,
  `Caused by: java.lang.ClassNotFoundException: a.B`
- **AND** the class named is the first entry; Frevo has no class path, so
  every entry fails, including the name of a class HAPI's image contains
  (`DEV-0042`, approved); an empty entry is the class name `` (the message
  ends `classpath: `)
- **AND** oracle: config-roundtrip, case `config.collection.006` (recorded,
  group F-1), and cases `server.start.012-a` (two entries) and `-b` (the
  HAPI class `ca.uhn.fhir.rest.server.interceptor.ResponseSizeCapturingInterceptor`,
  which HAPI starts with; `DEV-0042`), recordable

#### Scenario: [server.start.013] a custom provider class fails to start

- **WHEN** `hapi.fhir.custom_provider_classes` holds one or more entries and
  `custom_interceptor_classes` holds none
- **THEN** Frevo fails to start with server.start.012's lines with
  `Interceptor class` replaced by `Provider class` in every message
  (`registerCustomProviders`, `StarterJpaConfig.java`), naming the first
  entry
- **AND** oracle: config-roundtrip, case `server.start.013-a`
  (`custom_provider_classes: a.B`), recordable

#### Scenario: [server.start.014] interceptor classes are checked before provider classes

- **WHEN** both lists hold entries
- **THEN** the failure is server.start.012's, naming the first interceptor
  class
- **AND** oracle: config-roundtrip, case `server.start.014-a`, recordable

#### Scenario: [server.start.015] without allow-circular-references the bean cycle fails to start (F-20)

- **WHEN** a version gate is on and `spring.main.allow-circular-references`
  is not bound `true` (server.start.009), as when the packaged
  `application.yaml` is replaced by a file that does not set it
  (config.object.005)
- **THEN** Frevo fails to start with the `WARN` line ending
  `Unable to start web server`, the `INFO` line, the `ERROR` line of
  `o.s.b.d.LoggingFailureAnalysisReporter` and the failure analysis whose
  description is
  `The dependencies of some of the beans in the application context form a cycle:`,
  a blank line, then verbatim
  `   hapiServletRegistration defined in ca.uhn.fhir.jpa.starter.Application`,
  `      ↓`,
  `   restfulServer defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]`,
  `      ↓`,
  `   mySystemDao<V> (field protected ca.uhn.fhir.rest.server.util.ISearchParamRegistry ca.uhn.fhir.jpa.dao.BaseStorageDao.mySearchParamRegistry)`,
  `┌─────┐`,
  `|  searchParamRegistry (field private ca.uhn.fhir.jpa.cache.IResourceChangeListenerRegistry ca.uhn.fhir.jpa.searchparam.registry.SearchParamRegistryImpl.myResourceChangeListenerRegistry)`,
  `↑     ↓`,
  `|  resourceChangeListenerRegistry defined in class path resource [ca/uhn/fhir/jpa/searchparam/config/SearchParamConfig.class]`,
  `↑     ↓`,
  `|  inMemoryResourceMatcher (field ca.uhn.fhir.rest.server.util.ISearchParamRegistry ca.uhn.fhir.jpa.searchparam.matcher.InMemoryResourceMatcher.mySearchParamRegistry)`,
  `└─────┘`, two blank lines, `Action:`, a blank line and
  `Relying upon circular references is discouraged and they are prohibited by default. Update your application to remove the dependency cycle between beans. As a last resort, it may be possible to break the cycle automatically by setting spring.main.allow-circular-references to true.`
- **AND** `<V>` is `R4` for gate `fhir-r4` and, for the other version
  gates, `Dstu2`, `Dstu3`, `R4B` or `R5` as the record holds; Frevo has no
  bean cycle, and reproduces this failure as HAPI's behaviour (`DEBT-0037`,
  proposed)
- **AND** this failure precedes server.start.017's: a non-R4 version without
  the setting fails here
- **AND** exactly one version gate is on when any is: every version
  condition compares the single property `hapi.fhir.fhir_version` with
  its own version (`OnR4Condition.java`, and its siblings), so `<V>` is
  always that version's
- **AND** oracle: config-roundtrip, every F-20 case of the record
  (`config.object.005` among them; recorded with `<V>` = `R4`) and cases
  `server.start.015-a` to `-d` (`DSTU2`, `DSTU3`, `R4B`, `R5`), recordable

#### Scenario: [server.start.016] no version gate fails to start (F-18)

- **WHEN** every `fhir-*` gate is off (config.gate.004: a version string the
  gates do not know)
- **THEN** Frevo fails to start with the `WARN` line ending
  `Unable to start web server`, the `INFO` line, the `ERROR` line of
  `o.s.b.d.LoggingFailureAnalysisReporter` and the failure analysis whose
  description is
  `Parameter 0 of method restfulServer in ca.uhn.fhir.jpa.starter.common.StarterJpaConfig required a bean of type 'ca.uhn.fhir.context.FhirContext' that could not be found.`,
  two blank lines, `Action:`, a blank line and
  `Consider defining a bean of type 'ca.uhn.fhir.context.FhirContext' in your configuration.`
- **AND** this failure precedes server.start.015's
- **AND** oracle: config-roundtrip, the F-18 cases (`config.gate.004`, `-b`,
  `config.coerce.016-b`, `.017-b`, `-d`, `.026`), recorded

#### Scenario: [server.start.017] a version HAPI serves and this build does not refuses to start

- **WHEN** exactly one of the gates `fhir-dstu2`, `fhir-dstu3`, `fhir-r4b`,
  `fhir-r5` is on (including the empty `fhir_version` that turns on
  `fhir-dstu2`, config.gate.003) and no earlier failure applies
- **THEN** HAPI starts and serves that version; Frevo fails to start in the
  failure-analysis form, with no `WARN` or `INFO` line, with `Description:`
  `The FHIR version selected by hapi.fhir.fhir_version is <V>; this build of Frevo serves R4 only.`
  and `Action:` `Set hapi.fhir.fhir_version to R4, or use a build of Frevo that serves <V>.`,
  `<V>` the gate's version name (`DSTU2`, `DSTU3`, `R4B`, `R5`)
  (`DEV-0041`, approved)
- **AND** oracle: unit tests of `frevo`; config-roundtrip cases
  `server.start.017-a` to `-d` recorded on the HAPI side (`started`)

#### Scenario: [server.start.018] an empty logger name fails to start (F-3)

- **WHEN** `hapi.fhir.logger.name` binds the empty string or only whitespace
  (config.yaml.008: `logger.name: NULL`)
- **THEN** Frevo fails to start with the `WARN` line ending
  `Unable to start web server`, the `INFO` line, the run-failed `ERROR` line
  and the chain
  `org.springframework.context.ApplicationContextException: Unable to start web server`,
  `Caused by: org.springframework.boot.web.server.WebServerException: Unable to start embedded Tomcat`,
  `Caused by: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'hapiServletRegistration' defined in ca.uhn.fhir.jpa.starter.Application: Unsatisfied dependency expressed through method 'hapiServletRegistration' parameter 0: Error creating bean with name 'restfulServer' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'restfulServer' parameter 12: Error creating bean with name 'loggingInterceptor' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Failed to instantiate [ca.uhn.fhir.rest.server.interceptor.LoggingInterceptor]: Factory method 'loggingInterceptor' threw exception with message: Logger name can not be null/empty`,
  the same message's `UnsatisfiedDependencyException` for `restfulServer`,
  `BeanCreationException` for `loggingInterceptor` and
  `BeanInstantiationException` lines as the record holds them, and
  `Caused by: java.lang.IllegalArgumentException: Logger name can not be null/empty`
- **AND** this failure precedes server.start.012's and follows
  server.start.015's and .016's
- **AND** oracle: config-roundtrip, case `config.yaml.008` (recorded, group
  F-3), and case `server.start.018-a` (`logger.name: "  "`), recordable

#### Scenario: [server.start.019] a blank logger format fails to start

- **WHEN** `hapi.fhir.logger.format` or `hapi.fhir.logger.error_format`
  binds a blank string and `logger.name` is not blank
- **THEN** Frevo fails to start with server.start.018's lines with
  `Logger name can not be null/empty` replaced by
  `Message format can not be null/empty`
- **AND** `format` is checked before `error_format`, both after `name`
  (`StarterJpaConfig.loggingInterceptor`)
- **AND** oracle: config-roundtrip, cases `server.start.019-a` (`format: ""`)
  and `-b` (`error_format: ""`), recordable

#### Scenario: [server.start.020] the order of the owned start-up failures

- **WHEN** a configuration has several of the failures of this requirement
- **THEN** the one reported is the first in this order: the configuration
  layer's environment-stage failures (server.start.001), `spring.main.*`
  binding (server.start.007, environment preparation), `spring.main.sources`
  (server.start.024, context preparation), then the four phases of the
  context refresh below:
  (1) **component scan** of `Application`: binding `AppProperties` (any
  `hapi.fhir.*` key of it), a missing `fhir_version`,
  `ElasticsearchProperties`, and the strict reads of `app_content_path`,
  `custom_content_path`, `spring.ai.mcp.server.enabled`, `fhir_version`,
  `cr.enabled` and `cdshooks.enabled`, each `WARN` line ending
  `BeanDefinitionStoreException: Failed to read candidate component class: URL […/<class>]`
  (config.error.008's table, `openspec/specs/config/spec.md:2768-2778`;
  130 record cases hold such a line in some member, 92 of them naming
  `common/PartitionModeConfigurer.class`, as `config.dump.006`); the
  mechanism is `@Conditional(OnPartitionModeEnabled.class)` on that
  `@Component` (`PartitionModeConfigurer.java:18-19`), which binds all of
  `hapi.fhir` while the class path is scanned
  (`OnPartitionModeEnabled.java:12`, `EnvironmentHelper.java:16-17`);
  then, after every scanned class is read, the strict read of
  `hapi.fhir.custom-bean-packages`, made when the scanned
  `FhirServerConfig<V>` (`FhirServerConfigR4.java:12-21`) imports
  `StarterJpaConfig`, whose
  `@ComponentScan(basePackages = {"${hapi.fhir.custom-bean-packages:}"})`
  (`StarterJpaConfig.java:109`) is parsed inside `Application`'s component
  scan: with a version gate on, `BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfig<V>]: Could not resolve placeholder 'nope' in value "${nope}"`
  (cases `config.read.007-e`, `-e-dstu2`, `-e-dstu3`, `-e-r4b`, `-e-r5`,
  `config.gate.026-c`); with no version gate on,
  `BeanDefinitionStoreException: Failed to parse configuration class [ca.uhn.fhir.jpa.starter.Application]`
  caused by the `PlaceholderResolutionException` (cases
  `config.gate.026-d`, `config.read.010`, `-b`; config.gate.026);
  (2) **import candidates**, the deferred auto-configuration imports and
  their conditions, processed after `Application`'s whole parse
  (`Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]`):
  an unconvertible `server.port` (server.start.002, F-17, oracle finding
  O-6) and the strict read of `spring.main.cloud-platform` (case
  `server.address.007-p`), in an order between them not recorded;
  (3) **`onRefresh`**: the reactive failure (server.start.008), else the web
  server's creation, where the other `server.*` binding failures
  (server.start.004, .006) and the strict read of `scheduling_disabled`
  fail inside `ApplicationContextException: Unable to start web server`;
  (4) **singleton creation**: the `CrProperties`, `CareGapsProperties`,
  `CqlCompilerProperties`, `CdsHooksProperties`, `CqlProperties`,
  `CqlData` and `CqlTerminologyProperties` beans, whose `WARN` line ends
  `ConfigurationPropertiesBindException: Error creating bean with name '<bean>'`
  without the web-server wrapper (23 record cases, as
  `config.error.008-cr`, `config.unknown.005`); then the context path (server.start.005), no version gate
  (server.start.016), the bean cycle
  (server.start.015), the logger (server.start.018, then .019), interceptor
  classes (server.start.012), provider classes (server.start.013), an
  unsupported version (server.start.017), unimplemented transport settings
  (server.start.011), `spring.lifecycle.*` binding (server.listen.009), then
  the connector's start: a port above `65535` (server.start.003) or the
  port in use (server.listen.005)
- **AND** three orders inside this list are UNVERIFIED, no record holding
  the pair, and are kept as written until one does (debt candidates
  `DEBT-0040`, proposed, register-entries.md section 5, item 10): the
  singleton-creation failures of phase 4 before the `restfulServer`
  wiring failures (server.start.016 to .013), although the records wrap
  the wiring failures in `Unable to start web server`, raised in
  `onRefresh`, which would put them first; server.start.011-c's SSL
  failure, which HAPI raises while it creates the web server, at the
  place of Frevo's transport refusals (server.start.011) rather than
  before the `restfulServer` wiring; and the strict read of
  `scheduling_disabled` (phase 3), which `frevo-config` checks after the
  phase 4 beans
- **AND** each failure's phase is recorded (its `WARN` exception), and
  the order across phases is recorded by these pairs: `-j`
  (`spring.main.banner-mode: bogus` with `hapi.fhir.default_page_size:
  abc`: the `spring.main` failure,
  `Failed to bind properties under 'spring.main.banner-mode' to org.springframework.boot.Banner$Mode`),
  `-n` (`server.port: not-a-number` with `hapi.fhir.default_page_size:
  abc`: the `AppProperties` failure, `WARN` naming
  `common/PartitionModeConfigurer.class`, then
  `Failed to bind properties under 'hapi.fhir.default-page-size' to java.lang.Integer`),
  `-o` (`server.address: not a host` with `hapi.fhir.cr.enabled: maybe`:
  server.start.004, `WARN` `Unable to start web server`, then
  `Failed to bind properties under 'server.address' to java.net.InetAddress`),
  `-p` (`custom-bean-packages: ${nope}` with `server.port:
  not-a-number`: the `custom-bean-packages` failure, `WARN`
  `Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.common.FhirServerConfigR4]: Could not resolve placeholder 'nope' in value "${nope}"`),
  and `server.start.008-f`, `server.start.025-g`, `-h` (below); the
  mechanism (component scanning while `Application` is parsed, the
  deferred imports after it, `onRefresh` after bean-factory
  post-processing, singletons after `onRefresh`) is consistent with them
- **AND** Frevo currently reports every `Refresh`-stage failure of the
  configuration layer before all of these, even before `spring.main.*`
  (server.start.001); tasks.md task 31 brings it to this order
- **AND** `spring.lifecycle.*` binds after the wiring: HAPI binds
  `LifecycleProperties` when it creates the lifecycle processor, after
  `restfulServer`, so `timeout-per-shutdown-phase: abc` with
  `custom_interceptor_classes: a.B` reports server.start.012's failure
  (`WARN` `Unable to start web server`, last causes
  `ConfigurationException: Interceptor class was not found on classpath: a.B`
  and `ClassNotFoundException: a.B`; record `server.start.020-k`); Frevo
  places it after its own refusals and before the connector
- **AND** the strict read of `spring.main.cloud-platform` (server.address.007,
  case `server.address.007-p`: an unresolvable `${nope}`) fails while
  configuration-class conditions are evaluated, the phase in which F-17 is
  raised: the record's chain is
  `BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error processing condition on org.springframework.boot.actuate.autoconfigure.health.HealthEndpointAutoConfiguration`,
  then `IllegalStateException` with the same condition, then
  `IllegalArgumentException: Unable to instantiate factory class [org.springframework.boot.actuate.autoconfigure.cloudfoundry.CloudFoundryEndpointExposureOutcomeContributor] for factory type [org.springframework.boot.actuate.autoconfigure.endpoint.condition.EndpointExposureOutcomeContributor]`,
  `InvocationTargetException` and
  `PlaceholderResolutionException: Could not resolve placeholder 'nope' in value "${nope}"`,
  in the run-failed form; the valve's own check, which reads the same
  environment later, is never reached. It comes after F-17 and before the
  reactive failure: `${nope}` with `server.port: not-a-number` reports
  F-17 (server.start.002's failure analysis, its `WARN` naming the
  springdoc condition
  `MultipleOpenApiSupportConfiguration$SpringDocWebMvcActuatorDifferentConfiguration`;
  record `server.start.020-l`), and `${nope}` with
  `web-application-type: reactive` reports the `cloud-platform` chain
  above, the `HealthEndpointAutoConfiguration` condition failing on the
  placeholder, with the logger field
  `onfigReactiveWebServerApplicationContext` (record `-m`)
- **AND** the port range is not checked when `server.port` binds: HAPI binds
  `70000` as an `Integer` and fails only when the `webServerStartStop`
  bean starts the connector in `finishRefresh`, after every bean is created,
  so every wiring failure (server.start.016, .015, .018, .019, .012, .013),
  Frevo's .017 and .011 refusals and the context path (.005) are reported
  in preference to it (case `server.start.003-g`: `70000` with
  `custom_interceptor_classes: a.B` reports server.start.012's failure)
- **AND** with `spring.main.web-application-type: reactive` the reactive
  failure of server.start.008 is raised in
  `ReactiveWebServerApplicationContext.onRefresh`
  (`ReactiveWebServerApplicationContext.java:84-90`), before any singleton
  bean is created: it follows the configuration layer's environment
  stage, `spring.main.*` binding, `spring.main.sources`, the component-scan
  failures of phase 1 (record `server.start.008-f`, `reactive` with
  `hapi.fhir.default_page_size: abc`: the `AppProperties` failure) and an unconvertible `server.port` (below), and precedes the
  singleton-creation failures of phase 4, every wiring failure (server.start.016, .015, .018,
  .019, .012, .013; case `server.start.008-d`: with F-1 the reactive
  failure is reported), Frevo's .017 and .011 refusals, the other `server.*`
  binding failures (server.start.004, .006, bound only when a bean is
  created) and the servlet-container checks (context path .005, port range
  .003, port in use .listen.005)
- **AND** with `reactive`, an unconvertible `server.port` reports F-17
  before the reactive failure (case `server.start.008-e`), with
  server.start.002's failure analysis unchanged (description,
  `Failed to convert to type java.lang.Integer`, the "Additionally" lines
  and the action) and a different `WARN` line: its logger field is
  `onfigReactiveWebServerApplicationContext` and the condition it names is
  Spring Boot Actuator's, not springdoc's:
  `<ts>  WARN <pid> --- [hapi-fhir-jpaserver-starter] [           main] onfigReactiveWebServerApplicationContext : Exception encountered during context initialization - cancelling refresh attempt: org.springframework.beans.factory.BeanDefinitionStoreException: Failed to process import candidates for configuration class [ca.uhn.fhir.jpa.starter.Application]: Error processing condition on org.springframework.boot.actuate.autoconfigure.web.server.ManagementContextAutoConfiguration$DifferentManagementContextConfiguration`,
  followed by the `INFO` line of config.error.013
- **AND** with `spring.main.web-application-type: none` the failure after
  `spring.main.sources` is a component-scan failure of phase 1 when there
  is one, the strict read of `custom-bean-packages` included (a plain
  `AnnotationConfigApplicationContext` scans `Application` too; records
  `server.start.025-g`, `none` with `hapi.fhir.default_page_size: abc`:
  the `AppProperties` failure, and `-h`, `none` with
  `hapi.fhir.custom-bean-packages: ${nope}`: the `custom-bean-packages`
  failure in its `FhirServerConfigR4` form), else
  server.start.008's or .025's
  bean-creation failure: no `server.*` binding failure (case
  `server.start.025-f`: an unconvertible `server.port` gives
  server.start.008's lines), no context-path, wiring, unsupported-version,
  transport, port-range or port-in-use failure is reported
  (server.start.025)
- **AND** where HAPI's record of a pair disagrees with this order the record
  wins and this scenario is corrected
- **AND** oracle: config-roundtrip, cases `server.start.020-a` (F-17 with
  F-20), `-b` (F-18 with F-3), `-c` (F-20 with F-3), `-d` (F-3 with F-1),
  `-e` (`spring.main.banner-mode: bogus` with F-17), `-f`
  (`spring.main.sources: a.B` with `server.port: abc`), `-g`
  (`spring.main.sources: a.B` with `server.servlet.context-path: x`), `-h`
  (`custom_provider_classes: a.B` with `fhir_version: R5`, server.start.013
  reported), `-i` (`server.servlet.context-path: x` with
  `fhir_version: r-4`, server.start.005 reported), recorded; and cases
  `server.start.003-g`, `.008-d`, `.008-e` and `.025-f` above, and `-j`,
  `-k`, `-l`, `-m`, `-n`, `-o`, `-p`, `server.start.008-f`, `.025-g`,
  `.025-h` (above), recorded

#### Scenario: [server.start.021] nothing listens before every check has passed

- **WHEN** Frevo fails to start for any reason of this requirement
- **THEN** no socket was bound at any point and no database connection was
  opened (config.error.001)
- **WHEN** every check passes
- **THEN** the listener is bound and `GET /fhir/metadata` is answered; no
  PostgreSQL connection is required by this change
- **AND** oracle: unit tests of `frevo`

#### Scenario: [server.start.022] the application name of the failure lines

- **WHEN** any failure of this requirement is reported
- **THEN** the application-name and group fields of each line follow
  config.error.011: `[hapi-fhir-jpaserver-starter] ` with the packaged file,
  no field when the packaged file is replaced and nothing sets
  `spring.application.name` (as `config.object.005`'s record shows)
- **AND** oracle: config-roundtrip, the recorded F-cases above

#### Scenario: [server.start.023] server.* keys that would change an answer bind and do nothing

- **WHEN** `server.error.include-message`, `include-path`,
  `include-exception`, `include-stacktrace`, `include-binding-errors`,
  `whitelabel.enabled` or `path`; `server.servlet.encoding.charset`,
  `enabled`, `force`, `force-request` or `force-response`;
  `server.tomcat.uri-encoding`; `server.tomcat.max-http-form-post-size`; or
  `server.tomcat.max-parameter-count` is set to a value that converts
- **THEN** in HAPI the 404 document (server.listen.003), the response
  charset and bytes (server.negotiate.009), the container's parameter
  decoding (server.params.005) or its form-parameter limits change
  accordingly; Frevo binds and type-checks the key and answers as with its
  default (`DEV-0047`, approved)
- **AND** oracle: config-roundtrip plus requests, cases
  `server.start.023-a` (`server.error.include-message: always` with
  `GET /nope`), `-b` (`server.servlet.encoding.charset: ISO-8859-1`,
  `force: true`), `-c` (`server.tomcat.uri-encoding: ISO-8859-1`),
  recorded against `DEV-0047`

#### Scenario: [server.start.024] spring.main.sources fails to start

- **WHEN** `spring.main.sources` holds one or more entries
- **THEN** HAPI tries each as a class, a resource and a package and, for a
  name that is none of these (`a.B`), fails to start in the run-failed form
  whose last exception line is
  `java.lang.IllegalArgumentException: Invalid source 'a.B'` (or the chain
  HAPI's record holds); Frevo has no class path and fails this way for
  every entry, naming the first, including a class or package HAPI's image
  contains, where HAPI starts (`DEV-0042`, approved)
- **AND** oracle: config-roundtrip, cases `server.start.024-a` (`a.B`),
  `-b` (`ca.uhn.fhir.jpa.starter.Application`, which HAPI starts with;
  `DEV-0042`), recordable

#### Scenario: [server.start.025] the start-up failures with web-application-type none

- **WHEN** `spring.main.web-application-type: none` and the configuration
  layer (server.start.001), `spring.main.*` binding (server.start.007) and
  `spring.main.sources` (server.start.024) pass
- **THEN** Frevo fails to start, binding no socket, with one of two
  failures, as HAPI's record holds:
  - with a version gate on, server.start.008's `VersionedUrlFallbackConfig`
    failure, whatever else the configuration holds: with F-1
    (`custom_interceptor_classes: a.B`), F-3 (`logger.name: ""`) or F-20
    (the packaged file replaced, `fhir_version: R4`) HAPI reports this
    failure and not the owned one, which is never reached; with the
    packaged file replaced the lines carry no application-name field
    (server.start.022);
  - with no version gate (F-18, `fhir_version: r-4`), the `WARN` line of
    `s.c.a.AnnotationConfigApplicationContext`
    `Exception encountered during context initialization - cancelling refresh attempt: org.springframework.beans.factory.UnsatisfiedDependencyException: Error creating bean with name 'entityManagerFactory' defined in class path resource [ca/uhn/fhir/jpa/starter/common/StarterJpaConfig.class]: Unsatisfied dependency expressed through method 'entityManagerFactory' parameter 4: No qualifying bean of type 'ca.uhn.fhir.context.FhirContext' available: expected at least 1 bean which qualifies as autowire candidate. Dependency annotations: {}`,
    the `INFO` line, the `ERROR` line of
    `o.s.b.d.LoggingFailureAnalysisReporter` and the failure analysis whose
    description is
    `Parameter 4 of method entityManagerFactory in ca.uhn.fhir.jpa.starter.common.StarterJpaConfig required a bean of type 'ca.uhn.fhir.context.FhirContext' that could not be found.`,
    two blank lines, `Action:`, a blank line and
    `Consider defining a bean of type 'ca.uhn.fhir.context.FhirContext' in your configuration.`
- **AND** so with `none`, server.start.012, .013, .015, .016, .018 and .019
  are never reported, and neither is Frevo's own refusal of a non-R4
  version (server.start.017, `DEV-0041`, which applies only where HAPI
  starts): a version gate other than `fhir-r4` with `none` gives the
  `VersionedUrlFallbackConfig` failure too (case `server.start.025-e`,
  `none` with `fhir_version: R5`, lines identical to
  `server.start.008-a`'s)
- **AND** with `none` no `server.*` failure is reported: a `server.*` value
  that does not convert gives the failure above for the configuration's
  gates (case `server.start.025-f`: `server.port: not-a-number` with the
  packaged file gives server.start.008's lines exactly, not F-17), and the
  context path (server.start.005), Frevo's transport refusal
  (server.start.011), the port range (server.start.003) and the port in
  use (server.listen.005) are never reached
- **AND** oracle: config-roundtrip, cases `server.start.025-a` (F-1),
  `-b` (F-3), `-c` (F-18), `-d` (F-20), recorded with the failures above
  and graded on the `application` member's config-related lines as
  config.oracle.003 compares them; `-e` (`none` with `fhir_version: R5`)
  and `-f` (`none` with `server.port: not-a-number`), recorded, each with
  server.start.008-a's lines; `-g` (`none` with
  `hapi.fhir.default_page_size: abc`) and `-h` (`none` with
  `hapi.fhir.custom-bean-packages: ${nope}`), server.start.020, recorded

#### Scenario: [server.start.026] values the starter's wiring does not accept

- **WHEN** the configuration layer accepts one of these values, which the
  starter's source suggested its bean methods would reject:
  - `hapi.fhir.server_address` non-empty but blank (`"  "`), passed to
    `new HardcodedServerAddressStrategy(serverAddress)`, which calls
    `Validate.notBlank(theValue, "theValue must not be null or empty")`
    (`StarterJpaConfig.java:445-447`, `HardcodedServerAddressStrategy.java:37-39`);
  - `hapi.fhir.use_apache_address_strategy: ~`
    (`StarterJpaConfig.java:448-449`);
  - `hapi.fhir.default_pretty_print: ~` (`StarterJpaConfig.java:408`) or
    `default_encoding: ~` (`StarterJpaConfig.java:413`,
    `RestfulServer.java:627-629`);
  - `hapi.fhir.allow_multiple_delete: ~` (`FhirServerConfigCommon.java:51`);
  - `hapi.fhir.logger: ~` (`StarterJpaConfig.java:261-264`);
  - `hapi.fhir.cors.allowed_methods: [GET, ~]`
    (`CorsConfiguration.java:302-312`);
  - `custom_interceptor_classes: [~]`, or `spring.main.sources: [""]`
- **THEN** the record shows (a YAML `~` is the empty string in Spring
  Boot's YAML property source, so several of the derivations above do not
  hold):
  - blank `server_address` fails to start in `restfulServer`, as
    server.start.012's chain does (`WARN` `Unable to start web server`,
    `Unable to start embedded Tomcat`, `hapiServletRegistration`,
    `restfulServer`), its last causes
    `BeanInstantiationException: … Factory method 'restfulServer' threw exception with message: theValue must not be null or empty`
    and `java.lang.IllegalArgumentException: theValue must not be null or empty`
    (record `server.start.026-a`);
  - `use_apache_address_strategy: ~`, `default_pretty_print: ~`,
    `default_encoding: ~`, `allow_multiple_delete: ~` and
    `cors.allowed_methods: [GET, ~]` start: `GET /fhir/metadata` is `200`
    with the CapabilityStatement and its access line (records `-b`, `-c`,
    `-d`, `-e`, `-g`); no other answer under these values is recorded;
  - `logger: ~` fails in the component scan (server.start.020 phase 1),
    in config.error.002's form: `WARN` naming
    `common/PartitionModeConfigurer.class`, then
    `Failed to bind properties under 'hapi.fhir.logger' to ca.uhn.fhir.jpa.starter.AppProperties$Logger:`,
    `Reason: org.springframework.core.convert.ConverterNotFoundException: No converter found capable of converting from type [java.lang.String] to type [ca.uhn.fhir.jpa.starter.AppProperties$Logger]`
    and `Update your application's configuration` (record `-f`);
  - `custom_interceptor_classes: [~]` fails as server.start.012 does with
    an empty class name: `Interceptor class was not found on classpath: `
    and `java.lang.ClassNotFoundException: ` (record `-h`);
  - `spring.main.sources: [""]` fails in context preparation, as
    server.start.024 does, in the run-failed form with no `WARN` line:
    `org.springframework.beans.factory.xml.XmlBeanDefinitionStoreException: Line 1 in XML document from class path resource [] is invalid`,
    `Caused by: org.xml.sax.SAXParseException; lineNumber: 1; columnNumber: 1; Content is not allowed in prolog.`
    (record `-i`)
- **AND** Frevo follows each record: it fails to start with HAPI's lines
  for `-a`, `-f`, `-h` and `-i`, in the place of server.start.020 that
  each failure's phase gives, and starts for `-b`, `-c`, `-d`, `-e` and
  `-g`, answering `GET /fhir/metadata` as HAPI does. Frevo currently
  starts with every one of them (tasks.md task 31)
- **AND** the siblings not recorded are UNVERIFIED and are taken to
  behave as the recorded value they resemble until recorded:
  `use_apache_address_strategy_https: ~` with the strategy `true` (as
  `-b`; owed case `server.start.026-j`), `logger.log_exceptions: ~` (as
  `-b`, starts; owed case `-k`), `custom_provider_classes: [~]` (as `-h` with
  `Provider class was not found on classpath: `, server.start.013; owed
  case `-l`) and `spring.main.sources: [~]` (as `-i`; owed case `-m`)
- **AND** oracle: config-roundtrip, cases `server.start.026-a`
  (blank `server_address`), `-b` (`use_apache_address_strategy: ~`),
  `-c` (`default_pretty_print: ~`), `-d` (`default_encoding: ~`),
  `-e` (`allow_multiple_delete: ~`), `-f` (`logger: ~`), `-g`
  (`cors.allowed_methods: [GET, ~]`), `-h`
  (`custom_interceptor_classes: [~]`), `-i` (`spring.main.sources: [""]`),
  recorded

### Requirement: The listener and the FHIR base

Frevo SHALL listen as HAPI's embedded server does for the bound `server.*`
values, SHALL serve the FHIR endpoint at `<server.servlet.context-path>/fhir`
and every path beneath it (the starter's servlet mapping `/fhir/*`), and
SHALL answer a path outside it as HAPI's Spring Boot application answers a
path no component serves, except the paths later changes own.

#### Scenario: [server.listen.001] the FHIR base is /fhir under the context path

- **WHEN** Frevo starts with `server.port: 8080` and no context path
- **THEN** `GET http://localhost:8080/fhir/metadata` returns `200` with the
  CapabilityStatement of server.metadata.004
- **AND** with `server.servlet.context-path: /ctx` the same request is
  `GET /ctx/fhir/metadata`, and `GET /fhir/metadata` is answered by
  server.listen.003
- **AND** with `server.servlet.context-path: /fhir` the endpoint is
  `/fhir/fhir`, while the server base it reports is cut at the first
  `/fhir/` (server.address.001)
- **AND** oracle: differential (packaged configuration); config-roundtrip
  plus a request for `/ctx` (case `server.start.005-d`, which also starts
  the HAPI side and issues the request through the harness)

#### Scenario: [server.listen.002] /fhir and /fhir/ are the FHIR root

- **WHEN** `GET /fhir` or `GET /fhir/` is requested with no `Accept` header
  naming `text/html`
- **THEN** the answer is server.route.001's root request error
- **AND** oracle: differential, cases `server.listen.002-a` (`/fhir`) and
  `-b` (`/fhir/`)

#### Scenario: [server.listen.003] a path outside the FHIR base is Spring Boot's 404

- **WHEN** a request is made for a path outside `<context-path>/fhir` that
  no later change owns (for example `/nope`, `/fhirx/metadata`,
  `/healthz`), with an `Accept` header that does not prefer `text/html`
- **THEN** the status is `404` and the body is Spring Boot's JSON error
  document with the members `timestamp`, `status` (`404`), `error`
  (`Not Found`) and `path` (the request path), in that order, with
  `Content-Type: application/json`, as the record holds
- **AND** with `Accept: text/html` the body is Spring Boot's
  "Whitelabel Error Page" HTML as the record holds
- **AND** the paths later changes own are excluded from this scenario: `/`,
  `/content/**`, `/web/**`, `/resources/**` (`add-tester-ui`),
  `/actuator/**` (`add-observability`), `/mcp/**` (`add-mcp`),
  `/cds-services/**` (`add-cds-hooks`); Frevo answers them by this scenario
  until those changes land (`DEV-0045`, approved)
- **AND** no X-Powered-By, X-Request-ID or access-log line is produced
- **AND** the Whitelabel page's date is written in GMT
  (`Sat Dec 19 17:07:51 GMT 2026`), and a mixed `Accept` list
  (`text/html;q=0.5, application/json`) selects the Whitelabel page
  (`Content-Type: text/html;charset=UTF-8`, `Content-Language: en`),
  despite `text/html`'s lower quality (record `server.listen.003-e`)
- **AND** the JSON document's `timestamp` is epoch milliseconds
  (record `-a`); with gate `tester` off it is ISO-8601 (server.params.005,
  record `server.params.005-l`; its extent beyond that record is
  UNVERIFIED, server.params.005)
- **AND** oracle: differential, cases `server.listen.003-a` to `-d`
  (`/nope`, `/fhirx/metadata`, `/healthz`, `/nope` with `text/html`);
  the timestamp member is masked by the new `spring_error_timestamp` rule
  (design.md section 9)

#### Scenario: [server.listen.004] server.port and server.address

- **WHEN** Frevo starts with `server.port: P` (`1`-`65535`) and no
  `server.address`
- **THEN** it accepts connections on port `P` of every local interface
- **AND** with `server.address: A` it accepts connections only on `A`
- **AND** with `server.port: 0` it listens on a port the operating system
  assigns, and with a negative value (`-1`, `-2`) it opens no listener
  (server.start.003)
- **AND** oracle: integration tests of `frevo` (a connection to another
  interface is refused); the HAPI side of `0` and `-1` is recorded by
  config-roundtrip (server.start.003)

#### Scenario: [server.listen.005] the port in use fails to start

- **WHEN** another process already listens on the bound address and port
- **THEN** Frevo fails to start in the failure-analysis form with no `WARN`
  line before it other than the one HAPI's record holds, with
  `Description:` `Web server failed to start. Port P was already in use.`
  and `Action:` `Identify and stop the process that's listening on port P or configure this application to listen on another port.`
- **AND** this check is last (server.start.020): every configuration failure
  is reported in preference to it
- **AND** another bind failure (an address that is not local) is
  reported in server.start.003's run-failed form: `WARN`
  `Failed to start bean 'webServerStartStop'`, then
  `WebServerException: Unable to start embedded Tomcat server`,
  `IllegalArgumentException: standardService.connector.startFailed`,
  `LifecycleException: Protocol handler start failed` and
  `java.net.BindException: Cannot assign requested address` (record
  `server.listen.005-b`, `server.address: 192.0.2.1`)
- **AND** oracle: config-roundtrip, case `server.listen.005-a` (the harness
  holds the port), recordable

#### Scenario: [server.listen.006] relaxed query characters

- **WHEN** the raw request target's query contains one of the characters
  `"`, `<`, `>`, `[`, `\`, `]`, `^`, `` ` ``, `{`, `|`, `}` unescaped
- **THEN** if the character is listed in `server.tomcat.relaxed-query-chars`
  the request is processed normally (the packaged file lists `|`, so
  `GET /fhir/metadata?x=a|b` returns `200`)
- **AND** otherwise the status is `400` and the body is the embedded
  server's error page, with no FHIR processing and no access-log line, as
  the record holds: headers `Content-Type: text/html;charset=utf-8`,
  `Content-Language: en`, `Content-Length`, `Date` and `Connection: close`,
  and the page titled `HTTP Status 400 – Bad Request`; a raw `<` in the
  query of the packaged configuration is rejected this way (records
  `server.params.009-a`, `-b`)
- **AND** Frevo's HTTP parser (`hyper`, through `httparse`) refuses `<`,
  `>` and `` ` `` in the path and `"`, `<` and `>` in the query before
  Frevo's listener sees the request, and answers `400` with an empty body,
  no `Content-Type` and no `Server` header, also when `relaxed-query-chars`
  or `relaxed-path-chars` lists the character; this differs from HAPI
  (`DEV-0050`, approved), and the cases are graded per case against it; the other
  characters are rejected by Frevo's listener with HAPI's page
- **AND** `relaxed-query-chars` binds as a list of characters
  (`java.util.List<java.lang.Character>`); an entry of more than one
  character fails to start in the failure-analysis form, as the record holds
- **AND** indexed keys (`relaxed-query-chars[0]`) and the `\uXXXX` form
  bind (record `server.listen.006-f`: `?x=a{b` is `200`, `?x=a^b`
  Tomcat's `400` page); a numeric string of two characters fails to start
  in the failure-analysis form, `Property: server.tomcat.relaxed-query-chars[0]`,
  `Value: "94"`,
  `Reason: failed to convert java.lang.String to java.lang.Character (caused by java.lang.IllegalArgumentException: String [94] with length 2 cannot be converted to char type: neither Unicode nor single character)`
  (record `-g`); an empty element leaves the list unbound and fails to
  start with each element listed, `Reason: The elements [server.tomcat.relaxed-query-chars[0],server.tomcat.relaxed-query-chars[1]] were left unbound.`
  (record `-h`, `['', '{']`)
- **AND** oracle: differential, cases `server.listen.006-a` (`|`), `-b`
  (`{`), `-c` (`^`); config-roundtrip case `server.listen.006-d`
  (`relaxed-query-chars: "ab"`) and `-e` (`relaxed-query-chars: ["{", "|"]`,
  with `?x=a{b` and `?x=a^b`), `-f`, `-g`, `-h` (above), recorded

#### Scenario: [server.listen.007] relaxed path characters

- **WHEN** the raw request path contains one of the characters of
  server.listen.006 unescaped
- **THEN** it is processed when listed in
  `server.tomcat.relaxed-path-chars` (default: none listed) and otherwise
  rejected as server.listen.006 rejects it
- **AND** oracle: differential, case `server.listen.007-a`
  (`/fhir/Fo{o`); config-roundtrip plus a request, case `-b`
  (`relaxed-path-chars: "{"`), recordable

#### Scenario: [server.listen.008] encoded and malformed path characters

- **WHEN** the request path holds `%2F`, `%5C`, `%00`, a malformed escape
  (`%zz`), a `..` segment or a `;` path parameter
- **THEN** the answer (status, and body where there is one) is what the
  embedded server in HAPI's image answers, as the record holds, before any
  FHIR processing where that server rejects the request
- **AND** where the embedded server lets the request through, the FHIR
  server's answer is the one server.route.017 or .018 states
- **AND** a path whose percent-decoding is not valid UTF-8 is rejected by
  the embedded server with its `400` page (live differential record
  `server.start.023-c-live`)
- **AND** oracle: differential, cases `server.listen.008-a` to `-f`,
  recordable

#### Scenario: [server.listen.009] graceful shutdown

- **WHEN** Frevo receives `SIGTERM` with `server.shutdown` at its default
  (`graceful`)
- **THEN** it stops accepting new connections, lets each in-flight request
  complete for up to `spring.lifecycle.timeout-per-shutdown-phase` (default
  `30s`), then exits with status `143`, as the record holds for HAPI
- **AND** with `server.shutdown: immediate` in-flight requests are aborted
  and the process exits at once with the same status
- **AND** `spring.lifecycle.timeout-per-shutdown-phase` binds as a
  `java.time.Duration` (config.coerce.* duration rules); an unconvertible
  value fails to start in the failure-analysis form; an empty value keeps
  the default: with `timeout-per-shutdown-phase: ""` HAPI starts, answers
  the in-flight request and exits with `143` (record
  `server.listen.009-f`)
- **AND** on `SIGINT` HAPI shuts down as on `SIGTERM`: the in-flight
  request is answered and the exit status is `130` (record
  `server.listen.009-e`); Frevo does the same
- **AND** Spring Boot's graceful-shutdown log lines, which HAPI writes
  (record `server.listen.009-a`, `application.stdout`: `Commencing
  graceful shutdown. Waiting for active requests to complete`, `Graceful
  shutdown complete`), are not written by Frevo (server.log.010)
- **AND** oracle: integration tests of `frevo`; the HAPI exit status and the
  duration failure are recorded by config-roundtrip, cases
  `server.listen.009-a` (`SIGTERM` with a request in flight), `-b` (an
  unconvertible timeout), `-c` (`server.shutdown: immediate`) and `-d`
  (`timeout-per-shutdown-phase: 2s`), recorded and graded by
  `startup::listen_009`, `-e` (`SIGINT`) and `-f` (an empty timeout),
  recorded

#### Scenario: [server.listen.010] HTTP/1.1 and keep-alive

- **WHEN** a client sends HTTP/1.1 requests on one connection, or an
  HTTP/1.0 request
- **THEN** each is answered on that connection with the status, headers
  (server.header.*) and body this specification gives, and HTTP/1.0 is
  answered without chunked framing
- **AND** HTTP/2 is not offered (server.start.011)
- **AND** oracle: integration tests of `frevo`

#### Scenario: [server.listen.011] the request target forms

- **WHEN** the request target is in absolute form
  (`GET http://localhost:8080/fhir/metadata HTTP/1.1`) or in origin form
- **THEN** both are processed alike when the `Host` header names the
  absolute target's authority, the `Host` header deciding the server base
  (server.address.001)
- **AND** when the `Host` header differs from the absolute target's
  authority, Tomcat 10.1's default (`allowHostHeaderMismatch` `false`)
  rejects the request with its `400` page (`Content-Type:
  text/html;charset=utf-8`, `Content-Language: en`, `Content-Length`,
  `Connection: close`), no FHIR header and no access line (record
  `server.listen.011-b`: `GET http://localhost:8080/fhir/metadata` with
  `Host: other.example:8080`); Frevo currently lets the `Host` header
  decide, and must answer Tomcat's page (tasks.md task 31)
- **AND** `OPTIONS *` is answered by the embedded server itself: `200`,
  `Allow: GET, HEAD, POST, PUT, DELETE, OPTIONS`, `Content-Length: 0`, an
  empty body, no FHIR header and no access line (record
  `server.listen.011-c`)
- **AND** oracle: differential, case `server.listen.011-a`, recordable;
  differential (live corpus), case `server.listen.011-c`, recorded

#### Scenario: [server.listen.012] the bootstrap endpoints are gone

- **WHEN** `GET /healthz` is requested, or `FREVO_PORT` is set in the
  environment
- **THEN** `/healthz` is answered by server.listen.003 and `FREVO_PORT` has
  no effect: the port is `server.port` (default `8080` from the packaged
  configuration)
- **AND** oracle: differential, case `server.listen.003-c`; unit test of
  `frevo` for `FREVO_PORT`

#### Scenario: [server.listen.013] server.server-header

- **WHEN** `server.server-header` is bound to a non-empty value (`frevo-x`)
- **THEN** every response the listener writes, FHIR or not, success or
  error, CORS answers and embedded-server rejections included, carries
  `Server: <value>`, as the embedded server in HAPI's image sends it
- **AND** when it is absent, empty or only whitespace no `Server` header
  is sent (Spring sets the connector property only for a value with text)
- **AND** oracle: config-roundtrip plus requests, cases
  `server.listen.013-a` (`GET /fhir/metadata`), `-b` (`GET /nope`), `-c`
  (a CORS rejection), `-d` (`server-header: " "`: no header), recordable

#### Scenario: [server.listen.014] the context root without a trailing slash

- **WHEN** `server.servlet.context-path` is non-empty (`/ctx`) and the
  request path is exactly the context path (`GET /ctx`)
- **THEN** with `server.tomcat.redirect-context-root` at its default
  `true`, the answer is the embedded server's redirect to `/ctx/` (status
  `302`), with no FHIR processing and no access line; the query string is
  appended after `?`
- **AND** its `Location` is absolute by default, built from the request's
  scheme, the `Host` header's host and port (the port omitted when it is
  the scheme's default) and `/ctx/` (`http://localhost:8080/ctx/`); with
  `server.tomcat.use-relative-redirects: true` it is the relative `/ctx/`
- **AND** the forwarded-header valve does not rewrite it: Tomcat sends this
  redirect from `CoyoteAdapter.postParseRequest`, while mapping the
  request, before the engine's valves (`RemoteIpValve` among them,
  server.address.008) run, so the `Location` uses the request's own scheme
  and `Host` even when the valve is active (record
  `server.listen.014-f`: `GET /ctx` with `X-Forwarded-Proto: https` and
  `X-Forwarded-Host: ext.example` is `302` with
  `Location: http://localhost:8080/ctx/`)
- **AND** with no `Host` header (HTTP/1.0) the `Location` is
  `http://localhost:8080/ctx/`, with `Connection: close` (record
  `server.listen.014-g`)
- **AND** with `redirect-context-root: false`, and for `/ctx/` itself, HAPI
  answers with the web tester its packaged `hapi.fhir.tester` configuration
  enables at the context root; Frevo answers with server.listen.003's `404`
  (`path` `/ctx` or `/ctx/`) until `add-tester-ui` (`DEV-0045`, approved)
- **AND** oracle: config-roundtrip plus requests, with the runner not
  following redirects (server.oracle.005), cases `server.listen.014-a`
  (`GET /ctx`), `-b` (`GET /ctx?a=1`), `-c` (`redirect-context-root:
  false`, recorded against `DEV-0045`), `-d` (`use-relative-redirects:
  true`), `-e` (`Host: example.org:80`), recordable; `-f`, `-g`
  (above), recorded

### Requirement: Routing

Frevo SHALL parse the path beneath the FHIR base, select the handler and
answer every request no wired handler serves exactly as HAPI 8.12.0's
`RestfulServer` does, in the same order of checks.

#### Scenario: [server.route.001] the root request

- **WHEN** the path beneath the FHIR base is empty (`GET /fhir`,
  `GET /fhir/`, `DELETE /fhir/`) and nothing is wired for the root with
  that verb and these parameters
- **THEN** the answer is an OperationOutcome error
  `HAPI-0287: This is the base URL of FHIR server. Unable to handle this request, as it does not contain a resource type or operation name.`
  with status `400`
- **AND** in this change nothing is wired for the root, so every verb but
  `OPTIONS` (server.route.006) that reaches the FHIR server gets it, `POST`
  with a body included (`add-store-transactions` wires the root `POST`),
  `TRACK` included; `CONNECT` never reaches it (server.route.013)
- **AND** `/fhir//` is not the root request: the path beneath the base is
  `/` once the leading `/` is removed, which is not blank, so the answer is
  server.route.011's error,
  `Invalid request: The FHIR endpoint on this server does not know how to handle GET operation[/] with parameters [[]]`
  with status `400` (record `server.route.001-h`)
- **AND** a parameter named `_getpages` (even blank) changes this answer to
  server.route.011's, and a non-blank one on `GET` or `POST` to
  server.route.016's
- **AND** oracle: differential (`GET`, `DELETE`, `PUT`; HAPI wires no root
  handler for them; cases `server.route.001-b`, `-c`), server-probe
  (`POST`, `PATCH`, `TRACK`, and `GET /fhir?_getpages=`; cases
  `server.route.001-d`, `-e`, `-f`, `-g`, `-h` (`/fhir//`, above),
  recorded)

#### Scenario: [server.route.002] the path tokens

- **WHEN** the path beneath the FHIR base is split on `/`
- **THEN** empty segments are dropped; each remaining segment is
  percent-decoded (decoded only if it holds `%` or `+`, `+` then becoming a
  space unless the segment starts with `application/`) and then sanitised:
  `'` → `&apos;`, `"` → `&quot;`, `<` → `&lt;`, `>` → `&gt;`, a line feed →
  `&#10;`, a carriage return → `&#13;`, and every other character below
  U+0020 removed
- **AND** a segment is an operation token when it starts with `_` or `$` or
  equals `metadata`
- **AND** the first token is the resource type unless it is an operation
  token; the second is an operation token or the id; a third `_history`
  followed by a fourth token is the version, `_history` alone is the
  operation, another operation token is the operation, and anything else is
  the compartment; later tokens fill the operation if empty, then the
  secondary operation
- **AND** the messages of server.route.003-.005 quote the path beneath the
  FHIR base raw (undecoded, leading `/` removed once)
- **AND** oracle: differential via the messages of server.route.003-.009,
  cases `server.route.002-a` (`/fhir/F%6Fo` names `'Foo'`), `-b`
  (`/fhir/%3Cb%3E` names `'&lt;b&gt;'`), `-c` (`/fhir//metadata`)

#### Scenario: [server.route.003] a version with no id

- **WHEN** the second token is an operation token and the third is
  `_history` followed by a fourth token (`GET /fhir/Foo/$op/_history/1`)
- **THEN** the answer is the OperationOutcome error
  `HAPI-0298: Don't know how to handle request path: Foo/$op/_history/1`
  with status `400`, whatever the resource type
- **AND** when the first token is the operation token
  (`GET /fhir/$x/abc/_history/2`) the tokens fill an id and a version with
  no resource type, and the answer is `500` with
  `If theVersionIdPart is populated, theResourceType and theIdPart must be populated`
  (server.log.002; record `server.route.003-b`)
- **AND** oracle: differential, case `server.route.003-a`; config-roundtrip
  plus a request, case `server.route.003-b`, recorded

#### Scenario: [server.route.004] two operations

- **WHEN** the second and third tokens are both operation tokens
  (`GET /fhir/Foo/$a/$b`)
- **THEN** the answer is the OperationOutcome error
  `HAPI-0299: URL Path contains two operations: Foo/$a/$b` with status `400`
- **AND** oracle: differential, case `server.route.004-a`

#### Scenario: [server.route.005] an unexpected trailing token

- **WHEN** a token remains after the operation and the secondary operation
  are filled (`GET /fhir/Foo/1/_history/2/x/y/z`)
- **THEN** the answer is the OperationOutcome error
  `HAPI-0300: URL path has unexpected token 'z' at the end: Foo/1/_history/2/x/y/z`
  with status `400`
- **AND** oracle: differential, case `server.route.005-a`

#### Scenario: [server.route.006] OPTIONS on the root is the CapabilityStatement

- **WHEN** `OPTIONS /fhir` or `OPTIONS /fhir/` is not a CORS preflight
  (server.cors.004)
- **THEN** the answer is `200` with the CapabilityStatement, as `GET
  /fhir/metadata` answers (server.metadata.*)
- **AND** `OPTIONS` with a resource type is answered by server.route.008
  or .011, `OPTIONS /fhir/metadata` by server.route.007 (HAPI-0388), and
  `OPTIONS` with another operation by server.route.011
- **AND** oracle: differential, cases `server.route.006-a`, `-b`

#### Scenario: [server.route.007] /metadata and its verbs

- **WHEN** the first token is `metadata` and no resource type precedes it
- **THEN** `GET` and `HEAD` return the CapabilityStatement (`HEAD` with no
  body, server.metadata.018)
- **AND** every other verb (`POST`, `PUT`, `DELETE`, `PATCH`, `OPTIONS`) is
  the OperationOutcome error
  `HAPI-0388: /metadata request must use HTTP GET or HTTP HEAD` with status
  `405` and no `Allow` header
- **AND** tokens after `metadata` that are not operation tokens are ignored
  (`GET /fhir/metadata/x` returns the CapabilityStatement), while an
  operation token replaces it (`GET /fhir/metadata/$x` is server.route.011's
  error with `operation[metadata/$x]`)
- **AND** oracle: differential, cases `server.route.007-a` to `-g`

#### Scenario: [server.route.008] an unknown resource type

- **WHEN** the first token is not an operation token and no resource
  provider is wired for it (`GET /fhir/Foo`, `GET /fhir/patient`,
  `POST /fhir/Patient`, `GET /fhir/Patient/metadata`)
- **THEN** the answer is the OperationOutcome error
  `HAPI-0302: Unknown resource type 'Foo' - Server knows how to handle: [<types>]`
  with status `404`, where `<types>` is the sorted, comma-and-space
  separated list of the resource types with a wired resource provider
- **AND** in this change that list is empty (`[]`): the conformance
  provider's `OperationDefinition` binding is not a resource provider
- **AND** oracle: server-probe, cases `server.route.008-a` to `-d`; the live
  HAPI answer for `Foo` (all R4 types listed) is recorded by the
  differential to keep `DEV-0045` visible

#### Scenario: [server.route.009] a known resource type with no handler

- **WHEN** a resource type has a binding but none for this request
  (`GET /fhir/OperationDefinition`, `DELETE /fhir/OperationDefinition/x`,
  `GET /fhir/OperationDefinition/x/_history/1`)
- **THEN** the answer is server.route.011's error
- **AND** oracle: server-probe, cases `server.route.009-a` to `-c`

#### Scenario: [server.route.010] the OperationDefinition read

- **WHEN** `GET` or `HEAD /fhir/OperationDefinition/<id>` has no
  compartment, no operation, and only parameters whose names start with `_`
- **THEN** HAPI's conformance provider's read runs; in this change no
  operation or named query is wired, so the answer is the OperationOutcome
  error `HAPI-2249: OperationDefinition/<id>` with status `404` (no body for
  `HEAD`), the id spelled as the record holds
- **AND** a parameter whose name does not start with `_` (`?foo=1`), a
  compartment (`/OperationDefinition/x/y`), another method, or an operation
  token in the id position (`/OperationDefinition/$x`, which is an
  operation, not an id) makes the read not match, and the answer is
  server.route.011's
- **AND** an id with no id part (a blank id) is the OperationOutcome error
  `HAPI-2245: <id>` with status `404`
  (`ServerCapabilityStatementProvider.java:701-702`), `<id>` the id as
  `IdType.toString` prints it: the resource type alone, with no `/` and
  no id part, so `GET /fhir/OperationDefinition/%20` is
  `HAPI-2245: OperationDefinition` with the access line
  `ERROR - GET http://localhost:8080/fhir/OperationDefinition/%20`
  (record `server.route.010-g`)
- **AND** oracle: server-probe, cases `server.route.010-a` (`x`), `-b`
  (`x?_pretty=true`: HAPI-2249), `-c` (`x?foo=1`: HAPI-0303), `-d`
  (`HEAD`), `-e` (`x/y`), `-f` (`$x`: HAPI-0303)

#### Scenario: [server.route.011] a request no handler serves

- **WHEN** a request resolves to the root or a known resource type and no
  wired method matches it (`GET /fhir/$foo`, `POST /fhir/_history`,
  `GET /fhir/OperationDefinition`)
- **THEN** the status is `400` and the body is an OperationOutcome with
  exactly one issue: severity `error`, code `not-supported`, and
  diagnostics
  `Invalid request: The FHIR endpoint on this server does not know how to handle <VERB> operation[<path>] with parameters [<names>]`,
  with no `HAPI-0303: ` prefix (the issue is the error's own)
- **AND** `<VERB>` is the HTTP method, `<path>` the path beneath the FHIR
  base (server.route.002), and `<names>` the parameter names as Java's
  `Set.toString()` prints them (`[]`, `[a]`, `[a, b]`) in the order of
  server.params.004, so an empty map prints `[[]]`
- **AND** the access-log `exceptionMessage` of that request is the message
  with the `HAPI-0303: ` prefix (server.log.004)
- **AND** oracle: server-probe, cases `server.route.011-a` to `-d` (the last
  with three parameters, server.params.004)

#### Scenario: [server.route.012] the order of the routing checks

- **WHEN** a request has more than one routing problem
- **THEN** the first applicable of: the CORS check (server.cors.*), path
  parsing (server.route.003-.005, .017), `_elements` validation
  (server.params.008), the `/metadata` verb check (server.route.007), the
  resource type (server.route.008), handler selection (a matching handler,
  server.route.016 included; else server.route.011 when a `_getpages`
  parameter is present; else server.route.001 for a blank path; else
  server.route.011) decides the answer
- **AND** oracle: differential and server-probe, cases
  `server.route.012-a` (`GET /fhir/Foo/$a/$b?_elements=a:b` → HAPI-0299),
  `-b` (`GET /fhir/Foo?_elements=a:b` → HAPI-0295), `-c`
  (`POST /fhir/metadata?_elements=a:b` → HAPI-0295), `-d`
  (`POST /fhir/Foo/metadata` → HAPI-0302)

#### Scenario: [server.route.013] the HTTP methods

- **WHEN** the method is one HAPI's `RequestTypeEnum` names (`GET`,
  `POST`, `PUT`, `DELETE`, `PATCH`, `HEAD`, `OPTIONS`, `TRACK`, `CONNECT`,
  `TRACE`) and the embedded server lets it through
- **THEN** it is processed by the FHIR server as this requirement states,
  with the access-log line of its outcome: `TRACK /fhir/metadata` is
  HAPI-0388 with `405`, `TRACK /fhir` HAPI-0287, `TRACK /fhir/Foo`
  HAPI-0302, as the record holds
- **AND** `CONNECT` never reaches the FHIR server, although
  `RestfulServer.service` would send it to `handleRequest`
  (`RestfulServer.java:1957`): the embedded server answers it itself with
  `501`, `Content-Type: text/html;charset=utf-8`, `Content-Language: en`,
  `Connection: close` and its page titled `HTTP Status 501 – Not Implemented`,
  with no `X-Powered-By`, no `X-Request-ID` and no access line (record
  `server.route.013-c`)
- **AND** `TRACE` is stopped before the FHIR server: `TRACE /fhir/metadata`
  is `405` with `Allow: HEAD, DELETE, POST, GET, OPTIONS, PUT`, an empty
  body and no FHIR header (record `-d`); outside the FHIR base it is the
  same: `TRACE /nope` is `405` with
  `Allow: HEAD, DELETE, POST, GET, OPTIONS, PUT`, `Content-Length: 0`, an
  empty body and no access line (record `server.route.013-h`)
- **AND** a method name outside the enum (`FOO`) is answered with `501` and
  Spring Boot's JSON error document (`status` `501`, `error`
  `Not Implemented`, `path` the request path) with `Connection: close`, and
  no access line (record `-e`)
- **AND** method names are case-sensitive: a lower-case `trace`, `get` or
  `head` is a method outside the enum, answered as `FOO` is: `501`,
  `Content-Type: application/json`, `Connection: close`, Spring Boot's
  JSON error document
  `{"timestamp":<ms>,"status":501,"error":"Not Implemented","path":"/fhir/metadata"}`
  (for `head` the status and headers with an empty body), and no access
  line (records `server.route.013-f`: `trace /fhir/metadata`; `-g`:
  `get` and `head /fhir/metadata`)
- **AND** oracle: server-probe, cases `server.route.013-a`
  (`TRACK /fhir/metadata`), `-b` (`TRACK /fhir`), `-c`
  (`CONNECT /fhir/Foo`), `-f`, `-g`; differential (live corpus), cases
  `-d` (`TRACE`), `-e` (`FOO`), `-h` (`TRACE /nope`), recorded

#### Scenario: [server.route.014] HEAD answers as GET without a body

- **WHEN** `HEAD` is sent for any path beneath the FHIR base
- **THEN** the status and headers are those `GET` would give and no body is
  sent, including for errors (`HEAD /fhir/Foo` is `404`)
- **AND** oracle: differential, cases `server.route.014-a`, `-b`

#### Scenario: [server.route.015] a request body is not read when nothing is wired

- **WHEN** `POST /fhir/Foo` or `PUT /fhir/Foo/1` carries a body (valid,
  invalid or not FHIR)
- **THEN** the answer is server.route.008's; the body is neither parsed nor
  reported
- **AND** oracle: server-probe, cases `server.route.015-a`, `-b`

#### Scenario: [server.route.016] _getpages without a paging provider

- **WHEN** a `GET` or `POST` whose path has no resource type and whose
  operation is not `metadata` has a non-blank `_getpages` parameter
  (`GET /fhir?_getpages=abc`, `GET /fhir/$foo?_getpages=abc`,
  `GET /fhir/_history?_getpages=abc`)
- **THEN** HAPI's always-registered paging binding matches; with no paging
  provider, which is Frevo's wiring until `add-search-core`, the answer is
  the OperationOutcome error `HAPI-0416: This server does not support paging`
  with status `400`
- **AND** a blank `_getpages`, or another method, does not match and is
  server.route.011's error (not the root error)
- **AND** `/metadata` is decided before the paging binding and ignores
  parameters: `GET /fhir/metadata?_getpages=abc` returns the
  CapabilityStatement (`200`) and `POST /fhir/metadata?_getpages=abc` is
  HAPI-0388 (server.route.007)
- **AND** live HAPI, whose starter sets a database paging provider, answers
  from stored searches instead (`DEV-0045`, approved)
- **AND** oracle: server-probe with the paging provider unset
  (server.oracle.002), cases `server.route.016-a` to `-c`, `-d`
  (`GET /fhir/metadata?_getpages=abc`), `-e`
  (`POST /fhir/metadata?_getpages=abc`)

#### Scenario: [server.route.017] ids and versions are decoded twice

- **WHEN** the id or version token of the path, already decoded by
  server.route.002, is decoded again, as HAPI does
  (`populateRequestDetailsFromRequestPath`)
- **THEN** `GET /fhir/Foo/a%2525b` has the id `a%b`, and
  `GET /fhir/Foo/a%25zz` is an internal error (`500`) during path parsing,
  before the resource-type check, with diagnostics
  `URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: "zz"`
  as the record holds; the same holds for a version token
  (`/fhir/Foo/1/_history/a%25zz`)
- **AND** oracle: differential, cases `server.route.017-a` (status and
  headers only: its answer is HAPI-0302, so the double-decoded id is graded
  by case -c), `-b` (the `500`, body compared);
  server-probe, case `-c` (`GET /fhir/OperationDefinition/a%2525b`:
  HAPI-2249 naming `a%b`)

#### Scenario: [server.route.018] path parameters stay in the FHIR path

- **WHEN** the raw path beneath the FHIR base, or the `/fhir` segment
  itself, carries a `;` path parameter (`GET /fhir/metadata;x=1`,
  `GET /fhir;x=1/metadata`)
- **THEN** the embedded server still maps the request to the FHIR server,
  and HAPI cuts the raw path after the servlet path, so the parameter is
  part of the first token: `metadata;x=1` and `;x=1` are resource types,
  answered by server.route.008
- **AND** the raw path is cut by the lengths of the decoded context path
  and servlet path (`RestfulServer.getRequestPath`,
  `RestfulServer.java:850-852`), each space in them counted as three
  characters (`escapedLength`, `RestfulServer.java:2105-2114`), so an
  escape inside the `/fhir` segment shifts the cut:
  `GET /f%68ir/metadata` is cut after its first five raw characters
  (`/f%68`, the length of the decoded `/fhir`), so its path is
  `ir/metadata` and the answer is `404` with
  `HAPI-0302: Unknown resource type 'ir' - Server knows how to handle: []`
  and the access line `ERROR - GET http://localhost:8080/f%68ir/metadata`
  (record `server.route.018-c`)
- **AND** a path parameter of the context path (`/ctx;x=1/fhir/metadata`
  with `context-path: /ctx`) shifts the cut the same way; its answer is
  the one config-roundtrip case `server.address.001-h` records (HAPI's
  `404`)
- **AND** a context path holding a space (raw `%20`, where
  `escapedLength` counts the space as three characters) is cut correctly:
  with `context-path: "/a b"`, `GET /a%20b/fhir/Foo/$a/$b` is HAPI-0299
  and `GET /a%20b/fhir/metadata` is `200` with
  `Content-Location: http://localhost:8080/a%20b/fhir/CapabilityStatement/<id>`
  (record `server.route.018-d`); Frevo currently does not model it
  (tasks.md task 31)
- **AND** oracle: server-probe, cases `server.route.018-a`, `-b`

#### Scenario: [server.route.019] the OperationDefinition read refuses search parameters

- **WHEN** the OperationDefinition read of server.route.010 matches and a
  parameter name, lower-cased, starts with `_contained`, `_count`,
  `_include`, `_revinclude`, `_sort` or `_total`
  (`GET /fhir/OperationDefinition/x?_count=1`)
- **THEN** the read is refused before the provider runs, with the
  OperationOutcome error
  `HAPI-0384: Invalid query parameter(s) for this request: "[<names>]"` and
  status `400`, `<names>` the refused names as written, in parameter-map
  order (server.params.004), joined by `, ` (`ReadMethodBinding.java:168-195`;
  message `ReadMethodBinding.invalidParamsInRequest`,
  `hapi-messages.properties:59`)
- **AND** the records agree: `?_count=1` gives
  `HAPI-0384: Invalid query parameter(s) for this request: "[_count]"` and
  `?_COUNT=1&_sort=x` gives `"[_COUNT, _sort]"`, status `400`
- **AND** oracle: server-probe, cases `server.route.019-a`
  (`?_count=1`), `-b` (`?_COUNT=1&_sort=x`)

### Requirement: Request parameters

Frevo SHALL build the request's parameter map as HAPI does: by its own
parser for `GET` and `POST`, by the servlet container's for the other
methods, keeping Java `HashMap` iteration order wherever the map is
observable.

#### Scenario: [server.params.001] the query string of GET and POST

- **WHEN** a `GET` or `POST` request has a non-blank query string
- **THEN** HAPI's own parser builds the map: the query is split on `&`; blank pieces are skipped; a piece without
  `=` is a name with the value `""`; the name is what precedes the first
  `=` and the value what follows it; repeated names keep their values in
  order
- **AND** a `GET` or `POST` with no query string, or a blank one, gets the
  container's map instead (server.params.005)
- **AND** oracle: server-probe via server.route.011's names and the access
  log's `requestParameters` (server.log.006), cases `server.params.001-a`
  to `-c`

#### Scenario: [server.params.002] decoding of names and values

- **WHEN** a name or value holds `%` or `+`
- **THEN** it is URL-decoded as UTF-8 (`+` → space), except that a string
  starting with `application/` and holding no `%` is kept as it is, so
  `_format=application/fhir+json` keeps its `+`
- **AND** a string with neither character is not decoded
- **AND** oracle: differential via `_format` (server.negotiate.001) and
  access-log, cases `server.params.002-a` to `-c`

#### Scenario: [server.params.003] a malformed escape in a GET or POST query

- **WHEN** a `GET` or `POST` query holds a malformed escape (`?a=%zz`,
  `?a=%2`)
- **THEN** the answer is an OperationOutcome error with status `500` whose
  diagnostics is the decoder exception's message (server.error.003), for
  example
  `URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: "zz"`
  and `URLDecoder: Incomplete trailing escape (%) pattern`, as the record
  holds (HAPI's behaviour, matched; the hazard is
  `DEBT-0035`, approved)
- **AND** no access-log normal line is written; the error line is
  (server.log.004)
- **AND** oracle: differential, cases `server.params.003-a`, `-b`

#### Scenario: [server.params.004] the order of parameter names

- **WHEN** the parameter map is shown (server.route.011's `<names>`,
  server.log.006's `requestParameters`)
- **THEN** the names are in the iteration order of the Java 21
  (`21.0.12.1`, the pinned image's JVM) `java.util.HashMap<String, …>` HAPI
  holds: buckets in ascending index `(h ^ (h >>> 16)) & (n - 1)`, with `h`
  the Java `String.hashCode` of the name and `n` the final table size;
  the order of the names inside one bucket depends on how the map was built
- **AND** for HAPI's own parser (server.params.001, .006: a `GET` or `POST`
  with a non-blank query) the names enter a `HashMap` by `computeIfAbsent`,
  which puts each new name at the head of its bucket, and that map is then
  copied entry by entry with `put` into a second `HashMap` in its iteration
  order; both tables grow by insertion from 16, doubling when the count
  exceeds three quarters of the table. So `n` is the insertion size, and
  names sharing a bucket come out in reverse order of their first arrival
  (query pieces before body pieces, server.params.006):
  `GET /fhir/$foo?AaAa=1&BBBB=2&AaBB=3&BBAa=4&x=5` (the first four share a
  hash) prints `[[x, BBAa, AaBB, BBBB, AaAa]]`
- **AND** for the sanitised rebuild of server.params.009 (`Collectors.toMap`)
  the names are put one by one, in the original map's iteration order, from
  16 with the same resize rule, names of one bucket in the order they
  entered it
- **AND** for the container's map (server.params.005) the map is a copy,
  `new HashMap<>(map)`, of the container's names in their order of first
  arrival; on Java 21 the copy sizes its table at once to the power of two
  at or above `ceil(size / 0.75)` (12 names: 16 slots; 13 names: 32), and
  names of one bucket keep their arrival order:
  `DELETE /fhir/$foo?p12=1&p11=1&…&p1=1` prints
  `[[p12, p11, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10]]`
- **AND** a bucket reaching eight names (treeification, or the resize a
  table below 64 slots takes instead) is not recorded; Frevo is not graded
  on it (design.md section 6)
- **AND** oracle: server-probe, cases `server.params.004-a` (`b`, `a`,
  `_count`: printed `[[a, b, _count]]`), `-b` (13 names, past one resize),
  `-c` (`DELETE` with 12 names, the copy's table of 16), `-d` (the four
  colliding names, reverse arrival); unit tests of `frevo` against the
  table the probe's JVM generates (`harness/server-probe/hashmap-order.json`),
  graded for `GET`/`POST` against a column built HAPI's way
  (`computeIfAbsent` then the `put` copy) and for the container's map
  against the `copy` column

#### Scenario: [server.params.005] parameters of the other methods

- **WHEN** the method is `PUT`, `DELETE`, `PATCH`, `HEAD`, `OPTIONS`,
  `TRACK` or `CONNECT`, or a `GET` or `POST` has no or a blank query string,
  and server.params.007 does not apply
- **THEN** the map is a copy of the servlet container's: the query decoded
  as UTF-8 with `+` always a space, a malformed escape dropping that
  parameter without an error (`DELETE /fhir/$foo?a=%zz&b=%41+c` prints
  `[[b]]`)
- **AND** a `POST` body with
  `Content-Type: application/x-www-form-urlencoded` is parsed into the map,
  its parameters added after the query's (`POST /fhir/_history`, body
  `b=2&a=3`: `[[a, b]]`)
- **AND** with gate `tester` on (config.gate.016; the packaged file sets
  `hapi.fhir.tester`) a `PUT`, `PATCH` or `DELETE` form body adds nothing:
  `PUT`, `PATCH` and `DELETE /fhir/$foo?q=a+b` with
  `Content-Type: application/x-www-form-urlencoded` and body `b=2&q=3`
  each print `[[q]]` (records `005-b`, `-j`, `-k`)
- **AND** with gate `tester` off (no `hapi.fhir.tester*` property in any
  source) the same three requests add the body's parameters after the
  query's: each prints `[[q, b]]` (config-roundtrip record
  `server.params.005-l`, the packaged file with its `tester:` block
  removed; oracle finding O-9). The record shows the dependency on the
  gate, not its mechanism; the likely one, UNVERIFIED
  (`FhirTesterMvcConfig` and `FormContentFilter` are not in `reference/`),
  is that `FhirTesterConfig`, active under `FhirTesterConfigCondition`
  (`EnvironmentHelper.getPropertiesStartingWith(env, "hapi.fhir.tester")`
  non-empty), imports `FhirTesterMvcConfig` with `@EnableWebMvc`, so
  `WebMvcAutoConfiguration` and its `OrderedFormContentFilter`, which adds
  `PUT`/`PATCH`/`DELETE` form bodies to the container's map, back off
- **AND** with gate `tester` off such a body is decoded by Spring's form
  filter (`FormContentFilter`, `FormHttpMessageConverter.read`), not by
  `POST`'s rules, as the config-roundtrip records with `005-l`'s
  configuration file show:
  - a malformed escape fails the whole request before the FHIR server:
    `PUT /fhir/$foo?q=a+b` with body `a=%zz&b=1` is `500`,
    `Content-Type: application/json`, `Connection: close`, Spring Boot's
    JSON error document with an ISO-8601 timestamp
    (`{"timestamp":"<yyyy-MM-dd'T'HH:mm:ss.SSS+00:00>","status":500,"error":"Internal Server Error","path":"/fhir/$foo"}`),
    no access line, and the container's `ERROR` line
    `Servlet.service() for servlet [hapiServletRegistration] in context with path [] threw exception`
    with `Could not decode HTTP form payload` (record `server.params.005-m`);
  - Tomcat's 2 MB and 10000-parameter limits do not apply: a body over
    2 MB holding `b=2` prints `[[q, b]]` (record `-n`) and 10001 body
    parameters print `[[q, a, b]]` (record `-o`);
  - each `&`-separated piece is trimmed and an empty piece dropped, the
    name before `=` kept as it then stands and a piece with no `=` taken
    as a name: body ` b =2&&c` prints `[[q, b , c]]` (record `-p`)
  - Frevo decodes the body as UTF-8 with ASCII hexadecimal digits in each
    escape; a `charset` parameter other than UTF-8 in the `Content-Type`
    and the non-ASCII digits Java's `Integer.parseInt` accepts are
    UNVERIFIED, not recorded (debt candidate `DEBT-0041`, proposed,
    register-entries.md section 5, item 10)
- **AND** with gate `tester` off a path outside the FHIR base gets the
  same `404` JSON as server.listen.003, but with an ISO-8601 `timestamp`
  (`"2026-12-19T17:10:40.291+00:00"` in the record) and the three
  `Vary` headers `Origin`, `Access-Control-Request-Method` and
  `Access-Control-Request-Headers` (record `005-l`, request `GET /nope`)
- **AND** the ISO-8601 timestamp and the three `Vary` headers are recorded
  only for that `404` and for the `500` of `005-m`; Frevo applies them to
  every Spring Boot error document while gate `tester` is off. That is
  the implementation's choice and UNVERIFIED for the other documents (the
  `501` of server.route.013, the Whitelabel page, the `500`s of
  server.log.002 and .004; debt candidate `DEBT-0042`, proposed,
  register-entries.md section 5, item 10)
- **AND** a `multipart/form-data` body adds no parameters: HAPI's servlet
  registration (`Application.hapiServletRegistration`) sets no multipart
  configuration (record `005-e`: `[[]]`)
- **AND** with Tomcat 10.1.54's defaults, which Frevo keeps
  (`server.tomcat.max-http-form-post-size` 2 MB,
  `server.tomcat.max-parameter-count` 10000; `DEV-0047`), neither limit is
  an error and the request is answered as without the excess: a form body
  of 2097152 bytes keeps its parameters (record `005-f-at`: `[[b]]`), one
  of 2097153 bytes contributes none (`005-f`: `[[]]`); 10000 parameters are
  kept (`005-g-at`: `[[a, b]]`) and the 10001st and later are dropped
  (`005-g`: `[[a]]`)
- **AND** at the first request in the process that exceeds the parameter
  limit the container writes two physical lines at `INFO` from logger
  `org.apache.tomcat.util.http.Parameters`:
  `More than the maximum number of request parameters (GET plus POST) for a single request ([10,000]) were detected. Any parameters beyond this limit have been ignored. To change this limit, set the maxParameterCount attribute on the Connector.`
  and ` Note: further occurrences of this error will be logged at DEBUG level.`
  (later occurrences at `DEBUG`); the 2 MB limit writes no line at `INFO`
  (record `005-f`, oracle finding O-10); the first malformed escape the
  container drops likewise writes
  `Character decoding failed. Parameter [a] with value [%zz] has been ignored. Note that the name and value quoted here may be corrupted due to the failed decoding. Use debug level logging to see the original, non-corrupted values.`
  and ` Note: further occurrences of Parameter errors will be logged at DEBUG level.`
  (record `005-a`); these are HAPI's lines, which Frevo does not write
  (server.log.010, `DEV-0048`, approved)
- **AND** a UTF-8 byte-order mark at the start of a form body is not
  stripped by the container, so it is part of the first name (record
  `005-h`: `[[\uFEFFb, a]]`)
- **AND** a leading `?` of the query is not stripped by the container
  (`DELETE /fhir/$foo??a=1` prints `[[?a]]`, record `005-i`)
- **AND** oracle: server-probe, cases `server.params.005-a`
  (`DELETE /fhir/Foo?a=%zz` → `404`), `-b` (`PUT` with a form body: body
  ignored), `-c` (`DELETE` with a malformed escape), `-d` (`POST` form body,
  no query), `-e` (`POST /fhir/_history`, `multipart/form-data` body),
  `-f` and `-f-at` (form bodies of 2 MB plus one byte and of 2 MB), `-g`
  and `-g-at` (10001 and 10000 parameters), `-h` (form body starting with a
  byte-order mark), `-i` (`DELETE /fhir/$foo??a=1`), `-j` (`PATCH`), `-k`
  (`DELETE`), all recorded; config-roundtrip plus requests, case `-l`
  (gate `tester` off) with its `GET /nope` request, and `-m` to `-p`
  (above), recorded; the container's log lines are recorded on the
  HAPI side only and are not compared with Frevo (server.log.010)

#### Scenario: [server.params.006] form parameters of a POST

- **WHEN** a `POST` has a non-blank query string and `Content-Type`
  starting with `application/x-www-form-urlencoded`
- **THEN** its body is parsed as server.params.001 parses a query, and the
  map holds the query's and the body's parameters, the query's values first
  for a shared name
- **AND** the body is read as HAPI reads request contents: when
  `Content-Encoding` is exactly `gzip` (case-sensitive) and the body is not
  empty it is gunzipped first, so a gzipped form body is parsed decompressed,
  and a body that is not gzip data is the OperationOutcome error
  `HAPI-0308: Could not load request resource: Not in GZIP format` with
  status `400`; any other `Content-Encoding` value (`GZIP`, `br`) reads the
  raw bytes
- **AND** a gzip stream that ends early is
  `HAPI-0308: Could not load request resource: Unexpected end of ZLIB input stream`
  with status `400` and the error access line (record
  `server.params.006-j`), and a body that is not valid UTF-8 is read, not
  refused: `b=<0xFF>&a=3` prints `[[a, b]]` (record `-l`)
- **AND** for two concatenated gzip members (`b=2`, then `c=4`) HAPI
  prints `[[a, b]]` (record `-k`), which holds whether the second member is
  read (`b=2c=4`, one parameter `b`) or not; which of the two HAPI does is
  UNVERIFIED (owed case `server.params.006-m`, members `b=2&` and `c=4`,
  where reading the second adds `c`)
- **AND** a failure to read the body (the client's connection breaking
  mid-body) is UNVERIFIED and cannot be recorded deterministically: the
  record harness cannot place the break at a fixed point of HAPI's read,
  so no owed case decides it
- **AND** the body is decoded as UTF-8 after a leading UTF-8 byte-order mark
  is removed (`StringUtil.toUtf8String`), so a body `\uFEFFb=2` gives the
  name `b` (record `006-f`: `[[a, b]]`)
- **AND** one leading `?` is removed from the query and from the body
  before splitting (`UrlUtil.parseQueryString`), so
  `GET /fhir/$foo??a=1` prints `[[a]]` (record `006-g`)
- **AND** neither the 2 MB nor the 10000-parameter limit of
  server.params.005 applies: HAPI reads the whole body itself (record
  `006-h`: a body over 2 MB holding `b=2` prints `[[a, b]]`)
- **AND** a `POST` with a non-blank query and any other `Content-Type`
  (`multipart/form-data` included) has the query's parameters alone
  (server.params.001)
- **AND** a form `POST` with no query string is the container's
  (server.params.005)
- **AND** oracle: server-probe, cases `server.params.006-a`
  (`POST /fhir/_history?a=1` with body `b=2&a=3`: names `[[a, b]]`), `-b`
  (the same body, no query string), `-c` (`Content-Encoding: gzip`, gzipped
  body: names `[[a, b]]`), `-d` (`Content-Encoding: gzip`, plain body:
  HAPI-0308), `-e` (`Content-Encoding: GZIP`, plain body: names `[[a, b]]`),
  recordable; `-d` is also a differential case (the error precedes handler
  selection); `-f` (`POST /fhir/_history?a=1`, body
  `\uFEFFb=2`: `[[a, b]]`), `-g` (`GET /fhir/$foo??a=1`), `-h`
  (`POST /fhir/_history?a=1`, form body over 2 MB holding `b=2`), `-i`
  (`POST /fhir/_history?a=1`, `multipart/form-data` body: `[[a]]`),
  recorded

#### Scenario: [server.params.007] Content-Encoding suppresses form parsing

- **WHEN** a request carries a non-blank `Content-Encoding` header and is
  not a `GET` or `POST` with a non-blank query string
- **THEN** the map is the query string's alone, parsed as
  server.params.001, or empty when the query is blank; the body is not read
  for parameters
- **AND** oracle: server-probe, cases `server.params.007-a`
  (`DELETE /fhir/Foo/1?a=1` with `Content-Encoding: gzip`), `-b`
  (`POST /fhir/_history` with a form body and `Content-Encoding`: names
  `[[]]`)

#### Scenario: [server.params.008] _elements values may not hold a colon

- **WHEN** any value of `_elements` contains `:` (`_elements=Patient:name`)
- **THEN** the answer is the OperationOutcome error
  `HAPI-0295: Invalid _elements value: "Patient:name"` with status `400`
- **AND** for `_elements:exclude` it is `HAPI-0296: Invalid _elements value: "<value>"`
- **AND** the whole value is quoted, not a comma-separated part of it
- **AND** oracle: differential, cases `server.params.008-a`, `-b`

#### Scenario: [server.params.009] parameter names are sanitised

- **WHEN** any parameter name holds `'`, `"`, `<`, `>`, a carriage return,
  a line feed or another character below U+0020
- **THEN** every name is rewritten as server.route.002 sanitises a path
  segment and the map is rebuilt from the rewritten names (inserted one by
  one, in the original map's iteration order), which changes the order
  HAPI-0303 and `${requestParameters}` print
- **AND** when two names rewrite to the same name (`?a%3C=1&a%26lt;=2`)
  the answer is an internal error (`500`) whose diagnostics is the
  `IllegalStateException` message `Duplicate key a&lt; (attempted merging values …)`,
  with `Connection: close` and the access line
  `ERROR - GET http://localhost:8080/fhir/OperationDefinition`, the Java
  array identities masked by the `java_identity_hash` rule (record
  `server.params.009-d`, the percent-encoded form; the duplicate of `-b`
  sends a raw `<`, which the embedded server rejects first,
  server.listen.006)
- **AND** a raw `<` in the query never reaches this scenario with the
  packaged configuration: cases `server.params.009-a`
  (`GET /fhir/OperationDefinition?a<b=1&c=2`) and `-b`
  (`?a<=1&a%26lt;=2`) record the embedded server's `400` page of
  server.listen.006, so they grade server.listen.006, not the sanitising
- **AND** oracle: server-probe, case `server.params.009-c`
  (`GET /fhir/$foo?a%0Ab=1&a%22c=2&d=3`: names sanitised, recorded); `-a`,
  `-b` (recorded, the container's rejection), `-d` (recorded)

### Requirement: Content negotiation

Frevo SHALL choose the response encoding, the response content type, the
pretty-printing mode and the transfer encoding of every FHIR response,
success or error, exactly as HAPI 8.12.0's `RestfulServerUtils` does, with
the one interim difference of `DEV-0039` (approved) for encodings other than
JSON.

#### Scenario: [server.negotiate.001] the _format parameter

- **WHEN** `_format` is `json`, `application/json`, `application/fhir+json`,
  `application/json+fhir`, `text/json`, or any of these followed by `;` and
  parameters (`application/fhir+json;charset=utf-8`), or one with a space in
  place of `+` (`application/fhir json`)
- **THEN** the response is JSON
- **AND** the match is exact and case-sensitive after the text before `;`
  is trimmed and spaces become `+`: `JSON` and `Application/json` are not
  recognised
- **AND** oracle: differential, cases `server.negotiate.001-a` to `-h`
  (`GET /fhir/metadata?_format=…`)

#### Scenario: [server.negotiate.002] the first recognised _format wins and an unrecognised one is ignored

- **WHEN** `_format` is repeated, or holds a value no encoding recognises
  (`_format=foo`, `_format=html/json` until `add-tester-ui`)
- **THEN** the first recognised value decides; when none is recognised the
  `Accept` header decides as if `_format` were absent
- **AND** an unrecognised `_format` is never an error
- **AND** oracle: differential, cases `server.negotiate.002-a`
  (`_format=foo&_format=json`), `-b` (`_format=foo` with
  `Accept: application/fhir+json`)

#### Scenario: [server.negotiate.003] _format beats Accept

- **WHEN** both `_format` and `Accept` name a recognised encoding
- **THEN** `_format` decides
- **AND** oracle: differential, case `server.negotiate.003-a`

#### Scenario: [server.negotiate.004] how Accept is read

- **WHEN** one or more `Accept` headers are present
- **THEN** each value is split on `,`; in each piece leading spaces are
  skipped, the media type runs to the first space or `;`, and the
  parameters after it are split on `;`; a `q` parameter is read as a Java
  `float` (negative becomes `0`; an unreadable `q` leaves `1.0`; `q=NaN`
  reads as NaN, which never wins a comparison, so that media type is never
  selected); other parameters are ignored
- **AND** a space ends the media type as `;` does, so
  `application/json q=0.5` reads `q=0.5` as a parameter; the `q` forms
  Java's `Float.parseFloat` reads beyond decimals and `NaN` (a `f` or `d`
  suffix, hexadecimal floats, `Infinity`) are read as Java reads them;
  with the tie between equal `q` values broken in favour of the
  preferred encoding (`RestfulServerUtils.java:609`), HAPI selects JSON for
  `q=0.5f` and `q=0x1p-1` against JSON's `q=0.6` (record `-i`: an
  unreadable `q` would leave `1.0` and select XML, so Java's float forms
  are confirmed); record `server.negotiate.004-h`
  (`application/fhir+xml q=0.5, application/fhir+json;q=0.5`) and the
  `q=Infinity` request of `-i` select JSON under either reading, so the
  space-as-separator reading stays UNVERIFIED (peripheral, no owed case
  added)
- **AND** a media type is recognised by server.negotiate.001's table plus
  `application/fhir+xml`, `application/xml+fhir`, `application/xml`,
  `text/xml`, `xml`, `application/x-turtle`, `application/fhir+turtle`,
  `text/turtle`, `ttl`, `rdf`, `application/fhir+ndjson`,
  `application/ndjson`, `text/ndjson`, `ndjson`; wildcards (`*/*`,
  `application/*`) and every other type are not recognised
- **AND** oracle: differential, cases `server.negotiate.004-a` to `-f`,
  `-g` (`Accept: application/fhir+xml;q=NaN, application/fhir+json;q=0.1`:
  JSON)

#### Scenario: [server.negotiate.005] the highest q wins, the default encoding wins ties

- **WHEN** several recognised media types are offered
- **THEN** the one with the greatest `q` is chosen; among equal `q` the
  first offered is kept unless a later one has the server's default
  encoding (`hapi.fhir.default_encoding`), which then replaces it
- **AND** `Accept: application/fhir+xml, application/fhir+json` with the
  default `JSON` selects JSON; with `default_encoding: XML` it selects XML
- **AND** oracle: differential, cases `server.negotiate.005-a` to `-c`

#### Scenario: [server.negotiate.006] q=0 is still selected

- **WHEN** the only recognised media type has `q=0`
  (`Accept: application/fhir+json;q=0`)
- **THEN** it is selected as any other: the response is JSON, not `406`
  (HAPI's behaviour; the specification difference is `DEV-0046`, approved)
- **AND** oracle: differential, case `server.negotiate.006-a`

#### Scenario: [server.negotiate.007] the request Content-Type is the next fallback

- **WHEN** neither `_format` nor `Accept` gives a recognised encoding and
  the request has a `Content-Type` that is recognised (even on a `GET`)
- **THEN** the encoding and its legacy form are taken from it: each
  `Content-Type` value is split on `,`, a piece starting with `;` is
  skipped, the rest of a piece is cut at `;` and trimmed, and the first
  recognised piece decides
- **AND** oracle: differential, cases `server.negotiate.007-a`
  (`Content-Type: application/json+fhir` → `application/json+fhir`), `-b`,
  `-c` (`Content-Type: ;x, text/plain, application/json+fhir`)

#### Scenario: [server.negotiate.008] the default encoding is the last fallback

- **WHEN** nothing above decides
- **THEN** the encoding is `hapi.fhir.default_encoding` (class default and
  packaged value `JSON`) with the current content type
  (`application/fhir+json`)
- **AND** `Accept: text/plain` or `Accept: */*` falls back this way
- **AND** oracle: differential, cases `server.negotiate.008-a` to `-c`

#### Scenario: [server.negotiate.009] the response content type

- **WHEN** JSON is chosen
- **THEN** `Content-Type` is `application/json+fhir;charset=UTF-8` when the
  deciding value was a legacy FHIR type (`application/json+fhir`, or its
  space form), and `application/fhir+json;charset=UTF-8` otherwise
  (`json`, `application/json`, `text/json`, the default)
- **AND** the spelling is exact: no space before `charset`, `UTF-8` in
  upper case
- **AND** oracle: differential, cases `server.negotiate.009-a` to `-d`

#### Scenario: [server.negotiate.010] _pretty

- **WHEN** `_pretty` is present
- **THEN** its first value decides: exactly `true` pretty-prints, every
  other value (`false`, `TRUE`, `1`, empty) does not, whatever `Accept`
  says
- **AND** oracle: differential, cases `server.negotiate.010-a` to `-d`

#### Scenario: [server.negotiate.011] the default pretty mode and Accept's pretty=true

- **WHEN** `_pretty` is absent
- **THEN** the response is pretty-printed when
  `hapi.fhir.default_pretty_print` is true (class default `true`) or when
  any `Accept` value contains the text `pretty=true` anywhere
- **AND** with `default_pretty_print: false` and no such `Accept` text it
  is compact
- **AND** oracle: differential, cases `server.negotiate.011-a`, `-b`;
  config-roundtrip plus a request, case `-c` (`default_pretty_print:
  false`), recordable

#### Scenario: [server.negotiate.012] the pretty JSON layout

- **WHEN** a JSON response is pretty-printed
- **THEN** its bytes follow HAPI's Jackson layout: an object opens with `{`,
  each member on its own line indented two spaces per level as
  `"name": value`, members separated by `,` at line end, the closing `}` on
  its own line at the parent's indent; an array is written inline as
  `[ v1, v2 ]` with one space inside each bracket and `, ` between values
  (an array of objects reads `[ {` … `}, {` … `} ]`); an empty object is
  `{ }` and an empty array `[ ]`; no trailing newline
- **AND** oracle: differential, cases `server.negotiate.012-a`
  (`GET /fhir/Foo/$a/$b`, HAPI-0299, pretty by default) and `-b`
  (`?_pretty=true`), bytes compared; server-probe for the CapabilityStatement
  in pretty form

#### Scenario: [server.negotiate.013] the compact JSON layout

- **WHEN** a JSON response is not pretty-printed
- **THEN** it has no whitespace outside strings and no trailing newline
- **AND** a control character inside a string is escaped as Jackson
  escapes it (`\u00XX`, upper-case hex, besides `\n`, `\r`, `\t`, `\b`,
  `\f`): `GET /fhir/OperationDefinition/a%2501?_pretty=false` is the
  compact `HAPI-2249: OperationDefinition/a\u0001` (record
  `server.negotiate.013-b`: the path token is sanitised after its first
  decoding, server.route.002, and the id's second decoding,
  server.route.017, puts U+0001 into the diagnostics); a control
  character with a hexadecimal letter is not recorded, so the case of the
  hex digits is UNVERIFIED (owed case `server.negotiate.013-c`, `a%251F`)
- **AND** member order is resource-definition order for every resource the
  server writes (model.bytes.005), not sorted
- **AND** oracle: differential, case `server.negotiate.013-a`
  (`GET /fhir/Foo/$a/$b?_pretty=false`); server-probe for the
  CapabilityStatement

#### Scenario: [server.negotiate.014] gzip

- **WHEN** the first `Accept-Encoding` header (later ones are ignored),
  trimmed and split on commas with surrounding whitespace, holds a piece
  exactly `gzip`
- **THEN** a successful FHIR response carries `Content-Encoding: gzip` and
  its body is the gzip compression of the bytes it would otherwise send
- **AND** `gzip;q=1`, `GZIP`, `x-gzip`, `*` and `deflate` alone do not
  compress
- **AND** `HEAD /fhir/metadata` with `Accept-Encoding: gzip` carries
  `Content-Encoding: gzip` and no body (record `server.negotiate.014-h-p`)
- **AND** an error response (server.error.*) is never compressed; a
  response that is neither a success nor an error is compressed or not as
  its call site passes `respondGzip` to `streamResponseAsResource`; no
  handler of this change writes one, and Frevo compresses `2xx` only
  (UNVERIFIED and not recordable in this change, since no request reaches
  such an answer; owed to the first change whose handler writes one)
- **AND** oracle: differential, cases `server.negotiate.014-a` to `-e`,
  `-f` (two headers, `gzip` only in the second: not compressed), compared
  after decompression plus the header

#### Scenario: [server.negotiate.015] XML, Turtle and NDJSON are answered in JSON until their writers exist

- **WHEN** the negotiation selects XML (`_format=xml`,
  `Accept: application/fhir+xml`, `default_encoding: XML`), RDF
  (`_format=ttl`) or NDJSON (`_format=ndjson`)
- **THEN** HAPI answers in XML, Turtle, or (for NDJSON) an XML body labelled
  `application/fhir+ndjson`; Frevo answers the same status with the JSON
  body and `Content-Type: application/fhir+json;charset=UTF-8`, pretty mode
  as server.negotiate.010-.011 decide (`DEV-0039`, approved)
- **AND** the negotiated encoding is still the one the access log prints
  (`${responseEncodingNoDefault}` `XML` or `RDF`, server.log.002)
- **AND** where such a request is part of a config-roundtrip case, its
  deviation is the request's, not the case's: the request carries
  `"deviation": "DEV-0039"` in the case's `requests.json` (read only by
  `crates/frevo-server/tests/startup.rs`; the runner sends only the wire
  keys), and the grader `format_by_dev0039` compares Frevo's answer with
  HAPI's recorded answer and access line, replacing only HAPI's
  `Content-Type` (after asserting it was `application/fhir+xml;…` or
  `application/x-turtle;…`) by `application/fhir+json;charset=UTF-8` and
  the UUID of `Content-Location` by the body's `id`; status, every other
  header and the access line are compared unchanged, and a case-level
  `deviation:` (which would take the whole case out of `frevo-config`'s
  judged binding) is not used (requests 0 and 3 of case
  `server.log.002-e`)
- **AND** oracle: differential, cases `server.negotiate.015-a` to `-d`,
  recorded and graded against `DEV-0039`'s documented result

#### Scenario: [server.negotiate.016] browser requests are answered in JSON until the highlighter exists

- **WHEN** the request is a `GET` whose highest-ranked `Accept` media type
  is `text/html`, with no `X-Requested-With` and no `Origin`, or uses
  `_format=html/json`, `html/xml`, `html/turtle`, `html` or `text/html`
- **THEN** HAPI answers with its response-highlighter HTML page; Frevo
  answers as if the HTML media types were absent (`DEV-0039`, approved)
- **AND** oracle: differential, cases `server.negotiate.016-a`, `-b`,
  recorded against `DEV-0039`

#### Scenario: [server.negotiate.017] errors are negotiated like successes

- **WHEN** a request ends in an error (server.error.*)
- **THEN** the OperationOutcome's encoding, content type and pretty mode
  are chosen by server.negotiate.001-.011 and .015, from the same request
- **AND** an error raised while the parameter map is built (stage 2: the
  malformed escape of server.params.003, the duplicate key of
  server.params.009) is negotiated with an empty parameter map: that
  request's `_format` and `_pretty` are ignored, and the headers and the
  defaults decide: `GET /fhir/metadata?a=%zz&_pretty=false` is `500`,
  pretty JSON, with
  `URLDecoder: Illegal hex characters in escape (%) pattern - Error at index 0 in: "zz"`
  (record `server.negotiate.017-c`)
- **AND** oracle: differential, cases `server.negotiate.017-a`
  (`GET /fhir/Foo/$a/$b?_format=application/json+fhir&_pretty=false`), `-b`
  (`GET /fhir/Foo/$a/$b` with `Accept: application/json`)

#### Scenario: [server.negotiate.018] Binary requests read Accept and Content-Type strictly

- **WHEN** the request's resource type is `Binary` (`GET /fhir/Binary`,
  answered by server.route.008 in this change)
- **THEN** `Accept` and the request `Content-Type` are matched against the
  strict table only: the resource content types of each encoding
  (`application/fhir+json`, `application/json+fhir`,
  `application/fhir+xml`, `application/xml+fhir`, `application/x-turtle`,
  `text/turtle`, `application/fhir+ndjson`) and their space forms, without
  the lenient additions (`application/json`, `text/json`,
  `application/xml`, `text/xml`, `application/fhir+turtle`,
  `application/ndjson`, `text/ndjson`) and the plain values (`json`, `xml`,
  `ttl`, `ndjson`, …)
  (`RestfulServerUtils.java:524-531`, `EncodingEnum.java:85-103`)
- **AND** `_format` is still read with the lenient table of
  server.negotiate.001
- **AND** so `GET /fhir/Binary` with `Accept: application/xml` falls back
  to the default (`${responseEncodingNoDefault}` empty), where
  `GET /fhir/Foo` with the same header selects XML
- **AND** the records agree: `Accept: application/xml` and
  `Content-Type: text/json` give the JSON OperationOutcome (records
  `server.negotiate.018-a`, `-b`), `_format=application/xml` gives XML in
  HAPI (record `-c`, graded as `-a` under `DEV-0039`)
- **AND** oracle: differential with the access line, cases
  `server.negotiate.018-a` (`GET /fhir/Binary`, `Accept: application/xml`),
  `-b` (`GET /fhir/Binary`, `Content-Type: text/json`), `-c`
  (`GET /fhir/Binary?_format=application/xml`), recorded

### Requirement: Response headers

Frevo SHALL add to every response its FHIR server writes the headers HAPI's
`RestfulServer` adds, and no others beyond the transport's.

#### Scenario: [server.header.001] X-Powered-By

- **WHEN** the FHIR server writes a response body (success or error)
- **THEN** it carries one `X-Powered-By` header; HAPI's value is
  `HAPI FHIR 8.12.0 REST Server (FHIR Server; FHIR 4.0.1/R4)` and Frevo's
  is `Frevo <version> REST Server (FHIR Server; FHIR 4.0.1/R4)`, `<version>`
  the `frevo` package version (`DEV-0040`, approved)
- **AND** CORS preflights and rejections (server.cors.004, .005) and paths
  outside the FHIR base (server.listen.003) carry none
- **AND** oracle: differential, every case, with the substitution of
  `DEV-0040` (server.oracle.001)

#### Scenario: [server.header.002] a valid X-Request-ID is echoed

- **WHEN** the request's first `X-Request-ID` header (any case) is
  non-blank and every character is a letter or digit (Java
  `Character.isLetterOrDigit`, header bytes read as ISO-8859-1, so `é`
  counts) or one of `.`, `-`, `_` and space
- **THEN** the response carries `X-Request-ID` with that exact value
- **AND** HAPI names the response header after the request's own key as
  the container reports it (lower case), so an echoed id is sent as
  `x-request-id` and a generated one (server.header.003) as
  `X-Request-ID` (record; header names are compared ignoring case,
  `header_name_case`); Frevo's HTTP layer writes every header name in
  lower case (`DEV-0049`, approved), which the `header_name_case` rule
  hides from the oracle; server.oracle.001 cites it as that rule's
  reason
- **AND** "letter or digit" for a character above U+007F is
  `Character.isLetterOrDigit` over ISO-8859-1 (`ª`, `µ`, `º`, `À`-`Ö`,
  `Ø`-`ö`, `ø`-`ÿ` are letters; `×`, `÷` are not): the id `ªµºÀÖØöøÿ` is
  echoed (record `server.header.002-c`) and `a×b÷` is replaced by a
  generated id (record `-d`)
- **AND** oracle: differential, cases `server.header.002-a` (`abc-1.2_3 4`),
  `-b` (lower-case header name), compared exactly

#### Scenario: [server.header.003] otherwise a request id is generated

- **WHEN** the header is absent, blank, or holds any other character
  (`a/b`, `a:b`)
- **THEN** the response carries `X-Request-ID` with 16 characters drawn
  uniformly from `A`-`Z`, `a`-`z`, `0`-`9`, new for each request
- **AND** should the operating system's random source fail, Frevo still
  generates an id of that form, from a clock and a counter (design.md
  section 4); HAPI has no such path
- **AND** oracle: differential, cases `server.header.003-a` to `-c`, the
  value checked against `^[A-Za-z0-9]{16}$` (server.oracle.001)

#### Scenario: [server.header.004] the request id is on every FHIR response

- **WHEN** the FHIR server writes any response body
- **THEN** `X-Request-ID` is present, the same id that the access log's
  `${requestId}` prints (server.log.002)
- **AND** a CORS preflight or rejection carries none
- **AND** oracle: differential and access-log

#### Scenario: [server.header.005] no other FHIR headers in this change

- **WHEN** any response of this change is written
- **THEN** besides `Content-Type`, `Content-Encoding` (server.negotiate.014),
  `X-Powered-By`, `X-Request-ID`, the CORS headers (server.cors.*) and the
  transport's own (`Date`, `Content-Length` or `Transfer-Encoding`,
  `Connection`, `Keep-Alive`), `Content-Location` on a CapabilityStatement
  response (server.header.006) and `Server` when `server.server-header` is
  set (server.listen.013), no header is sent: no `ETag`, `Last-Modified`,
  `Location`, `Allow`, and no `Server` by default
- **AND** the embedded server's own answers (server.listen.006-.008, the
  `TRACE`, `CONNECT` and unknown-method answers of server.route.013, the
  redirect of server.listen.014) carry the headers their records hold,
  `Allow` on `TRACE` included
- **AND** oracle: differential, every case (header sets compared by
  server.oracle.001)

#### Scenario: [server.header.006] Content-Location on a CapabilityStatement response

- **WHEN** `GET` or `HEAD /fhir/metadata`, or `OPTIONS /fhir`, is answered
  with a CapabilityStatement (from the cache or not)
- **THEN** the response carries
  `Content-Location: <base>/CapabilityStatement/<id>`, `<id>` the body's
  `id` and `<base>` the server base of **this** request
  (server.address.*, trailing `/` removed), which can differ from the
  cached `implementation.url` (server.metadata.016)
- **AND** an error response carries none
- **AND** oracle: differential (header present; the suffix after each
  side's own base compared, the UUID tied to the body's `id` by the
  `content_location_capability` rule of server.oracle.001); server-probe,
  cases `server.header.006-a` (fixed `Host`, base compared exactly), `-b`
  (two fixed hosts within the cache window)

### Requirement: Error responses

Frevo SHALL turn every error of request processing into HAPI 8.12.0's
OperationOutcome response, with HAPI's status, issue and diagnostics.

#### Scenario: [server.error.001] the OperationOutcome of a HAPI error

- **WHEN** processing ends with an error this specification names by its
  `HAPI-nnnn` code
- **THEN** the body is an OperationOutcome with one issue: `severity`
  `error`, `code` `processing`, `diagnostics` the message including its
  `HAPI-nnnn: ` prefix; no `id`, `meta`, `text` or `details`
- **AND** the error of server.route.011 is the one exception (its own
  issue, server.route.011)
- **AND** a HAPI error with no OperationOutcome of its own that carries
  additional messages (`BaseServerResponseException.getAdditionalMessages`)
  has one more issue per message after its own, each `severity` `error`,
  `code` `processing`, `diagnostics` the message; the loop is inside the
  `oo == null` branch of `createOperationOutcome`
  (`ExceptionHandlingInterceptor.java:181`, `:198-205`), so an error that
  carries its own OperationOutcome keeps that OperationOutcome unchanged,
  and an exception that is not a HAPI error gets no extra issue; no error
  of this change carries additional messages, so this is graded by a unit
  test covering the three cases
- **AND** oracle: differential and server-probe, every error case

#### Scenario: [server.error.002] statuses

- **WHEN** an error occurs
- **THEN** its status is the one its scenario states: `400` (invalid
  request), `404` (unknown resource type, unknown OperationDefinition),
  `405` (`/metadata` verb), `500` (internal)
- **AND** oracle: differential and server-probe

#### Scenario: [server.error.003] an internal error

- **WHEN** processing fails for a reason that is not a HAPI request error
  (server.params.003, server.address.006)
- **THEN** the status is `500` and the diagnostics is the underlying
  exception's message, with no class-name prefix (HAPI wraps it in an
  `InternalErrorException` whose message is the cause's `getMessage()`,
  and builds the issue from the original exception's `getMessage()`)
- **AND** the access log's `${exceptionMessage}` is the same message
- **AND** oracle: differential, the cases of server.params.003 and
  server.route.017; server-probe, the cases of server.address.006

#### Scenario: [server.error.007] an internal error with no message

- **WHEN** an internal error's exception has no message (as an escaped
  `StackOverflowError` has none)
- **THEN** the status is `500` and the OperationOutcome's one issue has
  `severity` `error` and `code` `processing` and no `diagnostics`
- **AND** in this change no request reaches this case; it is specified for
  the later changes whose handlers can throw, and tested in-process
- **AND** oracle: unit test of `frevo-server` (an injected failing handler)

#### Scenario: [server.error.004] the headers of an error response

- **WHEN** an error response is written
- **THEN** it carries the negotiated `Content-Type` (server.negotiate.017),
  `X-Powered-By`, `X-Request-ID`, and the CORS headers already set for the
  request (server.cors.012), and never `Content-Encoding`
- **AND** more generally every header set on the response before the error
  is kept except `Content-Encoding` (`resetOutputStreamIfPossible`,
  `ExceptionHandlingInterceptor.java:129-145`); in this change the headers
  above are the only ones a request can have set
- **AND** oracle: differential

#### Scenario: [server.error.005] _summary and _elements do not shape an error

- **WHEN** a failing request carries `_summary` or `_elements` (without a
  colon, server.params.008)
- **THEN** the OperationOutcome is written whole
- **AND** oracle: differential, cases `server.error.005-a`
  (`GET /fhir/Foo/$a/$b?_summary=count`), `-b` (the same with
  `?_elements=id`)

#### Scenario: [server.error.006] no narrative on an error OperationOutcome

- **WHEN** `hapi.fhir.narrative_enabled` is `false` (the packaged value)
- **THEN** the OperationOutcome has no `text`
- **AND** when it is `true` HAPI adds a generated narrative; Frevo does not
  until `add-narrative` (`DEV-0045`, approved)
- **AND** oracle: differential (packaged); config-roundtrip plus a request
  for `true`, recorded against `DEV-0045`

#### Scenario: [server.error.008] a parser error is a 400

- **WHEN** processing fails with a parser error (HAPI's
  `DataFormatException`, as a malformed resource body raises)
- **THEN** it is converted to an `InvalidRequestException` with status
  `400` (`ExceptionHandlingInterceptor.preProcessOutgoingException`,
  `ExceptionHandlingInterceptor.java:153-156`), and the OperationOutcome
  has one issue, `severity` `error`, `code` `processing`, `diagnostics` the
  parser error's message (its own `HAPI-nnnn: ` prefix included)
- **AND** in this change no request parses a resource; it is specified for
  the later changes whose handlers parse bodies, and tested in-process
- **AND** oracle: unit test of `frevo-server` (an injected handler that
  fails with a parser error)

### Requirement: CapabilityStatement generated from the wiring

Frevo SHALL answer `GET <base>/metadata`, `HEAD <base>/metadata` and
`OPTIONS <base>` with the CapabilityStatement HAPI 8.12.0's
`JpaCapabilityStatementProvider` generates for a `RestfulServer` holding
exactly the providers and interceptors Frevo has wired, with HAPI's caching,
so that each later change extends it only by wiring more.

#### Scenario: [server.metadata.003] only what is wired is declared

- **WHEN** the CapabilityStatement is generated in this change
- **THEN** `rest` has one entry with `mode` `server` and one `resource`,
  `OperationDefinition` (server.metadata.014); it has no `interaction`,
  `operation`, `searchParam` or `compartment` at the `rest` level, and the
  statement has no `instantiates`
- **AND** for each later change, a resource, interaction, search parameter
  or operation appears exactly when that change wires it, as HAPI's
  provider derives it from the bindings
- **AND** server.metadata.002 (modified above) states the same for the
  minimal wiring
- **AND** oracle: server-probe, case `server.metadata.003-a`

#### Scenario: [server.metadata.004] the document

- **WHEN** `GET /fhir/metadata` is answered with the packaged configuration
- **THEN** the body is a CapabilityStatement whose members are, in this
  order: `resourceType`, `id`, `text`, `name` (`RestServer`), `status`
  (`active`), `date`, `publisher` (`Not provided`), `kind` (`instance`),
  `software` (`name`, `version`), `implementation` (`description`, `url`),
  `fhirVersion` (`4.0.1`), `format`, `patchFormat`, `rest`
- **AND** no other member is present (no `url`, `version`, `title`,
  `contact`, `description`, `copyright`, `implementationGuide`,
  `messaging`, `document`)
- **AND** oracle: server-probe, case `server.metadata.004-a`, compared
  whole after server.oracle.002's masks

#### Scenario: [server.metadata.005] the id

- **WHEN** a CapabilityStatement is generated
- **THEN** its `id` is a new random version-4 UUID in lower-case hex with
  hyphens
- **AND** every response served from the cache (server.metadata.015)
  carries the same `id` as the response that generated it
- **AND** oracle: server-probe (the id masked, but checked against the UUID
  pattern and for equality across cached responses)

#### Scenario: [server.metadata.006] text and the server name

- **WHEN** a CapabilityStatement is generated
- **THEN** `text.status` is `generated` and `text.div` is
  `<div xmlns="http://www.w3.org/1999/xhtml">NAME</div>`, NAME the server
  name: HAPI's is `HAPI FHIR Server`, Frevo's is `Frevo` (`DEV-0040`,
  proposed)
- **AND** the div is not affected by `hapi.fhir.narrative_enabled`
- **AND** oracle: server-probe, with `DEV-0040`'s substitution

#### Scenario: [server.metadata.007] the date

- **WHEN** a CapabilityStatement is generated
- **THEN** `date` is the constant `2026-10-02T19:32:18Z`, identical in every
  generation: HAPI's `RestfulServer.createConfiguration` reads the
  `Build-Time` attribute of the `/META-INF/MANIFEST.MF` its class loader
  finds and sets it as the conformance date through `new InstantDt(value)`,
  which keeps the attribute's second precision and `Z`; the pinned image
  supplies that manifest, so the generation-time fallback of HAPI's
  provider never applies
- **AND** Frevo writes the same constant in the same form (second
  precision, `Z`), independent of the process time zone and of when it was
  built or started; whether Frevo should write its own build time instead
  is an open question for the owner (proposal.md "Decisions needed from the
  owner", item 11), which would need a deviation and a normalisation rule
- **AND** oracle: server-probe, case `server.metadata.007-a` (two
  generations 61 s apart, `Cache-Control: no-cache`), compared without the
  `capability_date` rule, so the value is compared exactly; every other
  CapabilityStatement case masks it by `capability_date` after a format
  check (server.oracle.002)

#### Scenario: [server.metadata.008] publisher, status, kind, fhirVersion

- **WHEN** a CapabilityStatement is generated
- **THEN** `publisher` is `Not provided`, `status` `active`, `kind`
  `instance`, `fhirVersion` `4.0.1`
- **AND** oracle: server-probe

#### Scenario: [server.metadata.009] software

- **WHEN** a CapabilityStatement is generated
- **THEN** `software.name` is the server name (server.metadata.006) and
  `software.version` the server version: HAPI's are `HAPI FHIR Server` and
  `8.12.0`, Frevo's `Frevo` and the `frevo` package version (`DEV-0040`,
  proposed)
- **AND** oracle: server-probe, with `DEV-0040`'s substitution

#### Scenario: [server.metadata.010] implementation

- **WHEN** a CapabilityStatement is generated
- **THEN** `implementation.description` is HAPI's `HAPI FHIR R4 Server`
  and Frevo's `Frevo R4 Server` (`DEV-0040`, approved), and
  `implementation.url` is the server base of the generating request
  (server.address.*)
- **AND** oracle: server-probe, with `DEV-0040`'s substitution

#### Scenario: [server.metadata.011] no copyright and no bulk-data declaration

- **WHEN** a CapabilityStatement is generated in this change
- **THEN** there is no `copyright` (the starter sets none) and no
  `instantiates` (no `$export` is wired; `add-bulk-export` adds
  `http://hl7.org/fhir/uv/bulkdata/CapabilityStatement/bulk-data` when it
  wires one)
- **AND** oracle: server-probe

#### Scenario: [server.metadata.012] format

- **WHEN** a CapabilityStatement is generated
- **THEN** HAPI's `format` lists `application/fhir+xml`, `xml`,
  `application/fhir+json`, `json`, then the Turtle pair
  `application/x-turtle`, `ttl` if HAPI's image supports RDF, then the
  response highlighter's `html/xml`, `html/json` (and `html/turtle`) as the
  record holds; Frevo's lists `application/fhir+json`, `json` only, the
  encodings it writes (`DEV-0039`, approved)
- **AND** oracle: server-probe, recorded against `DEV-0039`; HAPI's exact
  list is the record's

#### Scenario: [server.metadata.013] patchFormat

- **WHEN** a CapabilityStatement is generated
- **THEN** `patchFormat` is `application/fhir+json`, `application/fhir+xml`,
  `application/json-patch+json`, `application/xml-patch+xml`, in that
  order, whether or not any patch is wired (`JpaCapabilityStatementProvider`
  adds them unconditionally)
- **AND** oracle: server-probe

#### Scenario: [server.metadata.014] the OperationDefinition entry

- **WHEN** a CapabilityStatement is generated in this change
- **THEN** `rest[0].resource[0]` has `type` `OperationDefinition`, `profile`
  `http://hl7.org/fhir/StructureDefinition/OperationDefinition`,
  `interaction` `[{"code":"read"}]`, `versioning`
  `versioned-update`, `conditionalDelete` `single` (or `multiple` when
  `hapi.fhir.allow_multiple_delete` is `true`), and `searchParam`
- **AND** `searchParam` holds exactly the JPA search-parameter registry's
  active parameters for `OperationDefinition` (no search method is wired,
  so HAPI's `_`-prefixed gap-fill from search bindings, and with it
  `filter_search_enabled`, has no effect), each with `name`, `type`,
  `documentation` (the description, relative URLs made absolute as HAPI's
  `transformRelativeUrls` does) and `definition`, in the iteration order of
  a `java.util.HashMap` copy of the registry's map keyed by parameter name
  (`ResourceSearchParams.makeCopy`: the copy rule of server.params.004),
  names of one bucket in the registry's insertion order (the registry map
  is itself a `HashMap` pre-sized with `new HashMap<>(myMap.size())`,
  `ResourceSearchParams.java:66` in `toFilteredForContext`, and doubled
  while its count exceeds three quarters of the table; with no parameter
  filtered out, as in the record, its final table equals the copy's
  `tableSizeFor(ceil(n / 0.75))`, so the copy meets each bucket's names in
  that order)
- **AND** the registry's insertion order is the order in which
  `ReadOnlySearchParamCache` reads the structures jar's
  `sp/search-parameters.json` bundle, which is not in `reference/`; Frevo
  models it as: the parameters whose bases include `Resource` or
  `DomainResource` first, then the others by their first declared base,
  each group by code. This reproduces the record's four bucket collisions
  (`code`/`instance`, `_lastUpdated`/`jurisdiction`, `title`/`type`,
  `status`/`base`, case `-a`); it is UNVERIFIED for every other resource
  type, each of which records its own list when a later change wires it
  (not recordable in this change: no other type is wired)
- **AND** the registry holds the package's parameters that declare an
  expression: `_text`, `_content` and `_query`, which declare none, are
  absent (case `-a` lists 28 parameters: `date`, `code`, `instance`,
  `context-type-value`, `_lastUpdated`, `jurisdiction`, `description`,
  `context-type`, `title`, `type`, `context-quantity`, `output-profile`,
  `context`, `context-type-quantity`, `kind`, `_security`, `version`,
  `url`, `input-profile`, `system`, `_profile`, `_tag`, `name`,
  `publisher`, `_source`, `_id`, `status`, `base`, in that order);
  UNVERIFIED beyond `OperationDefinition`, and not recordable in this
  change, for the same reason
- **AND** each `documentation` equals the package's
  `SearchParameter.description` after `transformRelativeUrls` for all 28
  (case `-a`); other types are UNVERIFIED and not recordable in this
  change (no other type is wired); each later change records its own
- **AND** there is no `supportedProfile` member (cases `-a`, `-b`): HAPI
  lists, sorted, the URLs of the resource-kind StructureDefinitions on
  `OperationDefinition` whose base is not `DomainResource` or `Resource`,
  among those the validation-support chain's
  `fetchAllNonBaseStructureDefinitions()` returns, and omits the member
  when that list is empty
- **AND** whether the R4 core package contributes any URL to that list, for
  any type, is UNVERIFIED: the core package's
  `DefaultProfileValidationSupportBundleStrategy.fetchAllNonBaseStructureDefinitions`
  returns `null` (`DefaultProfileValidationSupportBundleStrategy.java:175-177`)
  and `ValidationSupportChain`, which combines the chain's answers, is not
  in `reference/`. For `OperationDefinition` the answer is the same either
  way (the package has no such StructureDefinition on it). Frevo's
  generated core-profile table applies HAPI's rule to the package (a
  StructureDefinition with no `baseDefinition`, `Resource` itself, is kept
  under the key `Resource`, unobservable while no `rest.resource` has that
  type); a later change that wires another resource type records that
  type's `supportedProfile` first, and the record decides whether the
  table is used (not recordable in this change: no other type is wired)
- **AND** there is no resource-count extension (no resources are stored in
  this change)
- **AND** oracle: server-probe, cases `server.metadata.014-a` (packaged),
  `-b` (`allow_multiple_delete: true`)

#### Scenario: [server.metadata.015] the 60-second cache

- **WHEN** a CapabilityStatement has been generated and stored
- **THEN** every `GET`/`HEAD /metadata` and `OPTIONS` root request within 60
  seconds of its storing is answered with it unchanged (same `id`, `date`,
  `implementation.url`)
- **AND** the first such request after the 60 seconds is still answered
  with the stored statement and starts a regeneration in the background,
  whose result replaces it; requests after that see the new one
- **AND** the first request after start-up generates synchronously
- **AND** HAPI's expiry check and reset are not atomic
  (`ConformanceMethodBinding.java:151-153`), and its executor has one
  thread, a queue of one and `DiscardOldestPolicy`
  (`ConformanceMethodBinding.java:89-96`), so two requests that find the
  statement expired at once can both submit a regeneration and the later
  one's base can win; Frevo starts one regeneration, for the base of the
  request that reset the expiry. Observable only with concurrent stale
  requests from different bases; UNVERIFIED, and not recordable
  deterministically: it depends on the timing of a race inside HAPI
- **AND** HAPI's background regeneration reads the server base from the
  triggering request after that request's answer was sent; Frevo captures
  the request's server base when it starts the regeneration. Case `-b`
  agrees for one client; a recycled request answering differently is
  UNVERIFIED, and not recordable deterministically (it depends on when
  Tomcat recycles the request object)
- **AND** the cache period (`@Metadata(cacheMillis)`) and HAPI's test mode
  (`HapiSystemProperties.isTestModeEnabled()`, which turns the cache off)
  are not configurable in the starter, and are not in Frevo
- **AND** oracle: server-probe, cases `server.metadata.015-a` (two requests
  within a second), `-b` (across the expiry; harness waits 61 s); HAPI's
  `CapabilityStatementCacheR4Test` cross-checks

#### Scenario: [server.metadata.016] the cache keeps the generating request's base

- **WHEN** two requests with different server bases (different `Host`, or
  different forwarded headers under server.address.003) arrive within the
  cache window
- **THEN** both receive the `implementation.url` of whichever generated the
  stored statement, while each response's `Content-Location` uses its own
  base (server.header.006) (HAPI's behaviour, matched; the hazard is `DEBT-0033`,
  proposed)
- **AND** oracle: server-probe, case `server.metadata.016-a`

#### Scenario: [server.metadata.017] Cache-Control: no-cache regenerates

- **WHEN** a request carries `Cache-Control` with a comma-separated piece
  that is exactly `no-cache` after trimming
- **THEN** a new statement is generated for it (new `id`, its own base) and
  stored, restarting the 60 seconds
- **AND** `no-store`, `No-Cache` and `max-age=0` do not bypass the cache
- **AND** oracle: server-probe, cases `server.metadata.017-a` to `-c`

#### Scenario: [server.metadata.018] HEAD /metadata

- **WHEN** `HEAD /fhir/metadata` is requested
- **THEN** the status and headers are those of `GET` and no body is sent
- **AND** it uses and fills the cache as `GET` does
- **AND** oracle: differential, case `server.metadata.018-a`

#### Scenario: [server.metadata.019] parameters on /metadata

- **WHEN** `/metadata` is requested with `_format` or `_pretty`
- **THEN** they apply (server.negotiate.*)
- **AND** `_summary`, `_elements` and `_narrative` are ignored by Frevo
  until `add-store-crud`, where HAPI applies them (`DEV-0045`, approved)
- **AND** any other parameter is ignored
- **AND** oracle: differential, cases `server.metadata.019-a` to `-c`

### Requirement: The server base

Frevo SHALL compute the server base of a request, which in this change is
observable as `implementation.url`, with the strategy the starter selects:
`hapi.fhir.server_address` when non-empty, else the forwarded-header
strategy when `hapi.fhir.use_apache_address_strategy` is `true`, else the
incoming request.

#### Scenario: [server.address.001] from the incoming request

- **WHEN** `server_address` is unset or empty and
  `use_apache_address_strategy` is `false` (both packaged defaults)
- **THEN** the base is the request URL (as the embedded server rebuilds it
  from the scheme, the `Host` header's host and its port, the port omitted
  when it is the scheme's default, so `Host: example.org:80` gives
  `http://example.org`; with no `Host`, the host is Tomcat's local name
  `localhost` and the port the connector's local port, not the
  listener's bound address: an HTTP/1.0 request with no `Host` gives
  `Content-Location: http://localhost:8080/fhir/CapabilityStatement/<id>`
  and `Connection: close` (record `server.address.001-i`, server-probe,
  graded with Frevo listening on port 8080), and Frevo writes the same,
  `localhost` with its listening port)
  followed by the raw request path, cut at the end of the first occurrence
  of `/fhir/` (or, failing that, `/fhir`) after the authority, with one
  trailing `/` removed (`IncomingRequestAddressStrategy`,
  `RestfulServer.getServerBaseForRequest`)
- **AND** so it is `http://localhost:8080/fhir` and
  `http://example.org/ctx/fhir` in the ordinary cases, but
  `http://host/fhir` (not `…/fhir/fhir`) with `context-path: /fhir`,
  `http://host/a/fhir` with `context-path: /a/fhir`, and it includes any
  path parameter of the raw path (`/ctx;x=1/fhir` keeps `;x=1`)
- **AND** `Forwarded` and `X-Forwarded-*` headers are ignored unless the
  forwarded-header valve is active (server.address.007), in which case the
  request URL above is the one the valve has rewritten (server.address.008)
- **AND** oracle: server-probe, cases `server.address.001-a` to `-c`, `-d`
  (`Host: example.org:80`), `-e` (`Host: example.org:8080`);
  config-roundtrip plus requests, cases `-f` (`context-path: /fhir`), `-g`
  (`context-path: /a/fhir`), `-h` (`/ctx;x=1/fhir/metadata` with
  `context-path: /ctx`), recordable

#### Scenario: [server.address.002] hapi.fhir.server_address

- **WHEN** `server_address` is a non-empty string
- **THEN** the base is that string exactly as bound, with no trailing-slash
  removal or validation, whatever the request's headers
- **AND** oracle: server-probe, cases `server.address.002-a`
  (`http://fhir.example.org/fhir/`), `-b` (`not a url`)

#### Scenario: [server.address.003] the forwarded-header strategy

- **WHEN** `use_apache_address_strategy` is `true` and `server_address` is
  unset or empty
- **THEN** the base is the request URL adapted as Spring Framework 6.2.19's
  `ForwardedHeaderUtils` adapts it (the `Forwarded` header's first element
  `proto`, `host`, `for`-independent; else `X-Forwarded-Host` first value,
  `X-Forwarded-Port`, `X-Forwarded-Proto`, `X-Forwarded-Ssl`), its query
  removed and its path replaced by `X-Forwarded-Prefix` when present
  (exactly, so `/fhir` is not appended) or else the request's base path
- **AND** when `X-Forwarded-Host` is present and `X-Forwarded-Proto` is not,
  the scheme is `https` if `use_apache_address_strategy_https` is `true`
  and `http` otherwise
- **AND** when Spring's `ServletServerHttpRequest.getURI` cannot build a
  URI from the request (`Could not resolve HttpServletRequest as URI`), the
  request is an internal error (server.error.003); Frevo models this for
  path characters only
- **AND** a `Host` header Tomcat's parser refuses never reaches a URI
  construction: Tomcat answers it itself, before the FHIR server, with
  `400`, `Content-Type: text/html;charset=utf-8`, `Content-Language: en`,
  `Content-Length`, `Connection: close` and its page titled
  `HTTP Status 400 – Bad Request` (as server.listen.006's), with no FHIR
  header and no access line, and writes the `INFO` line
  `o.apache.coyote.http11.Http11Processor : The host [a_b] is not valid`
  with the "Note:" line and `java.lang.IllegalArgumentException: The character [_] is never valid in a domain name.`
  (record `server.address.003-h`, `Host: a_b`; Frevo writes no such line,
  server.log.010). Tomcat's `Host` grammar is approximated (labels of
  letters, digits and `-` separated by `.`, or a bracketed IPv6 literal);
  its other refused forms are UNVERIFIED (owed case
  `server.address.003-i`, `Host: a..b`, peripheral): Frevo's check covers
  the characters only, so valid characters in an arrangement Tomcat may
  refuse (`a..b`) pass it (debt candidate `DEBT-0043`, proposed, register-entries.md section 5,
  item 10)
- **AND** oracle: server-probe, cases `server.address.003-a` to `-g`
  (each header alone, host with port, prefix, the https flag, `Forwarded`)

#### Scenario: [server.address.004] forwarded headers are trusted from any client

- **WHEN** the forwarded-header strategy is selected
- **THEN** any client's `X-Forwarded-Host` decides the base it sees, and,
  through server.metadata.016, the base other clients see during the cache
  window (HAPI's behaviour, matched; the hazard is `DEBT-0036`, approved)
- **AND** oracle: server-probe, case `server.address.004-a`

#### Scenario: [server.address.005] server_address wins

- **WHEN** both `server_address` is non-empty and
  `use_apache_address_strategy` is `true`
- **THEN** server.address.002 applies
- **AND** oracle: server-probe, case `server.address.005-a`

#### Scenario: [server.address.006] an unreadable forwarded port fails every request

- **WHEN** the forwarded-header strategy is selected and
  `X-Forwarded-Port` (or a `Forwarded` host's port) is not a number
- **THEN** every FHIR request, not only `/metadata`, is an internal error
  (server.error.003) whose diagnostics is
  `Failed to parse a port from "forwarded"-type headers.`
  as the record holds
- **AND** Frevo's model of this answer writes `Content-Type` last, with
  `;charset=UTF-8`, which assumes that Spring Boot's character-encoding
  filter (`force-request`) ran before the failure; the request of `-b`
  with its own `Content-Type: text/plain` gives the same headers in the
  same order (record `server.address.006-c`)
- **AND** oracle: server-probe, cases `server.address.006-a` (`/metadata`),
  `-b` (`/Foo`)

#### Scenario: [server.address.007] when the forwarded-header valve is active

- **WHEN** Frevo starts
- **THEN** the forwarded-header valve (HAPI's Tomcat `RemoteIpValve`, as
  `TomcatWebServerFactoryCustomizer.customizeRemoteIpValve` installs it) is
  active exactly when `server.tomcat.remoteip.protocol-header` or
  `server.tomcat.remoteip.remote-ip-header` has text, or
  `server.forward-headers-strategy` is `native`, or that strategy is unset
  and a cloud platform other than none is active
- **AND** `forward-headers-strategy: none` keeps the valve off unless a
  `remoteip.*` header key with text (`protocol-header`, `remote-ip-header`)
  turns it on
- **AND** the active cloud platform is decided as `CloudPlatform.getActive`
  decides it, against the application's full environment after every
  configuration file has loaded (not only the sources config.profile.019
  reads before any file):
  - when `spring.main.cloud-platform` has any value, set in any source, the
    platform is the constant whose name equals it ignoring case
    (`kubernetes`, `CLOUD_FOUNDRY`, `azure_app_service`, `none`) and there
    is no detection; a value that names no constant (`foo`, the empty
    string, the hyphenated `cloud-foundry` or `azure-app-service`) gives no
    platform, so the valve stays off even with the Kubernetes variables set
  - when it has no value, the first platform detected in this order:
    Cloud Foundry (`VCAP_APPLICATION` or `VCAP_SERVICES` present in the
    environment), Heroku (`DYNO`), SAP (`HC_LANDSCAPE`), Nomad
    (`NOMAD_ALLOC_ID`), Kubernetes, Azure App Service (`WEBSITE_SITE_NAME`,
    `WEBSITE_INSTANCE_ID`, `WEBSITE_RESOURCE_GROUP` and `WEBSITE_SKU` all
    present); the full environment includes configuration files, so
    `DYNO: 1` written in `./application.yaml` selects Heroku
  - Kubernetes alone reads only the system environment: it is detected
    when both `KUBERNETES_SERVICE_HOST` and `KUBERNETES_SERVICE_PORT` are
    there, or any pair `<X>_SERVICE_HOST` and `<X>_SERVICE_PORT`
    (`DB_SERVICE_HOST` with `DB_SERVICE_PORT`)
  - every platform but none uses forward headers
- **AND** reading `spring.main.cloud-platform` resolves its placeholders
  strictly, so an unresolvable value (`${nope}`) fails HAPI's start in this
  check, not only in Actuator's read (F-23), with the output HAPI's record holds;
  Frevo fails the same way
- **AND** the detection is `frevo-config`'s existing implementation of
  `CloudPlatform` (config.profile.019), evaluated against the full
  environment; there is no second implementation
- **AND** the platform's effect on configuration documents
  (`spring.config.activate.on-cloud-platform`) is config.profile.014 and
  .028 to .032 of this change's `config` delta (`DEV-0031` item (3) retired
  by the owner on 2026-12-18). Those documents see the platform decided
  before any activated document is read, from the sources present before any
  file is read and the plain documents (config.profile.031), so it can differ
  from the valve's: `DYNO: 1` written in `./application.yaml` selects Heroku
  for the valve only
- **AND** oracle: config-roundtrip plus requests (a request from a client
  in an internal-proxy range carrying `X-Forwarded-Proto: https` and
  `X-Forwarded-Host: ext.example`, whose answer's `implementation.url`
  shows whether the valve is active), cases `server.address.007-a`
  (`KUBERNETES_SERVICE_HOST` and `_PORT` set), `-b` (only
  `KUBERNETES_SERVICE_HOST`), `-c` (`spring.main.cloud-platform:
  kubernetes`), `-d` (`cloud-platform: none` with the Kubernetes
  variables), `-e` (`remoteip.remote-ip-header: x-real-ip`), `-f`
  (`forward-headers-strategy: native`), `-g` (`forward-headers-strategy:
  none` with the Kubernetes variables), `-h` (`DYNO` in the environment),
  `-i` (`DB_SERVICE_HOST` with `DB_SERVICE_PORT`), `-j`
  (`cloud-platform: foo` with the Kubernetes variables), `-k`
  (`cloud-platform: ""` with them), `-l` (`cloud-platform: cloud-foundry`
  with them), `-m` (`DYNO: 1` in `./application.yaml`), `-n`
  (`cloud-platform: foo` in `./application.yaml` with the Kubernetes
  variables), `-o` (`forward-headers-strategy: none` with
  `remoteip.protocol-header: X-Forwarded-Proto`), `-p`
  (`spring.main.cloud-platform: ${nope}`), recordable

#### Scenario: [server.address.008] what the valve rewrites

- **WHEN** the valve is active and the client's address matches
  `server.tomcat.remoteip.internal-proxies` (default: the regular
  expression of `ServerProperties.Tomcat.Remoteip`, covering `10/8`,
  `192.168/16`, `169.254/16`, `127/8`, `100.64/10`, `172.16/12`, `::1`
  and the IPv6 link-local and unique-local ranges) or
  `server.tomcat.remoteip.trusted-proxies` (default none)
- **THEN** before any FHIR processing the request is rewritten as Tomcat
  10.1.54's `RemoteIpValve.invoke` rewrites it (the Tomcat version Spring
  Boot 3.5.14 pins, `reference/spring-boot/gradle.properties:24`; source
  read from the upstream tag, not vendored):
  - **remote address:** the values of every remote-IP header
    (`remote-ip-header`, default `X-Forwarded-For`) are joined and split on
    commas, then walked right to left: internal-proxy addresses are skipped,
    trusted-proxy addresses are collected, and the first other address is
    the remote address (or the leftmost value when all match); the
    remote-IP header is then rewritten to the addresses left of it, or
    removed when none is left, and `X-Forwarded-By` is set to the
    collected trusted proxies in their header order, followed last by the
    client's own address when the client matched `trusted-proxies` but not
    `internal-proxies` (`T,C` for one trusted hop `T` and client `C`), or
    removed when there are none; all of this only when a remote-IP header
    is present
  - both rewritten headers are joined with `,` and no space
    (`10.0.0.1,10.0.0.2`), whatever spacing the request used
  - **scheme and port, only when the protocol header is present**
    (`protocol-header`, default `X-Forwarded-Proto`): `https` and secure
    when its value equals `protocol-header-https-value` (default `https`)
    ignoring case (for a comma-separated value, when every part does),
    else `http`; the server port is then the `port-header` value
    (default `X-Forwarded-Port`) when present and an integer, else `443`
    or `80` for that scheme
  - **without the protocol header** scheme, secure flag and port are left
    as they were, and `X-Forwarded-Port` alone changes nothing
  - **server name:** from `host-header` (default `X-Forwarded-Host`) when
    present and parsable, with any `:port` dropped; the port does not come
    from it
- **AND** the rewritten values are what the server base
  (server.address.001, and under server.address.003 the request URL
  `ForwardedHeaderUtils` then adapts), `implementation.url`,
  `Content-Location` (server.header.006), the CORS same-origin test
  (server.cors.002) and the access log's `${remoteAddr}`, `${requestUrl}`
  and `${requestHeader.x-forwarded-for}` / `${requestHeader.x-forwarded-by}`
  (server.log.002) see; the context-root redirect (server.listen.014) is
  sent before the valve runs and does not see them
- **AND** `internal-proxies` and `trusted-proxies` are Java regular
  expressions matched against the whole address; Frevo translates the
  `\p{…}` POSIX classes and possessive quantifiers to its own regular
  expressions; any other construct only Java accepts (lookaround,
  backreferences) does not compile in Frevo and then matches nothing, where
  HAPI matches it, or fails to start with a `PatternSyntaxException` when
  Java refuses it too. HAPI matches a lookahead pattern:
  `internal-proxies: '(?=127\.)127\.0\.0\.1'` applies the valve
  (record `server.address.008-j`: `remote[203.0.113.9]`,
  `url[https://ext.example/fhir/metadata]`); Frevo must match such
  patterns as Java does (tasks.md task 31)
- **AND** `protocol-header-https-value: ~` (the empty string in Spring
  Boot's YAML property source) does not fail: the valve still rewrites the
  host, and no protocol value is secure, so the base is
  `http://ext.example` for `X-Forwarded-Proto: https` with
  `X-Forwarded-Host: ext.example`, and `http://localhost:8080` without
  them (record `server.address.008-k`)
- **AND** every `server.tomcat.remoteip.*` key binds as
  `ServerProperties` declares it and is honoured
- **AND** oracle: config-roundtrip plus requests with
  `remoteip.remote-ip-header: X-Forwarded-For` set, cases
  `server.address.008-a` (`X-Forwarded-Proto: https`,
  `X-Forwarded-Host: ext.example`: `https://ext.example/fhir`), `-b`
  (`X-Forwarded-Proto: https` with `X-Forwarded-Port: 8443`:
  `https://ext.example:8443/fhir`), `-c` (`X-Forwarded-For` chain, the
  access line's `${remoteAddr}` and `${requestHeader.x-forwarded-for}`
  checked, the request sending `X-Forwarded-For: 203.0.113.9, 198.51.100.7, 10.0.0.1`
  with spaces and the rewritten header expected without them), `-d` (`internal-proxies` narrowed), `-e`
  (`X-Forwarded-Port: 8443` alone: base unchanged), `-f`
  (`X-Forwarded-Host: ext.example:9000` alone: `http://ext.example:8080/fhir`,
  the listener's port kept), `-g` (`internal-proxies` narrowed to exclude
  the harness client, `trusted-proxies` matching it, and
  `X-Forwarded-For: 203.0.113.9`: `${remoteAddr}` is `203.0.113.9`,
  `${requestHeader.x-forwarded-for}` is empty and
  `${requestHeader.x-forwarded-by}` is the client's address), `-h` (as -g
  with `trusted-proxies` also matching `198.51.100.7` and
  `X-Forwarded-For: 203.0.113.9, 198.51.100.7`:
  `${requestHeader.x-forwarded-by}` is `198.51.100.7,<client>`),
  recordable; the expected values are derived from the Tomcat source and
  are corrected by the record if it differs (task 2); `-j`, `-k` (above),
  recorded

#### Scenario: [server.address.009] a client outside the internal proxies

- **WHEN** the valve is active and the client's address matches neither
  `internal-proxies` nor `trusted-proxies`
- **THEN** no forwarded header is applied and the request is processed as
  server.address.001 states with the valve inactive
- **AND** oracle: config-roundtrip plus requests, case
  `server.address.009-a` (`internal-proxies: "10\\.9\\.9\\.9"`, so the
  harness's client is external), recordable

### Requirement: CORS

When gate `cors` is on, Frevo SHALL process cross-origin requests before any
FHIR processing exactly as HAPI's `CorsInterceptor` does with the
`CorsConfiguration` the starter builds from `hapi.fhir.cors.*`, evaluated by
Spring Framework 6.2.19's `DefaultCorsProcessor`.

#### Scenario: [server.cors.001] the gate

- **WHEN** gate `cors` is off (`hapi.fhir.cors` absent or null,
  config.gate.*)
- **THEN** no request receives a CORS header, a preflight is an ordinary
  `OPTIONS` (server.route.006 or .007), and no request is rejected for its
  `Origin`
- **AND** when it is on (packaged), server.cors.002-.014 apply
- **AND** when it is on, HAPI's start-up writes `INFO` lines
  `CORS is enabled on this server` and
  `CORS allows the following origins: <origins joined by ", ">`
  (`StarterJpaConfig.java:322`, `:329`; recorded in
  `server.listen.009-a`'s `application.stdout`, with origins `*`); Frevo
  does not write them (server.log.010)
- **AND** oracle: differential (on); config-roundtrip plus a request, case
  `server.cors.001-a` (off), recorded; its configuration file, which
  replaces the packaged one, sets `hapi.fhir.narrative_enabled: false`
  (the packaged value), so that its `OPTIONS /fhir/metadata` request, the
  `405` HAPI-0388 of server.route.007, carries no narrative (`DEV-0045`)
  and the case grades CORS alone

#### Scenario: [server.cors.002] a request that is not cross-origin

- **WHEN** a request has no `Origin`, or an `Origin` whose scheme, host and
  port (default ports `80`/`443` filled in) equal the request's
- **THEN** it is processed with no CORS header and no `Vary` header
- **AND** oracle: differential, cases `server.cors.002-a`, `-b`

#### Scenario: [server.cors.003] an allowed cross-origin request

- **WHEN** a non-preflight request has a cross-origin `Origin` that an
  `allowed_origin` pattern matches and its method is allowed
- **THEN** the response carries, besides its ordinary headers,
  `Vary: Origin`, `Vary: Access-Control-Request-Method`,
  `Vary: Access-Control-Request-Headers` (three header lines),
  `Access-Control-Allow-Origin` with the request's `Origin` verbatim, and
  `Access-Control-Expose-Headers` with the configured list joined by `, `
  (default `Location, Content-Location, ETag, Date, Retry-After, X-Correlation-Id, X-Progress, X-Request-Id`)
- **AND** the request is then processed normally
- **AND** no `Access-Control-Allow-Methods`, `-Allow-Headers` or `-Max-Age`
  is sent
- **AND** oracle: differential, cases `server.cors.003-a`
  (`GET /fhir/metadata`), `-b` (`OPTIONS /fhir` with `Origin` and no
  `Access-Control-Request-Method`: the CapabilityStatement with the CORS
  headers)

#### Scenario: [server.cors.004] an allowed preflight

- **WHEN** an `OPTIONS` request has a cross-origin `Origin` and an
  `Access-Control-Request-Method`, both allowed, and at least one requested
  header allowed or none requested
- **THEN** the status is `200` with an empty body and no `Content-Type`,
  the three `Vary` lines, `Access-Control-Allow-Origin` (the `Origin`),
  `Access-Control-Allow-Methods` (the configured list, joined as the record
  holds), `Access-Control-Allow-Headers` (the requested headers that are
  allowed, in the request's spelling and order; absent when none were
  requested), `Access-Control-Expose-Headers`, and
  `Access-Control-Allow-Credentials: true` when server.cors.009 applies
- **AND** the requested headers are every `Access-Control-Request-Headers`
  line split at `,`, each piece trimmed and empty pieces dropped, and the
  allowed and exposed lists are joined with `, `, skipping `null`
  elements; Spring's `HttpHeaders`, which does this, is not in
  `reference/` (the pinned spring-web sources hold `web/cors` and
  `web/util` only), so this is reconstructed; the record of
  `Access-Control-Request-Headers: "accept", cache control,  Prefer ,`
  allows `accept, Prefer` (record `server.cors.004-d`): the quoted piece
  matches `accept`, and `cache control` matches no allowed header
- **AND** processing stops: no FHIR processing, no `X-Powered-By`, no
  `X-Request-ID`, no access-log line
- **AND** oracle: differential, cases `server.cors.004-a` to `-c`

#### Scenario: [server.cors.005] a rejected request

- **WHEN** a cross-origin request's origin is not allowed, its method (or a
  preflight's requested method) is not allowed, or a preflight requests
  headers none of which is allowed
- **THEN** the status is `403`, the body is the bytes `Invalid CORS request`
  with no `Content-Type`, the three `Vary` lines are present and no other
  CORS header
- **AND** processing stops as in server.cors.004
- **AND** oracle: differential, cases `server.cors.005-a` (origin), `-b`
  (a preflight with `Access-Control-Request-Method: FOO`), `-c`
  (headers), with a configuration narrowing `allowed_origin` recorded by
  config-roundtrip plus a request (`-d`)

#### Scenario: [server.cors.006] allowed methods

- **WHEN** `allowed_methods` is bound
- **THEN** the request's method (the requested method for a preflight) is
  allowed when it is in the list, compared case-sensitively as given; `*`
  allows every method; an empty list allows `GET` and `HEAD`; a name that
  is not a standard method is kept as given (`HttpMethod.valueOf`, not in
  `reference/`; UNVERIFIED beyond `FOO` of `server.cors.005-b`)
- **AND** the default is `GET, POST, PUT, DELETE, OPTIONS, PATCH, HEAD`
- **AND** oracle: differential (default); config-roundtrip plus requests,
  cases `server.cors.006-a` (`[GET]`), `-b` (`[]`), `-c` (`["*"]`),
  recordable

#### Scenario: [server.cors.007] allowed headers

- **WHEN** a preflight lists `Access-Control-Request-Headers`
- **THEN** each listed name is allowed when it equals an `allowed_headers`
  entry ignoring case, or when the list holds `*`; the request is rejected
  only when none is allowed (or `allowed_headers` is empty)
- **AND** a non-preflight request is never rejected for its headers
- **AND** the default list is `Origin, Accept, Content-Type, Authorization,
  Cache-Control, If-Match, If-None-Match, x-fhir-starter, X-Requested-With,
  Prefer`
- **AND** oracle: differential, cases `server.cors.007-a` (all allowed),
  `-b` (partly: only the allowed echoed), `-c` (none: `403`)

#### Scenario: [server.cors.008] origin patterns

- **WHEN** `allowed_origin` holds patterns
- **THEN** each is matched as a Spring `CorsConfiguration` origin pattern:
  `*` matches every origin; otherwise the request origin with one trailing
  `/` removed must match the pattern, where `*` stands for any characters
  and a port list `[8080,8081]` or `[*]` for those ports or any port
- **AND** each `allowed_origin` entry holding `,` is several patterns:
  it is split at each `,` outside a `[…]` port list and each piece trimmed
  (`CorsConfiguration.parseCommaDelimitedOrigin`,
  `CorsConfiguration.java:265-287`), and a `null` entry is skipped
  (`:249-252`)
- **AND** a pattern is compiled as the Java regular expression
  `\Q<pattern>\E` with each `*` replaced by `\E.*\Q`
  (`CorsConfiguration.java:803-804`), so a pattern that itself contains
  `\E` ends the quoting early and its remainder is read as regular
  expression syntax: `allowed_origin: ['http://a\E.*']` compiles
  `\Qhttp://a\E.\E.*\Q\E` and fails to start in `corsInterceptor`
  (`WARN` `Unable to start web server`, server.start.012's chain through
  `restfulServer` to `corsInterceptor`, last cause
  `java.util.regex.PatternSyntaxException: Illegal/unsupported escape sequence near index 13`
  with the pattern and a caret line; record `server.cors.008-d`); Frevo
  currently quotes the whole literal and starts (tasks.md task 18b)
- **AND** `Access-Control-Allow-Origin` echoes the request's `Origin`
  unchanged, never `*`
- **AND** the same-origin test compares the request's server name (the
  `Host` header as sent) with the origin's host case-sensitively
  (`ObjectUtils.nullSafeEquals`): `Host: LOCALHOST:8080` with
  `Origin: http://localhost:8080` is cross-origin and gets the CORS
  headers (record `server.cors.008-e`)
- **AND** oracle: differential (`*`, `null` origin); config-roundtrip plus
  requests, cases `server.cors.008-a` to `-c`, recordable

#### Scenario: [server.cors.009] credentials

- **WHEN** `allow_Credentials` is bound `true`
- **THEN** every allowed cross-origin response carries
  `Access-Control-Allow-Credentials: true`
- **AND** when it is `false` (default) or empty, none does
- **AND** oracle: config-roundtrip plus requests, case `server.cors.009-a`,
  recordable

#### Scenario: [server.cors.010] the configuration keys

- **WHEN** `hapi.fhir.cors.*` is bound
- **THEN** `allowed_origin`, `allowed_headers`, `exposed_headers` and
  `allowed_methods` take their defaults when null, and an explicit empty
  list stays empty (an empty `exposed_headers` sends no
  `Access-Control-Expose-Headers`)
- **AND** the binding and its failures are `frevo-config`'s (config.*)
- **AND** a YAML `~` element is the empty string in Spring Boot's YAML
  property source, not `null`: `allowed_methods: [GET, ~]` starts
  (server.start.026, record `server.start.026-g`); an empty exposed header
  is kept in the join, so `exposed_headers: [Location, ~]` sends
  `Access-Control-Expose-Headers: Location,`, and an empty allowed header
  equals no requested header, so with `allowed_headers: [~, accept]` a
  preflight requesting `accept, x-b` allows `accept` and one requesting
  `x-b` alone is `403` `Invalid CORS request` (record
  `server.cors.010-d`)
- **AND** oracle: config-roundtrip plus requests, cases `server.cors.010-a`
  (`exposed_headers: []`), `-b` (null `allowed_headers` and
  `allowed_methods`), `-c` (`allowed_headers: []`), `-d` (above),
  recorded

#### Scenario: [server.cors.011] credentials with every origin

- **WHEN** `allow_Credentials: true` and `allowed_origin: ["*"]`
- **THEN** every origin is echoed with
  `Access-Control-Allow-Credentials: true`, and Frevo starts (HAPI's
  behaviour, matched; the hazard is `DEBT-0034`, approved)
- **AND** oracle: config-roundtrip plus a request, case
  `server.cors.011-a`, recordable

#### Scenario: [server.cors.012] CORS headers on an error

- **WHEN** an allowed cross-origin request ends in an error
  (`GET /fhir/Foo/$a/$b`)
- **THEN** the error response carries the CORS headers of server.cors.003
- **AND** oracle: differential, case `server.cors.012-a`

#### Scenario: [server.cors.013] an Origin that is not a URI

- **WHEN** the `Origin` header cannot be parsed as a URI (`http://a b`)
- **THEN** the answer is what HAPI's record holds for it
- **AND** a non-numeric port is also `Bad authority`, not
  `The port must be an integer`: `Origin: http://a:x` is `500` with the
  OperationOutcome diagnostics `Bad authority`, `Connection: close`, the
  access line `ERROR - GET http://localhost:8080/fhir/Foo/$a/$b` and the
  interceptor service's `ERROR` line naming
  `SERVER_INCOMING_REQUEST_PRE_PROCESSED` and
  `org.springframework.web.util.InvalidUrlException: Bad authority`, the
  failure raised in `RfcUriParser.captureHost` (record
  `server.cors.013-b`); the other `RfcUriParser` failures (a `{` in the
  port, the `StringIndexOutOfBoundsException` of crossing indices) are
  derived from its source and UNVERIFIED (owed case `server.cors.013-c`,
  `Origin: http://a:{1}`)
- **AND** oracle: differential, case `server.cors.013-a`, recordable;
  differential (live corpus), case `server.cors.013-b`, recorded

#### Scenario: [server.cors.014] CORS runs before path parsing

- **WHEN** a request is rejected by CORS and also has a path error
  (`GET /fhir/Foo/$a/$b` from a disallowed origin)
- **THEN** the answer is server.cors.005's `403`
- **AND** oracle: config-roundtrip plus a request, case
  `server.cors.014-a`, recordable

### Requirement: Access logging

Frevo SHALL write HAPI's `LoggingInterceptor` lines to standard output, with
`hapi.fhir.logger.*` and the console layout of HAPI's packaged logback
configuration.

#### Scenario: [server.log.001] one line per request that completes normally

- **WHEN** a FHIR request completes without an error
- **THEN** exactly one line is written:
  `<ts>  INFO <pid> --- [<app>] [<thread>] <logger> : <message>`, the fields
  formatted as config.error.011 formats them, `<logger>` the
  `hapi.fhir.logger.name` (default `fhirtest.access`) in logback's
  `%-40.40logger{39}` form, and `<message>` the `logger.format` template
  with its `${…}` keys replaced (server.log.002)
- **AND** with the default format, `GET /fhir/metadata` from `curl/8.5.0`
  writes the message
  `Path[/fhir] Source[] Operation[metadata  ] UA[curl/8.5.0] Params[] ResponseEncoding[] Operation[metadata  ] UA[curl/8.5.0] Params[] ResponseEncoding[]`
- **AND** oracle: access-log, every differential case that completes
  normally

#### Scenario: [server.log.002] the template keys

- **WHEN** the template is expanded
- **THEN** `operationType` is the interaction code (`metadata`, …) or empty;
  `operationName` the operation name for an extended operation, else empty;
  `id` the request's id or empty; `idOrResourceName` the id, else the
  resource type, else empty; `servletPath` `<context path>`-less `/fhir`;
  `requestParameters` per server.log.006; `remoteAddr` the peer address (as rewritten by server.address.008 when
  the valve applies);
  `responseEncodingNoDefault` `JSON`, `XML`, `RDF` or `NDJSON` when
  `_format`, `Accept` or `Content-Type` decided it, else empty;
  `requestUrl` the request URL without the query; `requestVerb` the method;
  `requestBodyFhir` the request body as UTF-8 when its `Content-Type` is a
  FHIR one, else empty; `processingTimeMillis` the milliseconds since the
  request entered the FHIR server; `requestId` the request id
  (server.header.002-.003); `responseId` the unqualified id of a
  `Location` response header, else empty; `requestHeader.<name>` the first
  value of that request header, else empty
- **AND** for a `PUT`, a `Content-Location` request header replaces the
  request's id after path parsing and the server base
  (`RestfulServer.java:1137-1144`: `id.setValue(contentLocation)`), so
  `id` and `idOrResourceName` print that header's value as an id prints
  it: `PUT /fhir/Foo/1` with `Content-Location: Foo/2` prints
  `id[Foo/2] ior[Foo/2]` (record `server.log.002-j`)
- **AND** `requestBodyFhir` of a body with `Content-Encoding: gzip` that
  does not decompress (`{}` sent as plain text) fails inside the hook,
  with `c.u.f.r.s.servlet.ServletRequestDetails : Could not load request resource`
  written: on a normal line the failure is server.log.009's, so
  `GET /fhir/metadata` is answered `200` with the CapabilityStatement and
  no access line; on the error line it escapes (server.log.004), so
  `POST /fhir/Foo/$a/$b` is `500`, `Content-Type: application/json`,
  `Connection: close`, Spring Boot's JSON error document
  (`"status":500,"error":"Internal Server Error","path":"/fhir/Foo/$a/$b"`)
  and no access line (record `server.log.002-k`, `logger.format`
  `body[${requestBodyFhir}]`, `error_format` `E body[${requestBodyFhir}]`)
- **AND** `responseId` reads the `Location` response header as `IdDt`
  does; no handler of this change writes `Location`, so it is always empty
- **AND** an id with a version and no resource type, which
  `IdType.setParts` receives during path parsing for
  `GET /fhir/$x/abc/_history/2` (an operation token first, so no resource
  type, then an id and a version, `RestfulServer.java`
  `populateRequestDetailsFromRequestPath`), fails in `setParts` with a
  `NullPointerException`: the answer is `500`, `Connection: close`, the
  OperationOutcome diagnostics
  `If theVersionIdPart is populated, theResourceType and theIdPart must be populated`,
  and the error line prints `${id}` and `${idOrResourceName}` empty
  (`E id[] ior[] ex[If theVersionIdPart is populated, theResourceType and theIdPart must be populated]`
  with `error_format` `E id[${id}] ior[${idOrResourceName}] ex[${exceptionMessage}]`;
  record `server.route.003-b`)
- **AND** `exceptionMessage` is the error's message on the error line and
  is left as the literal `${exceptionMessage}` on a normal line
- **AND** any other key is replaced by `!VAL!`, and `\${x}` writes `${x}`
- **AND** expansion is commons-text `StringSubstitutor`'s with its
  defaults: a substituted value is itself expanded, so a `User-Agent` of
  `${requestVerb}` writes `UA[GET]`; `${key:-default}` writes `default`
  when the key's value is null (so `${exceptionMessage:-none}` writes
  `none` on a normal line); and a value that refers to itself
  (`X-A: ${requestHeader.x-a}`) fails with
  `IllegalStateException: Infinite loop in property interpolation of …`
  (server.log.009)
- **AND** oracle: access-log, cases `server.log.002-a` to `-f` with custom
  formats recorded by config-roundtrip plus requests, and `-g` to `-i`
  (recursion, default, self-reference) using request headers only, since
  parameters are escaped; request 1 of `-b` is `PUT /fhir/Foo/$a/$b`
  (HAPI-0299, raised before any resource type is looked up), so its
  `${exceptionMessage}` does not depend on the providers wired, and
  requests 0 and 3 of `-e` (`_format=xml`, `_format=ttl`) are graded
  under `DEV-0039` per request (server.negotiate.015); `-j`, `-k`
  (above), recorded

#### Scenario: [server.log.009] an expansion failure after the response

- **WHEN** expanding the normal-completion line fails (the self-reference
  of server.log.002), after the response has been written
- **THEN** the client receives the response already written (record
  `server.log.009-a`: `200` with the CapabilityStatement) and no error
  handling runs: HAPI declares `SERVER_PROCESSING_COMPLETED_NORMALLY` with
  `ExceptionHandlingSpec().addLogAndSwallow(Throwable.class)`
  (`Pointcut.java:668-672`), so the interceptor service logs the failure
  and swallows it; no access line, normal or error, is written
- **AND** HAPI's interceptor service writes an `ERROR` line from logger
  `c.u.f.i.executor.BaseInterceptorService`,
  `Exception thrown by interceptor for pointcut SERVER_PROCESSING_COMPLETED_NORMALLY: java.lang.IllegalStateException: Infinite loop in property interpolation of <template>: requestHeader.user-agent`,
  followed by the exception and its stack frames (record `-a`); Frevo does
  not write it (server.log.010)
- **AND** the hazard of client-controlled expansion is `DEBT-0038`
  (proposed)
- **AND** oracle: access-log plus differential, case `server.log.009-a`,
  recordable

#### Scenario: [server.log.003] placeholders in a configured template

- **WHEN** `logger.format` or `logger.error_format` is set in configuration
- **THEN** `${…}` keys that are also configuration properties or
  environment variables are resolved at binding time, as config.placeholder.009
  states (`DEBT-0024`); the rest reach the template intact
- **AND** oracle: config-roundtrip plus a request, case `server.log.003-a`
  (`requestVerb=X` in the environment), recordable

#### Scenario: [server.log.004] the error line

- **WHEN** a FHIR request ends in an error and `logger.log_exceptions` is
  `true` (default)
- **THEN** one line is written at level `INFO` with the
  `logger.error_format` template (default `ERROR - ${requestVerb} ${requestUrl}`,
  for example `ERROR - GET http://localhost:8080/fhir/Foo`), and no
  normal line
- **AND** with `log_exceptions: false` no access line is written for it
- **AND** when expanding the error line itself fails (a self-referencing
  header with a custom `error_format`), the exception escapes
  `handleRequest`, since `SERVER_HANDLE_EXCEPTION` swallows nothing: the
  answer is `500`, `Content-Type: application/json`, `Connection: close`,
  Spring Boot's JSON error document
  (`"status":500,"error":"Internal Server Error","path":"/fhir/Foo/$a/$b"`),
  no access line, and the interceptor service's `ERROR` line
  `Exception thrown by interceptor for pointcut SERVER_HANDLE_EXCEPTION: java.lang.IllegalStateException: Infinite loop in property interpolation of E ${requestHeader.x-a}: requestHeader.x-a`
  (record `server.log.004-c`: `error_format` `E ${requestHeader.x-a}`,
  `GET /fhir/Foo/$a/$b` with `X-A: ${requestHeader.x-a}`); Frevo currently
  writes no line and answers the error's OperationOutcome (tasks.md task
  31)
- **AND** oracle: access-log, every differential error case;
  config-roundtrip plus a request for `false`

#### Scenario: [server.log.005] requests that write no access line

- **WHEN** a request is a CORS preflight or rejection, is rejected by the
  embedded server (server.listen.006-.008), or is outside the FHIR base
- **THEN** no access line is written
- **AND** oracle: access-log

#### Scenario: [server.log.006] requestParameters

- **WHEN** `${requestParameters}` is expanded
- **THEN** it is empty for no parameters, else `?` then `name=value` pairs
  joined by `&`, one pair per value, names in server.params.004's order,
  each name and value percent-escaped leaving only `A`-`Z`, `a`-`z`,
  `0`-`9`, `-`, `_`, `.`, `*` unescaped (space as `%20`, UTF-8 bytes in
  upper-case hex)
- **AND** oracle: access-log, cases `server.log.006-a` to `-c`

#### Scenario: [server.log.007] logger settings Frevo does not honour

- **WHEN** `logging.level.<logger name>`, `logging.pattern.console` or
  another `logging.*` setting would change or silence the access line in
  HAPI
- **THEN** Frevo writes the line as server.log.001 states
  (`DEV-0035`, extended, approved)
- **AND** oracle: config-roundtrip plus a request, case `server.log.007-a`
  (`logging.level.fhirtest.access: off`), recorded against `DEV-0035`

#### Scenario: [server.log.008] the access logger of a custom name

- **WHEN** `logger.name` is set (`my.access`)
- **THEN** the lines carry that name in the logger field
- **AND** oracle: config-roundtrip plus a request, case `server.log.008-a`

#### Scenario: [server.log.010] log lines other than the access line

- **WHEN** a request, or the start or shutdown of a server that starts,
  makes HAPI write a log line other than the access logger's
- **THEN** HAPI writes, among others, as its records hold:
  - from `c.u.f.r.s.i.ExceptionHandlingInterceptor`, only when the
    exception carries no OperationOutcome of its own (`oo == null`,
    `ExceptionHandlingInterceptor.java:181`): for a HAPI error below `500`,
    `WARN` `Failure during REST processing: <exception class>: <message>`
    (record `server.params.005-a`, HAPI-0302); for a HAPI error of `500` or
    more, `WARN` `Failure during REST processing` with the stack trace; for
    a thrown `InternalErrorException`, `ERROR`
    `Failure during REST processing` with the stack trace (`:186`); for an
    exception that is not a HAPI error (an escaped runtime exception, a
    parser error), `ERROR` `Failure during REST processing: <exception toString>`
    with the stack trace (`:207`). An error that carries its own
    OperationOutcome, as server.route.011's does, writes no such line
    (record `server.params.005-c`);
  - `WARN` from `c.uhn.fhir.rest.server.ResourceBinding`,
    `No methods exist for resource: null`, for a request on the root that
    no method serves (record `server.params.005-c`);
  - the container's `INFO` lines of server.params.005 (records `005-a`,
    `005-g`), and, for a request target the container refuses
    (server.listen.006), `INFO` from `o.apache.coyote.http11.Http11Processor`
    `Error parsing HTTP request header`, the line
    ` Note: further occurrences of HTTP request parsing errors will be logged at DEBUG level.`,
    the `IllegalArgumentException: Invalid character found in the request target [<target> ]. The valid characters are defined in RFC 7230 and RFC 3986`
    and its stack trace (record `server.params.009-a`; first occurrence in
    a process only);
  - the interceptor service's `ERROR` line of server.log.009 (record
    `server.log.009-a`);
  - at start-up with CORS on, `INFO` from
    `c.u.f.j.starter.common.StarterJpaConfig`
    `CORS is enabled on this server` and
    `CORS allows the following origins: *` (server.cors.001,
    `StarterJpaConfig.java:322`, `:329`; record `server.listen.009-a`,
    `application.stdout`, packaged file);
  - on `SIGTERM`, `INFO` from `o.s.b.w.e.tomcat.GracefulShutdown`
    `Commencing graceful shutdown. Waiting for active requests to complete`
    (thread `ionShutdownHook`) and `Graceful shutdown complete` (thread
    `tomcat-shutdown`), then the shutdown lines of the JPA server's
    components: `MatchingQueueSubscriberLoader`, `BaseSchedulerServiceImpl`
    `Shutting down task scheduler...`, Quartz's `Scheduler … shutting down.`,
    `paused.`, `shutdown complete.`, `Closing JPA EntityManagerFactory for
    persistence unit 'HAPI_PU'` and Hikari's `HikariPool-1 - Shutdown
    initiated...`, `Shutdown completed.` (record `server.listen.009-a`,
    `application.stdout`)
- **AND** Frevo writes none of them: its standard output holds the access
  lines (server.log.*) and the start-up failure lines (config.error.*)
  only (`DEV-0048`, approved). This is also the out-of-scope row
  "start-up and runtime log lines other than the access log" of
  proposal.md (`add-observability`)
- **AND** this includes Frevo's own lines: Frevo currently writes the
  `tracing` line `INFO frevo: frevo listening addr=<address> version=<version>`
  to standard output when it starts listening
  (`crates/frevo-server/src/main.rs:211-219`), which neither HAPI nor
  `DEV-0048` has; that line is removed (tasks.md task 31), and no other
  line is written in its place
- **AND** oracle: a test of `frevo` that, for the requests of cases
  `server.params.005-a`, `-c`, `-g`, `server.params.009-a` and
  `server.log.009-a`, and for the start and the `SIGTERM` of case
  `server.listen.009-a`, asserts that Frevo's standard output holds the
  access lines alone; HAPI's lines are recorded on its side by those cases
  and are not compared (server.oracle.004 compares the access logger only)

### Requirement: Java extension points

Frevo SHALL treat the starter's Java extension points as configuration of a
class path Frevo does not have, and say so at start-up rather than run
without what was asked for.

#### Scenario: [server.ext.001] custom-bean-packages scans nothing

- **WHEN** `hapi.fhir.custom-bean-packages` names one or more packages
- **THEN** HAPI scans them for Spring beans; Frevo resolves the value as
  config.gate.026 states (its failures included) and scans nothing, and
  starts (`DEV-0042`, approved)
- **AND** oracle: config-roundtrip, case `server.ext.001-a`
  (`ca.uhn.fhir.jpa.starter.custom`), recorded against `DEV-0042`

#### Scenario: [server.ext.002] empty extension lists start

- **WHEN** `custom_interceptor_classes` and `custom_provider_classes` are
  absent, empty lists or null
- **THEN** Frevo starts, and no interceptor or provider beyond those of
  this requirement and the later changes' wiring is registered
- **AND** oracle: config-roundtrip, case `server.ext.002-a`

#### Scenario: [server.ext.003] list binding of the class names

- **WHEN** a class list is written as a comma-separated string, a YAML
  sequence or indexed keys
- **THEN** it binds as config.collection.* binds a `List<String>`, and the
  first element is the one named by server.start.012 or .013
- **AND** oracle: config-roundtrip, case `server.ext.003-a`
  (`"a.B, c.D"`: the message names `a.B`)

### Requirement: The request pipeline

Frevo SHALL run each FHIR request through HAPI's stages in HAPI's order:
request id and start time; parameter parsing; incoming-request
pre-processing (CORS); path parsing and server base; `Accept-Encoding`;
pre-handler selection; request validation (`_elements`); handler selection;
post-processing; the handler; normal completion (access line); and, for an
error, outgoing-exception processing, exception handling (access error
line), the OperationOutcome; and completion.

#### Scenario: [server.pipeline.001] the starter's interceptors in this change

- **WHEN** Frevo starts with the packaged configuration
- **THEN** the interceptors in effect are the access logger (server.log.*)
  and the CORS processor when gate `cors` is on (server.cors.*), registered
  in that order (`StarterJpaConfig.java:435`, `:477`), and the default
  exception handler, which is not registered:
  `RestfulServer.DEFAULT_EXCEPTION_HANDLER` writes the OperationOutcome
  after the `SERVER_HANDLE_EXCEPTION` hooks (`RestfulServer.java:1281`), so
  the logger's error line (E2) precedes it (E3); no two of these
  interceptors share a pointcut, so their relative order is not observable
  in this change and matters only once a later change adds a second
  interceptor at stage 3, 12 or E2; every other
  interceptor the starter registers is absent until its owning change
  wires it (`DEV-0045`, approved): the response highlighter
  (`add-tester-ui`), `FhirPathFilterInterceptor`
  (`add-fhirpath-filter-interceptor`), the subscription and validation
  interceptors, `OpenApiInterceptor` (`add-openapi`), the cascading-delete,
  binary-access, repository-validating and IPS interceptors (their owning
  changes)
- **AND** oracle: server-probe (its wiring list equals this one,
  server.oracle.002)

#### Scenario: [server.pipeline.002] the stage order is observable

- **WHEN** a request fails at a stage
- **THEN** no later stage runs and every earlier stage's effect is kept:
  a CORS rejection precedes path errors (server.cors.014), path errors
  precede `_elements` errors and the resource-type check
  (server.route.012), the request id is set before any of them (every error
  carries `X-Request-ID`), and the server-base failure of server.address.006
  precedes handler selection
- **AND** oracle: differential and server-probe, the cases named

#### Scenario: [server.pipeline.003] the start time

- **WHEN** `${processingTimeMillis}` is expanded
- **THEN** it counts from the moment the FHIR server received the request,
  before parameter parsing, and is a non-negative integer
- **AND** oracle: access-log (masked to a number)

#### Scenario: [server.pipeline.004] requests are independent

- **WHEN** many requests are processed concurrently
- **THEN** each answer is the one it would get alone, except for the shared
  CapabilityStatement cache (server.metadata.015-.017)
- **AND** oracle: integration test of `frevo` (64 concurrent mixed
  requests)

### Requirement: Oracles for the server

The server's behaviour SHALL be graded against HAPI 8.12.0 by oracles that
can see it: the live image for what does not depend on wiring, a probe
wired like Frevo for what does, the start-up record for failures, and the
access log.

#### Scenario: [server.oracle.001] the live differential corpus

- **WHEN** `harness/corpus/server-skeleton.yaml` runs against live HAPI
  8.12.0 and Frevo with the packaged configuration
- **THEN** each case's status, headers and body are compared after only
  these normalisations: the `X-Request-ID` value when generated (pattern
  `^[A-Za-z0-9]{16}$` checked on both sides), the `Date` header (presence
  checked), `Content-Length`, `Transfer-Encoding`, `Connection` and
  `Keep-Alive` (framing), `X-Powered-By` compared with `DEV-0040`'s
  substitution, header names compared ignoring case (`header_name_case`,
  whose reason is `DEV-0049`, approved), and the Spring error
  `timestamp` (format checked)
- **AND** `Content-Location` on a CapabilityStatement response is compared
  with its UUID replaced by the body's `id` on each side
  (`content_location_capability`), after `harness/normalize.py` has
  stripped each side's own base from it (its standing treatment of
  `Content-Location` and `Location`), so the differential compares the
  suffix; the base itself is graded only where the request fixes it
  (server.oracle.002)
- **AND** `harness/normalize.py`'s `volatile_headers` rule is not applied to
  this corpus: `Vary`, `X-Request-ID` and `X-Powered-By` are compared
- **AND** no body this corpus compares depends on which providers are
  wired: a case whose answer is a CapabilityStatement or HAPI-0302 carries
  the `headers_only` rule (status and headers compared, body not), and the
  same request is a case of `harness/corpus/server-probe.yaml`, which
  grades the body; layout cases use wiring-independent bodies (the path
  errors HAPI-0298, -0299, -0300)
- **AND** oracle: the harness self-test (a case run against HAPI twice
  agrees with itself)

#### Scenario: [server.oracle.002] the server probe

- **WHEN** `harness/server-probe/` starts the pinned image's own
  `Application` with `hapi.fhir.custom-bean-packages` naming the probe's
  package in `/app/extra-classes/`
- **THEN** the probe's bean, after `RestfulServer` initialises, unregisters
  every resource provider, plain provider and interceptor not listed in
  `harness/server-probe/wiring.yaml`, keeping the conformance provider,
  and answers `harness/corpus/server-probe.yaml` cases as HAPI with only
  that wiring would
- **AND** the server base is handled one of two ways per case: a case that
  grades the base (server.address.*, server.metadata.010, .016,
  server.header.006) sends a fixed `Host` header (`fhir.test:8080`) or
  fixed forwarded headers, so both sides derive the same base and
  `implementation.url` and `Content-Location` are compared exactly; every
  other case applies the `base_url` rule, which replaces each side's own
  base (given per side to the runner) in `implementation.url` and
  `Content-Location` before comparing
- **AND** its comparisons are server.oracle.001's plus: the
  CapabilityStatement `id` (UUID pattern; equal within a case where the
  scenario says so, and tied to `Content-Location`) and `date` (format) are
  masked, except in the case of server.metadata.007, which compares `date`
  exactly
- **AND** besides unregistering, the bean sets `RestfulServer`'s paging
  provider to none (`wiring.yaml`: `paging_provider: none`), because the
  `_getpages` binding HAPI always registers (`RestfulServer.init`) answers
  by whether one is set (server.route.016)
- **AND** `wiring.yaml` lists what Frevo wires and is edited by each change
  that wires more; for this change it lists the conformance provider, the
  exception handler, `LoggingInterceptor` and `CorsInterceptor`
- **AND** oracle: server.oracle.003

#### Scenario: [server.oracle.003] the probe's self-test

- **WHEN** the probe runs with a `wiring.yaml` listing every provider and
  interceptor HAPI registers
- **THEN** it answers every case of `harness/corpus/server-skeleton.yaml`
  exactly as the unmodified image does; a difference fails the oracle
- **AND** oracle: itself, in CI

#### Scenario: [server.oracle.004] the access-log comparison

- **WHEN** a corpus case has `compare_access_log: true`
- **THEN** the lines of the access logger (logger field equal to
  `logger.name`) written by each side for that request are compared after
  masking the timestamp, the process id, the thread name and the value of
  `processingTimeMillis`
- **AND** oracle: the harness self-test

#### Scenario: [server.oracle.005] the start-up cases

- **WHEN** a server.start.* or other scenario names a config-roundtrip case
- **THEN** the case exists in `harness/config-roundtrip/` with
  `covers: <scenario id>`, is recorded on the HAPI side by the
  `application` runner, and a case whose scenario needs a request after
  start-up records that request's answer too
- **AND** the runner's requests never follow redirects: a `3xx` answer is
  recorded as it is, `Location` included
- **AND** oracle: `openspec-guard` and the config-roundtrip runner

#### Scenario: [server.oracle.006] every scenario has a case or a test

- **WHEN** the change's tests and corpora are complete
- **THEN** every scenario ID of this delta is named by at least one corpus
  case (`scenarios:` or `covers:`) or a `// covers:` comment of a test
- **AND** oracle: `openspec-guard`

### Requirement: Serve-path performance

The serve path every later read inherits SHALL meet a stated budget and
SHALL not regress, measured with the access logger enabled.

#### Scenario: [server.perf.001] /metadata throughput and latency

- **WHEN** the `metadata` workload of `bench/workloads.yaml`
  (`GET /metadata`, concurrency 16, 5000 iterations after the default
  warm-up) runs on the CI runner
- **THEN** p99 latency is at most 2 ms and throughput at least 10,000
  requests per second
- **AND** oracle: `bench/`

#### Scenario: [server.perf.002] the routing error path

- **WHEN** the `unknown-type` workload (`GET /Foo`, concurrency 16, 5000
  iterations) runs
- **THEN** p99 latency is at most 2 ms
- **AND** oracle: `bench/`

#### Scenario: [server.perf.003] a cached CapabilityStatement is served as bytes

- **WHEN** the `server-pipeline` micro workload of
  `bench/micro/workloads.yaml` serves `/metadata` from the cache in-process
- **THEN** its median is at most 5 µs per request and no JSON is parsed or
  serialised per request (the encoded compact and pretty forms are stored
  with the statement)
- **AND** under the packaged configuration the form served is the stored
  pretty one (`default_pretty_print` takes its class default `true`), so the
  workload measures the pretty bytes, not the compact ones
- **AND** oracle: `bench/micro`, plus a unit test counting encoder calls

#### Scenario: [server.perf.004] negotiation is cheap

- **WHEN** the `server-negotiate` micro workload negotiates a request with
  `_format`, three `Accept` values with `q`, and `_pretty`
- **THEN** its median is at most 1 µs and it allocates nothing
- **AND** since `_format` decides before `Accept` is read
  (server.negotiate.003), this fixture does not measure the `Accept`
  parsing; an `Accept`-only variant is recorded beside it, ungraded, and
  whether the fixture should drop `_format` is for the owner
  (register-entries.md section 5)
- **AND** oracle: `bench/micro`

#### Scenario: [server.perf.005] memory and start-up

- **WHEN** Frevo starts with the packaged configuration
- **THEN** it answers its first `GET /fhir/metadata` within 1 s of process
  start, and its resident set is at most 64 MiB idle and 256 MiB under the
  `metadata` workload
- **AND** oracle: `bench/` (`bench/targets.md`)

#### Scenario: [server.perf.006] no regression

- **WHEN** the workloads of this requirement run on a pull request
- **THEN** none is more than 10% worse than its `bench/` baseline
- **AND** oracle: `bench/`
