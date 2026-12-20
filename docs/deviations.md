# Deviations

Cases where HAPI FHIR 8.12.0 and the FHIR specification disagree, or where Frevo
deliberately differs from HAPI.

This file is the **only** exception mechanism to "HAPI 8.12.0 is the reference".
A behaviour that is not recorded here and differs from HAPI is a bug, not a
decision.

## Rules

- The default resolution is **HAPI's behaviour**, because the point of the port
  is that existing deployments can switch without changing anything.
- **A configuration flag is not added speculatively.** Owner decision of
  2026-11-08: where matching HAPI is a latent hazard, Frevo still matches HAPI
  with no flag, and the flag we did not build is recorded as an entry in
  [`docs/tech-debt.md`](tech-debt.md) with the trigger that would make it due.
  A flag ships when a consumer needs the specification behaviour, not because
  the hazard is foreseeable. The reason is that every flag is a second code
  path, a second set of differential expectations and a setting no HAPI
  configuration file sets; carrying that cost before anyone needs it buys
  nothing and makes the parity surface larger than HAPI's own.
- Every entry needs a reproducing request, both responses, and a decision. An
  entry without a test referencing its ID is incomplete.
- New entries require owner review. They are a phase-boundary checkpoint.

## Entry format

```markdown
### DEV-0001 — short title

- **Area:** search | store | validator | terminology | ...
- **Scenario IDs:** search.chain.014
- **HAPI 8.12.0 behaviour:** what HAPI does, with the request and response.
- **Specification requirement:** the clause, quoted and cited.
- **Chosen behaviour:** HAPI | specification | configurable
- **Configuration flag:** `hapi.fhir.<key>` or none
- **Debt:** `DEBT-NNNN` in `docs/tech-debt.md`, or none if nothing is owed
  beyond matching HAPI.
- **Rationale:** why.
- **Normalizer impact:** whether the differential harness must treat this field
  as expected-to-differ, and under which rule.
- **Reviewed:** date, by whom.
```

## Entries

All twenty-seven entries below come from `add-fhirpath-and-codegen-r4`;
`DEV-0013`, `DEV-0015`, `DEV-0017`, `DEV-0018`, `DEV-0019`, `DEV-0021`, `DEV-0022`, `DEV-0023`, `DEV-0024`, `DEV-0025`, `DEV-0026`, `DEV-0028`, `DEV-0029` and `DEV-0030` were accepted as written by the owner on 2026-11-21 (see their entries);
`DEV-0012` and `DEV-0014` were ruled for HAPI (2026-11-17 and 2026-11-14).
`DEV-0001` through `DEV-0010` are the same kind of case: the pinned R4
`FHIRPathEngine` does something the FHIRPath specification does not describe. In
every one of those the chosen behaviour is **HAPI's**, because the point of the
port is that an existing deployment can switch without changing anything. None
of the ten is a deviation *from HAPI*; each is a place where following HAPI
means not following the specification, which is what rule 1 of the constitution
says to record here. `DEV-0011` is the one entry of the other kind — a place
where Frevo deliberately does **not** match HAPI, because what HAPI does there
is end the call with an unchecked Java exception.

The first ten were reviewed and accepted by the owner on 2026-11-08: **match
HAPI, no configuration flag.** `DEV-0001` through `DEV-0009` were signed off
together; `DEV-0010` was raised afterwards by the second revision of this change
and signed off separately, because a new deviation is a phase-boundary
checkpoint and does not inherit an earlier decision. `DEV-0011` was raised on
2026-11-12 by the implementation of tasks 28-30 and signed off by the owner the
same day: **match HAPI where it has a defined result, diagnose the six inputs.**

Six of the first ten leave something owed even where the behaviour is settled — a
flag we may need, a bug report we owe upstream, or behaviour we have not
characterised — and those carry a `Debt:` field pointing at
`docs/tech-debt.md`. The other four owe nothing beyond parity. Accepting a
deviation is not the same as deciding it is harmless; the register is what keeps
the difference visible.

Short path below: `ENGINE` =
`reference/org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/fhirpath/FHIRPathEngine.java`
at `73c432b5f43ddbce979978a760ec4aa81e929094`. Specification clauses are cited
by section rather than quoted: the `HL7/FHIRPath` repository carries no licence
file, so its prose is not redistributable here (see `oracles/PINS.md`).

### DEV-0001 — `single()` on an empty collection throws instead of returning empty

- **Area:** path
- **Scenario IDs:** path.subset.003
- **HAPI 8.12.0 behaviour:** `Patient.name.prefix.single()` over
  `patient-example.xml` raises `FHIRPATH_NO_COLLECTION`. `funcSingle`
  (`ENGINE:5087`) returns the focus only when `focus.size() == 1` and throws
  otherwise, so size 0 takes the throw.
- **Specification requirement:** FHIRPath 2.0.0, Existence — `single()` returns
  the single item, and returns an empty collection when the input is empty.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** validation invariants are written against HAPI's engine. An
  invariant relying on `single()` being empty-safe already fails on HAPI today,
  so matching the specification would change which resources validate.
- **Normalizer impact:** none. It surfaces as an `OperationOutcome` from a
  validation invariant, which the differential harness already compares.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; nothing owed beyond parity.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced.
  Over `patient-example.xml`, through `FhirPathR4` and through the raw
  `FHIRPathEngine` (`org.hl7.fhir.r4` 6.9.12, `hapi-fhir-structures-r4` 8.12.0),
  `Patient.name.prefix.single()` throws `The function single can only be used on
  a singleton value but found 0 (@char 21)` (`FhirPathExecutionException`,
  `HAPI-0255` prefix, on `FhirPathR4`; `PathEngineException` on the raw engine),
  `Patient.name.single()` throws the same with `found 3 (@char 14)`, and
  `Patient.id.single()` is `id:example`. Frevo returns the same message text and
  the same values.

### DEV-0002 — an ordered comparison with a multi-item operand returns empty instead of erroring

- **Area:** path
- **Scenario IDs:** path.compare.007
- **HAPI 8.12.0 behaviour:** `(1 | 2) < 3` returns an empty collection.
  `opLessThan` (`ENGINE:2409`) handles the empty-operand case and two
  singleton-and-singleton cases, then falls through to
  `return new ArrayList<Base>()`. `opGreater`, `opLessOrEqual` and
  `opGreaterOrEqual` have the same shape.
- **Specification requirement:** FHIRPath 2.0.0, Comparison — the comparison
  operators are defined for singletons; a collection of more than one item is an
  error.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** an invariant comparing a repeating element without `.first()`
  currently evaluates to empty and so passes `all(...)` on HAPI. Making it an
  error would fail resources HAPI accepts.
- **Normalizer impact:** none directly; it affects validation outcomes, which
  the differential harness compares.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; nothing owed beyond parity.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced.
  `(1 | 2) < 3`, `(1 | 2) > 0`, `(1 | 2) <= 3`, `(1 | 2) >= 0` and
  `1 < (2 | 3)` each evaluate to the empty collection on `FhirPathR4` and on the
  raw engine, as does `{} < 3`. Frevo returns empty for all six.

### DEV-0003 — `<` rejects `unsignedInt` and `positiveInt` while `<=`, `>` and `>=` accept them

- **Area:** path
- **Scenario IDs:** path.compare.001, path.compare.011
- **HAPI 8.12.0 behaviour:** `opLessThan`'s numeric branch (`ENGINE:2418`) is
  gated on `l.hasType("integer") || l.hasType("decimal")`, while `opGreater`
  (`ENGINE:2465`), `opLessOrEqual` (`ENGINE:2513`) and `opGreaterOrEqual`
  (`ENGINE:2563`) are gated on
  `hasType("integer", "decimal", "unsignedInt", "positiveInt")`. Comparing two
  `positiveInt` values with `<` raises `FHIRPATH_CANT_COMPARE`; the same
  comparison with `>` returns a boolean.
- **Specification requirement:** FHIRPath 2.0.0, Comparison — comparison is
  defined on the numeric types uniformly; there is no notion of one operator
  accepting fewer types than its mirror.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0003`
- **Rationale:** this reads as an upstream oversight rather than a decision, and
  it is reachable from real data (`Media.height`, `Timing.repeat.count`).
  Matching it is still right for the port: an invariant written with `<` over a
  `positiveInt` errors on HAPI today and Frevo must produce the same
  `OperationOutcome`. Worth reporting upstream.
- **Normalizer impact:** none.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; the residual hazard is tracked as `DEBT-0003`.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced,
  and wider than the entry says. Over a `Media` with `height` 5 and `width` 10
  (both `positiveInt`), `Media.height < Media.width` throws `Unable to compare
  values of type positiveInt and positiveInt (@char 1)`, and so do
  `Media.height < 7` (`positiveInt and integer`) and `7 < Media.height`
  (`integer and positiveInt`), while `>`, `<=` and `>=` return booleans
  (`Media.height > Media.width` is `false`, `<=` is `true`, `>=` is `false`,
  `7 > Media.height` is `true`). Over a `Bundle` with `total` 5 (`unsignedInt`),
  `Bundle.total < 7` and `Bundle.total < Bundle.total` throw the same message
  with `unsignedInt` and the other three operators answer. Identical on
  `FhirPathR4` and the raw engine, and identical in Frevo (message text and
  values). The asymmetry holds for a mixed `positiveInt` or `unsignedInt` and
  `integer` operand, not only for two of the same type.

### DEV-0004 — numeric comparison and the transcendental math functions go through binary floating point

- **Area:** path
- **Scenario IDs:** path.compare.012
- **HAPI 8.12.0 behaviour:** all four comparison operators compute
  `Double.valueOf(left) OP Double.valueOf(right)` (`ENGINE:2419`, `:2466`,
  `:2514`, `:2564`). `funcSqrt`, `funcAbs`, `funcCeiling`, `funcFloor`,
  `funcExp`, `funcLn`, `funcLog` and `funcPower` parse the focus with
  `Double.parseDouble` (`ENGINE:4102`–`:4260`), and `sort`'s numeric comparator
  uses `Double.compare` (`ENGINE:6186`). `+`, `-`, `*`, `/`, `div`, `mod`,
  `round` and `truncate` use `BigDecimal` and are exact.
- **Specification requirement:** FHIRPath 2.0.0, Types and Literals — `Decimal`
  carries arbitrary precision and operations on it are decimal operations.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0005`
- **Rationale:** an implementation using exact decimals for comparison would
  differ from HAPI on operands beyond double precision — two
  `Observation.valueQuantity.value` readings with 20 significant digits, say.
  The divergence is silent and would show only as a differential diff, so it is
  cheaper to match deliberately than to discover.
- **Normalizer impact:** none. Stored bytes are unaffected; only comparison
  outcomes are.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; the residual hazard is tracked as `DEBT-0005`.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced.
  `1.00000000000000000001 <= 1.00000000000000000000` is `true` (exact decimals
  give `false`), `1.00000000000000000002 >= 1.00000000000000000003` is `true`,
  `1.00000000000000000002 > 1.00000000000000000001` and
  `1.00000000000000000001 < 1.00000000000000000002` are `false`, and
  `9007199254740993.0 > 9007199254740992.0` is `false`, whereas `=` on the same
  pair is `false` and `+` is exact (`9007199254740993.0 + 1` is
  `9007199254740994.0`). `(1.00000000000000000002 |
  1.00000000000000000001).sort()` keeps its input order (the two compare equal
  under `Double.compare`). The math functions round-trip through `double`:
  `1.00000000000000000001.abs()` is `1.0`, `9007199254740993.0.abs()` is
  `9007199254740992`, `9007199254740993.0.sqrt()` is `94906265.62425156`,
  `0.1.ln()` is `-2.3025850929940455`, and `9007199254740993.0.ceiling()` is the
  integer `2147483647` (clamped to `Integer.MAX_VALUE`, not recorded above).
  Identical on `FhirPathR4` and the raw engine, and identical in Frevo for every
  expression listed.

### DEV-0005 — comparing incommensurable quantities compares magnitudes instead of erroring

- **Area:** path
- **Scenario IDs:** path.quantity.015
- **HAPI 8.12.0 behaviour:** `1 'cm' < 1 's'` returns `true`.
  `qtyToCanonicalDecimal` (`ENGINE:2301`) asks UCUM for each operand's canonical
  form and returns the bare decimal with **no** dimension check; `opLessThan`
  then compares `0.01 < 1`. With a worker context whose `getUcumService()`
  returns `null`, `ENGINE:2444` returns `false` outright for two quantities
  whose unit codes differ. (Corrected 2026-11-21: `FhirPathR4`'s
  `HapiWorkerContext` does not return `null`, it throws; see the confirmation
  line below.)
