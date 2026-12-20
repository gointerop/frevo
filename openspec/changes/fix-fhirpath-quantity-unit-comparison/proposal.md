# fix-fhirpath-quantity-unit-comparison

## Why

HAPI FHIR 8.12.0 evaluates FHIRPath on the server through `FhirPathR4` and
`SearchParamExtractorR4`. Both build the R4 `FHIRPathEngine` over
`HapiWorkerContext`, whose `getUcumService()` throws
`UnsupportedOperationException("HAPI-0274: ")`. So on the server-facing path,
`1 'cm' < 1 's'`, `1 'cm' = 1 's'` and every other quantity operation that asks
the worker for UCUM raise `HAPI-0274: `. This was confirmed in-process on
2026-11-21 (`DEV-0005`, confirmation line) and recorded for 238 probes in
`harness/fhirpath-compare/differential/hapi-observed.json`. Frevo answers with
UCUM in every configuration (`DEV-0029`), so it returns a boolean where HAPI
raises.

On 2026-11-22 the owner ruled on `DEV-0005`: "Do as hapi does." Frevo must
raise the same error there. That makes the current behaviour an undocumented
difference from HAPI, which is a bug. The same ruling resolves the
2026-11-20 blocker "quantity operations under HAPI's server-facing worker"
(`tasks/blockers.md`) as its option (b): the server-facing configuration
raises, and the oracle harness keeps the suite worker's answers.

## What changes

`crates/frevo-path` gains two **workers**, chosen when an engine is built
(`path.quantity.028`):

- **server-facing** (the default): it stands for `HapiWorkerContext`. Wherever
  HAPI's engine asks the worker for its UCUM service, evaluation fails with
  exactly `HAPI-0274: ` (`path.quantity.029`). Everywhere else it answers as
  the suite worker does. It never reads `ucum-essence.xml`
  (`path.quantity.042`).
- **suite**: it stands for the UCUM-equipped worker the pinned suite runs with.
  This is today's behaviour, unchanged, and it is what the oracle harness uses
  (`path.quantity.043`).

The raise points are HAPI's, operator by operator (`path.quantity.030` to
`.041`):

| Operation | Raises under the server-facing worker when |
|---|---|
| `=`, `!=` | the two items are quantities and both have a value, **whatever their units** (`.030`) |
| `~`, `!~` | the same, also when the quantities are children of the complex items compared (`doEquivalent` recurses; `=` does not) (`.031`) |
| `<` | two single `Quantity` items whose `code` lists differ (`.033`) |
| `>`, `>=` | two single `Quantity` items whose `unit` lists differ (`.034`) |
| `<=` | the left `unit` is present and differs from the right one (`.035`) |
| `*`, `/` | a single quantity on each side, after the size and type checks (`.037`) |
| `comparable()` | both are UCUM, both codes are present, and the codes differ (`.038`) |
| `\|`, `union()`, `distinct()`, `isDistinct()`, `intersect()`, `exclude()`, `in`, `contains` | they compare two valued quantities (`.039`) |

Anything that never reaches those points answers as before: empty operands,
size mismatches, short-circuited operands, two quoted-code literals under
`>`, `>=` and `<=`, navigation, `+`, `-`, boundaries and the static check
(`.032`, `.036`, `.041`). Quantities from resource data, and the types derived
from `Quantity`, follow the same rules (`.040`).

The spec delta modifies the requirement "Quantities and UCUM". It reconciles
`path.quantity.015` (a boolean under the suite worker, `HAPI-0274: ` under the
server-facing one) and `path.quantity.019` (Frevo now reproduces the failures;
the `DEV-0029` "Frevo answers" clause is removed). It also adds one clause to
`.016` and updates the four `DEV-0029` mentions in `.020`, `.024`, `.025` and
`.027`. The titles of `.015` and `.019` are kept
verbatim, because OpenSpec matches a MODIFIED scenario by its title; their
bodies say which worker each clause describes. It adds the requirement "Quantity operations under the server-facing
worker" with `path.quantity.028` to `.043`. No scenario ID is renumbered or
reused; `.028` to `.043` were free in `openspec/specs/**` and in the archive.

