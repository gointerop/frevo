# Tasks — `fix-fhirpath-quantity-unit-comparison`

Ordered. Every task that changes behaviour names the scenario IDs it satisfies.

**Role boundaries.** Tasks 1 to 3 are `oracle-builder` work (tests,
`harness/**`). Tasks 4 to 9 are `implementer` work in `crates/frevo-path/**`,
plus the harness seam in task 9. No file under `crates/` is edited before
`review.md` reads `APPROVED`. No task after 3 starts before its scenarios have
failing tests. Task 11 is the coordinator's.

## Phase A — the oracle and the failing tests

- [ ] **1. Owed probes and inputs.** Add the probes listed in design.md
  section 6 to `harness/fhirpath-compare/differential/probes.py`, each under
  both workers and with the scenario's expression and input, plus the two
  inputs `parameters-quantities-novalue.xml` and
  `parameters-quantities-age.xml`. Fetch the oracle content first
  (`bash oracles/fetch.sh --only fhir-test-cases`, because
  `ucum-essence.xml` is missing locally), then regenerate `probes.json` and
  re-run the Java probe. Commit `hapi-observed.json`. If any owed probe
  records an outcome other than the one its scenario states, stop: write it to
  `tasks/blockers.md` for the proposer, and do not adapt the test to it.
  (`path.quantity.015`, `.029` to `.036`, `.038` to `.040`; `.031#04`-`#08`
  for `~` over complex items)
- [ ] **2. Grade per worker.** In `harness/fhirpath-compare/src/bin/differential.rs`,
  evaluate each probe on Frevo under the worker it names. Grade every
  `path.quantity.*` probe under both workers. Remove `documented="DEV-0029"`
  from the `path.quantity.019` probes. Compare the `exception` field for every
  probe whose HAPI outcome is `HAPI-0274: `, and only for those (design.md
  section 6). Leave `path.utility.024` and
  `path.strictness.005` graded `suite`. (`path.quantity.019`, `.028`, `.029`,
  `.041`)
- [ ] **3. In-process tests.** In `crates/frevo-path/tests/`: write a test
  with `// covers:` for each of `path.quantity.028` to `.043`. Rewrite the
  `.015` and `.019` tests to assert both workers. Add the
  `FhirPathEngineR4Test.testComponentCode` analogue (`.041`) and the
  no-UCUM-data test (`.042`, its own process, `FREVO_UCUM_ESSENCE` naming a
  missing file). Make every existing test of a suite-worker scenario select
  the suite worker explicitly, with no assertion changed, relaxed, deleted or
  ignored.

## Phase B — implementation

- [ ] **4. The worker choice.** Add a worker to engine construction, with
  server-facing as the default and suite chosen explicitly. Export it. Keep
  it independent of `EngineSettings`, host services, application context and
  time zone. (`path.quantity.028`)
- [ ] **5. Equality and equivalence.** Under the server-facing worker, raise
  `HAPI-0274: ` where `qtyEqual` and `qtyEquivalent` ask the worker: after the
  value-presence checks, before any system, code or unit is read. Keep the
  loop orders of `opEquals`, `opNotEquals`, `opEquivalent`,
  `opNotEquivalent`, `doContains`, `distinct()`, `isDistinct()`, `in` and
  `contains`, and `doEquivalent`'s recursion into the children of complex
  items. The error identifies its kind as
  `java.lang.UnsupportedOperationException`. (`path.quantity.029` to `.032`,
  `.039`, `.040`)
- [ ] **6. Ordered comparisons.** Under the server-facing worker, raise where
  `<` finds differing `code` lists, `>` and `>=` differing `unit` lists, and
  `<=` a present, differing left `unit`. Leave the `lunit` null failure first.
  (`path.quantity.033` to `.036`, `.040`)
- [ ] **7. `*`, `/` and `comparable()`.** Raise after the size and type
  checks, and in `comparable()` only for two different UCUM codes.
  (`path.quantity.037`, `.038`)
- [ ] **8. No UCUM data under the server-facing worker.** Under the
  server-facing worker, evaluation never initialises the essence data. Update
  the provenance and "Modified by" headers that cite `DEV-0029` as "UCUM in
  every configuration" (`src/eval/quantity.rs` and any other).
  (`path.quantity.042`)
- [ ] **9. The suite worker where the suite runs.** The oracle harness
  (`tests/oracle/engine.rs`) and the differential bin's suite-graded probes
  build their engines with the suite worker. (`path.quantity.043`)

## Phase C — gates

- [ ] **10. Gates.** Run the HL7 FHIRPath suite (statuses and rate unchanged,
  `path.oracle.012`). The differential must show zero `disagree` and no
  `documented` marker left on `path.quantity.*`. Run the `bench/micro` rows of
  design.md section 8 (none more than 10% slower; report before/after
  medians), clippy, fmt and nextest.
- [ ] **11. [coordinator] Registers and graph.** Apply `register-entries.md`
  to `docs/deviations.md` (`DEV-0051` only after the owner approves it),
  `docs/tech-debt.md` and `tasks/blockers.md` (any
  branch may append them). Then, at archive, set
  `fix-fhirpath-quantity-unit-comparison` to `done` in `tasks/graph.yaml` and
  update `docs/inventory.md`.