- **Specification requirement:** FHIRPath 2.0.0, Quantity — comparison is
  defined for commensurable units; units that cannot be converted give an empty
  result or an error.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0001`
- **Rationale:** an invariant comparing a dose to a duration is a modelling
  error, but such invariants exist in published profiles and currently yield a
  boolean on HAPI. Erroring instead would fail resources HAPI accepts.
- **Normalizer impact:** none.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; the residual hazard is tracked as `DEBT-0001`.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced
  with a UCUM service, and the no-UCUM branch is corrected. With `ucum` 1.0.9's
  `ucum-essence.xml` supplied to the raw engine through a delegating
  `IWorkerContext` (`HapiWorkerContext.setUcumService` itself throws),
  `1 'cm' < 1 's'` is `true`, `1 'cm' < 1 'm'` is `true`, `1 'kg' < 1 'cm'` is
  `false`, `1 'cm' = 1 's'` is `false`, `1 'cm' > 1 's'` is `false` and `<=`
  and `>=` are `true`; Frevo returns the same eight results (it always has UCUM
  data, `path.quantity.016`). Through `FhirPathR4`, or the raw engine over
  `HapiWorkerContext`, the `getUcumService() == null` branch is never reached:
  `HapiWorkerContext.getUcumService()` throws `UnsupportedOperationException`
  with message `HAPI-0274: `, so `1 'cm' < 1 's'`, `1 'cm' < 1 'm'`,
  `1 'kg' < 1 'cm'` and `1 'cm' = 1 's'` raise it, while `1 'cm' < 1 'cm'` is
  `false` and `>`, `<=`, `>=` return the same booleans as the UCUM run. So on
  the server-facing path HAPI raises where Frevo answers `true`; the entry's
  decision (answer a boolean) holds for a UCUM-equipped engine, such as the
  suite's and the validator's, and this narrower difference was not recorded
  with it. It needs the owner's ruling at the checkpoint: keep answering (the
  current behaviour) or raise `UnsupportedOperationException`-equivalent errors
  when no UCUM data is configured, which Frevo cannot be today. No
  search-parameter expression known to this change compares quantities with
  differing unit codes (not checked against the generated table).
- **Owner ruling, 2026-11-22:** "Do as hapi does." Through `FhirPathR4`, the
  server-facing path, HAPI 8.12.0 raises `UnsupportedOperationException`
  (`HAPI-0274: `) from `HapiWorkerContext.getUcumService()` when `<`, `<=`,
  `>`, `>=`, `=`, `!=`, `~` or `!~` meet two quantities whose units differ (the
  confirmation line above records the cases probed). Frevo is to raise the same
  error for those comparisons. That part of the behaviour is therefore **not**
  a deviation: it is a fix owed, tracked as change
  `fix-fhirpath-quantity-unit-comparison` in `tasks/graph.yaml`, which also
  reconciles the `path.quantity.*` scenarios. Until it lands, Frevo answers a
  boolean where HAPI raises, an undocumented difference that is a bug. What
  remains of this entry is the UCUM-equipped raw engine (the HL7 suite's and
  the validator's worker), where HAPI answers booleans with no dimension check
  and Frevo answers the same; that decision stands.
- **Fixed, change `fix-fhirpath-quantity-unit-comparison`:** under Frevo's
  server-facing worker, the default, the comparisons this entry's
  confirmation probed raise `HAPI-0274: ` as HAPI's do, together with every
  other UCUM-consulting operation (`path.quantity.019`, `.028` to `.042`,
  `DEV-0029`). This entry now covers only the suite worker, which the oracle
  harness uses: there `1 'cm' < 1 's'` is `true` and the other incommensurable
  comparisons answer booleans with no dimension check, as HAPI's
  UCUM-equipped engine does (`path.quantity.015`).

### DEV-0006 — a string function over a non-string focus returns empty instead of erroring

- **Area:** path
- **Scenario IDs:** path.string.020, path.string.024
- **HAPI 8.12.0 behaviour:** `1.startsWith('1')` returns an empty collection.
  Fifteen call sites guard on
  `focus.get(0).hasType(FHIR_TYPES_STRING) || doImplicitStringConversion`, and
  `FHIR_TYPES_STRING` (`ENGINE:2407`) lists only the 12 string-like FHIR types —
  no `integer`, `decimal` or `boolean`. `setDoImplicitStringConversion`
  (`ENGINE:300`) flips this, and both HAPI wrappers leave it off.
- **Specification requirement:** FHIRPath 2.0.0, String Manipulation — the
  string functions require a `String` focus; another type is an error unless it
  implicitly converts.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none for the default. The engine's own
  `doImplicitStringConversion` setting is exposed, matching HAPI's surface, and
  is off by default as HAPI leaves it.
- **Debt:** none
- **Rationale:** returning empty is the silent-failure mode this project
  dislikes most, but it is what the search-parameter and invariant expressions
  in the R4 package were written against. Changing it would alter which
  invariants fire.
- **Normalizer impact:** none.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; nothing owed beyond parity.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced.
  On `FhirPathR4` and the raw engine, `1.startsWith('1')`, `1.endsWith('1')`,
  `1.contains('1')`, `1.length()`, `1.upper()`, `1.5.startsWith('1')`,
  `true.startsWith('t')`, `1.substring(0)`, `1.replace('1','2')`,
  `1.matches('1')` and `1.indexOf('1')` are all empty, while
  `'a'.startsWith('a')` is `true`. With `setDoImplicitStringConversion(true)` on
  the raw engine `1.startsWith('1')` is `true` and `1.length()` is `1`. Frevo
  agrees on all of them, including the implicit-conversion setting.

### DEV-0007 — `extension(url)` also returns modifier extensions

- **Area:** path
- **Scenario IDs:** path.utility.023
- **HAPI 8.12.0 behaviour:** `funcExtension` (`ENGINE:5464`) collects
  `getChildrenByName(item, "extension", ext)` and then
  `getChildrenByName(item, "modifierExtension", ext)` before filtering by URL,
  so a modifier extension with the requested URL is returned.
- **Specification requirement:** FHIR R4, FHIRPath additions — `extension(url)`
  is shorthand for `extension.where(url = url)`, which does not include
  `modifierExtension`.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0002`
- **Rationale:** every profile invariant written as `extension('...')` over a
  modifier extension currently finds it. A narrower implementation would ship
  green against the oracle — the `testExtension` group has no
  modifier-extension case — and diverge silently afterwards, which is the worst
  shape this bug can take.
- **Normalizer impact:** none.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; the residual hazard is tracked as `DEBT-0002`.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced.
  Over a `Patient` with extension `http://x/e` = `plain` and modifierExtension
  `http://x/m` = `modifier` and `http://x/e` = `modifier-same-url`,
  `Patient.extension('http://x/m').value` is `string:modifier` and
  `Patient.extension('http://x/e').value` is `plain, modifier-same-url`
  (ordinary extensions first), whereas `Patient.extension.where(url =
  'http://x/m').value` is empty and `Patient.extension.where(url =
  'http://x/e').value` is `plain`. Identical on `FhirPathR4` and the raw
  engine, and in Frevo.

### DEV-0008 — `now()` is not stable within one evaluation, and `today()` reads the process time zone

- **Area:** path
- **Scenario IDs:** path.datetime.003, path.datetime.004
- **HAPI 8.12.0 behaviour:** `funcNow` (`ENGINE:4772`) is
  `result.add(DateTimeType.now())` on every call and nothing in
  `ExecutionContext` caches an evaluation instant, so two `now()` calls in one
  expression may return different values. `funcToday` (`ENGINE:4779`) is
  `new DateType(new Date(), DAY)` in the platform default zone, which is why
  `FHIRPathTests.test` has to call `TimeZone.setDefault`.
- **Specification requirement:** FHIRPath 2.0.0, Utility Functions — `now()`
  returns the current instant and is consistent within one evaluation.
- **Chosen behaviour:** HAPI for the stability question. **Configurable** for
  the time zone: Frevo reads it from engine configuration rather than from the
  process default.
- **Configuration flag:** none exposed as `hapi.fhir.*`; the evaluation time
  zone is an engine setting, which is what the JVM default is for HAPI.
- **Debt:** none
- **Rationale:** caching an instant would be a nicer engine and would differ
  from HAPI in a way no test could see reliably, so it is not asserted. Taking
  the time zone from configuration is the one difference worth having: it
  removes a source of flake from every gate and produces the same results HAPI
  produces when its default zone is set the same way.
- **Normalizer impact:** the differential harness already normalises timestamps;
  no new rule.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; nothing owed beyond parity.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced
  for the time zone, and for `now()` as far as a probe can show. Through
  `FhirPathR4`, `now() = now()` evaluated 20,000 times was `true` 19,999 times
  and `false` once, so two calls in one expression can differ (`now() != now()`
  was `false` in all 20,000 runs and `(now() | now()).count()` was `1` in all
  2,000, so the divergence is a millisecond boundary and rare). `today()` and
  `now()` follow `TimeZone.getDefault()`: at 2026-11-21T14:11Z a default of
  `UTC` gave `today()` `2026-11-21`, `Pacific/Kiritimati` (+14:00) gave
  `2026-11-22` and `now()` `2026-11-22T04:11:18+14:00`, and `Pacific/Pago_Pago`
  (-11:00) gave `2026-11-21` and `2026-11-21T03:11:18-11:00`. Frevo with the
  evaluation zone set to 0, +840 and -660 minutes gives the same `today()` and
  `now()` offsets and dates. Frevo's `now() = now()` was `true` in the one run
  probed here; its freshness is asserted by `path.datetime.003`, not by this
  probe.

### DEV-0009 — `toDate()` does not exist in the R4 engine

- **Area:** path
- **Scenario IDs:** path.convert.012
- **HAPI 8.12.0 behaviour:** `'2015'.toDate()` fails to parse.
  `ExpressionNode.Function` has `ConvertsToDate` but no `ToDate`, and
  `Function.fromCode` has no `"toDate"` case, so the name resolves to no
  function. `toBoolean` exists and works; `toTime` and `toDateTime` exist but
  are stubs that raise "not implemented" (`DEV-0021`). (Corrected 2026-11-21:
  this entry used to say only that `toTime` exists.)