### Scope, against the ruling's wording

The ruling names "`<`, `<=`, `>`, `>=`, `=`, `!=`, `~` or `!~` [meeting] two
quantities whose units differ". HAPI goes further, in two ways:

- `qtyEqual` and `qtyEquivalent` ask the worker before they read any unit, so
  `1 'mg' = 1 'mg'` raises too (observed, `path.quantity.019#01`).
- The same worker call sits in `*`, `/`, `comparable()` and every collection
  operation that tests equality.

The ruling's operative words are "Do as hapi does", and the standing rule is
that HAPI's behaviour prevails. So this change covers all of HAPI's raise
points, not only the eight operators with differing units. Doing less would
leave `DEV-0029` half-open, with Frevo answering where HAPI raises for
`1 'mg' = 1 'mg'`, `2 'cm' * 1 'm'` and `1 'cm'.comparable(1 '[in_i]')`. This
is listed under "Questions for the owner" for confirmation, not as a blocker.

## Upstream source

| What | Path | Pin |
|---|---|---|
| R4 `FHIRPathEngine` (`qtyEqual` `:2258`, `qtyEquivalent` `:2331`, `opLessThan` `:2409`, `opGreater` `:2457`, `opLessOrEqual` `:2504`, `opGreaterOrEqual` `:2554`, `opTimes` `:2768`, `opDivideBy` `:2983`, `funcComparable` `:4609`, `doContains` `:2846`, `funcDistinct` `:5659`, `funcIsDistinct` `:5313`) | `reference/org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/fhirpath/FHIRPathEngine.java` | `org.hl7.fhir.core` 6.9.12, `73c432b5f43ddbce979978a760ec4aa81e929094` |
| `HapiWorkerContext.getUcumService()` / `setUcumService()` (`:371-379`) | `reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java` | `hapi-fhir` v8.12.0, `7ab4c7c7c49281496faa1b3c2498a652457669ae` |
| `FhirPathR4` (engine over `HapiWorkerContext`, `:34-40`; `HAPI-0255` wrapping of `FHIRException` only, `:66-70`) | `reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/fluentpath/FhirPathR4.java` | same |
| `SearchParamExtractorR4.initFhirPath` (`:99-101`) | `reference/hapi-fhir/hapi-fhir-jpaserver-searchparam/src/main/java/ca/uhn/fhir/jpa/searchparam/extractor/SearchParamExtractorR4.java` | same |
| `FhirPathFilterInterceptor` (catches only `FhirPathExecutionException`, `:80-84`) | `reference/hapi-fhir/hapi-fhir-server/src/main/java/ca/uhn/fhir/rest/server/interceptor/FhirPathFilterInterceptor.java` | same |
| suite worker (`TestingUtilities.context()`, `:89`) | `reference/org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/test/utils/TestingUtilities.java` | `73c432b5` |

No HAPI JUnit test asserts `HAPI-0274`. A `git grep` of
`hapi-fhir-structures-r4/src/test` and
`hapi-fhir-validation/src/test/java/org/hl7/fhir/r4` at the pin finds neither
the code nor `getUcumService`. The one R4 JUnit case that puts quantities
through `ctx.newFhirPath()`,
`hapi-fhir-validation/src/test/java/org/hl7/fhir/r4/utils/FhirPathEngineR4Test.java`
`testComponentCode` (`:74-88`), only navigates them and expects two results.
That agrees with `path.quantity.041`. The raise points are pinned by the
in-process probe instead.

Target crate: `frevo-path` only. The harness changes are in
`harness/fhirpath-compare/` and `harness/hapi-fhirpath-differential/`, which
are not crates of the workspace product.

## Oracle

