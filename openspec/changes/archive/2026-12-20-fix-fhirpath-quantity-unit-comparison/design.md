# Design — `fix-fhirpath-quantity-unit-comparison`

## 1. What HAPI does, in one paragraph

The R4 `FHIRPathEngine` asks its worker for UCUM through
`worker.getUcumService()` at nine places (`ENGINE` =
`reference/org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/fhirpath/FHIRPathEngine.java`
at `73c432b5`): `qtyEqual` `:2265`, `qtyEquivalent` `:2338`, `opLessThan`
`:2443`, `opGreater` `:2490`, `opLessOrEqual` `:2540`, `opGreaterOrEqual`
`:2588`, `opTimes` `:2793`, `opDivideBy` `:3013` and `funcComparable` `:4631`.
The calls inside `qtyToCanonicalPair` and `qtyToCanonicalDecimal`
(`:2294`, `:2307`) are reached only after one of those. `HapiWorkerContext`
(`reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java:371-374`
at `7ab4c7c7`) throws `UnsupportedOperationException(Msg.code(274))`, whose
message is `HAPI-0274: `. No catch in the engine handles it (the generic
`catch (Exception)` blocks at `:1911-1932`, `:3251`, `:4105-4263`, `:5451`
and `:6906-6921` wrap other calls). `FhirPathR4` wraps only `FHIRException`
(`FhirPathR4.java:66-70`), and `FhirPathFilterInterceptor` catches only
`FhirPathExecutionException`, so the exception reaches the caller unchanged.
The suite's worker (`TestingUtilities.java:89`) holds a `UcumEssenceService`
and answers. The engine's `getUcumService() == null` branches are therefore
dead under both workers.

`hapi-observed.json` shows this exactly. Of 868 probes, 252 differ between the
two workers: 238 are `HAPI-0274: ` under `server`, all in `path.quantity.*`;
12 are `path.strictness.005` (`DEV-0026`) and 2 are `path.utility.024#01`,
`#03` (`memberOf`: `HapiWorkerContext.validateCode` delegates to
`IValidationSupport`, `HapiWorkerContext.java:231-305`, and answers `false`).
Every other probe is identical under both. All 238 record
`"exception": "java.lang.UnsupportedOperationException"`.

The worker this change introduces splits **only the UCUM call sites**. The
two non-UCUM differences stay as they are, the same under both Frevo workers:
the type-name retry (`DEV-0026`, amended to say so) and `memberOf`
(proposed `DEV-0051`, owned by `add-terminology-operations`, which builds the
validation-support chain the server's `memberOf` really runs against). Both
are listed in `register-entries.md`.

## 2. Decision: a worker chosen when an engine is built; the default is server-facing

Frevo's `service()` (`crates/frevo-path/src/eval/quantity.rs`) is today the
only "worker", and it always has UCUM. The change introduces a worker choice
with two values, **server-facing** and **suite**, fixed when the engine is
built.

Options considered:

| Option | For | Against |
|---|---|---|
| (a) default suite, server-facing opt-in | no existing test changes its setup | every future server caller must remember to opt in. Forgetting is silent: the caller gets a boolean where HAPI raises, the very bug this change fixes. It also contradicts the strictness requirement: "default to the values `FhirPathR4` sets, because that is the configuration the server runs" |
| **(b) default server-facing, suite opt-in** (chosen) | matches the strictness rule (`path.strictness.001`); a server caller cannot get the wrong worker; the server needs no UCUM file | the in-process tests of suite-worker scenarios (`path.quantity.001` to `.027`, `path.math.015`-`.017`, `path.compare.*` quantity cases) must select the suite worker explicitly |
| (c) one process-wide switch (environment variable or installed flag) | small change | the oracle harness, the differential bin and the tests run both workers in one process; a global would make them order-dependent. It would also be a setting no HAPI configuration has |
| (d) let `HostServices` own UCUM | reuses an existing seam | HAPI's worker and host services are independent (`FhirPathR4.setEvaluationContext` sets the host services separately, `FhirPathR4.java:99`), and `ServerHostServices` is used by both search extraction and `_fhirpath` |

Consequences:

- **Good.** Server-facing callers (search-parameter extraction, `_fhirpath`)
  get HAPI's behaviour with no extra code. The server never loads
  `ucum-essence.xml`, so a deployment does not need the file, which may be
  redistributed only unmodified (`oracles/PINS.md`).
- **Bad.** Two answer sets for the same expression are now both "correct", one
  per worker. The differential has to grade each `path.quantity.*` probe twice
  (section 6). Every test must say which worker it means.
- **Revisit when** a third HAPI worker becomes observable. The likely one is
  the validator's worker (`add-validator-core`), if its `getUcumService()`
  behaves unlike both.

The choice is not a configuration flag in the sense of the owner's rule of
2026-11-08. No `hapi.fhir.*` key, environment variable or file selects it
(`path.quantity.028`). It mirrors two HAPI workers that both exist in HAPI
8.12.0. It does not offer the specification's behaviour.

The API shape is the implementer's (for example an `Evaluator::with_worker`
builder beside `with_settings`, and a `Worker` enum exported from `lib.rs`).
The spec fixes only the observable behaviour: the default, and the
independence from settings, host services, application context and time zone.