- **Specification requirement:** FHIRPath 2.0.0, Conversion — `toDate()` is
  defined alongside `convertsToDate()`.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0004`
- **Rationale:** implementing `toDate()` would make Frevo accept an expression
  HAPI rejects at parse time. A search parameter or invariant using it would
  then work on Frevo and fail on HAPI — a parity break in the direction hardest
  to notice. Worth reporting upstream.
- **Normalizer impact:** none.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no
  configuration flag; the residual hazard is tracked as `DEBT-0004`.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced,
  with the wording corrected above. `'2015'.toDate()` and
  `'2015-01-01'.toDate()` fail to parse on the raw engine with
  `FHIRLexerException: Error @1, 15: The name toDate is not a valid function
  name` (`@1, 21` for the second), and on `FhirPathR4` as
  `FhirPathExecutionException: HAPI-2409: ...` wrapping the same text. In the
  same probe `'2015'.toBoolean()` is empty, `'2015'.toTime()` and
  `'2015'.toDateTime()` raise `The function toTime is not implemented (@char
  8)` (likewise `toDateTime`), and `'2015'.convertsToDate()`,
  `'2015-01-01'.convertsToDate()` and `'2015-02-04T14'.convertsToDate()` are
  `true`. Frevo gives the same failure (`The name toDate is not a valid function
  name`, reported at offset 7 where HAPI's lexer reports column 15) and the same
  other results.

### DEV-0010 — a host constant resolved implicitly before navigation shadows a real element

- **Area:** path
- **Scenario IDs:** path.env.015, path.env.016, path.env.017
- **HAPI 8.12.0 behaviour:** at the entry of every expression, `execute`
  (`ENGINE:3183-3191`) checks `context.appInfo != null && hostServices != null`
  and, if both hold, calls
  `hostServices.resolveConstant(this, context.appInfo, exp.getName(),
  IMPLICIT_BEFORE)` for the leading **name** — not for a `%constant`. If the
  answer is non-empty the engine returns it and **never navigates the element**,
  so a host service that answers for `name` makes `Patient.name` unreachable
  through the expression `name`. A second site (`ENGINE:3210-3214`) asks with
  `IMPLICIT_AFTER` only after navigation produced an empty result, which is a
  harmless fall-through. Both are gated on a non-null application context, so
  with a null `appInfo` neither fires however the host service is configured.
  That makes the behaviour **unreachable through `FhirPathR4`** (corrected
  2026-11-21): its `evaluate` calls `FHIRPathEngine.evaluate(Base,
  ExpressionNode)`, which builds the execution context with a null `appInfo`
  (`ENGINE:697-703`), so only a caller of the raw engine's
  `evaluate(Object appContext, ...)` overloads (`ENGINE:716`, `753-796`)
  reaches it.
- **Specification requirement:** FHIRPath 2.0.0, Path selection — a leading
  identifier selects children of the context by name; environment variables are
  written `%name` and are a distinct production. Nothing in the grammar lets a
  host pre-empt a property name, and `%`-less shadowing is not described.
- **Chosen behaviour:** HAPI
- **Configuration flag:** none
- **Debt:** `DEBT-0010`
- **Rationale:** every caller this port ships that passes an application context
  — search-parameter extraction and the validator, and later CQL — travels this
  path, so it is live on the write path rather than academic. Not implementing
  it would make Frevo navigate an element where HAPI returns a host value: a
  silent difference in extracted index rows, which is the most expensive shape
  of parity bug to find. Implementing it means Frevo's own host services must
  answer empty for every name they do not own; that obligation is what
  `DEBT-0010` records, together with the diagnostic we have not built that
  would report a host constant shadowing a known element.
- **Normalizer impact:** none — HAPI and Frevo are expected to agree, and the
  differential harness grades the agreement rather than excusing it.
- **Reviewed:** 2026-11-08, owner — accepted. Match HAPI, no configuration
  flag; the residual hazard is tracked as `DEBT-0010`. Raised after the review
  of DEV-0001..0009 and signed off separately, as a new deviation requires.
- **Confirmed against HAPI 8.12.0 (in-process probe, 2026-11-21):** reproduced,
  with the reachability corrected above. Over `patient-example.xml`, a raw
  `FHIRPathEngine` with a host service answering `shadowed` for `name`,
  `shadowed-type` for `Patient` and `after-answer` for `foo`, and a non-null
  application context: `name` is `string:shadowed` (host asked
  `name/IMPLICIT_BEFORE`, the three `HumanName`s never navigated), `Patient` is
  `string:shadowed-type`, `Patient.name` and `name.given.first()` are empty,
  `foo` is `string:after-answer`, and `name.where(given.exists()).count()` is
  `0` (asked `name/IMPLICIT_BEFORE`, then `given/IMPLICIT_BEFORE` and
  `given/IMPLICIT_AFTER` over the shadowing string). With a null application context the
  same host is never asked and `name` gives the three `HumanName`s. Through
  `FhirPathR4.setEvaluationContext`, `name` gives the three `HumanName`s and
  the evaluation context is never called, whatever it answers. Frevo with an
  application context and the same host gives the same values, and the same
  questions in the same order, including the three asked for the `where` case.

### DEV-0011 — the front end diagnoses six inputs on which the pinned lexer crashes, accepts or truncates

- **Area:** path
- **Scenario IDs:** path.lexer.013, path.lexer.014, path.errors.003,
  path.errors.004, path.parse.008
- **HAPI 8.12.0 behaviour:** six truncated or malformed inputs leave the pinned
  lexer in a state it does not check for. Five end the call with an **unchecked
  Java exception** rather than a `FHIRLexerException`, so a caller that handles
  the engine's own exception type still gets a crash; the sixth is accepted:
  1. `'\u00'` — `processConstantString` takes `s.substring(i, i + 4)` with no
     bounds check (`FHIRPathEngine.java:1826`, and `FHIRLexer.java:462` for the
     unit decoder), so a `\u` with fewer than four characters after it raises
     `StringIndexOutOfBoundsException`;
  2. `'\u00zz'` — the same `substring` is handed to
     `Integer.parseInt(.., 16)`, which raises `NumberFormatException`;
  3. `'\u+041'` — the same `parseInt` **accepts** a leading sign, so this
     decodes to `A`. The pinned suite records the expression as
     `invalid="syntax"` (`testLiterals/testLiteralUnicodeInvalid`), so HAPI
     fails its own test case here;
  4. `2 -` — `FHIRLexer.java:152` evaluates
     `source.charAt(cursor) == '>'` outside the bounds check when the token is
     `-`, raising `StringIndexOutOfBoundsException` for a trailing `-`;
  5. `{` as the last character — `FHIRLexer.java:205` reads the next character
     unguarded, same exception;
  6. an unterminated `` %`… `` run — `FHIRLexer.java:182` steps over the
     closing backtick unconditionally and the following `substring` is then
     out of bounds, same exception.
  Separately, `Utilities.isDecimal` accepts a decimal literal of any width (it
  returns `RANGE`, which counts as a decimal), and `new DecimalType(String)`
  carries it as a `BigDecimal`.
- **Specification requirement:** FHIRPath 2.0.0, Literals — a unicode escape is
  `\u` followed by four hexadecimal digits; nothing in the grammar admits a
  sign. The specification says nothing about any of the truncated inputs, and
  nothing in it licenses a crash.
- **Chosen behaviour:** neither, in one narrow respect: Frevo returns a parse
  diagnostic with an offset for all six, and requires a unicode escape to be
  exactly four digits in the radix with no sign.
- **Configuration flag:** none
- **Debt:** `DEBT-0011`. None of the six leaves anything owed — each is a
  malformed input refused at parse time. The residual reported with this
  entry did: Frevo's decimal carried a 128-bit mantissa (`design.md`
  section 6's named fallback), so a literal above 38 significant digits was
  refused as `Invalid Constant` where HAPI carries it as a `BigDecimal`.
  Task 44b of `add-fhirpath-and-codegen-r4` replaced that mantissa with one of
  any number of digits (`crates/frevo-path/src/seam/unscaled.rs`), so Frevo
  now carries such a literal, and the arithmetic and comparisons over it, as
  HAPI does (`path.literal.017`); that pays `DEBT-0011`.
- **Rationale:** `path.errors.003` forbids a panic anywhere in the suite, and a
  Java unchecked exception is exactly the failure mode it forbids, so items 1,
  2, 4, 5 and 6 are not a choice. Item 3 is: HAPI accepts an escape the
  specification does not describe, and the consequence of matching it would be
  that Frevo also fails `testLiterals/testLiteralUnicodeInvalid`, a case the
  pinned suite marks `invalid="syntax"`. Rejecting it makes Frevo pass a case
  HAPI fails, which the gate permits — "at or above HAPI 8.12.0's own rate" —
  and the expression it rejects cannot occur in a search parameter or an
  invariant that works on HAPI today, because a `+` in a unicode escape is a
  typo in every real case.
- **Normalizer impact:** none. These are parse-time refusals of malformed
  expressions; no stored byte and no response body differs.
- **Reviewed:** owner, 2026-11-12. Raised the same day by the implementation of
  tasks 28-30 of `add-fhirpath-and-codegen-r4`; accepted as a new-deviation
  checkpoint, separately from DEV-0001..0010.

### DEV-0012 — a negative index raises instead of selecting nothing

- **Area:** path
- **Scenario IDs:** path.navigation.010
- **HAPI 8.12.0 behaviour:** `Patient.name[-1]` over `patient-example.xml`
  ends the call with an unchecked `IndexOutOfBoundsException`. `funcItem`
  (`ENGINE:6277-6283`) guards only the upper bound —
  `Utilities.isInteger(s) && Integer.parseInt(s) < focus.size()` — and
  `Utilities.isInteger` accepts a leading `-`, so `-1 < 3` holds and
  `focus.get(-1)` is reached. The pinned suite's `testIndexer/testIndexer3`
  expects empty and carries no `invalid` attribute, so HAPI fails its own
  case.
- **Specification requirement:** FHIRPath 2.0.0, Indexer — an index outside
  the collection yields an empty collection. The scenario
  `path.navigation.010` originally stated empty and now states HAPI's raise.
- **Chosen behaviour:** HAPI — a negative index is an execution error, as a
  returned error and not a panic (`path.errors.003`), consistent with
  `skip(-1)` (`DEV-0014`). Supersedes the earlier choice of empty.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner ruling, 2026-11-17: follow HAPI everywhere for a negative
  index. `testIndexer3` is `failed` on both sides, so it is parity under
  `path.oracle.012`, not `ahead-of-hapi`. The only residual difference from
  HAPI is that the failure is a typed error rather than a Java exception.
- **Normalizer impact:** none on stored bytes. Expressions using a negative
  index fail on both.
- **Reviewed:** owner, 2026-11-17 (ruled for HAPI). Raised 2026-11-12 by task
  31 of `add-fhirpath-and-codegen-r4`.

### DEV-0013 — a non-integer index is an execution error instead of empty

- **Area:** path
- **Scenario IDs:** path.navigation.011
- **HAPI 8.12.0 behaviour:** `funcItem` (`ENGINE:6277-6283`) converts the index
  to text with `convertToString` and selects only when `Utilities.isInteger`
  accepts that text; otherwise it returns the empty result it started with. So
  `Patient.name['x']` is **empty**, not an error; `Patient.name['1']` converts
  to `1` and **selects the second name**; a decimal `[1.0]` is empty; and a
  multi-item index is joined with `,` (`ENGINE:872`), fails `isInteger`, and is
  empty. No suite case grades any of these.
- **Specification requirement:** FHIRPath 2.0.0, Indexer — the index is an
  `Integer`; the approved scenario `path.navigation.011` states that evaluation
  fails for `Patient.name['x']`, and its test adds `'1'`.
- **Chosen behaviour:** specification — the scenario as approved: an index that
  is not a single integer (an integer literal, or a FHIR `integer`,
  `positiveInt` or `unsignedInt`) is an execution error. An empty index still
  selects nothing, as upstream.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** this is the one place task 31 departs from a *defined* HAPI
  result, which is against the owner's standing rule recorded with DEV-0011
  ("match HAPI where it has a defined result"). It was implemented anyway
  because the approved scenario and its committed test require it, and an
  implementer may change neither; the conflict is raised here and in
  `tasks/blockers.md` for the owner. If the owner rules for HAPI, the scenario,
  the test in `crates/frevo-path/tests/path_navigation.rs` and `func_item` in
  `crates/frevo-path/src/eval/mod.rs` change together and this entry closes.
- **Normalizer impact:** an expression indexing by a string or a decimal
  evaluates on HAPI and fails on Frevo. No R4 search-parameter expression does
  so (checked against the generated table, 2026-11-12); the core invariants
  have not been checked.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030). Raised 2026-11-12 by the implementation
  of task 31 of `add-fhirpath-and-codegen-r4`.

### DEV-0014 — `skip` with a negative or empty count, and `take` with an empty count, raise

- **Area:** path
- **Scenario IDs:** path.subset.006, path.subset.008
- **HAPI 8.12.0 behaviour:** `funcSkip` (`ENGINE:6101-6109`) and `funcTake`
  (`ENGINE:5024-5032`) read `n1.get(0).primitiveValue()` with no emptiness
  guard, so `skip({})` and `take({})` end with an unchecked
  `IndexOutOfBoundsException`; `funcSkip` starts its loop at the count, so
  `skip(-1)` reaches `focus.get(-1)` and raises too. `take(-1)` does not raise
  (it is empty). HAPI fails five of its own suite cases on this:
  `testSkip5`, `testSkip7`, `testSkip8`, `testTake8`, `testTake9`
  (`oracles/fhirpath/hapi-8.12.0-results.json`).
- **Specification requirement:** FHIRPath 2.0.0 and the pinned suite — a
  non-positive `skip` count returns the input, and an empty count yields empty.
- **Chosen behaviour:** HAPI — the three functions raise an execution error in
  those cases (as an error, not a panic: `path.errors.003`).
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner decision, 2026-11-14: HAPI 8.12.0's observable behaviour
  is the reference. The five cases are `failed` on both sides and so are parity
  under `path.oracle.012`, not a gap and not `ahead-of-hapi`. This reverses the
  earlier implementation, which returned the input or empty.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** owner, 2026-11-14 (ruled for HAPI).

### DEV-0015 — an operator that follows an indexer is silently dropped

- **Area:** path
- **Scenario IDs:** path.filter.002
- **HAPI 8.12.0 behaviour:** when an indexer is on the **first term** of an
  expression, argument or group, the proximal parse (`ENGINE:1199`) attaches
  trailing operators to `focus`, which the indexer has moved to the synthetic
  `item` node (`ENGINE:1188-1197`, `1203`, `1206-1213`); `execute` applies an
  operation only when `exp.isProximal()` (`ENGINE:1508`). So `given[1] = 'x'`
  evaluates as `given[1]`, with no parser error, and
  `where(given[1] = 'James')` fails the check because `where` parameter 1 is
  then a `string`. An indexer on a later term is unaffected:
  `Patient.name[0].given = 'Peter' | 'James'` (`testIndexer1`), `testIndexer2`,
  `testSort9` and `testQuantityUnitTextEqual` pass. Established by reading the pinned source and
  the implementer's failing assertion; not confirmed against a live HAPI.
- **Specification requirement:** FHIRPath 2.0.0 — an operator applies to the
  whole preceding invocation chain, indexer included.
- **Chosen behaviour:** HAPI — the operator is dropped.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** the owner's 2026-11-14 ruling for HAPI was given for a broader
  wording (any operator after an indexer); this entry is narrowed to the first
  term and needs the owner's re-confirmation. Confirm against live HAPI in the
  differential before closing; if the live engine differs, this entry is wrong.
- **Normalizer impact:** an R4 search-parameter expression whose first term
  carries an indexer followed by an operator would behave differently from the
  specification on HAPI and on Frevo alike; none is known (not checked against the generated table).
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030). Earlier: ruled for HAPI on 2026-11-14 for
  the broader wording; narrowed after review the same day.

### DEV-0017 — equality, equivalence, comparison, date arithmetic and division follow pinned-engine defects

- **Area:** path
- **Scenario IDs:** path.equality.001, path.equality.002, path.equality.004, path.equality.005, path.equality.012, path.compare.001, path.compare.002, path.compare.003, path.compare.004, path.combine.001, path.math.001, path.math.003, path.math.005, path.math.006, path.math.007, path.math.008, path.compare.013, path.compare.014, path.compare.015, path.quantity.009, path.quantity.011, path.quantity.012, path.quantity.013
- **HAPI 8.12.0 behaviour:** HAPI fails 43 cases of its own pinned suite
  (`oracles/fhirpath/hapi-8.12.0-results.json`) on these mechanisms.
  `removeTrailingZeros` (`ENGINE:2161-2182`) strips zeros from a number written
  with no decimal point, so `100 = 1.0` is `true` and `10 = 10.0` is `false`
  (`testEquality31`-`33`, `35`). A minute- or hour-precision `dateTime` is
  rejected by `DateTimeType.copy()` (`Invalid date/time format` with no offset, `does not support MINUTE
  precision` with one, `BaseDateTimeType.java:797`, `103-106`), which
  `equalsUsingFhirPathRules` (`BaseDateTimeType.java:924`) and `dateAdd`
  (`ENGINE:2716`) call
  (`testEquality37`-`40`, `testNEquality27`, `testEquivalent30`,
  `testPlusDate23`/`24`, `testMinus7`, `testUnion12`). `qtyEquivalent` returns
  `null`, which `doEquivalent` unboxes (`ENGINE:2204-2206`): a
  `NullPointerException` (`testEquivalent24`-`29`, `testNotEquivalent23`/`24`).
  With no UCUM system and no `code`, `qtyEqual` and `qtyEquivalent` return
  `null` when the left quantity has no unit or the units differ, and otherwise
  compare values alone (`ENGINE:2282`, `2355`): two unitless quantities are
  empty under `=` and raise under `~`, `1 'tablets' = 1` and `~` are `true`, and
  `1 ~ 1 'tablets'` raises (`testQuantityNoUnitEqual`,
  `testQuantityNoUnitEquivalent`, `testQuantityUnitVsNoUnitEqual`,
  `testQuantityUnitVsNoUnitEquivalent`, `testQuantityNoUnitVsUnitEquivalent`).
  `<=`, `>` and `>=` over quantities dereference `qtyToCanonicalDecimal`'s
  `null` for a non-UCUM system (`ENGINE:2301-2304`, `2494-2496`, `2544-2546`,
  `2592-2594`), and `<` over differing code lists compares canonical decimals
  (`ENGINE:2440`) (`testLessThan29`, `30`, `33`, the last over a unit-text
  quantity with no UCUM system, `testLessOrEqual28`/`29`,
  `testGreaterThan28`/`29`, `testGreatorOrEqual28`/`29`). `hasValue()` over a
  `HumanName` is `true` (`ENGINE:5776-5780`, `testHasCodingValue2`). Division
  and modulo by zero are empty only for integers and for `/` with a non-zero
  dividend; `0.0 / 0`, `0 div 0.0` and `0.0 mod 0` answer one item and
  `5.5 mod 0`, `5 mod 0.0` raise (`ENGINE:3005-3011`, `3050-3064`,
  `3098-3105`; `testDivide7`, `testDiv6`, `testMod6`-`8`). `0 - q` yields `abs(q)`
  and `q - q` yields empty (`ENGINE:2965-2970`). An ordered comparison of a
  `dateTime` finer than a day calls `setTimeZoneZulu(true)` on the operand
  object itself (`ENGINE:635-648`, `BaseDateTimeType.java:690-694`), so a later
  read of that element in the same evaluation gets its Zulu string
  (`testLessThan28`), and a compared `dateTime` literal's value does too,
  within that evaluation only: a `@` literal is rebuilt from its text on every
  evaluation (`ENGINE:1336`, `1653-1672`). The same applies to any
  `DateTimeType` the evaluation builds and then compares and that is finer
  than a day (`now()`, date arithmetic on a `dateTime`, and a
  `lowBoundary`/`highBoundary` at precision 14 or 17, of a `date` focus as
  well as a `dateTime` one; a boundary at precision 10 or less is day
  precision or coarser and is not rewritten),
  and the rewritten object is what `where` and `select` return
  (`path.compare.015`).