- **Differential, in-process** (graded): `harness/hapi-fhirpath-differential/`
  runs HAPI 8.12.0's R4 `FHIRPathEngine` under both workers (`server` =
  `HapiWorkerContext`, `suite` = `SimpleWorkerContext` + `UcumEssenceService`).
  `harness/fhirpath-compare/src/bin/differential.rs` runs the same probes on
  Frevo. Selector: every probe whose scenario is `path.quantity.*`, graded
  under **both** workers. For the others, the worker each probe names, as
  today. Verdict required: `agree` for every one, with no `documented`
  marker on any `path.quantity.019` probe. The owed probes are listed in
  design.md section 6.
- **HL7 FHIRPath suite** (`oracles/fhirpath/tests-fhir-r4.xml`, all 1,191
  cases, under the suite worker): every case's status unchanged, rate at or
  above HAPI's (`path.oracle.012`, `path.quantity.043`).
- **In-process tests** in `crates/frevo-path/tests/`: one or more per scenario
  `path.quantity.028` to `.043`, plus the rewritten `.015` and `.019` tests.
  `.042` (no UCUM data) is Frevo-only and graded only here.
- No live-server case: no HTTP surface evaluates FHIRPath yet.

## Out of scope

| What | Covered by |
|---|---|
| The HTTP answer when `_fhirpath` evaluation raises `HAPI-0274: ` (it escapes `FhirPathFilterInterceptor`'s catch) | `add-fhirpath-filter-interceptor` |
| What a write or search does when a search-parameter expression raises during extraction, and HAPI's `\|` splitting before evaluation (`BaseSearchParamExtractor.split`) | `add-search-core` |
| Which worker the validator's FHIRPath invariants run under (HAPI's validator worker is not `HapiWorkerContext`) | `add-validator-core` |
| The no-UCUM `null` branch of `FHIRPathEngine` (`:2443-2445` etc.): unreachable under both HAPI workers and both Frevo workers (`path.quantity.015`) | not ported, by design |
| A specification-semantics dimension check (`DEBT-0001`) | unchanged; its trigger still stands for the suite worker |
| CQL quantity semantics | `add-cql-engine` |
| `memberOf` under the server-facing worker (`HapiWorkerContext.validateCode` → `IValidationSupport`; probes `path.utility.024#01`, `#03` answer `false` on HAPI's bare `FhirContext`), and the type-name retry (`DEV-0026`). The worker splits only UCUM | proposed `DEV-0051` (`add-terminology-operations`); `DEV-0026` amended |

## Questions for the owner

0. **New deviation `DEV-0051` needs approval** (`register-entries.md`
   section 5). Under HAPI's server-facing worker,
   `Patient.name.use memberOf 'http://hl7.org/fhir/ValueSet/name-use'` is
   `false` (validation goes to `IValidationSupport`); under the suite worker,
   and in Frevo under both workers, it is `true`. The proposal is that Frevo
   keeps one `memberOf` behaviour until `add-terminology-operations` builds
   the server's validation-support chain and states the server answer.

1. **Scope.** This change applies every raise point HAPI has under
   `HapiWorkerContext` (including equal units, `*`, `/`, `comparable()` and the
   equality-based collection operations), not only "units differ" for the
   eight operators. Confirm. (It follows "Do as hapi does", so work proceeds on
   that reading.)
2. **`DEV-0029` is rewritten, not withdrawn.** After this change, Frevo
   matches HAPI under both workers. But HAPI's server-facing failure still
   differs from the FHIRPath specification, where these operations are not
   errors. So `DEV-0029` becomes an entry of the first kind (HAPI chosen),
   following the blocker's option (b). The proposed text is in
   `register-entries.md`. It needs the owner's acknowledgment at the
   checkpoint.

## Impact

- `frevo-path` public API: a worker choice on engine construction. The
  default changes from UCUM-backed answers to `HAPI-0274: ` for the
  operations above. Every existing in-process test of a suite-worker scenario
  must select the suite worker explicitly; no assertion changes.
- No new dependency, no generated code, no configuration key.
- Registers: `DEV-0029` rewritten; `DEV-0005`, `DEV-0026` and `DEBT-0001`
  amended; the 2026-11-20 blocker resolved; **new `DEV-0051` proposed**
  (`register-entries.md`). No known gap.
- The error exposes its Java exception kind (`path.quantity.029`), which the
  differential compares.
