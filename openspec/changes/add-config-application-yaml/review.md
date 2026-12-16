CHANGES_REQUESTED

Eighth review of `add-config-application-yaml`, at `cc973d0` over the
approved `c1e6480`. I reviewed `git diff c1e6480 -- openspec/changes/add-config-application-yaml`:
the 68 new scenarios, the three edited in place, design.md sections 3.1, 3.2 and 3.6,
proposal.md, spec.md, register-entries.md and tasks.md (tasks 2-24 ticked, Phase E
tasks 27-32). I also reviewed `docs/deviations.md` `DEV-0031`, `DEV-0032` and `DEV-0034` to `DEV-0038`.

I checked the claims against the pinned sources in `reference/`: Spring Boot
`7d7b3ac1`, Spring Framework `6214eae8`, SnakeYAML `558c81a4` and the starter at
`377e6eba`. Spring Boot's `convert/` and `logging/` packages are not in the sparse
checkout, so I fetched them at the same SHA into a scratch directory. I ran six
cases on the unchanged pinned image `hapiproject/hapi:v8.12.0-2` (`0ff86aac4c7b`),
through its own ENTRYPOINT. Each case's files were mounted at
`/app/config/application.yaml`. The containers were labelled
`dev.frevo.spec-review=1` and run with `--rm`.

I checked these against the source and found them correct:
- the extension, wildcard, `env:`, `on-not-found`, unknown-scheme and empty-element
  location rules (config.source.032-.039);
- the properties-loader rules (config.properties.008, .009, .011);
- the tag, merge-error and depth texts (config.yaml.021, .022, .024);
- profile expressions and validation (config.profile.020, .022, .025);
- the `random.*` ranges (config.placeholder.019) and the escape-character property
  (config.placeholder.018);
- enum, number, `byte[]` and `Duration` conversion (config.coerce.029-.036);
- the `spring.application.json` lookup and ranking (config.args.014);
- `containsProperty` first (config.gate.025) and `equalsIgnoreCase` (config.gate.027);
- `LoggingSystemProperties` (config.error.011).

The 300 IDs are unique and grouped by area. No earlier ID was removed or
renumbered, and every new scenario has an oracle clause. Six findings follow.

1. **config.yaml.020 lists `\<TAB>` as an accepted escape. SnakeYAML 2.4 refuses
   it.**
   - **Source.** `ScannerImpl.java:117-156` (`ESCAPE_REPLACEMENTS`) holds `0 a b t
     n v f r e <SPACE> " \ N _ L P` and no tab character. `ESCAPE_CODES` holds
     only `x u U`. A tab after `\` is not a line break, so `ScannerImpl.java:1964-1966`
     throws `found unknown escape character ` + the character + `(9)`.
   - **Live image.** `hapi.fhir.server_address: "a\<TAB>b"` exits with the
     run-failed form. The lines are:
     - `while scanning a double-quoted scalar`;
     - the mark of the opening `"` (line 3, column 21);
     - `found unknown escape character <TAB>(9)`, with a literal tab;
     - the mark of the tab (column 24).
   - **Fix.**
     - Remove `<TAB>` from the AND clause.
     - Add `\<TAB>` to the refused escapes, with that message.
     - Make task 30 say so. The task already says "exactly SnakeYAML's
       `ESCAPE_REPLACEMENTS` and `ESCAPE_CODES`". yaml-rust2 accepts `\<TAB>` (YAML
       1.2), so the implementation will differ unless the fix is stated.

2. **config.profile.019: `spring.main.cloud-platform` is enforced from loaded
   files, not only from "the sources present before any file is read".**
   - **The order of the steps.**
     - `ConfigDataEnvironment.java:238-240` runs `processInitial` first.
       `withProcessedImports(importer, null)` loads and binds the default locations
       and their imports.
     - Only then does it call `createActivationContext(contributors.getBinder(null,
       FAIL_ON_BIND_TO_INACTIVE_SOURCE))`.
     - That binder holds every contributor (`ConfigDataEnvironmentContributors.java:229-231`).
       A document without `spring.config.activate.*` is active with a null context
       (`ConfigDataEnvironmentContributor.java:131-136`).
     - `ConfigDataActivationContext.deduceCloudPlatform` (`:58-64`) therefore
       enforces a value from a plain document of `./application.yaml`.
   - **Detection is different.** The fallback `CloudPlatform.getActive(environment)`
     (`CloudPlatform.java:178-180`) reads `environment.getProperty`, and the
     environment does not yet hold any config-data source. So an unrecognised value
     (`foo`) turns detection off only when it comes from an initial source. In a file
     it leaves detection on.
   - **Live image.**
     - `/app/config/application.yaml` = `spring.main.cloud-platform: kubernetes`,
       `---`, then an `on-cloud-platform: kubernetes` document importing a missing
       file. HAPI activated the document and failed with
       `Config data resource 'file [/nonexistent-k8s.yaml]' … does not exist`.
     - The same with `none` in both places, and `KUBERNETES_SERVICE_HOST` and
       `KUBERNETES_SERVICE_PORT` set. The `none` document applied (the same
       failure).
   - **Consequence.** As written, Frevo ignores the file's `none` and detects
     Kubernetes, so the `none` document does not apply. That is an unregistered
     difference in the part `DEV-0031` now says matches HAPI.
   - **The scenario contradicts itself.** config.placeholder.014 and
     config.profile.021 already treat `spring.main.cloud-platform` as read from
     loaded documents.
   - **Fix.** Correct the clause, and add these cases:
     - `none` enforced from `./application.yaml` on Kubernetes applies;
     - `foo` in `./application.yaml` on Kubernetes does not apply the `none`
       document;
     - `--spring.main.cloud-platform=foo` on Kubernetes applies it.
   - **Also state the detection sources.** The Cloud Foundry, Heroku, SAP, Nomad and
     Azure checks use `environment.containsProperty` over every initial source. So
     `--DYNO=1` or `-DDYNO=1` detects Heroku. Only the Kubernetes check is limited to
     `systemEnvironment`.

