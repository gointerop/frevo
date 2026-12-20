CHANGES_REQUESTED

Reviewed at `abfecf6` against `reference/org.hl7.fhir.core` (`73c432b5`),
`reference/hapi-fhir` (`7ab4c7c7`) and
`harness/fhirpath-compare/differential/hapi-observed.json`. I listed the
upstream raise points independently: the nine `worker.getUcumService()` call
sites of the R4 `FHIRPathEngine`, every caller of `doEquals`, `doEquivalent`
and `doContains`, the `preOperate` and `iif` short-circuits, and the
`HapiWorkerContext` methods the engine reaches. Then I compared them with the
delta. The operator table in design.md section 3 matches the source,
including the `code`/`unit` asymmetry of `<` against `>`/`>=`/`<=`, the
`lunit` null failure, the `&&` order in `opTimes`/`opDivideBy`, and the
`comparable()` shortcut. Every probe id the delta cites as observed exists in
`hapi-observed.json` with the stated outcome under both workers. Scenario IDs
`path.quantity.028` to `.043` are free in `openspec/specs/**`, the archive and
every `covers:` tag. No existing ID is renumbered. Three findings remain.

1. **`~` and `!~` between two complex items raise through `doEquivalent`'s
   recursion, and no scenario says so.** `FHIRPathEngine.java:2228-2250`: when
   neither item is primitive, `doEquivalent` merges `left.children()` with
   `right.children()` and calls `doEquivalent` on each pair of values. A pair
   of `Quantity` children reaches `qtyEquivalent` (`:2205-2206`), which asks
   the worker (`:2338`). So under `HapiWorkerContext`,
   `Parameters.parameter[2] ~ Parameters.parameter[2]` over
   `parameters-example-quantities.xml` raises `HAPI-0274: `. Under the suite
   worker the `tablets` unit-text rule (`:2349-2358`) makes it `true`.
   `Parameters.parameter[0] ~ Parameters.parameter[0]` raises `HAPI-0274: `
   under the server-facing worker, and under the suite worker it fails with
   `path.quantity.009`'s `NullPointerException`. The same applies to any
   resource or backbone element that holds a valued quantity
   (`Observation ~ Observation`, `Observation.referenceRange ~ ...`, `Range`,
   `Ratio`). By contrast, `=`, `!=`, `distinct()`, `|` and the other
   `doEquals` callers compare complex items with `Base.compareDeep`
   (`:2199-2200`), which never reaches `qtyEqual`. So
   `Parameters.parameter[2] = Parameters.parameter[2]` is `true` under both
   workers. `path.quantity.031` covers only "a quantity item with a quantity
   item". `.041` then requires every other `~` to answer as the suite worker
   does. An implementer following the delta would return `true` where HAPI
   raises. Add a scenario, or a clause of `.031`, covering `~`/`!~` over
   complex items whose children include valued quantities, with its `=`
   converse. Mark the outcomes UNVERIFIED and add owed probes for both
   workers: the two `~` cases above, the `=` converse, and one
   resource-level case over `observation-example.xml`. Also add them to
   design.md sections 3 and 6.

2. **The server-facing worker is required to equal the suite worker outside
   UCUM, but HAPI's two workers also differ elsewhere, and one of those
   differences has no register entry.** The ADDED requirement says the
   server-facing worker "SHALL answer everywhere else exactly as under the
   suite worker". `.028` says "the worker changes nothing outside" `.029` to
   `.042`. design.md section 1 counts 14 probes outside `path.quantity.*`
   where HAPI's workers differ:
   - `path.utility.024#01` and `#03`
     (`Patient.name.use memberOf 'http://hl7.org/fhir/ValueSet/name-use'`)
     are `true` under `suite` and `false` under `server`. `opMemberOf`
     (`:2602-2614`) calls `worker.validateCode`, and `HapiWorkerContext`
     delegates it to `IValidationSupport`
     (`HapiWorkerContext.java:231-305`). No `DEV-`, `DEBT-` or known-gap
     entry records this. The new default worker "stands for
     `HapiWorkerContext`", so by this change's own SHALL it would answer
     `true` where `FhirPathR4` answers `false`. That is an undocumented
     difference from HAPI.
   - `path.strictness.005` is covered by `DEV-0026`. However, `DEV-0026`'s
     chosen behaviour reads: "Frevo has one engine and one model, so the
     retry is not a property of a separate worker". This change falsifies
     that by introducing exactly such a worker. Frevo's suite worker would
     then knowingly differ from the suite's `BaseWorkerContext`
     (`:1183-1188`), and `register-entries.md` does not amend `DEV-0026`.

   Fix: scope the requirement and `.028` to the UCUM call sites. State
   explicitly that type-name lookup (`DEV-0026`) and `memberOf` validation
   are not split by worker in this change. Amend `DEV-0026`'s rationale in
   `register-entries.md`. For `path.utility.024`, either add a deviation
   entry or a known-gap entry with the owning change, or model it.

3. **The failure's exception kind is observable in HAPI but not specified.**
   `hapi-observed.json` records `"exception": "java.lang.UnsupportedOperationException"`
   for all 238 server-side `HAPI-0274: ` outcomes. Downstream HAPI behaviour
   depends on that class, not only on the message:
   - `FhirPathR4.java:66-70` wraps only `FHIRException`.
   - `FhirPathFilterInterceptor.java:80-84` turns only
     `FhirPathExecutionException` into `HAPI-0327`.
   - `BaseSearchParamExtractor.extractValues` (`:942-948`) builds
     `HAPI-0504` from `e.toString()`, so the text there is
     `java.lang.UnsupportedOperationException: HAPI-0274: `.

   `path.quantity.029` fixes only the message and the absence of an offset.
   An error that is indistinguishable from an ordinary `PathEngineException`
   with the text `HAPI-0274: ` would satisfy every scenario here. Neither
   `add-fhirpath-filter-interceptor` nor `add-search-core` could then
   reproduce HAPI from what this change exposes. Add a clause to `.029`: the
   error identifies itself as HAPI's `java.lang.UnsupportedOperationException`
   (for example an error kind whose Java class name is that string), distinct
   from the engine's `FHIRException`-class errors. Have the differential
   compare the probe's `exception` field for the `path.quantity.*` probes, or
   state why it does not.

Checked and found correct, with no change needed:
- the `preOperate` short-circuits (`:1542-1557`) and `iif` (`:5007-5021`)
  in `.032`
- the `opEquals`/`opNotEquals` stopping asymmetry
- the `opEquivalent` nested loop
- the empty, size and type paths of `.036` (`1 'mg' < 2` is empty: it is in
  neither branch)
- `Age`/`Duration`, which pass `instanceof Quantity` but fail
  `fhirType().equals("Quantity")` (`.040`)
- `combine`, `subsetOf`, `supersetOf` and `repeat`, which do not reach
  `doEquals`
- `+`, `-`, `toQuantity`, `convertsToQuantity`, `sort` and `dateAdd`, which
  never ask the worker
- the static check, which has no UCUM call site (owed probe `.029#02`)
- `DEV-0029`'s rewrite and the `DEV-0005` and `DEBT-0001` amendments
- every UNVERIFIED item, each of which names its owed probe