## 3. Where Frevo must raise, and in what order

The order inside each operation is observable. A different order changes
which error, or whether any error, comes out (`path.quantity.031`, `.033`).

| HAPI | Checks before the worker call (answer without raising) | Then |
|---|---|---|
| `opEquals` / `opNotEquals` `:2103-2159` | empty operand → empty; size mismatch → `false` / `true`; pairwise loop, `=` stops at the first `false`, `!=` at the first `true` | per pair, `doEquals` |
| `doEquals` → `qtyEqual` `:2190-2192`, `:2258-2265` | not both `instanceof Quantity` → other rules; both values absent → `true`; one absent → `null` | **raise**, before system, code or unit are read |
| `opEquivalent` / `opNotEquivalent` `:2363-2405` | size mismatch → `false` / `true`; for each left item, right items in order until one matches; stop at the first left item with no match | per pair, `doEquivalent` |
| `doEquivalent` → `qtyEquivalent` `:2204-2206`, `:2331-2338` | as `qtyEqual`, with a `null` then unboxed (the `NullPointerException` of `path.quantity.009`) | **raise** |
| `doEquivalent` over two complex items `:2228-2252` | child properties merged in order; a property on one side only, or values on one side only, → `false`; each pair of values recursively | a pair of valued `Quantity` children → `qtyEquivalent` → **raise** (`path.quantity.031`). `doEquals` uses `Base.compareDeep` for complex items (`:2199-2200`) and never recurses into `qtyEqual` |
| `opLessThan` `:2409-2455` | empty → empty; not exactly one `Quantity` each (by `fhirType()`) → empty; `code` lists equal → compare `value` | **raise** |
| `opGreater` / `opGreaterOrEqual` `:2457-2502`, `:2554-2600` | as above, with `unit` lists | **raise** |
| `opLessOrEqual` `:2504-2552` | as above; `lunit`/`runit` both absent or equal → compare values; `lunit` absent and `runit` present → `NullPointerException` (`:2537`) | **raise** |
| `opTimes` / `opDivideBy` `:2768-2808`, `:2983-3027` | empty → empty; size > 1 and wrong-type errors; numeric branches | both `instanceof Quantity` → **raise** |
| `funcComparable` `:4609-4641` | focus and argument each one `Quantity`; systems present and equal; codes present; equal codes → `true` | UCUM system → **raise**; otherwise `false` |
| `doContains`, `funcDistinct`, `funcIsDistinct`, `opIn`, `opContains` | their own loops (`path.quantity.039`) | per pair, `doEquals` |

Frevo's present code asks `service()` lazily: inside `canonical_pair` after the
system check, and inside `func_comparable` after the code checks. For the
server-facing worker the raise must sit where HAPI's call sits. In particular
it comes **before** the UCUM-system test in `qtyEqual` and `qtyEquivalent`,
which is why `1 year = 1 year` and the non-UCUM data of `path.quantity.018`
raise (`path.quantity.018#10`, `#13`). It comes **after** the code-equality
shortcut in `comparable()`.

## 4. The error

An execution error, message `HAPI-0274: ` exactly (with the trailing space), no
offset, raised from the evaluation stage only (`path.quantity.029`). It
**identifies its kind** as `java.lang.UnsupportedOperationException`, which is
distinct from every other failure kind the engine reports (other failures are
`FHIRException`-class, or the NullPointerException and NumberFormatException
failures section 6 lists, whose class this change does not grade).
The kind is observable in HAPI because the callers dispatch on the class:

- `FhirPathR4.evaluate` (`FhirPathR4.java:66-70`) wraps only `FHIRException`
  into `FhirPathExecutionException` `HAPI-0255: `. This one passes through
  unwrapped, so Frevo's evaluate surfaces neither prefix it nor convert it to
  `HAPI-0256: `.
- `FhirPathFilterInterceptor` (`FhirPathFilterInterceptor.java:80-84`) turns
  only `FhirPathExecutionException` into `InvalidRequestException`
  `HAPI-0327: Error parsing FHIRPath expression: ...` (HTTP 400). This one
  escapes the catch, and the server's generic handling answers instead
  (`add-fhirpath-filter-interceptor` reproduces that).
- `BaseSearchParamExtractor.extractValues` (`:942-948`) catches every
  `Exception` and throws `InternalErrorException` `HAPI-0504` with the
  `failedToExtractPaths` text built from `e.toString()`. The path text there
  therefore ends `java.lang.UnsupportedOperationException: HAPI-0274: `
  (`add-search-core` reproduces that).

So the error must expose the Java class name (for example an error kind whose
`java_class()` is `"java.lang.UnsupportedOperationException"`), not merely the
message. The static check pass is unaffected.

## 5. UCUM data

Under the server-facing worker, the process-wide essence `OnceLock`
(`quantity.rs`, `SERVICE`) is never initialised by evaluation
(`path.quantity.042`). The suite worker keeps `path.quantity.016`'s loading
and failures unchanged. A process may run both workers. The data the suite
worker loads is the same for every engine, as today.

## 6. Oracle plan, and what the oracle-builder needs

**Probes owed** (`harness/fhirpath-compare/differential/probes.py`, each under
both workers). Each id is the one the scenario names; the expressions are
the ones the scenario lists, in order:

