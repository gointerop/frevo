# Register entries — `fix-fhirpath-quantity-unit-comparison`

This is text for the coordinator. It follows the entry formats of
`docs/deviations.md`, `docs/tech-debt.md` and `tasks/blockers.md`. The
proposer writes nothing outside this directory. **No new deviation, debt or
known gap is proposed, except one new deviation: `DEV-0051` (section 5)
needs the owner's approval.** The other entries amend existing ones so that
they agree with the owner's ruling of 2026-11-22 on `DEV-0005` ("Do as hapi
does").

| Entry | Action |
|---|---|
| `DEV-0029` | rewrite (section 1): the chosen behaviour becomes HAPI's; it stays a HAPI-versus-specification entry |
| `DEV-0005` | append a line (section 2) |
| `DEBT-0001` | replace its ruling note (section 3) |
| `DEV-0026` | amend its chosen behaviour and rationale (section 6) |
| `DEV-0051` | **new, proposed, awaits the owner** (section 5) |
| `tasks/blockers.md`, 2026-11-20, "quantity operations under HAPI's server-facing worker" | append a resolution (section 4) |
| `tasks/graph.yaml`, `docs/inventory.md` | at archive (tasks.md task 11) |

`harness/scripts/check-registries.sh` holds after these: `DEV-0029`'s Debt
stays `none`, `DEV-0051`'s Debt is `none`, and `DEV-0005` ↔ `DEBT-0001`
reciprocity is unchanged.

---

## 1. `docs/deviations.md` — `DEV-0029`, replace the entry

### DEV-0029 — quantity operations raise `HAPI-0274: ` under the server-facing worker, where the specification computes them

- **Area:** path
- **Scenario IDs:** path.quantity.015, path.quantity.019, path.quantity.028, path.quantity.029, path.quantity.030, path.quantity.031, path.quantity.033, path.quantity.034, path.quantity.035, path.quantity.037, path.quantity.038, path.quantity.039, path.quantity.040
- **HAPI 8.12.0 behaviour:** `HapiWorkerContext.getUcumService()` throws
  `UnsupportedOperationException("HAPI-0274: ")`
  (`hapi-fhir-structures-r4/.../hapi/ctx/HapiWorkerContext.java:372-374`). It is
  the worker of `FhirPathR4` (`FhirPathR4.java:34-36`, the R4
  `newFhirPath()`, `FhirR4.java:54-57`) and of `SearchParamExtractorR4`
  (`:99-101`). So under HAPI's server-facing engine the following raise:
  every `=`, `!=`, `~` and `!~` between two valued quantities, whatever their
  units, including pairs of quantity children reached by `~`/`!~` over
  complex items (`ENGINE:2228-2250`); `<` when the `code` lists differ; `>` and `>=` when the `unit` lists
  differ; `<=` when the left `unit` is present and differs; quantity `*` and
  `/`; `comparable()` over two different UCUM codes; and the collection
  operations that test equality (`ENGINE:2265`, `2338`, `2443`, `2490`,
  `2540`, `2588`, `2793`, `3013`, `4631`). Observed in-process for 238 probes
  (`harness/fhirpath-compare/differential/hapi-observed.json`, `server`) and
  in `DEV-0005`'s confirmation (2026-11-21). The suite's worker carries a
  UCUM service (`TestingUtilities.java:89`) and answers.
- **Specification requirement:** FHIRPath 2.0.0 — quantities compare, add and
  multiply through UCUM; none of these operations is an error.
- **Chosen behaviour:** HAPI. Frevo has two workers
  (`path.quantity.028`). The server-facing worker, the default, raises
  `HAPI-0274: `, identified as `java.lang.UnsupportedOperationException`
  (`path.quantity.029`), exactly where HAPI's does. The suite worker, used by the
  oracle harness, answers as the suite's worker does.
- **Configuration flag:** none. The worker is chosen by the code that builds an
  engine; no `hapi.fhir.*` key selects it.
- **Debt:** none
- **Rationale:** owner ruling of 2026-11-22 on `DEV-0005`: "Do as hapi does."
  It resolves the blocker of 2026-11-20 as its option (b). The failure is an
  error, not a wrong answer, so no flag is owed under the rule of 2026-11-08.
  The entry was first written (2026-11-20) with the suite worker's answers in
  every configuration; change `fix-fhirpath-quantity-unit-comparison`
  replaced that.
- **Normalizer impact:** none on stored bytes. The differential grades every
  `path.quantity.*` probe under both workers. No probe is
  `disagree-documented` under this entry any longer.
- **Reviewed:** 2026-11-21, owner: accepted as first written (batch approval).
  2026-11-22, owner: ruled for HAPI's server-facing behaviour ("Do as hapi
  does"). Rewritten by `fix-fhirpath-quantity-unit-comparison`; the rewrite
  awaits the owner's acknowledgment at the next checkpoint.

---

## 2. `docs/deviations.md` — `DEV-0005`, append after the owner-ruling line