3. **config.args.013 and `DEV-0037` say `-Djava.class.path` breaks HAPI's JVM. It
   does not.**
   - **Live image.** I set `JAVA_TOOL_OPTIONS=-Djava.class.path=/x`, and in a second
     run `JDK_JAVA_OPTIONS=-Djava.class.path=/x`, each with
     `--spring.profiles.active=-x`. In both runs:
     - the JVM printed its notice;
     - logback loaded `jar:file:/app/main.war!/WEB-INF/classes!/logback.xml`;
     - Spring reported `Invalid profile property value found in Environment under
       'spring.profiles.active'`, exit 1.

     The ENTRYPOINT's `--class-path /app/main.war` wins. That is what
     config.source.040's second AND clause states, so the delta contradicts itself.
   - **What does break.** `-Djava.home=/nonexist` stops the JVM with
     `java.lang.ExceptionInInitializerError` / `NoSuchFileException:
     /nonexist/lib/modules`.
   - **Fix.**
     - Drop `java.class.path` from config.args.013's WHEN and from its "breaks on the
       two properties".
     - Grade the `java.class.path` case by equality under config.source.040.
     - Propose the matching correction to `DEV-0037`'s HAPI paragraph in
       `register-entries.md`. The entry's text is the owner's.

4. **No scenario for `.xml` reached through optional or default locations.**
   - **HAPI.** `PropertiesPropertySourceLoader` has the extensions `properties` and
     `xml`. Every default location is `optional:`. So HAPI loads:
     - `./application.xml` and `./config/application.xml`;
     - `application-<profile>.xml`;
     - an `.xml` file under any directory location.
   - **The registers.** `DEV-0031` ("`optional:` makes it a no-op instead") and
     `DEBT-0027` ("under `optional:` (including the default `application.xml`), runs
     without that configuration and is not told") both accept that Frevo ignores
     these.
   - **The delta.** No scenario states it. config.source.020 covers only a named
     `spring.config.import` `.xml`. The case that matters in practice, a file
     dropped next to the jar, therefore has no test and no oracle case.
   - **Also unspecified.** What Frevo does with an `.xml` found by a *mandatory*
     directory location: `--spring.config.location=file:./conf/` with
     `conf/application.xml` present. It could fail loudly or ignore the file, and
     neither the delta nor the entry says which.
   - **Fix.** Add scenarios citing `DEV-0031` for:
     - `./application.xml` under the defaults;
     - `optional:x.xml`;
     - a profile `.xml`;
     - an `.xml` found by the mandatory directory location.

     Add their cases to task 27.

5. **The status of `DEV-0032` (and `DEV-0031`) is inconsistent, and the new
   wording misdescribes HAPI.**
   - **Three documents disagree.**
     - config.relaxed.007 says the extension is "owner approval pending".
     - register-entries.md says "Proposed changes … not yet applied".
     - `docs/deviations.md` already carries the extended text. Its `Reviewed:` line
       is "scope and output form stated 2026-12-16", with no owner attribution.
   - **`DEV-0031`.** Its `Reviewed:` line does not record the 2026-12-16 narrowing.
   - **Why it matters.** The extension widens a deviation. Frevo now fails to start
     where HAPI starts: in named reads, in gate conditions and in the
     `spring.application.json` lookup (config.args.014). That needs the owner's
     recorded approval (CLAUDE.md section 1).
   - **The HAPI parenthetical is wrong.** It says HAPI's
     `ConfigurationPropertySourcesPropertyResolver` "ignores the exception of the
     relaxed lookup and falls back to a literal lookup". HAPI's relaxed lookup throws
     nothing for two spellings. `SpringIterableConfigurationPropertySource` returns
     the spelling that `HashSet` order puts first, as `DEV-0032`'s own HAPI
     paragraph says. In HAPI the read returns that value, so the
     `catch (Exception) // Ignore` at `ConfigurationPropertySourcesPropertyResolver:98-104`
     is not what decides it.
   - **Fix.**
     - Record the owner's approval of the extension, or remove it.
     - Make the three documents agree.
     - Correct the HAPI description in config.relaxed.007 and in the proposed entry
       text, so that the oracle cases record HAPI's pick.

6. **config.yaml.025's threshold cannot be tested as written.**
   - **Source.** `Composer.increaseNestingDepth` (`Composer.java:402-405`, called at
     `:211` for every node: scalars, mapping keys and collections) throws when a
     node is composed while `nestingDepth > 50`. That means a node with 51 open
     ancestors.
   - **Why the wording fails.** "Nests collections more than 50 levels deep" does not
     say whether the leaf scalar or key counts. With 51 nested mappings the 51st
     mapping's key scalar is node 52, and the load fails. With 51 nested flow
     sequences whose innermost is `[]` there is no node 52, and the load succeeds.
   - **Fix.** State the boundary in nodes, with one example that loads and one that
     fails.