| Probes | Scenario |
|---|---|
| `path.quantity.015#02` to `#08` | `.015` (the rest of the `DEV-0005` confirmation set) |
| `path.quantity.029#01`, `#02` (`#02` with `check="run"` over `patient-example.xml`) | `.029` |
| `path.quantity.031#01` to `#03` | `.031` (`!~`) |
| `path.quantity.031#04` to `#08` | `.031` (`~`/`!~` over complex items, the `=` converse, `Observation ~ Observation`) |
| `path.quantity.032#01` to `#23` | `.032` |
| `path.quantity.033#01` (`testLessThan33`'s expression and input) | `.033` |
| `path.quantity.034#01`, `#02` | `.034` |
| `path.quantity.035#01` | `.035` |
| `path.quantity.036#01` to `#03` | `.036` |
| `path.quantity.038#01` to `#03` (`Comparable1` to `3`) | `.038` |
| `path.quantity.039#01` to `#15` | `.039` |
| `path.quantity.040#01` to `#08` | `.040` |

Two new hand-built inputs under `harness/fhirpath-compare/differential/inputs/`
(written by `probes.py`, as the existing ones are):
`parameters-quantities-novalue.xml` (`.032#11`-`#14`) and
`parameters-quantities-age.xml` (`.040#04`-`#08`), with the contents the
scenarios state. The `DEV-0005` confirmation set is observed but not yet in a
committed record. Its probes make it one.

**Running the Java probe** (`harness/hapi-fhirpath-differential/README.md`)
needs:

- the fetched oracle content. `oracles/fhir-test-cases/fetched/ucum/ucum-essence.xml`
  is **missing in this worktree and the main checkout**. Fetch it with
  `bash oracles/fetch.sh --only fhir-test-cases`. It is fetched, never
  committed (licence, `oracles/PINS.md`), and the suite worker needs it on
  both sides;
- `hl7.fhir.r4.core#4.0.1` in the FHIR package cache;
- a JDK and Maven (the README's run used Adoptium 25.0.1 and `ucum` 1.0.9).

The server-worker outcomes need no UCUM file on either side.

**Grading changes** in `harness/fhirpath-compare/src/bin/differential.rs`:

- evaluate each probe on Frevo under the worker its `worker` field names,
  instead of always the suite worker;
- for every `path.quantity.*` probe, evaluate and grade under **both**
  workers, against HAPI's record for the same worker;
- remove `documented="DEV-0029"` from the `path.quantity.019` probes, so each
  must `agree`;
- for every probe whose HAPI outcome is `HAPI-0274: ` (238 under `server`),
  compare the `exception` field (`java.lang.UnsupportedOperationException`)
  as well as stage and message. Frevo's side reports the kind its error
  identifies (`path.quantity.029`). For every other failing probe, the
  `exception` field is **not** compared. HAPI records
  `java.lang.NullPointerException` (24 `suite`, 2 `server`) and
  `java.lang.NumberFormatException` (9, `path.quantity.024`) there, and no
  scenario states those classes. Stage and message are compared as today.
  Exposing those classes is left to the callers' changes that observe them
  (`add-search-core`'s `HAPI-0504` text embeds `e.toString()`);
- leave `path.utility.024` and `path.strictness.005` graded under the worker
  they name today (`suite`). Their server-side differences are `DEV-0051` and
  `DEV-0026`, not this change's.

**In-process tests** (`crates/frevo-path/tests/path_quantity.rs` and a new
file if the implementer prefers): `// covers:` one test per scenario
`path.quantity.028` to `.043`. `.015` and `.019` are rewritten to assert both
workers. `.042` must run in a process where `FREVO_UCUM_ESSENCE` names a
missing file and nothing is installed. `cargo nextest` runs each test in its
own process, so a dedicated test is enough, provided it sets the variable
before the first quantity operation. Existing tests of suite-worker scenarios
change only their engine construction. **No assertion is relaxed, deleted or
`#[ignore]`d.** The `.019` test's `!message.contains("HAPI-0274")` assertions
are replaced because the scenario they covered changes, not because they
fail.

**HL7 suite:** the oracle harness (`crates/frevo-path/tests/oracle/engine.rs`,
which builds `Evaluator::new`) selects the suite worker. `path.oracle.012`'s
gate and the recorded statuses do not change (`path.quantity.043`).

## 7. UNVERIFIED, in one place

Derived from the pinned source, not yet observed. Each is owed as a probe
in section 6. If a probe records something else, the probe wins and the
scenario is corrected (by the proposer) before implementation:

- `!~` raising, and `~`/`!~` over complex items holding quantities (`.031`);
- the not-reached cases of `.032`, including the short-circuits and the
  `opEquals`/`opNotEquals` asymmetry;
- `testLessThan33` under the server-facing worker (`.033#01`);
- `>=` and `<=` with differing calendar units (`.034#01`, `#02`, `.035#01`);
- the ordered-operator empties of `.036`;
- `Comparable1` to `3` raising (`.038`);
- every collection-operation case of `.039`;
- resource-data and `Age`/`Duration` cases of `.040`;
- the `where()` and check-pass cases of `.029`.

Observed: everything cited with a probe id from `hapi-observed.json`, and the
`DEV-0005` confirmation set.

## 8. Performance budget

FHIRPath evaluation is on the ingest path (search-parameter extraction) and
will be on the read path (`_fhirpath`). This change adds one test of the
worker at each of the nine call points. Under the server-facing worker it
removes the UCUM canonicalisation from those operations, because they now
fail at once.

Budget, measured by `bench/micro/workloads.yaml` (`cargo bench -p frevo-path
--bench path_micro`, `cargo bench -p frevo-model --bench path_bytes`):

| Workload | Scenario | Budget |
|---|---|---|
| `path-compile` | `path.perf.001` | median ≤ 20 µs (unchanged) |
| `path-eval-compiled` | `path.perf.002` | median ≤ 5 µs per evaluation, no reparse (unchanged) |
| `path-extract-patient` | `path.perf.003`, `.004` | median total ≤ 300 µs; `untouched_elements_materialised = 0` (unchanged) |
| `path-suite-wallclock` | `path.perf.005` | ≤ 10 s, suite worker (unchanged) |
| all rows | `path.perf.006` | none more than 10% slower than `bench/micro/baseline.json` |

No new workload is needed: none of the Patient search-parameter expressions
compares quantities, so `path-extract-patient` measures the added worker test
on the unaffected path. The pull request reports before/after medians for
the four rows.

## 9. Generated code, dependencies

None. No `@generated` file changes. No new crate dependency, runtime or dev.

## 10. Registers

See `register-entries.md`: `DEV-0029` rewritten (HAPI chosen); `DEV-0005` and
`DEBT-0001` amended; the 2026-11-20 blocker resolved; the `tasks/graph.yaml`
status updated at archive. No new deviation and no known gap.