- **Specification requirement:** FHIRPath 2.0.0 and the pinned suite: decimal
  equality by value, equality and equivalence of quantities and of
  minute-precision dateTimes, a difference for `q - q`, negation for `0 - q`,
  empty for every division by zero, and a comparison that leaves both
  operands' values unchanged.
- **Chosen behaviour:** HAPI, case by case, as `path.oracle.012` parity
  (`failed` on both sides). Frevo raises an execution error where HAPI raises an
  unchecked exception.
- **Configuration flag:** none
- **Debt:** DEBT-0017 (the Zulu rewrite of a compared `dateTime`,
  `path.compare.013`, `path.compare.015`), DEBT-0019 (unit-guard equality of
  unit-text quantities, `path.quantity.009`, `.011`, `.012`)
- **Rationale:** owner ruling, 2026-11-17: HAPI 8.12.0's observable behaviour is
  the reference. Established by reading the pinned source and HAPI's recorded
  run; not confirmed against a live HAPI. The value `0.0 / 0` yields depends on
  `org.fhir.ucum.Decimal`, which is not in `reference/` (see `tasks/blockers.md`).
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).
- **Update 2026-11-21:** `org.fhir.ucum.Decimal` is now pinned under
  `reference/Ucum-java` (`1.0.10`, `db9d22ad`; live HAPI runs 1.0.9, whose
  `Decimal` is identical, see `DEV-0030`). The zero-dividend items are
  `0.0 / 0` = the decimal `0`, `0 div 0.0` = the integer `0` and
  `0.0 mod 0` = the decimal `-0.0` (`Decimal.java:631-632`, `:381-384`,
  `:305-306`), and the two `mod` errors read
  `org.fhir.ucum.UcumException: Attempt to divide 5.5 by zero` and `... 5 by
  zero` (`path.math.005`, `.007`, `.008`). The remaining digit rules of
  decimal division are `DEV-0030`'s.

### DEV-0018 — a dateTime with no UTC offset is placed in the evaluation zone

- **Area:** path
- **Scenario IDs:** path.datetime.004
- **HAPI 8.12.0 behaviour:** ordered comparison is zone-dependent too:
  `compareDateTimeElements` converts both operands to Zulu when finer than a day
  (`ENGINE:643-648`), so `@2015-02-04T10:00:00 < @2015-02-04T05:30:00Z` depends
  on the machine's zone. For `=`, `couldBeTheSameTime` (`BaseDateTimeType.java:937-960`)
  reads the instant of an offset-less `dateTime` through the JVM default zone
  (`TimeZone.getDefault()`, `BaseDateTimeType.java:434`, `721-723`) before
  widening it by 14 hours each way, so `=` of an offset-less and an offset
  `dateTime` is `false` or empty depending on the machine's zone. The suite
  calls `TimeZone.setDefault(TimeZone.getTimeZone("UTC+1100"))`
  (`FHIRPathTests.java:174`), but `UTC+1100` is not an id `java.util.TimeZone`
  recognises (a custom id needs the `GMT` prefix), so the default becomes
  `GMT`, offset 0, and the recorded run used UTC. The record shows it:
  `testEquality23` and `testNEquality17`
  (`@2012-04-15T15:00:00Z = / != @2012-04-15T10:00:00`, expecting empty) are
  `passed` (`oracles/fhirpath/hapi-8.12.0-results.json:496`, `:530`), which
  `couldBeTheSameTime` gives at offset 0 and not at +11:00.
- **Specification requirement:** FHIRPath 2.0.0 — a `dateTime` without an offset
  compares as unknown against one with an offset, independent of the machine.
- **Chosen behaviour:** the evaluation zone configured on the engine, which the
  oracle harness sets to offset 0, UTC (`path.datetime.004`, restated
  2026-11-20 from an earlier `UTC+1100` that rested on reading the suite's zone
  id at face value), and UTC when none is configured. It is identical to HAPI whenever the zones agree, and does not
  read the machine's zone.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** reading the platform zone is the hazard `path.datetime.004`
  already rejects for `today()` and `now()`; this applies the same rule to
  offset-less literals. Differences arise only for a HAPI whose JVM default
  differs from the Frevo evaluation zone, for operands about 14 hours apart.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0019 — math functions on an empty focus raise, and `substring` fails on eight suite cases

- **Area:** path
- **Scenario IDs:** path.mathfn.010, path.string.004
- **HAPI 8.12.0 behaviour:** `abs`, `ceiling`, `floor`, `sqrt`, `ln`, `log`,
  `power`, `round` and `truncate` open with `if (focus.size() != 1) throw`, which
  covers an empty focus (`ENGINE:4096`, `4116`, `4139`, `4157`, `4201`, `4221`,
  `4249`, `4397`, `4273`); only `exp` returns empty (`ENGINE:4177`).
  `funcSubstring` (`ENGINE:5864-5895`) reads its start argument with no
  emptiness guard (`5867`), computes the end with an `int` sum (`5884`), drops an
  empty result (`5888`) and returns empty for an empty length (`5871-5872`).
  HAPI fails `testSubstring11`-`18` of its own suite
  (`oracles/fhirpath/hapi-8.12.0-results.json:352-359`).
- **Specification requirement:** FHIRPath 2.0.0 — a function over an empty input
  yields empty; `substring` of an empty start is empty, an empty length means
  the rest of the string, and a zero length gives `''`.
- **Chosen behaviour:** HAPI — an execution error for the nine math functions,
  and the eight `substring` cases fail identically (`path.oracle.012` parity).
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner ruling, 2026-11-17: HAPI 8.12.0's observable behaviour is
  the reference. Established from the pinned source; not confirmed against a
  live HAPI.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0021 — `toDateTime` and `toTime` are not implemented, and `convertsToDate` accepts a time component

- **Area:** path
- **Scenario IDs:** path.convert.004, path.convert.011, path.convert.013
- **HAPI 8.12.0 behaviour:** `funcToDateTime` and `funcToTime` are stubs whose
  whole body is `throw makeException(expr, FHIRPATH_NOT_IMPLEMENTED, ...)`
  (`ENGINE:4976-4987`): for any focus, including an empty one, evaluation fails
  with "The function toDateTime is not implemented" (`toTime` likewise). The
  static check passes for a primitive focus (`ENGINE:3650-3656`).
  `convertsToDateTime` and `convertsToTime` are implemented (`ENGINE:5942`,
  `5986`). `funcIsDate` tests a string against `DATE_TIME_REGEX`, not
  `DATE_REGEX`, with an upstream `FIXME` (`ENGINE:5957-5965`), so
  `'2015-02-04T14'.convertsToDate()` is `true`. The pinned suite has no case for
  `toDateTime`, `toTime` or the time forms.
- **Specification requirement:** FHIRPath 2.0.0 — `toDateTime` and `toTime`
  convert and yield empty on failure; `convertsToDate` accepts only a date.
- **Chosen behaviour:** HAPI, as above. Same direction as `DEV-0009`.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner ruling, 2026-11-17: HAPI 8.12.0's observable behaviour is
  the reference. Established from the pinned source; not confirmed against a
  live HAPI.
- **Normalizer impact:** none on stored bytes; no search-parameter expression
  is known to call these functions (not checked against the generated table).
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0022 — `join` on an empty focus, `unescape('json')` and `split` with an empty separator

- **Area:** path
- **Scenario IDs:** path.string.014, path.string.015, path.string.019
- **HAPI 8.12.0 behaviour:** `funcJoin` adds `b.toString()` outside any
  emptiness test (`ENGINE:4547-4565`), so `name.prefix.join(',')` is one empty
  string (`testJoinEmpty`, `hapi-8.12.0-results.json:457`).
  `Utilities.unescapeJson` (`Utilities.java:481-525`) turns `\"` into the letter
  `b` (`:492-494`) and, after `\u`, does not skip the four hex digits
  (`:516-519`, `:525`): `testUnescapeJson2`, `3`, `4` fail
  (`results.json:439-441`). `split` with an empty separator never terminates and
  grows a list until memory is exhausted (`Utilities.java:1985-1994`), so HAPI
  has no result for it.
- **Specification requirement:** FHIRPath 2.0.0 — `join` over an empty input is
  empty; `\"` unescapes to a quote and a unicode escape consumes its digits.
  Neither the specification nor HAPI defines a result for an empty `split`
  separator.
- **Chosen behaviour:** HAPI for `join` and `unescape('json')` (the four cases are
  `failed` on both sides, parity under `path.oracle.012`). For the empty
  separator Frevo returns an execution error, because the specification's bounds
  requirement (`path.errors.004`) forbids an unbounded evaluation; this is a
  departure from HAPI's non-termination, not a difference in a defined result.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner ruling, 2026-11-17: HAPI 8.12.0's observable behaviour is
  the reference. The empty-separator error is the implementer's choice and
  needs the owner's confirmation. Established from the pinned source; not
  confirmed against a live HAPI.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0023 — `matchesFull` on an empty focus is `false`, and the regex layer rejects constructs Java accepts

- **Area:** path
- **Scenario IDs:** path.string.008, path.string.009, path.string.010, path.string.025, path.string.026, path.string.027, path.string.028, path.string.029
- **HAPI 8.12.0 behaviour:** `funcMatchesFull` has no empty-propagation branch
  (`ENGINE:5711-5735`): `{}.matchesFull('b')` is `false`, where `funcMatches`
  (`ENGINE:5688`) yields empty. The three functions run `java.util.regex` through
  `RegexTimeout` with a 500 ms limit that raises `Timeout evaluating regex`
  (`ENGINE:186`, `5699-5700`), and Java accepts possessive quantifiers, `\v`,
  the inline flags `(?u)`, `(?U)` and `(?x)`, POSIX-named `\p{..}` properties,
  and `--` and `~~` after a range inside a class (`[a-z--b]` is `a-z`, `-` and
  `b` in Java, set difference in the `regex` crate), each with Java's meaning.
  Java also supports backreferences (`(a)\1`), lookahead and lookbehind, atomic
  groups, `\Q..\E`, `\R`, `\G`, `\Z` and `(?d)`, which the `regex` crate lacks
  (verified on an OpenJDK 25 probe for `(a)\1` and `a(?=b)`).
- **Specification requirement:** FHIRPath 2.0.0 — `matchesFull` over an empty
  input is empty; a pattern is a regular expression in the platform's dialect
  with no timeout.
- **Chosen behaviour:** HAPI for the empty focus (`false`). For the pattern
  dialect Frevo uses the `regex` crate behind a compatibility layer (ADR 0005,
  on its `chore/` branch): the listed constructs, whose `regex` meaning would
  silently differ, are **execution errors** (an unbalanced parenthesis is an
  error in HAPI too and is not a departure), and there is no wall-clock timeout
  because the engine is linear in the input. The constructs Java has and the
  `regex` crate lacks (backreferences, lookaround, atomic groups, `\Q..\E`,
  `\R`, `\G`, `\Z`, `(?d)`) are likewise execution errors where HAPI answers: a
  consequence of ADR 0005's choice of the crate, which the owner approved, and
  covered by `path.string.025`. Compiled-program size and group
  nesting are bounded (`size_limit` 2 MiB, `nest_limit` 100); a pattern over
  either is an execution error. These are departures from HAPI, which accepts
  them or times out. Also departures, where Frevo **answers differently rather
  than erroring** (all `DEBT-0015`): `$` without `(?m)` does not match before a
  final line terminator (Java does) in all three functions; `(?i)` folds Unicode
  case where Java's default is ASCII; `.` in `replaceMatches` is rewritten to
  exclude Java's five line terminators only when the pattern has no inline flag
  group; `\u` and other escapes the `regex` crate accepts and Java rejects are
  accepted; a lone surrogate carried as a private-use code point is an ordinary
  character; `replace_all` iteration can be O(m*n^2) on an adversarial pattern.
- **Configuration flag:** none
- **Debt:** DEBT-0015
- **Rationale:** owner decision, 2026-11-17 (ADR 0005): the dependency is the
  `regex` crate. HAPI 8.12.0's behaviour is the reference where the crate can
  match it. The departures need the owner's confirmation.
- **Normalizer impact:** none on stored bytes; search-parameter expressions that
  use `matches` are not known to use the rejected constructs (not checked
  against the generated table).
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0024 — `is` with an unknown type name is `false`, not an error

- **Area:** path
- **Scenario IDs:** path.types.011
- **HAPI 8.12.0 behaviour:** the static check reads the right operand of `is`
  and `as` with `executeTypeName`, which consults nothing
  (`ENGINE:1627-1628`); `Patient.gender is NoSuchType` passes the check and
  evaluates to `false` (`opIs`, `ENGINE:1940`; `funcIs`, `5095`). Only `as`,
  `as()` and `ofType()` test `isKnownType`, at evaluation, and raise
  `FHIRPATH_INVALID_TYPE` (`ENGINE:1881-1883`, `5163-5165`, `5206-5208`).
- **Specification requirement:** FHIRPath 2.0.0 — an unknown type specifier is
  an error.
- **Chosen behaviour:** HAPI.
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** owner ruling, 2026-11-17: HAPI 8.12.0's observable behaviour is
  the reference. Established from the pinned source; not confirmed against a
  live HAPI.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0025 — boundary functions edit decimals as text, return a dateTime for a date, and diverge on precision edge cases

- **Area:** path
- **Scenario IDs:** path.boundary.001, path.boundary.004, path.boundary.005,
  path.boundary.006, path.boundary.007, path.boundary.009, path.boundary.011,
  path.boundary.012, path.boundary.013, path.boundary.015, path.boundary.016
