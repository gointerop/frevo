# Spec delta — `add-config-application-yaml`

This is the index to the spec delta. The **normative text** — every
`#### Scenario:` with its `WHEN`/`THEN` body — lives in one capability file,
because that is the layout `openspec validate` parses and `openspec archive`
promotes into `openspec/specs/config/spec.md`:

| Capability | Delta file | Scenarios |
|---|---|---:|
| `config` | [`specs/config/spec.md`](specs/config/spec.md) | 301 |
| **Total** | | **301** |

[`keys.md`](keys.md) is normative for the four scenarios that reference its
tables (`config.key.001`, `.003`, `.004`, `.011`) and is otherwise the key
register: every inventory row, its disposition, its canonical path, its
scenarios and the change that wires it to behaviour.

This file carries no normative text of its own. It carries the ID registry,
which is the thing a later change must not collide with.

## ID allocation

Format is `<capability>.<area>.<nnn>`, written in a delta as
`#### Scenario: [<id>] <description>`. IDs are allocated once and never
renumbered or reused, because tests reference them by ID forever.

No `config.*` ID was allocated before this change: `openspec/specs/` holds
`codegen`, `model`, `path` and `server`, and the one archived change
(`2026-11-22-add-fhirpath-and-codegen-r4`) declares only `codegen.*`,
`model.*` and `path.*`. Every area below therefore starts at `001` and is
contiguous.

| Area | What it covers | IDs | Count |
|---|---|---|---:|
| `config.dump` | the effective-configuration document and `frevo-config effective` | `001`-`007` | 7 |
| `config.source` | packaged files, locations, imports, `optional:`, precedence across source kinds, JVM option variables, `/app/extra-classes/`, location syntax | `001`-`041` | 41 |
| `config.yaml` | YAML structure, YAML 1.1 scalar resolution, flattening, YAML errors | `001`-`025` | 25 |
| `config.properties` | `.properties` syntax | `001`-`012` | 12 |
| `config.profile` | profiles, profile files and documents, the packaged `cds` and `elastic` profiles, `on-cloud-platform`, profile-name validation | `001`-`027` | 27 |
| `config.env` | environment-variable name mapping | `001`-`016` | 16 |
| `config.args` | command-line arguments, `spring.application.json` | `001`-`015` | 15 |
| `config.placeholder` | `${...}` resolution, lenient and strict, `random.*`, JVM system properties | `001`-`020` | 20 |
| `config.relaxed` | relaxed property-name matching | `001`-`008` | 8 |
| `config.coerce` | value conversion and empty-value handling | `001`-`037` | 37 |
| `config.collection` | lists, sets and maps across sources | `001`-`008` | 8 |
| `config.object` | when nested objects exist | `001`-`006` | 6 |
| `config.unknown` | unknown, unbound, setter-less and not-yet-wired keys | `001`-`009` | 9 |
| `config.error` | failure output and early exit | `001`-`013` | 13 |
| `config.read` | keys the starter reads by name | `001`-`010` | 10 |
| `config.gate` | the starter's bean conditions and HAPI's `scheduling_disabled` | `001`-`027` | 27 |
| `config.key` | every key's defaults and round-trips; the inventory | `001`-`012` | 12 |
| `config.oracle` | the `config-roundtrip` harness | `001`-`005` | 5 |
| `config.perf` | load and access budgets | `001`-`003` | 3 |
| **Total** | | | **301** |

## Revision after the owner's rulings of 2026-11-22

Every open question of the first draft was decided (proposal.md,
"Decisions"). **4 IDs were added** at the end of their areas:
`config.source.023` and `.024` (Java system properties from the `-D` tokens of
`JAVA_TOOL_OPTIONS` and `JDK_JAVA_OPTIONS`), `config.profile.014`
(`on-cloud-platform` never activates) and `config.env.014` (an environment
variable named `--spring.config.location`). **1 scenario was rewritten in
place**: `config.unknown.007` now states that a key this build does not act
on yet is accepted silently, as in HAPI, instead of warned about. The other
scenarios that said "pending" keep their behaviour and now cite their register
entry or ruling. None was removed, renumbered, reused or repurposed.