- **Fixed, change `fix-fhirpath-quantity-unit-comparison`:** under Frevo's
  server-facing worker, the default, the comparisons this entry's
  confirmation probed raise `HAPI-0274: ` as HAPI's do, together with every
  other UCUM-consulting operation (`path.quantity.019`, `.028` to `.042`,
  `DEV-0029`). This entry now covers only the suite worker, which the oracle
  harness uses: there `1 'cm' < 1 's'` is `true` and the other incommensurable
  comparisons answer booleans with no dimension check, as HAPI's
  UCUM-equipped engine does (`path.quantity.015`).

---

## 3. `docs/tech-debt.md` — `DEBT-0001`, replace the "Note, owner ruling 2026-11-22" line

- **Note, owner ruling 2026-11-22 (`DEV-0005`):** through `FhirPathR4`, HAPI
  raises for these comparisons, and since change
  `fix-fhirpath-quantity-unit-comparison` Frevo's default, server-facing
  worker raises too (`path.quantity.033` to `.035`). The cost above applies
  only to the suite worker, which in Frevo is the oracle harness. If a later
  change runs FHIRPath under the suite worker on a user-facing path (for
  example `add-validator-core`), that change re-evaluates this trigger.

---

## 4. `tasks/blockers.md` — append to the 2026-11-20 entry "quantity operations under HAPI's server-facing worker"

**Resolved 2026-11-22 (owner ruling on `DEV-0005`, "Do as hapi does"):**
option (b). Change `fix-fhirpath-quantity-unit-comparison` gives Frevo a
server-facing worker, the default, that raises `HAPI-0274: ` wherever HAPI's
`HapiWorkerContext` does. The oracle harness keeps the suite worker's
answers. `path.quantity.019` and `DEV-0029` are rewritten
(`openspec/changes/fix-fhirpath-quantity-unit-comparison/`). The HTTP answer
for the escaped exception remains with `add-fhirpath-filter-interceptor` and
`add-search-core`.

---

## 5. `docs/deviations.md` — new entry, **proposed, awaits the owner**

### DEV-0051 — `memberOf` validates the same under both workers, where HAPI's server-facing worker answers `false` over a bare `FhirContext`

- **Area:** path
- **Scenario IDs:** path.utility.024, path.utility.025, path.quantity.028, path.quantity.041
- **HAPI 8.12.0 behaviour:** `opMemberOf` and `funcMemberOf`
  (`ENGINE:2602-2629`, `:4786-4808`) call `worker.validateCode`.
  `HapiWorkerContext` delegates that to the context's `IValidationSupport`
  (`hapi-fhir-structures-r4/.../hapi/ctx/HapiWorkerContext.java:231-305`).
  In-process over `FhirContext.forR4()`'s default validation support,
  `Patient.name.use memberOf 'http://hl7.org/fhir/ValueSet/name-use'` and
  `Patient.name.first().use.memberOf(...)` over `patient-example.xml` are
  `false` (probes `path.utility.024#01`, `#03`, `server`). Under the suite's
  worker they are `true` (`suite`). What a running starter answers depends on
  the JPA validation-support chain it wires, which this probe does not build.
- **Specification requirement:** FHIRPath 2.0.0 / FHIR R4 `memberOf` — true
  when the code is in the value set; `official` is in `name-use`, so `true`.
- **Chosen behaviour:** Frevo answers as the suite's worker under both of its
  workers (`true` here). The server-facing worker introduced by
  `fix-fhirpath-quantity-unit-comparison` splits only the UCUM call sites.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** the probe's `false` reflects a bare `FhirContext` with no
  terminology support, not the starter's wiring. Reproducing it would bake in
  an answer `add-terminology-operations` will replace once it builds the
  server's validation-support chain and states the server answer, with its
  own probes against the starter. Until then, Frevo's server-facing worker
  differs from HAPI's bare `HapiWorkerContext` for these two probes, and the
  differential keeps grading `path.utility.024` under the `suite` worker.
- **Normalizer impact:** none on stored bytes. `path.utility.024#01`, `#03`
  are not graded under `server`.
- **Reviewed:** proposed 2026-12-19 by `fix-fhirpath-quantity-unit-comparison`;
  awaits the owner.

---

## 6. `docs/deviations.md` — `DEV-0026`, amend

Replace **Chosen behaviour** with:

- **Chosen behaviour:** HAPI's server-facing lookup, under both of Frevo's
  workers, the oracle harness's suite worker included. Since
  `fix-fhirpath-quantity-unit-comparison`, Frevo has two workers, but they
  split only the UCUM call sites (`path.quantity.028`). The type-name retry is
  deliberately not split, so Frevo's suite worker differs here from the
  suite's `BaseWorkerContext` (`BaseWorkerContext.java:1183-1188`).

Append to **Rationale**:

  Splitting the retry by worker would change no suite result (no case names a
  mis-cased type) and would add a second lookup path for no observable
  benefit. The differential keeps grading `path.strictness.005` as it does
  today.