- **HAPI 8.12.0 behaviour:** `Utilities.lowBoundaryForDecimal` /
  `highBoundaryForDecimal` (`Utilities.java:1631-1716` at `73c432b5`) compute a
  decimal boundary on its text. `applyPrecision` rounds up with
  `(char)(nv.charAt(ld-1)+1)` (`:1672`), so a `9` becomes `:` and
  `new DecimalType` throws: `9.95.highBoundary(1)` and `(-9).lowBoundary(0)` are
  errors. `minusOne` (`:1683-1695`) keeps a leading zero: `10.lowBoundary(0)` is
  `09`. Only a lower-case `e` is split off and its digits are appended with no
  `e` (`:1635-1647`, `:1701-1713`): the value `9.5e2` has `lowBoundary(0)` `92`
  and `highBoundary()` `9.550000002`, and the value `1.5E2` has
  `lowBoundary(1)` `1.5` (`parameters-example-decimals.xml`). HAPI fails
  exactly 18 suite cases (`oracles/fhirpath/hapi-8.12.0-results.json:954-962`,
  `:987-995`). Every date and dateTime boundary is `new DateTimeType(...)`
  (`ENGINE:4318-4320`, `4362-4364`), so `@2014.lowBoundary(6)` is a `dateTime`.
  A quantity's precision is not range-checked (`ENGINE:4323-4327`), so
  `1.587 'cm'.lowBoundary(-1)` is a Quantity with no value (the text is cut to
  `""`, which `DecimalType.setValueAsString` reads as null,
  `DecimalType.java:153-157`), `12.5 'cm'.lowBoundary(-1)` is `1 'cm'`, and
  `-2` raises `StringIndexOutOfBoundsException`. `precision()` on an empty
  focus throws a message naming `highBoundary` (`ENGINE:4379-4381`). A date
  precision of 14 keeps 17 characters before the offset: `lowBoundary(14)` of
  `@2014-01-01T08` is the dateTime `2014-01-01T08:00:+14:00` (its seconds read
  as `+1`), while `highBoundary(14)` raises
  `Invalid date/time format: "2014-01-01T08:00:-12:00"`
  (`BaseDateTimeType.java:484-492`, `:540-553`). A time precision of 2, 4 or 6
  keeps a trailing separator (`@T10:30.lowBoundary(2)` is the time `10:`)
  (`DateTimeUtil.java:130-153`).
- **Specification requirement:** FHIRPath (the `lowBoundary`, `highBoundary`
  and `precision` functions), as the suite's `LowBoundary`/`HighBoundary`
  expectations encode it: the boundary is the numeric boundary at the requested
  precision (`-10.0`, `9`, `945`, `155.0`), of the input's type (a date for a
  date), empty for a precision out of range; a function over an empty input is
  empty; seconds precision of a dateTime and hour or minute precision of a time
  are well-formed values.
- **Chosen behaviour:** HAPI. The 18 suite cases are `failed` on both sides
  (parity under `path.oracle.012`); the untested behaviours match the pinned
  source.
- **Configuration flag:** none
- **Debt:** DEBT-0016
- **Rationale:** owner ruling, 2026-11-17 (as for `DEV-0019`): HAPI 8.12.0's
  observable behaviour is the reference, including where it fails its own
  suite. Established from the pinned source and HAPI's recorded suite run; the
  untested behaviours are not confirmed against a live HAPI.
- **Normalizer impact:** none on stored bytes. The R4 search-parameter table
  is not known to call the boundary functions (not checked against the
  generated table).
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

### DEV-0026 — a type name with an upper-case initial is retried lower-cased in every engine, as HAPI's server-facing lookup does

- **Area:** path
- **Scenario IDs:** path.strictness.005
- **HAPI 8.12.0 behaviour:** `as`, `as()` and `ofType()` test the type name
  with `isKnownType`, which asks the worker for the StructureDefinition
  (`ENGINE:1880-1882`, `1904-1935`, `5163-5165`, `5205-5207`). HAPI's
  server-facing worker, `HapiWorkerContext` over
  `DefaultProfileValidationSupport`, retries a miss whose first letter is
  upper-case with that letter lower-cased, for R4, R4B and R5
  (`hapi-fhir-base/.../DefaultProfileValidationSupportBundleStrategy.java:276-297`),
  so `Patient.gender.as(Code)` resolves to `code` and yields `male`. The core
  worker that the pinned suite's Java harness uses resolves exactly
  (`BaseWorkerContext.java:1183-1188`), so there the same expression fails with
  `The type FHIR.Code is not valid`. A lower-case initial is never retried, so
  `as(quantity)` fails in both.
- **Specification requirement:** FHIRPath 2.0.0 — type specifiers are
  case-sensitive identifiers; `Code` names no type.
- **Chosen behaviour:** HAPI's server-facing lookup, under both of Frevo's
  workers, the oracle harness's suite worker included. Since
  `fix-fhirpath-quantity-unit-comparison`, Frevo has two workers, but they
  split only the UCUM call sites (`path.quantity.028`). The type-name retry is
  deliberately not split, so Frevo's suite worker differs here from the
  suite's `BaseWorkerContext` (`BaseWorkerContext.java:1183-1188`).
- **Configuration flag:** none
- **Debt:** none
- **Rationale:** the server-facing behaviour is what an existing deployment
  observes, through search-parameter expressions such as `value.as(String)`,
  which the retry exists for (the comment at `:279-282`). No case in the pinned
  suite names a mis-cased type in `as`, `as()` or `ofType()`, so the oracle
  harness's results are the same either way. Established from the pinned
  source; not confirmed against a live HAPI.
  Splitting the retry by worker would change no suite result (no case names a
  mis-cased type) and would add a second lookup path for no observable
  benefit. The differential keeps grading `path.strictness.005` as it does
  today.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).
  2026-12-19, owner: approved the amendment by `fix-fhirpath-quantity-unit-comparison`.

### DEV-0028 — `Narrative.div` navigates as a `string` of recomposed XHTML, and Frevo's `xhtml` item does not take HAPI's HTML-mode string

- **Area:** path
- **Scenario IDs:** path.navigation.025, path.api.005
- **HAPI 8.12.0 behaviour:** navigating to `div` by name yields a
  `StringType` holding the parsed node recomposed in XML mode
  (`Narrative.java:364-366`), so `text.div is xhtml` is `false`. Navigating with
  `*` (`children()`, `descendants()`) yields an `XhtmlType` (`Narrative.java:343`)
  whose string, when read, is the node composed in HTML mode
  (`XhtmlType.java:77-78`, `:107-108`). Before composing, HTML mode edits the
  narrative's own node: for each child list, from the last child down to the
  second (never the first, and never descending into the first), it inserts a
  CR LF text node before an element named `li`, `ul`, `ol`, `tr`, `td`, `th`,
  `div` or `table` unless the previous sibling is text ending in CR or LF
  (`breakBlocksWithLines`, `XhtmlComposer.java:49`, `:85-104`). So
  `<div xmlns="http://www.w3.org/1999/xhtml"><ul><li>a</li><li>b</li></ul></div>`
  gets no insertion, and
  `<div xmlns="http://www.w3.org/1999/xhtml">x<ul><li>a</li><li>b</li></ul></div>`
  gets one before `<ul>` and one before the second `<li>`. The edit happens when
  the item's string is read (`Patient.text.children().ofType(xhtml).toString()`),
  not when it is navigated (`Patient.text.children().count()`), and it stays on
  the resource object, so a later `text.div` over it includes the CR LFs. With
  no `div` at all, `*` navigation still yields the `XhtmlType`, and reading its
  string creates an empty `div` on the narrative (`getDiv`,
  `Narrative.java:316-323`) and gives `<div></div>`; `text.div` is then
  `<div/>`.
- **Specification requirement:** FHIR R4 defines `Narrative.div` as type
  `xhtml`, so `text.div is xhtml` is `true`, and FHIRPath navigation does not
  change the value it returns.
- **Chosen behaviour:** HAPI for navigation by name (`string`, XML-mode
  composition, no edit; `path.navigation.025`). For the `xhtml` item from `*`
  navigation, the type is HAPI's but the string is Frevo's: the same XML-mode
  composition, with no CR LF insertion and no edit of the stored narrative
  (`<div/>` for an absent `div`, which stays absent). That part is a
  **difference from HAPI**.
- **Configuration flag:** none
- **Debt:** DEBT-0018
- **Rationale:** the HTML-mode composer is a second serialiser with its own
  void-element and entity rules, and its edit of the input contradicts the
  stored-bytes design (constitution section 6) in the same way as the open
  question in `tasks/blockers.md` ("element rewrite after the evaluation").
  No suite case, search parameter or known invariant reads the string of a
  `children()` or `descendants()` item of a narrative. Accepted by the owner 2026-11-21.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030).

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
  does"). 2026-12-19, owner: approved the rewrite by
  `fix-fhirpath-quantity-unit-comparison`.

### DEV-0030 — decimal `/`, `div` and `mod` and UCUM canonical values follow `org.fhir.ucum.Decimal`'s precision rules and defects

- **Area:** path
- **Scenario IDs:** path.math.015, path.math.016, path.math.017, path.quantity.017, path.quantity.018, path.quantity.020, path.quantity.021, path.quantity.022, path.quantity.023, path.quantity.024
- **HAPI 8.12.0 behaviour:** `opDivideBy`, and `opDiv` and `opMod` with a
  decimal operand, compute through `org.fhir.ucum.Decimal`
  (`ENGINE:3004-3012`, `3055-3063`, `3095-3103`; `UCUM` =
  `reference/Ucum-java/src/main/java/org/fhir/ucum/` at
  `db9d22ade3f0f4a667b45817b85a9ac4534e4224`, `org.fhir:ucum` 1.0.10, which the
  suite run and the recorded results use; live HAPI 8.12.0 resolves 1.0.9,
  `reference/hapi-fhir/pom.xml:1148`, `:1985-1989`, whose `Decimal`, `Lexer`,
  `ExpressionParser`, `Converter`, `ExpressionComposer`,
  `UcumEssenceService`, `UcumModel`, `Pair`, `Registry` and `HoldingHandler`
  are bytecode-identical to 1.0.10's, so every value here holds for both). A
  quotient that does not terminate, or that has a non-whole operand, is
  rounded to the significant digits its operands carry
  (`UCUM/Decimal.java:713-760`): `1 / 3` is `0.3`, `1.0 / 8` is `0.13`,
  `1.25 / 0.5` is `3`. A rounding that carries out of the leading digit yields
  a tenth of the rounded value (`:751-754`): `1.9 / 0.2` is `1.0`,
  `1.9 div 0.2` is `1`, `1.9 mod 0.2` is `1.7`. A zero remainder of a decimal
  `mod` is a negative zero, written with its `-` whenever its text has a
  fractional part (`-0.0`, `-0.00`; `:368-386`, `:305-306`, `:157-164`), so
  `4.0 mod 2 = 0` and `4 mod 2.0 = 0` are `false`, while `10 mod 2.5` is `0`. Quantity equality compares canonical value strings with the
  trailing-zero rule of `DEV-0017` (`ENGINE:2270`, `2161-2184`), so
  `1 'mg/dL' = 10 'mg/L'` is `false`, and the whole-number correction applies
  only to whole values (`UCUM/UcumEssenceService.java:279-282`,
  `UCUM/Decimal.java:831-855`), so `60.0 '/min' = 1 '/s'` is `false` while
  `60 '/min' = 1 '/s'` is `true`. `Cel` and `[degF]` are not canonicalised
  (`UCUM/Converter.java:162-172`), so `1 'Cel' = 274.15 'K'` is empty, and the
  logarithmic special units canonicalise as their reference unit
  (`UCUM/special/Registry.java`, `HoldingHandler.java`), so `1 'B' = 1 '1'`
  is `true`. A unit the library cannot canonicalise (unknown, special, or a
  non-UCUM system) falls back to comparing codes: equal codes compare values,
  different codes are empty under `=` and raise a `NullPointerException` under
  `~` and `<` (`ENGINE:2276-2285`, `2204-2206`, `2413`); quantity `*` raises
  the library's parse error and `/` is empty (`ENGINE:2800-2801`,
  `3020-3022`); `*` or `/` with an operand outside the UCUM system raises a
  `NullPointerException` (`UCUM/UcumEssenceService.java:314-325`), and so does
  `/` with a UCUM operand that has no `code`, on either side, unless the
  divisor's value is zero (`:322-323`). A number in a code outside the Java
  `int` range raises `NumberFormatException` from `Lexer.getTokenAsInt`
  (`UCUM/Lexer.java:199-201`), which is not a `UcumException`, so `=`, `~`,
  the ordered operators, `*` and `/` fail and only `comparable()` answers
  `false` (`UCUM/UcumEssenceService.java:237-239`).
  Decimal `mod` fails with `java.lang.Error("Unhandled")` when the dividend
  and the product `trunc(q) * other` are both below `0.1`, or when an
  exponent-form dividend's point lies past its digits
  (`UCUM/Decimal.java:462-468`): `0.05 mod 0.03`, `1e3 mod 7`; the engine
  catches only `UcumException` (`ENGINE:3101`). A quotient rounded up before
  truncation gives `0.5 div 0.03` = `17` and `0.5 mod 0.03` = `-0.01`.
  Exponent-form data whose mantissa, rounded to a `float` `f`, has
  `f + 1 == f` in `float` arithmetic (either sign: `16777216e0`,
  `-33554432e0`, `1234567890.5e0`; but `-16777217e0` and `16777218e0` are
  read), or whose exponent has a `+`, is refused (`UCUM/Decimal.java:182-208`,
  `UCUM/Utilities.java:45-63`): empty under `/` and `div`, an error under
  `mod`. An operand with no value fails with a `NullPointerException`
  (`UCUM/Decimal.java:76-78`). Frevo differs from HAPI in one place: it reads
  only ASCII digits where `Decimal` takes any Unicode digit
  (`Character.isDigit`, `UCUM/Decimal.java:130`, `:202`). For such a digit
  HAPI raises `java.lang.StringIndexOutOfBoundsException` from `divide`
  (Arabic-Indic one-two over `1`: `Index 2 out of bounds for length 2`),
  escaping every arm, where Frevo's refusal leaves `/` and `div` empty and
  fails `mod`; no valid `integer` or `decimal` can carry one
  (`path.math.017`).
  Quantity `*` and `/` answer in canonical units with no `unit` element
  (`ENGINE:2314-2316`), so `(1.0 'm' / 1.0 'm').toString()` is `1.0 'null'`.