## Revision after the review of 2026-11-22 (`review.md`, 13 findings)

**28 IDs were added** at the end of their areas: `config.source.025`-`.030`,
`config.profile.015`-`.018`, `config.args.008`-`.012`,
`config.placeholder.012`-`.013`, `config.unknown.008`,
`config.error.007`-`.010`, `config.read.008`, `config.gate.021`-`.024` and
`config.key.012`. **21 scenarios were rewritten in place**, keeping their
subject: `config.dump.006`, `config.source.017`, `.020`, `.023`, `.024`,
`config.yaml.003`, `.016`, `config.properties.004`, `config.profile.012`,
`config.args.007`, `config.placeholder.011`, `config.unknown.004`,
`config.error.002`, `config.read.001`, `config.gate.001`, `.005`, `.006`,
`.020`, `config.key.009`, `config.oracle.001` and `.003`. The rewrites state
what HAPI does as measured with the starter's own conditions and
`logback.xml` (`probe/`): failure output on standard output in two forms,
`/app/extra-classes/` as part of `classpath:`, `scheduling_disabled`, the
JVM's system properties and quoting, `ElasticsearchProperties`, and the
corrected `cr.enabled: yes`. None was removed, renumbered, reused or
repurposed. The delta changed after review, so the spec-reviewer must
re-review it.

## Revision after the second review of 2026-11-22

No ID was added. **4 scenarios were rewritten in place**, keeping their
subject: `config.error.002`, `.008` and `.009` and `config.oracle.003`.
Under the owner's ruling of 2026-11-22, the failure output is reproduced
verbatim only for the failure-analysis block or exception chain and the
config-related `WARN`/`INFO` lines (with HAPI's servlet-context logger
name); stack frames and every other log line (startup info, Tomcat, servlet
context, components) are not written, and the oracle compares only the
config-related lines. `DEV-0033` is approved and its scope extended
accordingly.

## Revision after the oracle findings of 2026-11-22 (O-1 to O-13)

No ID was added or removed; the count stays 232. The `config-roundtrip`
oracle's first full run inside the pinned image (Spring Framework 6.2.19,
ruled the reference) contradicted or sharpened thirteen points, and the owner
ruled that HAPI's recorded behaviour wins (proposal.md, "Oracle findings of
2026-11-22 and the owner's rulings"). **28 scenarios were rewritten in
place**, keeping their subject:

- O-1, logback status lines: `config.dump.006`, `config.error.007`, `.009`,
  `config.oracle.003`;
- O-2, O-3, environment names: `config.env.004`, `.014`;
- O-4, O-5, recorded exception lines: `config.args.007`, `.009`,
  `config.yaml.003`, `.016`;
- O-6, no version after `spring.config.location`: `config.source.007`,
  `.009`, `.010`, `.011`, `.013`, `config.key.001`, `.003`;
- O-7, gate site names: `config.placeholder.011`;
- O-8, `Bindable@<hex>`: `config.collection.002`, `config.oracle.002`;
- O-9, the bean-creation wrapper: `config.unknown.005`, `.008`;
- O-10: `config.gate.002`; O-11: `config.key.011`; O-12:
  `config.relaxed.007`; O-13: `config.key.007`;
- the jar versions and the `javac` build of the HAPI side:
  `config.oracle.001`;
- the enum action text the record shows: `config.error.002`.

The notation comment at the top of the delta now says that failure output is
on standard output, and how a scenario that replaces the default locations
without a version is to be read.

## Revision after the fourth review (`831c5ba`) and the re-record from HAPI's real `Application`

