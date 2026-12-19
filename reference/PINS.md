# Upstream reference pins

These repositories are cloned **read-only** into `reference/` by
`reference/clone.sh`. They are git-ignored, never modified, and never compiled
into the product. They exist so that agents can read the behaviour being ported
and so that every ported file can name its origin.

Resolution method, so this table can be rebuilt from scratch:

1. The starter release built on HAPI FHIR 8.12.0 is the newest `image/v8.12.0-*`
   release of `hapi-fhir-jpaserver-starter` (`image/v8.12.0-2`, published
   2026-10-02).
2. That starter's `pom.xml` declares parent `ca.uhn.hapi.fhir:hapi-fhir:8.12.0`
   and property `clinical-reasoning.version = 4.13.0`
   (`org.opencds.cqf.fhir:cqf-fhir-cr-hapi`).
3. `hapi-fhir` at `v8.12.0` declares `<fhir_core_version>6.9.12</fhir_core_version>`.
4. `clinical-reasoning` at `v4.13.0` declares, in `gradle/libs.versions.toml`,
   `hapi = "8.12.0"` (consistent with 1) and `cql = "5.4.0"`.
5. `org.hl7.fhir.core` `6.9.12` declares `org.fhir:ucum` `1.0.10` in its `pom.xml`
   (dependencyManagement); the source is `FHIR/Ucum-java` at tag `1.0.10`
   (added 2026-11-20 with the owner's approval).
6. The Spring sources define the configuration binding and property-source
   behaviour that `application.yaml` relies on (ruling of 2026-11-22, task 5 of
   `add-config-application-yaml`): `spring-projects/spring-boot` at `v3.5.14`,
   `spring-projects/spring-framework` at `v6.2.19` and SnakeYAML at
   `snakeyaml-2.4`, the YAML parser Spring Boot 3.5 manages. All three are
   Apache-2.0 (each tree's `LICENSE.txt` and, for SnakeYAML, its `pom.xml`).
   The Spring Framework pin is 6.2.19, not 6.2.18 (ruling of 2026-11-22): the
   pinned HAPI image `hapiproject/hapi:v8.12.0-2` ships `spring-core`,
   `spring-beans`, `spring-context`, `spring-aop` and `spring-expression` 6.2.19,
   and the image defines the reference. Spring Boot 3.5.14 and SnakeYAML 2.4 match
   the image; its `slf4j-api` is 2.0.16 and it has no `spring-jcl` jar.
7. The pinned image `hapiproject/hapi:v8.12.0-2` ships `jackson-core` and `jackson-databind`
   2.21.6 in `WEB-INF/lib`. They define the JSON parse errors and locations
   `SPRING_APPLICATION_JSON` shows (`frevo-config` `src/sources/json.rs`) and the
   `DefaultPrettyPrinter` layout HAPI writes (`frevo-server` `src/respond.rs`). Both
   are Apache-2.0 (each tree's `LICENSE`). The pins are the upstream release tags;
   the code `frevo-config` cites was read from the Maven Central sources jars of
   the same version, and the jars were not compared byte for byte with the tags.

| Repository | Ref | Commit SHA | Role |
|---|---|---|---|
| `hapifhir/hapi-fhir-jpaserver-starter` | `image/v8.12.0-2` | `377e6eba316920082e6a90551b488e4599a71eb8` | Configuration surface and wiring being matched (`application.yaml`, `AppProperties`) |
| `hapifhir/hapi-fhir` | `v8.12.0` | `7ab4c7c7c49281496faa1b3c2498a652457669ae` | Reference behaviour for storage, search, jobs, subscriptions, MDM, providers |
| `hapifhir/org.hl7.fhir.core` | `6.9.12` | `73c432b5f43ddbce979978a760ec4aa81e929094` | Validator, FHIRPath engine, converters, model definitions |
| `cqframework/clinical_quality_language` | `v5.4.0` | `c41c21f5616a0da82d49e32a9cc3a5b3ca299bc2` | CQL to ELM translator and ELM engine |
| `cqframework/clinical-reasoning` | `v4.13.0` | `ccba474a2fba73329353b41d270f9d0001d6cb52` | Measures, care gaps, `$apply`, SDC, CDS Hooks |
| `FHIR/Ucum-java` | `1.0.10` | `db9d22ade3f0f4a667b45817b85a9ac4534e4224` | UCUM library (`org.fhir:ucum`, BSD-3-Clause) that the FHIRPath engine uses for quantity arithmetic and `Decimal` |
| `spring-projects/spring-boot` | `v3.5.14` | `7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4` | Configuration binding, relaxed names, placeholder resolution and `application.yaml` loading (Apache-2.0) |
| `spring-projects/spring-framework` | `v6.2.19` | `6214eae8bd02c2ed7ab382bb8d16a9cc6de49522` | `Environment`, property sources, `PropertyResolver` placeholder and conversion-service behaviour (Apache-2.0) |
| `snakeyaml/snakeyaml` | `snakeyaml-2.4` | `558c81a4893726c3c03f5c433fed69e79001899e` | YAML parser under Spring Boot's YAML loading (Apache-2.0); hosted on Bitbucket, not GitHub |
| `FasterXML/jackson-core` | `jackson-core-2.21.6` | `2443bf1164ef8deac09c0942ac04eac1f31ca85d` | JSON parser and pretty printer in the pinned image (`jackson-core-2.21.6.jar`): the `SPRING_APPLICATION_JSON` parse errors and locations of `frevo-config` and the pretty layout of `frevo-server` (Apache-2.0; `NOTICE` carries its notice) |
| `FasterXML/jackson-databind` | `jackson-databind-2.21.6` | `5cf4246e1be4a579dbb64c83ef06a961381ca1a2` | Map and untyped-object deserialisers behind Spring Boot's JSON parser in the pinned image (Apache-2.0) |

> `image/v8.12.0-2` is an **annotated** tag: its tag-object SHA is
> `787185517037226c5355018f6bf5a902d830ecae`, and the commit it points at is
> `377e6eba316920082e6a90551b488e4599a71eb8`. The table records commits, which
> is what `git rev-parse HEAD` reports in a clone and what provenance headers
> must cite. `snakeyaml-2.4` is likewise annotated: its tag-object SHA is
> `e39a974bff7f1f75e5af32d172d063b39453d08c` and its commit is
> `558c81a4893726c3c03f5c433fed69e79001899e`. The Jackson tags are annotated too: the tag objects are
> `2b23936a1af676df9e1490f439ede28db9778d5d` (`jackson-core-2.21.6`) and
> `cb9b6016df2f06501382cb40882cfc8ffa548a28` (`jackson-databind-2.21.6`); the table records
> the commits they point at. The other tags are lightweight,
> so tag and commit coincide.

## Version note

**Ucum-java.** The pin is 1.0.10, the version `org.hl7.fhir.core` 6.9.12 declares. Live
HAPI 8.12.0 resolves `org.fhir:ucum` to **1.0.9** (`hapi-fhir/pom.xml:1148`, managed
at `:1985-1989`). The two jars are identical for every class the FHIRPath engine
uses except `XmlDefinitionsParser`: the short `yyyy-MM-dd` `revision-date`
form loads only on 1.0.10, and the spec states that branch
(`path.quantity.016`). The owner chose on 2026-11-21 to keep 1.0.10 so that the
citations stay valid; the differential run against live HAPI settles anything
else.


`hapi-fhir` `v8.12.1` exists upstream. The target set by the project owner is
**8.12.0**, and the starter's newest 8.12.x image release is built on 8.12.0, so
8.12.0 is what the differential oracle runs. Moving the pin is a deliberate,
reviewed change, not a routine dependency bump: it changes the definition of
correct for every gate.

## Refreshing

```bash
bash reference/clone.sh
```

The script is idempotent: an existing clone is left alone. To re-pin, delete the
directory and update this table in the same commit.