- **Specification requirement:** FHIRPath 2.0.0 — `/` is decimal division,
  `div` and `mod` are truncated division and its remainder, and quantity
  equality compares after conversion to common units, and comparing
  incommensurable or invalid quantities is empty or an error, never a crash;
  UCUM defines `Cel` as convertible to `K` and the logarithmic units as
  non-ratio units.
- **Chosen behaviour:** HAPI, value for value, as the suite worker computes it.
- **Configuration flag:** none
- **Debt:** DEBT-0020
- **Rationale:** constitution section 1 and the owner's decision of
  2026-11-08. HAPI passes every suite case these mechanisms touch
  (`testDivide1`-`6`, `testDiv1`-`5`, `testMod1`-`5`, `testQuantity1`-`11`),
  so parity with the suite is unaffected; the differences are visible only in
  expressions the suite does not contain. Several are wrong answers, not
  errors, which is what `DEBT-0020` records. Established by reading the pinned
  `Ucum-java` source and confirmed by compiling it; not confirmed against a
  live HAPI.
- **Normalizer impact:** none on stored bytes.
- **Reviewed:** 2026-11-21, owner: accepted as written, with HAPI's behaviour kept (batch approval of DEV-0013, 0015, 0017-0026, 0028-0030). Raised 2026-11-21.

## Considered and not recorded as deviations

Recorded so the reasoning is not re-derived:

- **Lenient request parsing.** HAPI's `FhirContext` installs
  `LenientErrorHandler` by default, so the server accepts an unknown element, a
  JSON type mismatch, a wrong-cardinality element and a missing required element
  with a `2xx`. That is not a deviation, because HAPI also ships
  `StrictErrorHandler` and chooses between them with
  `FhirContext.setParserErrorHandler`. Frevo keeps both modes and the same
  default, so it matches HAPI rather than differing from it. With one
  qualification: `model.json.016` (a duplicate JSON key) and `model.json.018`
  (a `null` inside a non-primitive array) give Frevo's strict mode an error
  HAPI has no callback for, so strict mode is a superset there rather than a
  match. It costs no parity, because the starter never selects strict mode --
  `ParserErrorHandler`, `StrictErrorHandler` and `LenientErrorHandler` appear
  nowhere in `reference/hapi-fhir-jpaserver-starter/src` -- so the differential
  cannot reach it. See
  `model.json.004`, `.013`, `.014`, `.015`, `.016`, `.018`, `.021`, `.022`,
  `.023`, `.024`, `.025`, `model.canonical.007` and `codegen.cardinality.002`.
  The same reasoning covers the three conditions specified last: a contained
  resource with no `id` survives a lenient decode and is still appended to
  `contained` (`model.json.024`), a `#` reference with no matching contained
  resource is a lenient diagnostic and a strict error (`model.json.025`), and
  the encode-side counterpart of that reference is diagnosed rather than
  rejected (`model.canonical.007`). All three are HAPI behaviour in both of the
  handlers HAPI ships, so none is a deviation.
  Implementing tasks 21, 21a, 22 and 26 found **three more strict-mode supersets
  of the same shape** and **one subset**, all four recorded here rather than as
  `DEV-nnnn` entries for the reason above -- the starter never selects strict
  mode, so the differential cannot reach any of them:
  - `model.json.013` where the element is a **primitive** given the wrong JSON
    scalar form (`"active": "true"` for a `boolean`). HAPI has no callback for
    that case: `JsonParser.parseChildren` at `:1489-1492` passes the scalar's
    string form to `attributeValue("value", ...)` whatever the JSON type was,
    and `"true"` then parses as a `boolean`, so nothing is reported.
    `incorrectJsonType` *is* HAPI's for the other three shapes --- a scalar
    where an object belongs (`ParserState.java:617`), a bare object where an
    array belongs (`JsonParser.java:1461`) and a non-object `_field`
    (`JsonParser.java:1298`, `:1409`) --- which is what the design's table row
    for `.013` was describing.
  - `model.primext.006`, unequal `_field` array lengths.
    `JsonParser.parseChildren` at `:1451-1458` iterates the **value** array and
    takes an alternate only `if (nextAlternateArray.size() >= (i + 1))`, so an
    imbalance in either direction is silent and the extra entries of an
    over-long `_field` array are never visited. Reporting it also means strict
    mode rejects `patient-name-extensions.json`, whose `given` has two entries
    and `_given` one; lenient mode accepts it and decodes it exactly as HAPI
    does, which is what `model.primext.002` grades.
  - `model.primext.009`, a `_field` property on a complex element.
    `JsonParser.java:1369` passes the `_name` value through for any element and
    `parseAlternates` (`:1274-1332`) handles `extension`, `modifierExtension`,
    `id` and `fhir_comments` without ever consulting whether the element is
    primitive. `design.md` section 3 states the Frevo behaviour deliberately.
  - `model.json.023`'s **blank** clause was a subset here until 2026-11-20:
    the spec now states HAPI's strict `1821` for a blank primitive value,
    `{"reference": ""}` included (`model.json.023`, `model.json.025`,
    `codegen.cardinality.005`), so it is no longer a difference.
- **No minimum-cardinality check on decode, and the first of two choice values
  kept leniently.** HAPI's parser accepts a resource missing a `1..1` or `1..*`
  element in both modes, and in lenient mode keeps the first of two `value[x]`
  properties and drops the second (`codegen.cardinality.002`, `.004`,
  `codegen.choice.004`). The FHIR specification makes such a resource
  non-conformant, but it is a validator's finding, not a parser's; Frevo
  matches HAPI's parser, so there is no deviation to record.
- **Double quotes rejected as string delimiters.** `allowDoubleQuotes` is off by
  default and both HAPI wrappers leave it off; FHIRPath uses single quotes, so
  the default agrees with the specification. No divergence.
- **An unfinished block comment is not an error.**
  `FHIRLexer.skipWhitespaceAndComments` is declared without `throws`, so
  `FHIRLexer.java:315` constructs the "Unfinished comment" exception and
  **drops** it. The scan then stops one character before the end of the source,
  and that last character becomes the next token. So `2 + 2 /* not finished`
  fails as `Premature ExpressionNode termination at unexpected token "d"` —
  still the syntax error `path.lexer.009` asks for — while `2 + /* c` parses as
  `2 + c` and `2 + 2 /*abc ` parses as `2 + 2`, because a trailing whitespace
  character is then consumed as whitespace. Frevo reproduces all three rather
  than raising on an unterminated comment, so there is nothing to record: an
  expression HAPI accepts is accepted, and an expression HAPI rejects is
  rejected. Writing the error upstream forgot to throw would have made Frevo
  reject two expressions HAPI accepts.
- **`FHIRLexer.isToken` inspects `charAt(1)` in a loop over `i`.**
  `FHIRLexer.java:126-129` tests the second character once per iteration
  instead of the `i`-th, so a name whose second character is `_` is not a token
  name at all — `a_b` is a syntax error on HAPI, `ab_c` is not. Reproduced, so
  no divergence. It is reachable only through an element or variable name
  shaped that way, and no FHIR element name is.