No ID was added or removed; the count stays 232. Every failing case of the
`config-roundtrip` record now comes from the image's own
`ca.uhn.fhir.jpa.starter.Application` (runner `application`; 80 of 419
cases), and the delta was diffed against the whole record. **20 scenarios
were rewritten in place**, keeping their subject (proposal.md, "Fourth review
(`831c5ba`) and the re-record from HAPI's real `Application`"):

- refresh-time log lines, per failure kind: `config.error.002`, `.008`
  (a per-kind table of the `WARN` exception and whether the `INFO` line
  appears), `config.dump.006`, `config.collection.002`, `config.gate.024`;
- the missing version: `config.gate.005` and the "fails as config.gate.005
  does" definition in the notation comment, `config.env.014`;
- strict and lenient placeholders: `config.placeholder.007`, `.011`,
  `config.read.007`;
- the CQL beans: `config.unknown.005`, `.008`;
- Jackson's location line and tab-led frames: `config.args.007`, `.009`,
  `config.error.007`, `.009`, `config.oracle.003`;
- the two runners: `config.oracle.001`;
- other clauses the record contradicted or sharpened: `config.source.016`
  (the action line), `config.source.020` (the `x.txt` cause differs from the
  `configserver:` one);
- the notation comment's reading rule (which cases set the version in
  their arguments, which in the named file), touching the text that
  `config.source.007`, `.009`, `.010`, `.011`, `.013` and `config.key.001`
  rely on without changing those scenarios' clauses.

config.oracle.003 no longer exempts the `WARN`/`INFO` logger field or
shortens the bean-creation wrapper: both rules existed only because the
record was the probe's. The `Bindable@<hex>` mask stays.

## Revision after the fifth review (`71965e8`): every case on the real `Application`

No ID was added or removed; the count stays 232. Every case now also runs on
HAPI's real `Application` (445 cases; 66 that the probe passes do not start,
the record's `application_failures`), and task 2's 26 owed cases are
recorded (proposal.md, "Fifth review (`71965e8`)"). Each new case maps to an
existing ID (`config.error.008-*` to config.error.008, `config.read.007-*`
to config.read.007). **4 scenarios were rewritten in place**, keeping their
subject:

- `config.oracle.001`: every case on both runners; a probe exit 0 means the
  configuration layer accepts the case, not that HAPI starts; the
  `application` member and `application_failures`;
- `config.error.008`: the four other properties beans, the strict reads'
  rows, the case `hapi.fhir.cr.caregaps: abc` that does not fail, and the
  recorded failure order;
- `config.read.007`: the five other reads as recorded, strict and in scope;
- `config.error.007`: a strict placeholder in a named read is in the
  run-failed list.

The notation comment now says that "starts" is the configuration layer's
verdict and points at design.md section 7's classification of the 66 cases
(all out of scope, each with its owning change), including what the bean
cycle of group F-20 means for the class-default scenarios.

## Revision after the sixth review (`c74a00c`): the version suffix

No ID was added or removed; the count stays 232. **2 scenarios were edited in
place**, keeping their subject:

- `config.read.007`: the `custom-bean-packages` and `scheduling_disabled`
  outputs name `FhirServerConfig<V>` and `'mySystemDao<V>'`, with `<V>` the
  active version (`Dstu2`, `Dstu3`, `R4`, `R4B`, `R5`), as recorded by the
  eight new cases `config.read.007-{e,f}-{dstu2,dstu3,r4b,r5}`;
- `config.error.008`: the `custom-bean-packages` row uses the same `<V>`.

`config.oracle.001`'s record count is updated (453 cases). `DEBT-0022`'s cost
now names the two splits that stop HAPI from starting (F-15, F-16).

## Revision of 2026-12-16: behaviour implemented before it was specified

**69 IDs were added**, each at the end of its area, none renumbered: the
HAPI behaviour that tasks 7 and 9 to 19 implemented and recorded in
`tasks/blockers.md` ("findings from task 7" to "findings from task 19"), one
scenario for each owner-approved deviation `DEV-0034` to `DEV-0038`, and
three YAML differences that are fixed (tasks 28 to 30):