- **The two escape decoders disagree with each other, and with the engine's.**
  `FHIRLexer.processConstant` (a quantity literal's unit) omits the advance past
  the escaped character, so `1 'a\tb'` decodes the unit as `a<TAB>tb` and
  `1 'a\\b'` is rejected as an unknown escape `\b`; `FHIRLexer.processFixedName`
  (a backtick-delimited name) reads `\u` in **base 32**
  (`FHIRLexer.java:511`) and knows no `` \` `` escape (so
  ``Patient.`\u006eame` `` looks up `Îame` and fails the check, as
  `testBasics/testEscapedIdentifierUnicode` does on HAPI, `path.navigation.001`); only
  `FHIRPathEngine.processConstantString`, which is what a string literal goes
  through, is self-consistent. All three are reproduced as they are. The
  `processFixedName` one is reachable and observable: HAPI decodes
  `\u006e` as U+00CE, the name is `Îame`, and
  `testBasics/testEscapedIdentifierUnicode` fails at the check on HAPI;
  Frevo's lexer matches, so the case is `failed` on both sides. The other two
  need a quantity unit or a delimited name that no real expression writes, and
  matching all three costs nothing.
- **The `@` prefix on a temporal expectation in the FHIRPath suite.** The
  pinned suite writes `<output type="date">@1974-12-25</output>`, and the pinned
  harness compares against `PrimitiveType.fpValue()`, which prepends `@` for a
  date, dateTime or instant and `@T` for a time. That is a property of the
  harness's comparison renderer, not of the engine: nothing in the engine's own
  string conversion, in `toString()` or in a value returned to a caller carries
  the prefix, and `fpValue()` has no caller in the engine at all. So there is no
  divergence to record — only a harness requirement, which is
  `path.oracle.008`. Normalising the prefix away on either side would be
  weakening the oracle under constitution rule 3.
- **The `documentFunctions` oracle group.** The R4 engine implements none of its
  seven functions, so 111 of the group's 115 cases fail for HAPI too (its 4
  `invalid="syntax"` cases pass, because the unknown-function error is the
  syntax failure they expect). That is parity —
  not a gap and not a deviation — and belongs in a note on the suite's runner.
- **No type-guard narrowing in the check pass.** The `isSemanticChecks` group's
  note (`tests-fhir-r4.xml:1695-1702`) says an `is` test narrows the type the
  other operand of `implies`, `and`, `or` and `iif` is checked against. The
  pinned engine narrows nothing: `executeType` types every operand of an
  operator chain against the same focus (`ENGINE:1621-1637`) and every `iif`
  argument against the same `$this` (`ENGINE:3261-3271`). So 14 cases that
  expect the check to pass fail it with `FHIRPATH_PRIMITIVE_ONLY` for
  `toString`: `isEffectOnLogic3`, `isGuardFnImplies`, `isGuardImpliesEmpty`,
  `isGuardOrTypesImplies`, `isGuardAndOtherImplies`, `isGuardOtherAndImplies`,
  `isGuardOrInnerImplies`, `isGuardAnd`, `isGuardOr`, `isGuardOrBoth`,
  `isGuardNotImplies`, `isGuardIifTrue`, `isGuardIifElse` and `isGuardNested`.
  HAPI's own run fails all 14 too. Its harness checks against the `Observation`
  root, which is not a primitive either. Not a deviation, because the
  FHIRPath specification defines no static check pass and so no narrowing; the
  requirement exists only in the suite's note. Not a gap, because HAPI fails the
  same cases (`docs/known-gaps.md`, Rules). Frevo matches HAPI by owner ruling
  of 2026-11-12 (`tasks/blockers.md`, 2026-11-12, "task 50", finding 3), and
  `path.check.005` to `path.check.012` specify the non-narrowing behaviour. No
  flag and no debt: matching HAPI rejects an expression rather than giving it a
  wrong answer, and `FhirPathR4` never runs the check (`path.check.013`).

Deviations are expected to concentrate in:

- search result ordering where the specification leaves order undefined;
- `_total` accuracy modes;
- validator severity levels on profile-slicing edge cases;
- `$expand` paging and `ValueSet.expansion.total` on pre-expanded value sets;
- HAPI's identifier and placeholder-reference handling in transactions.

### DEV-0031 — `configtree:` and `.xml` configuration locations fail loudly

- **Area:** config
- **Scenario IDs:** config.source.020, config.source.041
- **HAPI 8.12.0 behaviour:** Spring Boot 3.5.14 in the starter loads two
  things Frevo does not. (1) `spring.config.import=configtree:<dir>/`, one
  property per file under the directory. (2) `.xml` files in Java
  `Properties.loadFromXML` format at any location.
  `classpath:` locations are **not** part of this entry: Frevo resolves them
  as the image does, to the packaged files and then the fixed directory
  `/app/extra-classes/` (the last entry of the ENTRYPOINT's `loader.path`),
  for explicitly named and default locations alike (config.source.017, .030).
- **Specification requirement:** none; this is configuration loading, which
  the FHIR specification does not address. The reference is HAPI's behaviour
  alone.
- **Chosen behaviour:** Frevo. A `configtree:` or `.xml` location fails to
  start with a report naming the location and the supported kinds (`file:`,
  `classpath:`, `.properties`, `.yml`, `.yaml`); `optional:` makes it a no-op
  instead, as it does for a missing file.
- **Configuration flag:** none.
- **Debt:** `DEBT-0027`
- **Rationale:** Owner ruling of 2026-11-22: support is owed when, and only
  when, a deployment needs one of the three; the failure is loud precisely so
  that such a deployment finds out at startup rather than running with
  configuration silently missing. (1) and (2) are rare in starter deployments; the starter's
  own Helm chart uses `SPRING_CONFIG_IMPORT` with a plain file path, which
  Frevo supports. Failing loudly turns both into a startup error instead of a
  silent difference in effective configuration.
- **Normalizer impact:** none. The `config-roundtrip` cases for these two
  record HAPI's result and assert Frevo's documented failure instead of
  equality; no normalisation rule is added.
- **Reviewed:** 2026-11-22, owner: chosen as written (relayed by the
  coordinator); narrowed the same day after review finding 8, by the
  coordinator's direction that `classpath:` match HAPI. Narrowed on
  2026-12-16 toward HAPI (`none`), under the standing rule that HAPI prevails.
  2026-12-18, owner: item (3) retired; `on-cloud-platform` documents activate
  as in HAPI (`add-server-skeleton`).

### DEV-0032 — two non-kebab spellings of one property in one source fail to start

- **Area:** config
- **Scenario IDs:** config.relaxed.007, config.args.014
- **HAPI 8.12.0 behaviour:** when one configuration source spells the same
  property two ways, neither of them the canonical kebab-case form — for
  example one YAML mapping holding both `defaultPageSize: 4` and
  `default_page_size: 3` — HAPI starts and binds one of them, chosen by the
  iteration order of a `java.util.HashSet` of the source's names inside
  Spring Boot's `SpringIterableConfigurationPropertySource`. Measured on
  Spring Boot 3.5.14: it took `default_page_size` (3) over `defaultPageSize`
  (4), and `max_page_size` (5) over `maxPageSize` (6), whatever their order in
  the file. When one of the two spellings is the kebab-case form, that one
  wins deterministically (`config.relaxed.006`), and Frevo matches that.
  The same holds for a named read (`Environment.getProperty`), a gate's
  condition and the `spring.application.json` lookup: HAPI's relaxed lookup
  throws nothing for two spellings; `SpringIterableConfigurationPropertySource`
  returns the value of the spelling that `HashSet` iteration order puts first,
  and HAPI starts with it.
- **Specification requirement:** none; configuration binding is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo fails to start with a report naming both
  spellings and their origins (file and `line:column`).
  The failure is also raised wherever a named read, a gate's condition or the
  `spring.application.json` lookup meets two such spellings in one source. The
  report is written in the run-failed form (`ERROR … Application run failed`, a
  blank line, the report as the only exception lines, no class name, no `WARN`
  or `INFO` line), with the process id and application name only when met
  during context refresh.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** the configuration is ambiguous, and HAPI's answer is an
  accident of `String.hashCode` and hash-table capacity, not a rule anyone
  could rely on or document. Reproducing it would mean porting Java's
  `HashSet` iteration order into the binder. Refusing to start costs a
  deployment one edit, made once, with the report saying exactly which two
  lines collide.
- **Normalizer impact:** none. The `config-roundtrip` cases record HAPI's
  pick and assert Frevo's failure instead of equality.
- **Reviewed:** 2026-11-22, owner: chosen as written (relayed by the
  coordinator).
  Extended to named reads, gate conditions and the `spring.application.json`
  lookup (`config.args.014`) on 2026-12-18, owner: approved ("Sim").

### DEV-0033 — startup-failure output keeps only the config-related lines: no Java stack frames, no other log lines, no logback status lines

- **Area:** config
- **Scenario IDs:** config.dump.006, config.error.007, config.error.008,
  config.error.009, config.oracle.003
- **HAPI 8.12.0 behaviour:** when startup fails, HAPI's standard output holds,
  besides the failure itself, (1) Java stack frames after the exception
  chain of the `Application run failed` form, each led by a tab
  (`\tat <class>.<method>(<file>:<line>)`, `\t... N more` and `\t... N
  common frames omitted`; with no `hapi.fhir.fhir_version`, for example, 35
  frame lines from `ca.uhn.fhir.jpa.starter.annotations.On*Condition.matches`
  down to `ca.uhn.fhir.jpa.starter.Application.main`), and (2) log lines that
  are not about configuration: the startup-info lines `Starting Application
  using Java … with PID …` and `No active profile set, falling back to 1
  default profile: "default"` (or the active-profiles variant), embedded
  Tomcat's startup lines, the servlet context's initialisation lines,
  whatever HAPI components, beans and libraries (Hibernate, Hikari, Quartz)
  log before the failing bean is created, and their shutdown lines after the
  `WARN … cancelling refresh attempt` line, in an order set by HAPI's bean
  graph. (3) logback prints its own status lines (`HH:MM:SS,mmm |-<LEVEL> in
  …`, among them `|-WARN in …ConfigurationModelHandlerFull - Missing
  watchable .xml or .properties files.` and `Watching .xml files requires
  …`), because the packaged `logback.xml` sets `scan="true"` while it is read
  from inside a jar: on standard output on every run, failing or not (57
  lines in each of the oracle's 419 runs), and on standard error on every run
  except those that fail before the application context exists (2 lines in
  396 runs, none in the other 23).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo. It reproduces verbatim the failure-analysis
  block or the `Application run failed` exception chain (each exception class
  and message, SnakeYAML's position and caret lines, Jackson's space-led
  ` at [Source: …]` location line, each `Caused by:`), the `ERROR` line that
  introduces it, and the config-related `WARN` (`Exception encountered during
  context initialization - cancelling refresh attempt: <exception>`, with
  HAPI's `ConfigServletWebServerApplicationContext` logger name and HAPI's
  exception text, including the `BeanDefinitionStoreException` that names a
  class file under `jar:file:/app/main.war!/WEB-INF/classes!/`) and `INFO`
  (`.s.b.a.l.ConditionEvaluationReportLogger`, `Error starting
  ApplicationContext …`) lines, for exactly the failure kinds in which HAPI's
  `Application` prints them (config.error.008), all on standard output in the
  starter's logback console format. It writes no stack-frame line and none of
  the other log lines: no startup-info line, no Tomcat line, no
  servlet-context, component, library or shutdown line, and no logback status
  line on either stream, whether startup fails or succeeds.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** the frames describe the JVM call stack of HAPI's own code
  and the other lines describe a Java servlet container, a Spring bean graph
  and a logback configuration scanner that a Rust process does not have;
  reproducing them would be
  fabricated output that no operator can act on and that changes with every
  HAPI build. The lines an operator reads and alerts on — the failure itself
  and its config-related context — are kept identical.
- **Normalizer impact:** the `config-roundtrip` failure comparison
  (config.oracle.003) compares only the config-related lines of the record,
  which for every failing case is the image's own `Application`
  (config.oracle.001): the `ERROR` line and every line after it with
  stack-frame lines (`^\t+at `, `^\t+\.\.\. [0-9]+ more$`,
  `^\t+\.\.\. [0-9]+ common frames omitted$`; tab-led only, so Jackson's
  space-led location line is kept) removed, and the `WARN` and `INFO` lines
  above when HAPI has them, logger field included. In each compared log line
  the timestamp and process id are masked, and in every compared line the
  number of `Bindable@<hex>`. Every other line of
  HAPI's output is stripped before comparing, and Frevo's output must contain
  no line outside the compared set. Logback status lines, matching
  `^\d\d:\d\d:\d\d,\d\d\d \|-(INFO|WARN|ERROR) in `, are removed from
  both of HAPI's streams, for every case, before anything is compared, and
  counted in the record (`logback_status_lines`).
- **Reviewed:** owner approved 2026-11-22; scope extended same day; extended
  again the same day to logback's status lines (oracle finding O-1); text
  restated the same day against the record of HAPI's real `Application`
  (fourth review, findings 1 to 3), with no change of scope.

### DEV-0034 — URL configuration locations other than `file:` and `classpath:` are refused

- **Area:** config
- **Scenario IDs:** config.source.031
- **HAPI 8.12.0 behaviour:** a location such as `--spring.config.import=http://host/a.yaml` (also `https:`, `jar:`, `ftp:`, `nested:`) is a `UrlResource`: HAPI fetches it, and skips a missing one when the location is optional or a directory (read from Spring Boot 3.5.14's sources).
- **Specification requirement:** none; configuration loading is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo fails to start with `Config data resource 'URL [...]' is not supported: Frevo reads file: and classpath: resources only`.
- **Configuration flag:** none.
- **Debt:** `DEBT-0028`
- **Rationale:** Frevo has no HTTP client, and PostgreSQL is the only runtime dependency. Failing loudly avoids running with configuration missing.
- **Normalizer impact:** none. A case for this records HAPI's result and asserts Frevo's documented one instead of equality.
- **Reviewed:** 2026-12-16, owner: approved registering this difference with a debt trigger.

### DEV-0035 — logging settings do not change Frevo's console output

- **Area:** config
- **Scenario IDs:** config.dump.007, server.log.007
- **HAPI 8.12.0 behaviour:** `logging.pattern.*`, `logging.threshold.console`, `logging.charset.console` (also as `-D` properties) change the console lines; `logging.level.*` can silence the startup failure or fail on an invalid level; `logging.config` swaps the logback file or fails when it is missing; `debug: true` or `--debug` prints the condition-evaluation report in place of the `INFO` line. For example, `logging.level.root: off` with no `hapi.fhir.fhir_version` exits 1 with no failure report.
- **Specification requirement:** none; configuration loading is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo ignores these settings and always writes the default pattern and lines. Frevo's access lines (server.log.*) are written whatever these settings say. HAPI silences them with `logging.level.fhirtest.access: off` (or the level of a configured `hapi.fhir.logger.name`) and reformats them with `logging.pattern.console`. Extended 2026-12-18 by `add-server-skeleton`, owner approved.
- **Configuration flag:** none.
- **Debt:** `DEBT-0029`
- **Rationale:** they configure logback, which this change does not port.
- **Normalizer impact:** none. A case for this records HAPI's result and asserts Frevo's documented one instead of equality.
- **Reviewed:** 2026-12-16, owner: approved registering this difference with a debt trigger.

### DEV-0036 — names beneath a `String` property bind nothing

- **Area:** config
- **Scenario IDs:** config.unknown.009
- **HAPI 8.12.0 behaviour:** Spring Boot treats `java.lang.String` as a JavaBean for a name beneath one: `hapi.fhir.server_address.empty: true` binds against `String.isEmpty()`, and `hapi.fhir.server_address.bytes: 1` fails with `No setter found for property: bytes` (read from the sources, not recorded).
- **Specification requirement:** none; configuration loading is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo binds nothing beneath a `String` property and starts.
- **Configuration flag:** none.
- **Debt:** `DEBT-0030`
- **Rationale:** it is an accident of Java reflection that no deployment can use.
- **Normalizer impact:** none. A case for this records HAPI's result and asserts Frevo's documented one instead of equality.
- **Reviewed:** 2026-12-16, owner: approved registering this difference with a debt trigger.

### DEV-0037 — JVM start refusals from the option variables are not reproduced

- **Area:** config
- **Scenario IDs:** config.args.013
- **HAPI 8.12.0 behaviour:** `JDK_JAVA_OPTIONS=Main` fails with `Error: Cannot specify main class in environment variable JDK_JAVA_OPTIONS`; an unknown option (`JAVA_TOOL_OPTIONS=-Xbogus`) fails with `Unrecognized option`; `-Djava.home=/nonexist` stops the JVM with `java.lang.ExceptionInInitializerError`. `-Djava.class.path` does not break it: the ENTRYPOINT's class path wins, and Frevo matches that (config.source.040).
- **Specification requirement:** none; configuration loading is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo reads only the `-D` tokens and starts. An unmatched quote still fails as the JVM does.
- **Configuration flag:** none.
- **Debt:** `DEBT-0031`
- **Rationale:** Frevo is not a JVM, and reproducing its launcher's option table has no use.
- **Normalizer impact:** none. A case for this records HAPI's result and asserts Frevo's documented one instead of equality.
- **Reviewed:** 2026-12-16, owner: approved registering this difference with a debt trigger.

### DEV-0038 — residual differences from SnakeYAML's YAML 1.1 parser

- **Area:** config
- **Scenario IDs:** config.yaml.017
- **HAPI 8.12.0 behaviour:** SnakeYAML 2.4 scans YAML 1.1: `\u0085`, `\u2028` and `\u2029` break lines, so a plain scalar holding one reads differently; a long line's error snippet is cut at the reader's 1023-character window; its messages cover every scanner failure.
- **Specification requirement:** none; configuration loading is outside the
  FHIR specification.
- **Chosen behaviour:** Frevo. Frevo scans these characters by YAML 1.2's rules, shows the snippet cut only by the 75-character rule, and reports a failure with no mapping in the parser's own text in SnakeYAML's layout. Both fail or start alike in every recorded case. The tab, comment-after-quote and `\/` differences are not covered by this entry: they are fixed. Where SnakeYAML would fail with a message the
  parser adapter does not build (a tab after a tag or a block-scalar header, a bad
  character after an anchor, a malformed `\x`, `\u` or `\U` escape, a tab on a
  directive line, a character that cannot start any token), Frevo reports
  yaml-rust2's failure in SnakeYAML's layout, or accepts the file.
- **Configuration flag:** none.
- **Debt:** `DEBT-0032`
- **Rationale:** matching them means writing a YAML 1.1 scanner to replace the ADR 0007 parser, for inputs no configuration file is expected to hold.
- **Normalizer impact:** none. A case for this records HAPI's result and asserts Frevo's documented one instead of equality.
- **Reviewed:** 2026-12-16, owner: approved registering this difference with a debt trigger.

### DEV-0039 — responses are JSON until XML, Turtle and the HTML highlighter exist

- **Area:** server
- **Scenario IDs:** server.negotiate.015, server.negotiate.016,
  server.metadata.012
- **HAPI 8.12.0 behaviour:** HAPI writes XML for `_format=xml`,
  `Accept: application/fhir+xml` or `default_encoding: XML`; Turtle for
  `_format=ttl`; for `_format=ndjson` an XML body labelled
  `application/fhir+ndjson`; and for a browser `GET` (`Accept` led by
  `text/html`, no `X-Requested-With`, no `Origin`) or `_format=html/json`
  its response-highlighter HTML page. Its CapabilityStatement `format` lists
  the XML, JSON (and Turtle when supported) forms and the highlighter's
  `html/*` forms.
- **Specification requirement:** none violated by HAPI; the difference is
  Frevo's.
- **Chosen behaviour:** Frevo, interim. Until `add-xml-codec-r4` (XML),
  `add-tester-ui` (the highlighter) and an RDF node (none yet), Frevo writes
  JSON, labelled `application/fhir+json;charset=UTF-8`, with the same status
  and pretty mode, and lists only `application/fhir+json` and `json` in
  `format`.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** the CapabilityStatement must declare only what is served;
  an XML writer is a model-wide piece of work (every resource) that belongs
  with the codec, not the router.
- **Normalizer impact:** cases selecting XML, Turtle, NDJSON or HTML record
  HAPI's answer and assert Frevo's documented one; the `format` member is
  compared against this entry's list.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0040 — Frevo names itself where HAPI writes "HAPI FHIR"

- **Area:** server
- **Scenario IDs:** server.header.001, server.metadata.006,
  server.metadata.009, server.metadata.010
- **HAPI 8.12.0 behaviour:** `X-Powered-By: HAPI FHIR 8.12.0 REST Server
  (FHIR Server; FHIR 4.0.1/R4)`; CapabilityStatement `software.name` and the
  `text.div` content `HAPI FHIR Server`, `software.version` `8.12.0`,
  `implementation.description` `HAPI FHIR R4 Server`.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo writes `Frevo <version> REST Server (FHIR
  Server; FHIR 4.0.1/R4)`, `Frevo`, the `frevo` package version and `Frevo
  R4 Server` in the same positions and forms.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** constitution section 10: product names never contain
  "HAPI", and claiming to be HAPI FHIR would misinform operators and tools
  that read these fields. The descriptive `FHIR Server` and `FHIR 4.0.1/R4`
  attributes are kept because they describe the standard, not the product.
- **Normalizer impact:** a substitution rule (`powered_by_dev0040` and the
  probe's CapabilityStatement comparison) maps HAPI's strings to Frevo's
  before comparing.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0041 — a FHIR version other than R4 refuses to start

- **Area:** server
- **Scenario IDs:** server.start.017
- **HAPI 8.12.0 behaviour:** with `hapi.fhir.fhir_version` `DSTU2`,
  `DSTU3`, `R4B` or `R5` (or empty, which selects DSTU2, `DEBT-0023`) HAPI
  starts and serves that version.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: fails to start with `The FHIR
  version selected by hapi.fhir.fhir_version is <V>; this build of Frevo
  serves R4 only.` until `add-r4b-r5` and `add-dstu3-dstu2`.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** serving R4 under another version's configuration would
  return wrong answers; refusing is loud.
- **Normalizer impact:** the config-roundtrip cases record HAPI's start and
  assert Frevo's failure.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0042 — Frevo has no Java class path: custom classes and Spring sources fail, custom packages are not scanned, Java-only pointcuts have no counterpart

- **Area:** server
- **Scenario IDs:** server.start.012, server.start.013, server.start.014,
  server.start.024, server.ext.001
- **HAPI 8.12.0 behaviour:** `custom_interceptor_classes` and
  `custom_provider_classes` name classes HAPI loads and registers (a class
  absent from the class path fails to start, F-1);
  `custom-bean-packages` names packages Spring scans; custom Java code can
  hook every interceptor pointcut, among them `INTERCEPTOR_REGISTERED` and
  `SERVER_PROVIDER_METHOD_BOUND`. `spring.main.sources` entries are loaded
  as a class, a resource or a package; a name that is none of these fails
  to start with `IllegalArgumentException: Invalid source '<name>'`
  (`BeanDefinitionLoader.load`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo fails to start with HAPI's F-1 output (or its
  provider form) for every entry, including a class HAPI's image contains;
  fails with HAPI's `Invalid source` output for every `spring.main.sources`
  entry, including one HAPI can load; scans no package; and offers no
  run-time hook registration.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** Frevo cannot load Java classes; failing as HAPI does for a
  missing class is the closest observable behaviour and is loud.
- **Normalizer impact:** cases naming a class HAPI contains record HAPI's
  start and assert Frevo's failure.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0043 — `spring.main` settings with no Frevo counterpart bind and do nothing

- **Area:** server
- **Scenario IDs:** server.start.010
- **HAPI 8.12.0 behaviour:** `banner-mode: console` or `log` prints the
  Spring Boot banner; `lazy-initialization`, `log-startup-info`,
  `register-shutdown-hook`, `keep-alive` and
  `allow-bean-definition-overriding` change how Spring builds and runs the
  context. (`sources` is not here: Frevo fails on it as HAPI fails on an
  unloadable source, `DEV-0042`; `web-application-type` is honoured,
  server.start.008 and .025.)
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo binds and type-checks them as HAPI does
  (server.start.007) and ignores their values.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** they configure Spring's container, which Frevo does not
  have; the banner is HAPI's own artwork.
- **Normalizer impact:** cases record HAPI's result and assert Frevo's.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0044 — transport settings Frevo does not implement refuse to start

- **Area:** server
- **Scenario IDs:** server.start.011
- **HAPI 8.12.0 behaviour:** `server.ssl.*`, `server.http2.enabled`,
  `server.compression.enabled`, `server.forward-headers-strategy: framework`
  (Spring's `ForwardedHeaderFilter`) and
  `server.max-http-request-header-size` configure the embedded server.
  (`forward-headers-strategy` `native` and `none` are not in this entry:
  Frevo honours them with the forwarded-header valve, server.address.007.)
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: fails to start when one is set
  to a non-default value, until `add-server-transport-options`.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** silently serving plain HTTP when TLS was configured is a
  security hazard; a loud failure is not.
- **Normalizer impact:** cases record HAPI's start and assert Frevo's
  failure.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0045 — pieces later changes own answer as HAPI does without them

- **Area:** server
- **Scenario IDs:** server.listen.003, server.listen.014, server.route.008,
  server.route.016,
  server.error.006, server.metadata.019, server.pipeline.001
- **HAPI 8.12.0 behaviour:** HAPI's starter registers every resource
  provider, the system providers, a database paging provider, the
  highlighter, `OpenApiInterceptor` (packaged `openapi_enabled: true`) and
  narrative generation (when enabled), and serves the tester's paths.
  `GET /fhir/Patient` returns a search Bundle; `/metadata?_summary=true`
  is summarised; `GET /fhir?_getpages=<id>` is answered by the database
  paging provider from stored searches; with a context path, `/ctx/` (and
  `/ctx` with `redirect-context-root: false`) is the web tester's page.
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: until each owning change lands, a
  request is answered as HAPI answers it with that piece unwired, which is
  exactly what `server-probe` records (`GET /fhir/Patient` is `HAPI-0302`
  with `[]`; `GET /fhir?_getpages=abc` is `HAPI-0416: This server does not
  support paging`, because HAPI always registers the paging binding and the
  probe, like Frevo, has no paging provider; server.route.016).
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** a phased port; the differential cases of this change avoid
  wired pieces, and the probe grades the rest.
- **Normalizer impact:** live-HAPI cases that touch a piece not yet wired
  are recorded for visibility and not compared.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0046 — an `Accept` media range with `q=0` is still selected

- **Area:** server
- **Scenario IDs:** server.negotiate.006
- **HAPI 8.12.0 behaviour:** `Accept: application/fhir+json;q=0` selects
  JSON: HAPI keeps the best `q` starting from `-1`, so `0` beats nothing
  (`RestfulServerUtils.determineResponseEncodingNoDefault`); no `406` is
  ever returned for `Accept`.
- **Specification requirement:** RFC 9110 section 12.4.2: a `q` of `0`
  means "not acceptable".
- **Chosen behaviour:** HAPI.
- **Configuration flag:** none.
- **Debt:** none.
- **Rationale:** constitution section 1.
- **Normalizer impact:** none.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.

### DEV-0047 — `server.*` keys that change HAPI's answers bind and do nothing

- **Area:** server
- **Scenario IDs:** server.start.023, server.params.010
- **HAPI 8.12.0 behaviour:** `server.error.*` (`include-message`,
  `include-path`, `include-exception`, `include-stacktrace`,
  `include-binding-errors`, `whitelabel.enabled`, `path`) changes the error
  document of a path outside the FHIR base; `server.servlet.encoding.*`
  (`charset`, `enabled`, `force`, `force-request`, `force-response`) changes
  the response charset and bytes; `server.tomcat.uri-encoding` changes how
  the container decodes query parameters; `server.tomcat.max-http-form-post-size`
  and `max-parameter-count` cap the form-parameter maps;
  `server.tomcat.max-swallow-size` sets how much of an unread request body
  Tomcat discards after answering (server.params.010).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo, interim: binds and type-checks each key as
  HAPI does and answers as with its default (`server.server-header` and
  `server.tomcat.redirect-context-root` are not in this entry: Frevo
  honours them, server.listen.013, .014), until
  `add-server-transport-options`.
- **Configuration flag:** none.
- **Debt:** DEBT-0044
- **Rationale:** none of these is a security setting; failing to start on a
  cosmetic error-page setting would block deployments that set it.
- **Normalizer impact:** cases record HAPI's answer and assert Frevo's.
- **Reviewed:** 2026-12-18, owner: approved with the `add-server-skeleton` proposal.
  Amended 2026-12-20 (max-swallow-size, server.params.010, DEBT-0044), owner: approved.

### DEV-0048 — log lines other than the access line are not written

- **Area:** server
- **Scenario IDs:** server.log.009, server.log.010, server.params.005,
  server.cors.001, server.listen.009
- **HAPI 8.12.0 behaviour:** at run time HAPI writes, besides the access
  lines, `ExceptionHandlingInterceptor`'s `WARN`/`ERROR`
  `Failure during REST processing…` lines (with stack traces from `500`),
  `ResourceBinding`'s `WARN No methods exist for resource: null`, Tomcat's
  `org.apache.tomcat.util.http.Parameters` `INFO` lines (parameter limit,
  decoding failures; first occurrence only), the interceptor service's
  `ERROR` for a failing hook with its stack trace, the starter's
  `CORS is enabled on this server` / `CORS allows the following origins: *`
  start-up lines, and on `SIGTERM` Spring Boot's `GracefulShutdown` lines
  (`Commencing graceful shutdown. Waiting for active requests to
  complete`, `Graceful shutdown complete`) followed by the Quartz,
  scheduler, JPA `EntityManagerFactory` and Hikari shutdown lines (records
  `server.params.005-a`, `-c`, `-g`, `server.log.009-a`, and
  `server.listen.009-a`'s `application.stdout` for the start-up and
  shutdown lines).
  Exactly: `ExceptionHandlingInterceptor.createOperationOutcome` logs only
  when the exception carries no OperationOutcome (`:181`). For a HAPI error
  below `500` it writes `WARN Failure during REST processing: <toString>`
  (record `005-a`, HAPI-0302). From `500` it writes `WARN` with the stack
  trace. For a thrown `InternalErrorException` it writes
  `ERROR Failure during REST processing` with the trace (`:186`). For an
  exception that is not a HAPI error it writes
  `ERROR Failure during REST processing: <toString>` with the trace
  (`:207`). server.route.011's error carries its own OperationOutcome and
  writes none (record `005-c`). Tomcat also writes
  `INFO o.apache.coyote.http11.Http11Processor : Error parsing HTTP request header`,
  its "Note:" line, the `IllegalArgumentException: Invalid character found
  in the request target …` and a stack trace for a refused request target
  (record `server.params.009-a`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo writes the access lines and the start-up
  failure lines only (as `DEV-0033` does for start-up).
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** the other lines belong to `add-observability` (the
  out-of-scope row "start-up and runtime log lines other than the access
  log" of the `add-server-skeleton` proposal); they are observable now, and
  constitution section 1 makes an undocumented difference a bug.
- **Normalizer impact:** none (server.oracle.004 compares the access logger
  only).
- **Reviewed:** 2026-12-19, owner: approved (`add-server-skeleton` spec
  correction).

### DEV-0049 — response header names are written in lower case

- **Area:** server
- **Scenario IDs:** server.header.002, server.oracle.001
- **HAPI 8.12.0 behaviour:** Tomcat writes header names as set
  (`X-Powered-By`, `Content-Type`, `Content-Location`, …); an echoed request
  id is `x-request-id` (the request key as the container lowercases it), a
  generated one `X-Request-ID` (records `server.header.002-*`).
- **Specification requirement:** header names are case-insensitive (RFC 9110
  section 5.1).
- **Chosen behaviour:** Frevo writes every header name in lower case
  (`hyper`'s HTTP/1 encoder). `hyper`'s `title_case_headers` would write
  `X-Request-Id`, which is neither of HAPI's spellings; preserving per-header
  case needs `hyper` internals that are not public in 1.x (UNVERIFIED).
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** no client is entitled to the case of a header name (RFC
  9110 section 5.1), and HAPI's spellings cannot be reproduced through
  `hyper`'s public interface.
- **Normalizer impact:** the `header_name_case` rule is this entry's
  mechanism: it lower-cases header names on both sides
  (`harness/normalize.py`, and `WIRE_RULES` in
  `crates/frevo-server/tests/common/wire.rs`). Every rule set of
  `harness/corpus/server-skeleton.yaml`, `harness/corpus/server-probe.yaml`
  and `harness/config-roundtrip/make_cases.py` applies it, as do the inline
  `normalize:` lists that use no rule set; server.oracle.001 cites this
  entry as the rule's reason.
- **Reviewed:** 2026-12-19, owner: approved (`add-server-skeleton` spec
  correction).

### DEV-0050 — a request target with bytes the HTTP layer refuses gets an empty 400, not Tomcat's page

- **Area:** server
- **Scenario IDs:** server.listen.006, server.listen.007, server.params.009
- **HAPI 8.12.0 behaviour:** Tomcat refuses a request whose path holds
  `<`, `>` or `` ` `` or whose query holds `"`, `<` or `>` (unless
  `server.tomcat.relaxed-path-chars` / `relaxed-query-chars` allow it) with
  status `400` and its HTML error page: `Content-Type:
  text/html;charset=utf-8`, `Content-Language: en`, `Content-Length`,
  `Connection: close`, and `Server` when `server.server-header` is set; the
  request reaches no FHIR processing and writes no access line (records
  `server.params.009-a`, `-b`).
- **Specification requirement:** none.
- **Chosen behaviour:** Frevo answers those requests with `hyper`'s own
  `400`: the same status, no FHIR processing and no access line, but an
  empty body, no `Content-Type` and no `Server` header. `hyper` 1.x turns
  the request target into an `http::Uri` while parsing the head and
  answers before Frevo sees the request; there is no hook to accept the
  bytes or replace the answer. It does so even when
  `relaxed-path-chars` or `relaxed-query-chars` lists the character, where
  HAPI processes the request (server.listen.006, .007). The other
  characters Tomcat refuses are refused by Frevo's listener with Tomcat's
  recorded page.
- **Configuration flag:** none.
- **Debt:** none
- **Rationale:** matching the page needs either a second HTTP/1 framing
  parser in front of `hyper` on every connection (a request-smuggling
  surface and a per-request cost) or a fork of the `http` crate, to change
  the body of a rejection whose status and effect already match.
- **Normalizer impact:** the cases are recorded against this entry and
  graded per case, as `DEV-0039` is (`format_by_dev0039`,
  `crates/frevo-server/tests/startup.rs`): status from HAPI's record, no
  FHIR processing, no access line, an empty body and no `Content-Type` or
  `Server` header. Every other case is compared unchanged.
- **Reviewed:** 2026-12-19, owner: approved (option (e) of the
  `add-server-skeleton` spec correction).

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
- **Reviewed:** 2026-12-19, owner: approved (proposed by
  `fix-fhirpath-quantity-unit-comparison`).