| Area | New IDs | Subject |
|---|---|---|
| `config.dump` | `007` | logging settings (`DEV-0035`) |
| `config.source` | `031`-`041` | URL locations (`DEV-0034`), `env:`, `on-not-found`, extension matching, unknown schemes, empty list elements, `spring.config.name`, wildcard rules, duplicate resources, `_JAVA_OPTIONS`, `.xml` under optional and directory locations (`DEV-0031`) |
| `config.yaml` | `017`-`025` | residual scanner differences (`DEV-0038`); tabs, `'a'#c`, `\/` (fixed); inline merge keys, keys inside sequences, empty keys, explicit tags, nesting depth |
| `config.properties` | `008`-`012` | `!---` and comment prefixes, `[]` keys, ISO-8859-1, malformed `\u`, origin columns |
| `config.profile` | `019`-`027` | `on-cloud-platform: none`, invalid activation values, inactive documents, expressions, includes, indexed lists, the environment's name check, groups, name characters |
| `config.env` | `015`, `016` | `HashMap` name order, names with no element |
| `config.args` | `013`-`015` | JVM refusals (`DEV-0037`), relaxed `spring.application.json` lookup, Jackson details |
| `config.placeholder` | `014`-`020` | configuration-data values, inactive documents, bind failures, strict environment reads, the escape-character property, `random.*`, non-text values |
| `config.coerce` | `028`-`037` | primitives, blank text, integer text, numbers to `Boolean` and integers, enums, list elements, `byte[]`, `Duration`, JSON and tagged values |
| `config.collection` | `007`, `008` | map entries across sources, empty values and `null` elements |
| `config.object` | `006` | a value at a bean's own prefix |
| `config.unknown` | `009` | names beneath a `String` (`DEV-0036`) |
| `config.error` | `011`-`013` | name and group fields, bean failure order, when the `INFO` line is written |
| `config.read` | `009`, `010` | each condition re-reads its key; `scheduling_disabled` not read with every version gate off |
| `config.gate` | `025`-`027` | `containsProperty` first, `custom-bean-packages` twice, Unicode case folding |

**3 scenarios were edited in place**, keeping their subject:
`config.profile.014` (narrowed to real platforms; `none` is
config.profile.019), `config.gate.002` (`fhir-r4b` is a name comparison, task
18 item 1) and `config.relaxed.007` (`DEV-0032`'s output form and its reach
into reads and conditions; the entry's wording is the owner's). The
requirement sentence of "Value conversion" now excludes primitives
(config.coerce.028). design.md section 3.1's row 2 was wrong (the JSON ranks
below the arguments wherever it came from, task 10 item 1) and is corrected;
the delta's scenarios already agreed with HAPI.

Every new scenario ends with an "oracle:" clause (the notation comment of
the delta). Their cases are owed by task 27.

## Scenarios that carry a register entry

| Entry | Scenarios |
|---|---|
| `DEV-0031` — `configtree:`, `.xml`, `on-cloud-platform` for a real platform (narrowed again 2026-12-16: `none` matches HAPI) | `config.source.020`, `config.source.041`, `config.profile.014` |
| `DEV-0032` — two non-kebab spellings in one source | `config.relaxed.007` (approved 2026-11-22); `config.args.014` and the reads/conditions clause of `config.relaxed.007` (extension approved by the owner on 2026-12-18) |
| `DEV-0034` — URL locations other than `file:` and `classpath:` refused | `config.source.031` |
| `DEV-0035` — logging settings do not change the console output | `config.dump.007` |
| `DEV-0036` — names beneath a `String` property bind nothing | `config.unknown.009` |
| `DEV-0037` — JVM start refusals not reproduced | `config.args.013` |
| `DEV-0038` — residual differences from SnakeYAML's scanner | `config.yaml.017` |
| `DEV-0033` — failure output keeps only the config-related lines (no stack frames, no other log lines, no logback status lines); owner approved 2026-11-22; replacement text restated after the fourth review, still to be applied to `docs/deviations.md` | `config.dump.006`, `config.error.007`, `config.error.008`, `config.error.009`, `config.oracle.003` |
| `DEBT-0022` — named reads split from binding | `config.read.002`, `config.read.005`, `config.gate.006`, `config.gate.007` |
| `DEBT-0023` — empty `fhir_version` selects DSTU2 | `config.gate.003` |
| `DEBT-0024` — environment variables expand into the request-log templates | `config.placeholder.009` |
| `DEBT-0025` — `cr.cql.compiler.error_level` accepted and ignored | `config.relaxed.004` |
| `DEBT-0026` — `cr.cql.runtime.enable_validation` cannot be enabled | `config.unknown.005` |

The entries' text is in [`register-entries.md`](register-entries.md).
