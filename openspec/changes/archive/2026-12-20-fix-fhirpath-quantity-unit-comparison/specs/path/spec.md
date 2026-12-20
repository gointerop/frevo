## MODIFIED Requirements

### Requirement: Quantities and UCUM

The engine SHALL compare, add, subtract, multiply and divide quantities by converting to UCUM canonical form from the pinned `ucum-essence.xml`, and SHALL implement `comparable`, answering as HAPI's engine does under the suite's worker; under the server-facing worker it SHALL instead raise `HAPI-0274: ` wherever HAPI's engine asks that worker for its UCUM service (`path.quantity.019`, `path.quantity.028` to `.043`).

#### Scenario: [path.quantity.001] quantities in commensurable UCUM units compare equal after conversion

- **WHEN** `4.0000 'g' = 4000.0 'mg'` is evaluated
- **THEN** the result is `true` (`testQuantity/testQuantity1`)

#### Scenario: [path.quantity.002] equivalence of quantities rounds to the lower precision

- **WHEN** `4 'g' ~ 4000 'mg'` and `4 'g' ~ 4040 'mg'` are evaluated
- **THEN** both yield `true` (`testQuantity/testQuantity2`,
  `testQuantity/testQuantity4`)

#### Scenario: [path.quantity.003] equality of quantities does not round

- **WHEN** `4 'g' != 4040 'mg'` is evaluated
- **THEN** the result is `true` (`testQuantity/testQuantity3`)

#### Scenario: [path.quantity.004] calendar durations and UCUM units are commensurable where the engine says so

- **WHEN** `7 days = 1 week` and `7 days = 1 'wk'` are evaluated
- **THEN** both yield `true` (`testQuantity/testQuantity5`,
  `testQuantity/testQuantity6`)

#### Scenario: [path.quantity.005] quantities in commensurable units compare by magnitude

- **WHEN** `6 days < 1 week` and `8 days > 1 week` are evaluated
- **THEN** both yield `true` (`testQuantity/testQuantity7`,
  `testQuantity/testQuantity8`)

#### Scenario: [path.quantity.006] multiplying quantities multiplies their units

- **WHEN** `2.0 'cm' * 2.0 'm' = 0.040 'm2'` is evaluated
- **THEN** the result is `true` (`testQuantity/testQuantity9`)

#### Scenario: [path.quantity.007] dividing quantities divides their units

- **WHEN** `4.0 'g' / 2.0 'm' = 2 'g/m'` is evaluated
- **THEN** the result is `true` (`testQuantity/testQuantity10`)

#### Scenario: [path.quantity.008] dividing a unit by itself yields the dimensionless unit

- **WHEN** `1.0 'm' / 1.0 'm' = 1 '1'` is evaluated
- **THEN** the result is `true` (`testQuantity/testQuantity11`)

#### Scenario: [path.quantity.009] two unitless quantities: equality is empty and equivalence fails

- **WHEN** `Parameters.parameter[0].value = Parameters.parameter[1].value` and
  the same with the equivalence operator are evaluated over
  `parameters-example-quantities.xml` (two quantities of value `1`, with no
  `unit`, `code` or `system`)
- **THEN** equality yields an **empty** collection and equivalence **fails**:
  `qtyEqual` and `qtyEquivalent` (`FHIRPathEngine.java:2258-2290`,
  `:2331-2363`) first try UCUM canonical forms, which need a UCUM `system`
  (`qtyToCanonicalPair`, `:2292-2303`), so none of these quantities takes that
  path. With no `code` on either side they reach the unit guard
  `else if (!left.hasUnit() || right.hasUnit())` (`:2282`, `:2355`): it returns
  `null` when the **left** has no unit, or when the units differ, and otherwise
  falls through to compare the values, so a left quantity **with** a unit and a
  right one **without** compares by value alone. `opEquals` turns a `null` into
  an empty result (`:2114-2127`); `doEquivalent` unboxes it into a `boolean`
  (`:2204-2206`), which raises a `NullPointerException`. The left has no unit, so both return `null`
- **AND** Frevo's required status per case follows HAPI's own recorded run (`oracles/fhirpath/hapi-8.12.0-results.json`): `passed` for every case HAPI passes, and `failed` (parity under `path.oracle.012`) for the cases named here, which HAPI fails. A Frevo pass on one of them would be listed as `ahead-of-hapi`, not accepted as a pass of this scenario; both are failed: `testQuantityUnitComparison/testQuantityNoUnitEqual`
  (the suite expects `true`; HAPI finds no item, `hapi-8.12.0-results.json:632`)
  and `testQuantityNoUnitEquivalent` (the suite expects `true`; HAPI raises,
  `:633`)
- **AND** where HAPI raises a `NullPointerException`, Frevo returns an execution error, never a panic (`path.errors.003`), with no offset (`path.errors.002`) and with the message HAPI's run records, the JVM's text, exactly: `Cannot invoke "java.lang.Boolean.booleanValue()" because the return value of "org.hl7.fhir.r4.fhirpath.FHIRPathEngine.qtyEquivalent(org.hl7.fhir.r4.model.Quantity, org.hl7.fhir.r4.model.Quantity)" is null`
- **AND** the specification makes both `true`; recorded as `DEV-0017`, and the
  empty equality as a wrong-answer hazard, `DEBT-0019`

#### Scenario: [path.quantity.010] two quantities with the same unit text and no code compare equal

- **WHEN** `Parameters.parameter[2].value = Parameters.parameter[3].value` and
  the equivalence form are evaluated over `parameters-example-quantities.xml`
- **THEN** both yield `true`
  (`testQuantityUnitComparison/testQuantityUnitTextEqual`,
  `testQuantityUnitTextEquivalent`)

#### Scenario: [path.quantity.011] equality of a quantity with a unit and one without depends on which side has the unit

- **WHEN** `Parameters.parameter[2].value = Parameters.parameter[0].value` (left
  `1 'tablets'` as unit text only, right `1` with no unit) and the reverse are
  evaluated over `parameters-example-quantities.xml`
- **THEN** the first yields the single boolean **`true`** and the reverse an
  **empty** collection: `qtyEqual` and `qtyEquivalent` (`FHIRPathEngine.java:2258-2290`,
  `:2331-2363`) first try UCUM canonical forms, which need a UCUM `system`
  (`qtyToCanonicalPair`, `:2292-2303`), so none of these quantities takes that
  path. With no `code` on either side they reach the unit guard
  `else if (!left.hasUnit() || right.hasUnit())` (`:2282`, `:2355`): it returns
  `null` when the **left** has no unit, or when the units differ, and otherwise
  falls through to compare the values, so a left quantity **with** a unit and a
  right one **without** compares by value alone. `opEquals` turns a `null` into
  an empty result (`:2114-2127`); `doEquivalent` unboxes it into a `boolean`
  (`:2204-2206`), which raises a `NullPointerException`. With the unit on the left the guard
  is skipped and `1 = 1` is compared; with it on the right the guard returns
  `null`
- **AND** Frevo's required status per case follows HAPI's own recorded run (`oracles/fhirpath/hapi-8.12.0-results.json`): `passed` for every case HAPI passes, and `failed` (parity under `path.oracle.012`) for the cases named here, which HAPI fails. A Frevo pass on one of them would be listed as `ahead-of-hapi`, not accepted as a pass of this scenario: `testQuantityUnitComparison/testQuantityUnitVsNoUnitEqual`
  is failed (the suite expects no output; HAPI finds one item,
  `hapi-8.12.0-results.json:636`) and `testQuantityNoUnitVsUnitEqual` is
  passed (`:637`)
- **AND** the specification makes both empty; recorded as `DEV-0017`, and the
  `true` as a wrong-answer hazard, `DEBT-0019`

#### Scenario: [path.quantity.012] equivalence of a quantity with a unit and one without is `true` one way and fails the other

- **WHEN** the same two expressions with the equivalence operator are evaluated
- **THEN** `Parameters.parameter[2].value ~ Parameters.parameter[0].value`
  yields the single boolean **`true`**, and
  `Parameters.parameter[0].value ~ Parameters.parameter[2].value` **fails**,
  by the same guard as `path.quantity.011`, with `doEquivalent` unboxing the
  `null`
- **AND** Frevo's required status per case follows HAPI's own recorded run (`oracles/fhirpath/hapi-8.12.0-results.json`): `passed` for every case HAPI passes, and `failed` (parity under `path.oracle.012`) for the cases named here, which HAPI fails. A Frevo pass on one of them would be listed as `ahead-of-hapi`, not accepted as a pass of this scenario; both are failed:
  `testQuantityUnitComparison/testQuantityUnitVsNoUnitEquivalent` (the suite
  expects `false`; HAPI answers `true`, `hapi-8.12.0-results.json:638`) and
  `testQuantityNoUnitVsUnitEquivalent` (the suite expects `false`; HAPI raises,
  `:639`)
- **AND** where HAPI raises a `NullPointerException`, Frevo returns an execution error, never a panic (`path.errors.003`), with no offset (`path.errors.002`) and with the message HAPI's run records, the JVM's text, exactly: `Cannot invoke "java.lang.Boolean.booleanValue()" because the return value of "org.hl7.fhir.r4.fhirpath.FHIRPathEngine.qtyEquivalent(org.hl7.fhir.r4.model.Quantity, org.hl7.fhir.r4.model.Quantity)" is null`
- **AND** the specification makes both `false`; recorded as `DEV-0017`, and the
  `true` as a wrong-answer hazard, `DEBT-0019`

#### Scenario: [path.quantity.013] unit text without a code is handled per the suite's dedicated input

- **WHEN** the three cases using `parameters-quantity-unit-text.xml` (left
  `1` with unit text `mg/dL` only; right `2 'mg/dL'` with a UCUM `system` and
  `code`) are evaluated
- **THEN** `testLessOrEqual/testLessOrEqual30` (`<=`) and
  `testGreaterThan/testGreaterThan30` (`>`) yield `true`: those operators
  compare the `unit` children, which are equal, and then the values
  (`hapi-8.12.0-results.json:669`, `:728`, both passed)
- **AND** `testLessThan/testLessThan33` (`<`) **fails**: `<` compares the `code`
  children (`FHIRPathEngine.java:2438-2440`), which differ, so it compares the
  canonical decimals, and `qtyToCanonicalDecimal` returns `null` for the
  quantity with no UCUM system (`:2301-2303`); the recursive `opLessThan` calls
  `isPrimitive()` on it (`:2413`). This is the case `path.compare.001` lists
- **AND** Frevo's required status per case follows HAPI's own recorded run (`oracles/fhirpath/hapi-8.12.0-results.json`): `passed` for every case HAPI passes, and `failed` (parity under `path.oracle.012`) for the cases named here, which HAPI fails. A Frevo pass on one of them would be listed as `ahead-of-hapi`, not accepted as a pass of this scenario: `testLessThan33` is failed (the suite expects `true`;
  HAPI raises, `hapi-8.12.0-results.json:631`), the other two passed
- **AND** where HAPI raises a `NullPointerException`, Frevo returns an execution error, never a panic (`path.errors.003`), with no offset (`path.errors.002`) and with the message HAPI's run records, the JVM's text, exactly: `Cannot invoke "org.hl7.fhir.r4.model.Base.isPrimitive()" because the return value of "java.util.List.get(int)" is null`
- **AND** the specification makes it `true`; recorded as `DEV-0017`

#### Scenario: [path.quantity.014] `comparable()` reports whether two quantities are commensurable

- **WHEN** `1 'cm'.comparable(1 '[in_i]')`, `1 'cm'.comparable(1 '[s]')` and
  `1 'cm'.comparable(1 's')` are evaluated
- **THEN** the results are `true`, `false`, `false` (`Comparable/Comparable1`,
  `Comparable2`, `Comparable3`)

#### Scenario: [path.quantity.015] comparing incommensurable units returns a boolean, not an error

- **WHEN** `1 'cm' < 1 's'` is evaluated under the suite worker, which has
  the UCUM data loaded (`path.quantity.028`)
- **THEN** the result is a boolean, because the engine converts each operand to
  its canonical magnitude and compares the two decimals with no dimension check
  — `0.01 < 1` is `true`
- **AND** under the same worker `1 'cm' < 1 'm'` is `true`, `1 'kg' < 1 'cm'`
  is `false`, `1 'cm' = 1 's'` is `false`, `1 'cm' > 1 's'` is `false`, and
  `1 'cm' <= 1 's'` and `1 'cm' >= 1 's'` are `true`, and `1 'cm' < 1 'cm'`
  is `false` without asking the worker. Observed against HAPI
  8.12.0 with `ucum` 1.0.9 (the confirmation line of `DEV-0005`,
  2026-11-21) and, for `<` and `=`, in `hapi-observed.json`
  (`path.quantity.015#01`, `path.quantity.022#01`, both `suite`)
- **WHEN** the same eight expressions are evaluated under the server-facing
  worker
- **THEN** `1 'cm' < 1 's'`, `1 'cm' < 1 'm'`, `1 'kg' < 1 'cm'` and
  `1 'cm' = 1 's'` fail with `HAPI-0274: ` (`path.quantity.029`), while
  `1 'cm' < 1 'cm'` is `false` and `1 'cm' > 1 's'`, `1 'cm' <= 1 's'` and
  `1 'cm' >= 1 's'` are `false`, `true` and `true`, the suite worker's
  answers: `<` compares the `code` lists, which differ, and so asks the worker
  (`path.quantity.033`); `>`, `>=` and `<=` compare the `unit` lists, which
  two quoted-code literals do not have, and so compare the values without
  asking it (`path.quantity.034`, `.035`). Observed in the same confirmation
  (`HapiWorkerContext`, 2026-11-21) and in `hapi-observed.json`
  (`path.quantity.015#01`, `path.quantity.022#01`, `server`)
- **AND** the engine also has a branch for a worker whose `getUcumService()`
  returns `null`: there two quantities whose `code` (for `<`) or `unit` (for
  `<=`, `>`, `>=`) lists differ compare `false` outright
  (`FHIRPathEngine.java:2443-2445`, `:2490-2492`, `:2540-2542`, `:2588-2590`).
  Neither HAPI worker reaches it: the suite's worker has a UCUM service, and
  HAPI's server-facing worker throws instead of answering `null`
  (`path.quantity.019`). Frevo's two workers are those two
  (`path.quantity.028`), so the branch is not reachable in Frevo and is not
  graded
- **AND** the suite worker's boolean differs from the FHIRPath specification,
  which requires incommensurable quantities to be an error or empty; the
  divergence is recorded as `DEV-0005` and resolved as HAPI's behaviour, and
  the hazard as `DEBT-0001`. The server-facing failure is `DEV-0029`'s
- **AND** no live case grades it — the only `cm`/`s` pairs in the suite are
  `Comparable/Comparable2`, `Comparable3` and `testMinus/testMinus6` — so it
  is differential-only: probe `path.quantity.015#01` under both workers, and
  the other seven expressions, owed as probes `path.quantity.015#02` to `#08`
  under both workers (tasks.md task 1)

#### Scenario: [path.quantity.016] UCUM data comes from the pinned `ucum-essence.xml`

- **WHEN** the engine canonicalises any unit
- **THEN** it does so from the `ucum-essence.xml` the suite's worker loads:
  `TestingUtilities.context()` constructs
  `new UcumEssenceService(TestingUtilities.resourceNameToFile("ucum", "ucum-essence.xml"))`
  (`org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/test/utils/TestingUtilities.java:89`,
  `:481-492`), the class-path resource
  `org.hl7.fhir.r4/src/test/resources/ucum/ucum-essence.xml` at `73c432b5`,
  whose root carries `version="2.0.1"`, `revision="$Revision: 439 $"` and
  `revision-date="$Date: 2015-11-13 15:13:19 -0500 (Fri, 13 Nov 2015) $"`. The
  fetched copy `oracles/fhir-test-cases/fetched/ucum/ucum-essence.xml` is
  byte-identical. The `ucum-essence.xml` bundled in `Ucum-java`
  (`src/main/resources/ucum-essence.xml`, `version="2.2"`) sits at the
  class-path root, not under `ucum/`, and is **not** the file the suite loads
- **AND** the version reported with the suite result is the root element's
  `version` attribute, `2.0.1` (`XmlDefinitionsParser.java:89`,
  `UcumEssenceService.ucumIdentification`, `UcumEssenceService.java:106-109`)
- **AND** the file is read as `XmlDefinitionsParser.parse` reads it
  (`XmlDefinitionsParser.java:64-106`): document type declarations are refused
  (`XmlUtils.java:19-27`); the root element's name must be `root` (`:77-78`);
  `revision-date` must parse, as `yyyy-MM-dd HH:mm:ss Z` from characters 7-31
  when it is longer than 25 characters and as `yyyy-MM-dd` otherwise
  (`:79-88`; the `yyyy-MM-dd` branch exists only in 1.0.10, and 1.0.9, which
  live HAPI runs, does not have it — the pinned file uses the long form, so
  both load it the same, and the server-facing worker never loads a file,
  `path.quantity.019`); every child element of the root must be `prefix`, `base-unit` or
  `unit` (`:91-101`); a `base-unit` must have a non-empty `dim`, because
  `x.getAttribute("dim").charAt(0)` is read unconditionally (`:141`; an
  absent attribute is `""`, and `"".charAt(0)` raises
  `StringIndexOutOfBoundsException: Index 0 out of bounds for length 0`,
  which `parse` wraps as a `UcumException`, `:103-105`); a prefix's `value/@value` is a decimal read with
  precision 24 (`:150-159`), and a unit's `value/@value` a decimal read with
  precision 24 when it contains a `.` and with its own precision otherwise
  (`:123-137`); a unit is metric or special only when the attribute is exactly
  `yes` (`:109-121`); and units are looked up by `Code`, base units before
  defined units, in file order (`UcumModel.java:127-137`). The pinned file
  yields 24 prefixes, 7 base units (`m`, `s`, `g`, `rad`, `K`, `C`, `cd`) and
  303 defined units
- **AND** the `revision-date` reader is a lenient `java.text.SimpleDateFormat`
  in the JVM's default locale and time zone (`XmlDefinitionsParser.java:79-88`).
  Only whether the file loads is observable: the parsed date is kept in the
  model (`UcumModel.java:66-71`) but no FHIRPath operation reads it. From the
  source and the JDK's documented parsing, determinable and graded:
  - a value of **26 to 31** characters fails, because `dt.substring(7, 32)`
    raises `StringIndexOutOfBoundsException` (`Range [7, 32) out of bounds
    for length <n>`), wrapped as a `UcumException`; a value of 32 or more
    characters is parsed from its characters 7 to 31 only, so text after
    them is ignored (the pinned value is 53 characters);
  - the long form accepts an RFC 822 offset (`-0500`, `+0000`) and the zone
    ids `GMT` and `UTC` after the time; a zone written `GMT-05:00` does not fit
    the 25-character window and fails, and `Z` fails;
  - the short form (`yyyy-MM-dd`, 1.0.10 only) accepts one- or two-digit
    month and day fields (`2024-6-7`), leading whitespace (` 2024-06-17`),
    trailing text (`2024-06-17x`, because `DateFormat.parse(String)` stops at
    the end of the pattern) and out-of-range fields, which lenient parsing
    rolls over (`2024-13-45` loads); it refuses other separators
    (`2024/06/17`), a leading `+`, and the empty string
  - not determinable from the source, and not graded: whether a zone
    abbreviation such as `EST` or `PST` is accepted depends on the JDK's
    locale zone-name data (the JDK 25 run in the scratchpad accepted both);
    Frevo may refuse them, and the pinned file uses the RFC 822 form
- **AND** an absent or unreadable file, a file that is not well-formed XML or
  carries a DOCTYPE, a root element other than `root`, a missing or
  unparseable `revision-date` (including one of 26 to 31 characters), an
  unknown child element, a `base-unit` without a `dim`, or a malformed prefix
  or unit value fails the run rather than silently treating units as incomparable:
  each raises a `UcumException` from the constructor
  (`UcumEssenceService.java:91-99`, `XmlDefinitionsParser.java:64-70`,
  `:103-105`) — in the suite worker an absent class-path resource fails
  earlier, with a `NullPointerException` on `getResource(...).getPath()`
  (`TestingUtilities.java:484`) — and `TestingUtilities.context()` turns it into an `Error`
  (`TestingUtilities.java:91-93`), so no case of the suite is evaluated. Frevo's failure names the
  file and the cause; its message text is not graded, because no HAPI surface
  shows it (the server-facing worker never loads UCUM, `path.quantity.019`)
- **AND** this scenario is graded in-process by loading the pinned file, the
  fetched copy and one malformed file per failure condition above
- **AND** under the server-facing worker (`path.quantity.028`) the file is
  never read, so none of the failures above can occur there and a missing
  file does not fail evaluation (`path.quantity.042`)

#### Scenario: [path.quantity.018] a quantity whose system is not UCUM is not canonicalised

- **WHEN** two quantities whose unit codes differ are compared and at least one
  carries a `system` other than `http://unitsofmeasure.org`
- **THEN** canonicalisation yields nothing for that operand, because the engine
  returns no canonical pair or decimal unless the system is exactly
  `http://unitsofmeasure.org` (`qtyToCanonicalPair`, `qtyToCanonicalDecimal`,
  `qtyToPair`, `FHIRPathEngine.java:2288-2328`). A calendar-keyword literal for
  `year` or `month` (`1 year`, `2 months`) has **no** system
  (`:1104-1132`), so it is such an operand; the other keywords carry the UCUM
  system and codes `wk`, `d`, `h`, `min`, `s`, `ms`
- **AND** under `=` and `~` the operand falls back to the `code` and `unit`
  rules of `qtyEqual` and `qtyEquivalent` (`:2276-2285`, `:2349-2358`), as in
  `path.quantity.017`: two quantities of the same non-UCUM system with equal
  codes compare their values, and differing codes are empty under `=` and fail
  under `~`
- **AND** under `<` with differing `code` lists, and under `>`, `>=` and `<=`
  with differing `unit` lists, the `null` canonical decimal is dereferenced and
  evaluation fails with `path.quantity.013`'s message: `1 year < 2 'a'` and
  `1 year > 1 'a'` fail, while `1 year < 2 years` is `true` (equal, empty code
  lists). `<=` with no `unit` on the left and one on the right fails earlier,
  on `lunit.equals`, as `path.quantity.019` states
- **AND** under `*` and `/` the `null` pair is passed to the UCUM service,
  which dereferences it; the `NullPointerException` is not a `UcumException`,
  so neither arm catches it (`:2797-2802`, `:3017-3022`) and evaluation fails
  even under `/`, which otherwise answers empty. The messages are the JVM's,
  naming the `UcumEssenceService` parameter (`UcumEssenceService.java:314-325`;
  the published jar keeps parameter names, as `maven-compiler-plugin` 3.5.1
  compiles with debug information by default, `pom.xml:121-129`):
  `1 year * 1 'm'` fails with
  `Cannot invoke "org.fhir.ucum.Pair.getValue()" because "o1" is null`,
  `1 'm' * 1 year` with `... because "o2" is null`, `1 year / 1 'm'` with
  `... because "dividend" is null` and `1 'm' / 1 year` with
  `... because "divisor" is null`; Frevo returns an execution error with
  that message and no offset (`path.errors.002`, `path.errors.003`)
- **AND** under `comparable()` two different systems, or a missing system, are
  `false`, and two quantities of the same non-UCUM system are `true` only when
  their codes are equal (`funcComparable`, `:4609-4641`)
- **AND** this is not the no-UCUM-data case in `path.quantity.015`
- **AND** the `NullPointerException` failures differ from the specification;
  recorded as `DEV-0030`
- **AND** no live case grades it, so it is differential-only

#### Scenario: [path.quantity.019] under HAPI's server-facing worker every UCUM-consulting quantity operation raises `HAPI-0274: `

- **WHEN** a quantity operation that consults the worker's UCUM service is
  evaluated by HAPI's server-facing engine: `FhirPathR4`, the `newFhirPath()`
  of every R4 context (`hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/FhirR4.java:54-57`),
  built on `HapiWorkerContext` (`FhirPathR4.java:34-36`), which is also the
  worker of `SearchParamExtractorR4`
  (`hapi-fhir-jpaserver-searchparam/.../SearchParamExtractorR4.java:99-101`),
  or by Frevo's engine under its server-facing worker, the default
  (`path.quantity.028`)
- **THEN** evaluation fails with `java.lang.UnsupportedOperationException`
  whose message is exactly `HAPI-0274: `, because
  `HapiWorkerContext.getUcumService()` throws it
  (`hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java:372-374`)
  and the engine calls it:
  - in `qtyEqual` and `qtyEquivalent` for every pair of quantities that both
    have a value (`FHIRPathEngine.java:2265`, `:2338`), so every `=`, `!=`,
    `~` and `!~` between two valued quantities raises: `path.quantity.001` to
    `.004`, `.009` to `.012`, `.017`, `1 'mg' = 1 'mg'`, and the
    `testQuantity1` to `6` and `9` to `11` cases;
  - in `<` when the two `code` lists differ, in `>` and `>=` when the two
    `unit` lists differ, and in `<=` when the two `unit` values differ and the
    left one is present (`:2443`, `:2490`, `:2540`, `:2588`): `6 days < 1 week`
    and `8 days > 1 week` (`path.quantity.005`), `1 'cm' < 1 's'`
    (`path.quantity.015`) and `testLessThan33` (`path.quantity.013`) raise;
  - in `*` and `/` of two quantities (`:2793`, `:3013`: `path.quantity.006`,
    `.007`, `.008`);
  - in `comparable()` only when both quantities have the system
    `http://unitsofmeasure.org` and both have a `code` and the codes differ
    (`funcComparable`, `:4609-4641`, the call at `:4631`): so the three suite
    cases `Comparable/Comparable1` to `3` (`path.quantity.014`) raise, while
    `1 'cm'.comparable(2 'cm')` is `true` (equal codes, `:4628-4630`) and a
    quantity with no system or no code, or two different systems, is `false`
    (`:4622-4627`) under both workers
  - and therefore in every operation of `path.quantity.017`, `.018` and
    `.020` to `.024` that reaches one of the calls above, including the
    fallbacks for an unknown, special or non-UCUM unit, which are taken only
    after the worker has been asked (`:2265`, `:2338`, `:2443`, `:2793`,
    `:3013`)
- **AND** an ordered comparison whose `code` (for `<`) or `unit` (for the other
  three) lists are equal never consults the worker and answers by value:
  `testLessOrEqual30` and `testGreaterThan30` (`path.quantity.013`) are `true`
  under the server-facing worker as under the suite's
- **AND** `<=` with **no** `unit` on the left and one on the right fails
  **before** the worker is consulted, under both workers: it evaluates
  `lunit.equals(runit)` with a null `lunit` (`:2533-2538`), a
  `NullPointerException`, as `path.compare.002` and `path.compare.014` state
  for `1 'kg' <= 1 year`. So
  `Parameters.parameter[0].value <= Parameters.parameter[2].value` over
  `parameters-example-quantities.xml` (`1` with no unit, `1 'tablets'`) raises
  the `NullPointerException` there too, not `HAPI-0274: `, with the message
  `Cannot invoke "String.equals(Object)" because "lunit" is null` that
  `path.compare.014` states, and Frevo returns an execution error with that
  message and no offset (`path.errors.003`). `>` and `>=` compare the unit lists with
  `compareDeep` and do not fail this way (`:2485-2487`, `:2583-2585`)
- **AND** the exception is not a `FHIRException`, so `FhirPathR4` does not wrap
  it as `HAPI-0255: ` (it catches only `FHIRException`, `FhirPathR4.java:66-70`),
  and `FhirPathFilterInterceptor`, which catches only
  `FhirPathExecutionException` (`FhirPathFilterInterceptor.java:80-84`), lets
  it escape. What the server then answers over HTTP is not this change's:
  `add-fhirpath-filter-interceptor` states it for `_fhirpath` and
  `add-search-core` for search-parameter extraction, over
  `add-server-skeleton`'s handling of an exception no provider catches
- **AND** Frevo reproduces every one of these failures under its
  server-facing worker, with the message exactly `HAPI-0274: ` and no offset
  (`path.quantity.029`), and answers as the suite's worker wherever HAPI's
  server-facing engine does not ask the worker. `path.quantity.030` to `.041`
  state the rule operator by operator, and `path.quantity.042` that the
  server-facing worker reads no UCUM data. This is the owner's ruling of
  2026-11-22 on `DEV-0005` ("Do as hapi does"); the difference from the
  FHIRPath specification is recorded as `DEV-0029`, resolved as HAPI's
  behaviour
- **AND** every other `path.quantity.*` scenario states the engine's answer
  under the **suite's worker**, the `TestingUtilities` context that
  `FHIRPathTests` evaluates with, which carries a UCUM service
  (`org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/test/utils/TestingUtilities.java:89`);
  that is what the pinned suite's expectations and HAPI's recorded run reflect
- **AND** no live case grades it: the suite runs under its own worker
  (`path.quantity.043`). It is differential-only, graded by the in-process
  HAPI 8.12.0 probe (`harness/hapi-fhirpath-differential/`) under
  `HapiWorkerContext`, the server-facing worker, not by a live server: probes
  `path.quantity.019#01` to `#18` are graded under the `server` worker against
  Frevo's server-facing worker, and none of them carries a `documented`
  marker any longer, so each must `agree`

#### Scenario: [path.quantity.017] a quantity with an unknown unit code does not crash

- **WHEN** `1 'zzz' = 1 'zzz'` and `1 'zzz' = 1 'cm'` are evaluated
- **THEN** the first is `true` and the second is an **empty** collection, not
  an error: `zzz` is not a unit of the pinned file, so parsing it raises
  `UcumException` (`ExpressionParser.java:130-134`), which
  `qtyToCanonicalPair` turns into `null` (`FHIRPathEngine.java:2292-2298`);
  `qtyEqual` then falls back to the `code` rule (`:2276-2285`), under which
  equal codes compare the values and different codes return `null`, which
  `opEquals` makes empty (`:2114-2127`). `1 'zzz' = 2 'zzz'` is `false`,
  `1 'zzz' != 1 'cm'` is empty and `1 'cm' = 1 'zzz'` is empty
- **AND** `1 'zzz' ~ 1 'zzz'` is `true`, while `1 'zzz' ~ 1 'cm'` **fails**:
  `qtyEquivalent` returns `null` by the same fallback (`:2349-2352`) and
  `doEquivalent` unboxes it (`:2204-2206`), with the message
  `path.quantity.009` states for that `NullPointerException`
- **AND** `1 'zzz' < 2 'zzz'` is `true` (equal `code` lists compare the
  values, `:2438-2441`), while `1 'zzz' < 1 'cm'` and `1 'cm' < 1 'zzz'`
  **fail**: the code lists differ, `qtyToCanonicalDecimal` returns `null` for
  the unknown unit (`:2305-2311`), and the recursive `opLessThan` calls
  `isPrimitive()` on it (`:2413`), with the message `path.quantity.013` states
- **AND** `>`, `>=` and `<=` compare the `unit` lists, which two quoted-code
  literals do not have (`:1132` sets `unit` only for a calendar keyword), so
  they compare the values with no UCUM step: `2 'zzz' > 1 'cm'` is `true`,
  `1 'zzz' >= 1 'cm'` is `true` and `1 'zzz' <= 2 'cm'` is `true`
  (`:2485-2488`, `:2533-2539`, `:2583-2586`)
- **AND** `1 'zzz'.comparable(1 'cm')` is `false`: `isComparable` raises for
  the unknown unit (`UcumEssenceService.java:232-240`, `:333-343`) and
  `funcComparable` answers `false` (`FHIRPathEngine.java:4632-4636`)
- **AND** `1 'zzz' * 1 'm'` and `1 'm' * 1 'zzz'` fail with the parse error of
  `path.quantity.024`, and `1 'zzz' / 1 'm'` is empty (`:3020-3022`)
- **AND** the failures and the code-only fallback differ from the
  specification; recorded as `DEV-0030`
- **AND** no live case grades it, so it is differential-only

#### Scenario: [path.quantity.020] a canonical form is a value over base units, sorted by base-unit code

Source for `path.quantity.020` to `.024`: `reference/Ucum-java/src/main/java/org/fhir/ucum/`
at `db9d22ade3f0f4a667b45817b85a9ac4534e4224` (`org.fhir:ucum` 1.0.10; live HAPI
runs 1.0.9, identical for every class cited here, as the source note of
`path.math.015` states), files cited by name, over the `ucum-essence.xml` of `path.quantity.016`. Every value
below was derived from that source and confirmed by compiling it against the
pinned file. They state the suite worker's answers; under the server-facing
worker, HAPI's and Frevo's, each of these operations raises `HAPI-0274: `
(`path.quantity.019`, `path.quantity.037`, `DEV-0029`).

- **WHEN** a UCUM code is canonicalised — by `getCanonicalForm` for `=`, `~`
  and the ordered operators (`FHIRPathEngine.java:2293-2294`, `:2306-2308`),
  and for the result of `*` and `/` (`UcumEssenceService.java:314-325`)
- **THEN** the code is parsed (`path.quantity.024`) and converted by
  `Converter.normalise` (`Converter.java:57-127`): the value starts as
  `1.000000000000000000000000000000` (`:62`, `:130`); a base unit contributes
  itself with its exponent (`:132-133`); a defined unit is replaced by its
  `value/@Unit` expression, recursively, and the value is multiplied by its
  `value/@value` once per positive exponent and divided by it once per
  negative one (`:135-146`, `:158-180`); a prefix multiplies or divides the
  value the same way (`:147-154`); a factor multiplies, or divides after a
  `/` (`:78-82`); each operator applies only to the one component that
  follows it, left to right, so `m/s.s` is `m`, not `m.s-2`; and a
  parenthesised term is normalised on its own and its exponents negated after
  a `/` (`:65-97`), so `m/(s.s)` is `m.s-2`
- **AND** base units with the same code are merged by adding their exponents
  (`:101-111`), units whose exponent is `0` are removed (`:112-116`), and the
  rest are sorted by base-unit code with Java `String.compareTo`, upper case
  before lower case: `C`, `K`, `cd`, `g`, `m`, `rad`, `s` (`:119-124`)
- **AND** the canonical unit string is the units joined by `.`, each written as
  its code followed by its exponent when the exponent is not `1`
  (`ExpressionComposer.java:97-109`), and a dimensionless code canonicalises
  to the **empty** string: `g/m` is `g.m-1`, `kg.m/s2` is `g.m.s-2`,
  `mm[Hg]` is `g.m-1.s-2`, `mg/dL` is `g.m-3`, `L` and `l` are `m3`,
  `/min` is `s-1`, `10*3/uL` is `m-3`, `mol/L` is `m-3`, and `1`, `%`,
  `[ppth]`, `10*-3`, `{tablets}`, `[iU]` and `[pi]` are empty
- **AND** the canonical value of a quantity is its value times the code's
  canonical factor, by `Decimal.multiply` (`UcumEssenceService.java:268-285`,
  `Decimal.java:535-625`), the quantity's value entering as
  `new Decimal(value.toPlainString())` with a missing `code` read as `1`
  (`FHIRPathEngine.java:2293`): `4.0000 'g'` and `4000.0 'mg'` are `4.0000 g`,
  `4 'g'` and `4000 'mg'` are `4 g`, `4040 'mg'` is `4.04 g`, `1 'kg'` is
  `1000 g`, `1 '[lb_av]'` is `453.59237 g`, `185 '[lb_av]'` is
  `83914.58845 g`, `1 '[in_i]'` and `2.54 'cm'` are `0.0254 m`,
  `1 '[ft_i]'` and `12 '[in_i]'` are `0.3048 m`, `1.5 'km'` is `1500 m`,
  `7 'd'` and `1 'wk'` are `604800 s`, `1 'h'` is `3600 s`, `1 'a'` is
  `31557600 s`, `1 'mo'` is `2629800 s`, `1 'mo_s'` is `2551442.976 s`,
  `1 'L'` is `0.001 m3`, `1 'mL'` is `0.000001 m3`, `1 'mg/dL'` is `10 g.m-3`,
  `1 'mm[Hg]'` is `133322 g.m-1.s-2`, `1 '/min'` is
  `0.01666666666666666666666666666667 s-1`, `1 '%'` is `0.01`, `1 '[pi]'` is
  `3.1415926535897932384626433832795028841971693993751058209749445923`,
  `1 'mol/L'` is `602213670000000000000000000 m-3`, `-5.5 'mg'` is
  `-0.0055 g`
- **AND** when the quantity's value is a whole number, the canonical value is
  then passed through `checkForCouldBeWholeNumber` (`UcumEssenceService.java:279-282`,
  `Decimal.java:831-855`): when its precision is above 17, it has more than
  three digits and its second-to-last digit is `0` (or `9`), the run of `0`s
  (or `9`s) that ends at that digit is found, and if the run starts after the
  first digit and more than three digits from the end, the digits are cut just
  before the run (for `9`s, the digit before the run is also incremented),
  leaving the decimal point where it was. So `60 '/min'` canonicalises to
  `1 s-1`, while `60.0 '/min'`, whose value is not whole, is
  `1.0000000000000000000000000000002 s-1`
- **AND** a canonical value keeps every digit `Decimal.multiply` produces, with
  no limit on significant digits, and so does the result of `*` built from it
  (`path.quantity.021`): `(1 '[pi]' * 1 '1').toString()` is
  `3.1415926535897932384626433832795028841971693993751058209749445923 'null'`,
  `(1 '[pi]' * 1 '1').value` is
  `decimal:3.1415926535897932384626433832795028841971693993751058209749445923`,
  `1 '[pi]' * 1 'm'` is one `Quantity` with value
  `3.1415926535897932384626433832795028841971693993751058209749445923`, the UCUM
  system and code `m`, and `2 '[pi]' * 1 '1'` is one `Quantity` with value
  `6.2831853071795864769252867665590057683943387987502116419498891846`, the
  UCUM system and no code. `/` divides to `path.math.015`'s digits:
  `1 '[pi]' / 1 '1'` is `3.14159265358979323846264` with no code.
  `1 '[pi]' = 1 '1'` is `false` and `1 '[pi]' < 4 '1'` is `true`. None of these
  fails with a limit on significant digits (`DEBT-0011`, which `path.literal.017`
  and this bullet close)
- **AND** a code is observable through the result of `*` and `/`
  (`path.quantity.021`), and its value through equality and ordering
  (`path.quantity.022`)
- **AND** the whole-number step, and canonical values carried to 31
  significant digits, are the library's, not the specification's; recorded as
  `DEV-0030`
- **AND** no live case grades the canonical strings directly; the suite's
  `testQuantity` and `Comparable` cases grade them indirectly. The rest is
  differential-only, graded in-process against the values stated (the `[pi]`
  values by `path.quantity.020#27`, `#42`-`#47`)

#### Scenario: [path.quantity.021] quantity `*` and `/` answer in canonical units

- **WHEN** `*` or `/` is evaluated over two quantities that both have the UCUM
  system (`FHIRPathEngine.java:2793-2802`, `:3013-3022`)
- **THEN** the values are combined by `Decimal.multiply` or `Decimal.divide`
  (`path.math.015`'s digits), the codes are joined as `<left>.<right>` for `*`
  and as `<left>/<right>` for `/`, a side containing `/` or `*` being
  parenthesised for `/` only (`UcumEssenceService.java:314-325`), and the
  result is canonicalised (`path.quantity.020`)
- **AND** the result is one `Quantity` with that value
  (`new BigDecimal(value.toString())`), the system
  `http://unitsofmeasure.org`, the canonical code, and **no** `unit`; an empty
  canonical code leaves `code` absent (`pairToQty`, `:2314-2316`;
  `Quantity.setCode`, `Quantity.java:620-629`). Its `toString()` is the value's
  plain string, a space and the code in single quotes (`convertToString`,
  `FHIRPathEngine.java:887-906`, the quantity text at `:898-900`, reached
  through `funcToString`, `:4914-4919`), so a
  dimensionless result prints `'null'`. Its elements navigate
  (`path.quantity.025`)
- **AND** the results are: `2.0 'cm' * 2.0 'm'` is `0.040 'm2'`,
  `2 'cm' * 2 'm'` is `0.04 'm2'`, `2 'm' * 3 'm'` is `6 'm2'`,
  `2 'm/s' * 3 's'` is `6 'm'` (the joined code `m/s.s` applies `/` to `s`
  and then `.` to `s`), `2 'g' * 3 '1'` is `6 'g'`,
  `2 'm' * 3 '{tablets}'` is `6 'm'`, `2 'kg' * 3 '[lb_av]'` is
  `2721554.22 'g2'`, `2 'mm[Hg]' * 3 'm2'` is `799932 'g.m.s-2'`,
  `2 '%' * 3 '%'` is `0.0006` with no code; `4.0 'g' / 2.0 'm'` is
  `2.0 'g.m-1'`, `1.0 'm' / 1.0 'm'` is `1.0` with no code (its `toString()`
  is `1.0 'null'`), `2 'g' / 4 'g'` is `0.50` with no code, `1 'm' / 3 's'`
  is `0.3 'm.s-1'`, `6 'km' / 2 'h'` is
  `0.8333333333333333333333333333334 'm.s-1'`, `6 'kg.m' / 2 's'` is
  `3000 'g.m.s-1'`, `6 'g/m' / 2 'm/s'` is `3 'g.m-2.s'`,
  `6 'g/m' / 3 's'` is `2.00 'g.m-1.s-1'`, `6 'm' / 3 's/m'` is
  `2 'm2.s-1'`, `6 'm.s' / 3 'g'` is `2.00 'g-1.m.s'`, `6 '1' / 3 'm'` is
  `2.00 'm-1'`, `6 '10*3' / 3 '1'` is `2000` with no code
- **AND** these are why the suite's `2.0 'cm' * 2.0 'm' = 0.040 'm2'`,
  `4.0 'g' / 2.0 'm' = 2 'g/m'` and `1.0 'm' / 1.0 'm' = 1 '1'` are `true`
  (`path.quantity.006` to `.008`)
- **AND** a zero divisor value is empty under `/` (`1 'm' / 0 's'`), and a
  zero dividend is `0` (`0 'm' / 0 's'` is `0 'm.s-1'`), by
  `path.math.008`'s rule
- **AND** a code for which the service raises `UcumException`
  (`path.quantity.017`, `.023`, `.024`) makes `*` fail with an execution
  error whose message is the `UcumException`'s, followed by the ` (@char C)`
  suffix that names the `*` token (`:2800-2801`, `path.errors.002`), and makes
  `/` **empty** (`:3020-3022`); a code holding a number outside the Java `int`
  range raises a `NumberFormatException` instead, which fails both `*` and `/`
  (`path.quantity.024`)
- **AND** a quantity with the UCUM system and no `code` enters `*` and `/`
  with the code `null` (`qtyToPair` passes it through, `:2319-2328`, `:2324`).
  Under `*` the joined string spells it `null` (`UcumEssenceService.java:316`),
  so `*` fails with
  `Error processing unit 'null.m': The unit 'null' is unknown' at position 0`
  and the suffix. Under `/`, on **either** side, `divideBy` first divides the
  values and then calls `getCode().contains("/")` on the dividend and on the
  divisor (`UcumEssenceService.java:322-323`), so `/` fails with the JVM's
  `NullPointerException`, which the `/` arm does not catch (`:3020`), with the
  message exactly
  `Cannot invoke "String.contains(java.lang.CharSequence)" because the return value of "org.fhir.ucum.Pair.getCode()" is null`,
  and no offset (`path.errors.002`). It stays **empty** only when the
  divisor's value is zero and the dividend's is not, because `Decimal.divide`
  raises its `UcumException` before any code is read (`Decimal.java:634-635`);
  a zero dividend over a zero divisor still reaches the code and fails. Under
  `=` the same quantity is read as the code `1` (`:2293`)
- **AND** a quantity without the UCUM system fails `*` and `/` as
  `path.quantity.018` states
- **AND** `*` and `/` between a quantity and a number are the incompatible-type
  error (`:2803-2804`, `:3023-3024`)
- **AND** the canonical-unit result, the absent `unit` and the `'null'` string
  are HAPI's, not the specification's; recorded as `DEV-0030`
- **AND** only `path.quantity.006` to `.008` are graded by the suite; the rest
  is differential-only

#### Scenario: [path.quantity.022] canonical values are compared as strings for `=` and as doubles for ordering, with no dimension check for ordering

- **WHEN** two quantities that both canonicalise are compared
- **THEN** `=` and `!=` with **different** canonical unit strings are `false`
  and `true`, not empty, and `~` is `false` (`FHIRPathEngine.java:2268-2273`,
  `:2341-2346`): `1 'cm' = 1 's'` is `false`, `1 'g' != 1 'm'` is `true`,
  `1 'cm' ~ 1 's'` is `false`
- **AND** with **equal** canonical unit strings, `=` compares the two canonical
  values' strings with `path.equality.001`'s trailing-zero rule (`:2270`,
  `removeTrailingZeros` and `decEqual`, `:2161-2184`), and `~` compares them as `path.quantity.002`
  states (`:2343`). So `4.0000 'g' = 4000.0 'mg'`, `4 'g' = 4000 'mg'`,
  `1 '[in_i]' = 2.54 'cm'`, `1 'L' = 1000 'mL'`, `1 'h' = 60 'min'`,
  `1 'a' = 365.25 'd'`, `1 'kg' = 1000 'g'`, `1 'g/L' = 1000 'mg/L'`,
  `185 '[lb_av]' = 83914.58845 'g'`, `100 '%' = 1 '1'`, `1 '10*3' = 1000 '1'`
  and `60 '/min' = 1 '/s'` are `true`, and `4 'g' = 4040 'mg'` and
  `1 'mo' = 30 'd'` are `false`
- **AND** the trailing-zero rule makes two equal magnitudes unequal when one
  canonical string has no `.`: `1 'mg/dL' = 10 'mg/L'` is **`false`**
  (`10` against `10.00`, read as `1` against `10`), and so is
  `10 'mg/L' = 1 'mg/dL'`; and the whole-number step of `path.quantity.020`
  makes `60.0 '/min' = 1 '/s'` **`false`** while `60 '/min' = 1 '/s'` is
  `true`
- **AND** `<` with differing `code` lists, and `>`, `>=` and `<=` with differing
  `unit` lists, convert each canonical value string with `Double.valueOf` and
  compare, with **no** check that the canonical units agree (`<`: canonical
  branch `:2440-2450`, comparison `:2419`; `>`: `:2489-2498`, `:2466`;
  `<=`: `:2539-2548`, `:2514`; `>=`: `:2587-2596`, `:2564`): `1 'kg' < 2000 'g'` is `true`, `4 'g' < 4040 'mg'` is
  `true`, `1 'mo' < 30 'd'` is `false`, `6 days < 1 week` is `true`, and
  `1 'cm' < 1 's'` is `true` (`path.quantity.015`)
- **AND** the specification makes `1 'mg/dL' = 10 'mg/L'` and
  `60.0 '/min' = 1 '/s'` `true`; recorded as `DEV-0030` and `DEBT-0020`
- **AND** the suite grades `testQuantity1` to `8`, `testLessThan31` and the
  `Observation.value` `[lb_av]` cases of `testEquality28`, `testNEquality24`,
  `testEquivalent22`, `testNotEquivalent22`, `testLessThan22`,
  `testLessOrEqual22`, `testGreatorOrEqual22` and `testGreaterThan22`; the rest
  is differential-only

#### Scenario: [path.quantity.023] special units are not canonicalised unless a handler maps them to a ratio unit

- **WHEN** a code names a unit the pinned file marks `isSpecial="yes"`
- **THEN** `Converter.expandDefinedUnit` consults the handler registry
  (`Converter.java:158-180`; `special/Registry.java`, `init`): `Cel` and
  `[degF]` have handlers with an offset and raise
  `UcumException("Not handled yet (special unit with offset from 0 at intersect)")`
  (`Converter.java:168-171`; `CelsiusHandler.java`, `FahrenheitHandler.java`);
  a special unit with no handler raises
  `UcumException("Not handled yet (special unit)")` (`:163-164`), which is the
  case for `[degRe]`, `[hp'_X]`, `[hp'_C]`, `[hp'_M]`, `[hp'_Q]` and
  `B[10.nV]` (a `.` is a symbol character inside brackets) — the registry's
  keys `[hp_X]` and `[hp_C]` (`special/Registry.java:59-60`) do not match the
  file's `[hp'_X]` and `[hp'_C]`
- **AND** the seventh special unit of the file, `[m/s2/Hz^(1/2)]`, never
  reaches that check: the lexer does not admit `/` as a symbol character, even
  inside brackets (`Lexer.java:136-140`), so it fails at parse as
  `path.quantity.024` states, with
  `Error processing unit '[m/s2/Hz^(1/2)]': The unit '[m' is unknown' at position 0`
- **AND** the other special units are canonicalised as the handler's unit
  times the handler's value, not as a logarithm or a ratio scale
  (`HoldingHandler.java`; `Registry.java`, `init`): `[p'diop]` and
  `%[slope]` as `deg`, `[pH]` as `mol/l`, `Np`, `B` and `bit_s` as `1`,
  `B[SPL]` as `2` times `10*-5.Pa`, `B[V]`, `B[mV]`, `B[uV]`, `B[W]` and
  `B[kW]` as `V`, `mV`, `uV`, `W` and `kW`. So `1 '[pH]' = 1 'mol/L'`,
  `1 'B' = 1 '1'`, `1 'Np' = 1 '1'`, `1 'B[SPL]' = 2 '10*-5.Pa'` and
  `1 '%[slope]' = 1 'deg'` are `true`
- **AND** an operand that raises falls back as `path.quantity.017` states:
  `1 'Cel' = 1 'Cel'` is `true`, `1 'Cel' = 274.15 'K'` is empty,
  `1 'Cel' ~ 274.15 'K'` fails with `path.quantity.009`'s message,
  `1 'Cel' < 2 'K'` fails with `path.quantity.013`'s message,
  `1 'Cel'.comparable(1 'K')` is `false`, `1 'Cel' * 1 'm'` fails with
  `Not handled yet (special unit with offset from 0 at intersect)` and the
  ` (@char C)` suffix, and `1 'Cel' / 1 'm'` is empty
- **AND** the specification treats `Cel` as convertible to `K` and the
  logarithmic units as non-ratio; the HAPI behaviour is chosen and recorded in
  `DEV-0030`
- **AND** no live case grades it, so it is differential-only

#### Scenario: [path.quantity.024] UCUM codes are parsed by the pinned library's grammar, and its errors are the messages `*` shows

- **WHEN** a code is parsed by `ExpressionParser.parse` (`ExpressionParser.java:48-146`,
  `Lexer.java:52-206`)
- **THEN** the lexer reads `/`, `.`, `(`, `)`, an annotation `{...}`, a signed
  integer, and a run of symbol characters (letters, `[`, `]`, `%`, `*`, `^`,
  `'`, `"`, `_`; digits only before the first non-digit or inside brackets;
  `.` only inside brackets) as one token, a run of digits alone being a number
  (`Lexer.java:61-140`), so `m2` is `m` with exponent `2` and `10*3` is the
  unit `10*` with exponent `3`; an annotation alone is the
  factor `1`, and an annotation after a term multiplies implicitly
  (`ExpressionParser.java:65-78`); a number is a factor; a symbol takes the
  **first** prefix in file order whose code starts it and leaves a base unit
  or a metric unit, and otherwise is looked up whole (`:109-135`); a number
  after a symbol is its exponent (`:137-142`); an empty code is the factor
  `1` (`:58-59`)
- **AND** a code that does not parse raises `UcumException`, except for the
  number case below, with these messages, where `<code>` is the whole code and the position is the 0-based
  start of the token being read (`Lexer.java:64`, `:194-196`): an unknown
  symbol `Error processing unit '<code>': The unit '<sym>' is unknown' at position <n>`
  (`ExpressionParser.java:133-134`), so `1 'm' * 1 'zzz'` gives
  `Error processing unit 'm.zzz': The unit 'zzz' is unknown' at position 2`,
  and `[m/s2/Hz^(1/2)]` gives
  `Error processing unit '[m/s2/Hz^(1/2)]': The unit '[m' is unknown' at position 0`
  because `/` ends a symbol even inside brackets (`Lexer.java:136-140`);
  a component followed by anything but `/`, `.`, an annotation, `)` or the end
  `Error processing unit '<code>': Expected '/' or '.'' at position <n>`
  (`ExpressionParser.java:80`), so `m(s` gives
  `Error processing unit 'm(s': Expected '/' or '.'' at position 1`;
  a token that cannot start a component
  `Error processing unit '<code>': unexpected token looking for a symbol or a number' at position <n>`
  (`:105`), so `.m` gives it at position 0 and `m.)` at position 2;
  a missing term `Error processing unit '<code>': unexpected end of expression looking for a symbol or a number' at position <n>`
  (`:94-95`); an unclosed `(`
  `Error processing unit '<code>': Unexpected Token Type 'NONE' looking for a close bracket' at position <n>`
  (`:96-102`); an unterminated annotation
  `Error processing unit'<code>': Annotation contains non-ascii characters`
  (the end-of-input character is not ASCII, `Lexer.java:142-150`); an
  unexpected character
  `Error processing unit '<code>': unexpected character '<c>' at position <n>`
  (`:74`); a `+` or `-` with no digit after it
  `Error processing unit'<code>': unexpected character '<c>' at position <n>: a + or - must be followed by at least one digit`
  (`:87-89`; no space before the first quote), where `<c>` is the character
  after the sign, and at the end of the code the `NO_CHAR` constant,
  `Character.UNASSIGNED`, which is U+0000, so the message then contains a
  NUL character (`Lexer.java:39`, `peekChar` `:176-178`): `+` gives it with
  NUL at position 0, `m+` with NUL at position 1, `m-x` with `x` at
  position 1, and `m+.` with `.` at position 1; a nested `[`
  `Error processing unit '<code>': Nested [' at position <n>` and a `]`
  without `[` `Error processing unit '<code>': ] without [' at position <n>`
  (`:122-133`), the position being the start of the symbol token, so
  `[[m]]`, `[m[` and `m[[g]]` give `Nested [` at position 0 and `m]` gives
  `] without [` at position 0; and input left after a stray `)`
  `Expression was not parsed completely. Syntax Error?` (`ExpressionParser.java:51-52`,
  `m)m`), while a final stray `)` is accepted (`m)` canonicalises as `m`,
  because the lexer has consumed it when `finished()` is asked, `:203-205`).
  The quote before ` at position` is in the library's text
- **AND** for a `UcumException`, only `*` shows these messages
  (`path.quantity.021`): `=` and `~` fall back to the code rule of
  `path.quantity.017` (`FHIRPathEngine.java:2296`), `comparable()` answers
  `false`, `/` is empty (`:3020-3022`), and an ordered operator that
  canonicalises fails with `path.quantity.013`'s message (`:2309`)
- **AND** a number token outside the Java `int` range, as a factor or as an
  exponent (`10000000000`, `m10000000000`), makes `Lexer.getTokenAsInt`
  (`Lexer.java:199-201`, called at `ExpressionParser.java:89` and `:139`)
  throw `java.lang.NumberFormatException` with the message
  `For input string: "10000000000"`. It is not a `UcumException`, so neither
  `qtyToCanonicalPair` nor `qtyToCanonicalDecimal` (`:2296`, `:2309`) nor the
  `*` and `/` arms (`:2800`, `:3020`) catch it: `1 '10000000000' = 1 'm'`,
  `1 '10000000000' = 1 '10000000000'` (canonicalisation is tried before the
  codes are compared), the same under `~`, `1 '10000000000' < 1 'm'`,
  `1 'm10000000000' * 1 'm'` and `1 'm10000000000' / 1 'm'` all fail with an
  execution error carrying that message and no offset (`path.errors.002`).
  Only `comparable()` answers `false`, because `getCanonicalUnits` re-wraps
  every exception as `UcumException` (`UcumEssenceService.java:237-239`) and
  `funcComparable` catches that (`FHIRPathEngine.java:4632-4636`)
- **AND** these outcomes differ from the specification; recorded as `DEV-0030`
- **AND** `1 'cm'.comparable(1 '[s]')` is `false` because `[s]` is not a unit
  of the pinned file (`Comparable/Comparable2`), and
  `1 'cm'.comparable(1 '[in_i]')` is `true` because both canonicalise to `m`
  (`Comparable1`; `isComparable`, `UcumEssenceService.java:333-343`)
- **AND** `Comparable1` to `3` grade the comparable part in the suite; the
  messages are differential-only

#### Scenario: [path.quantity.025] a quantity the engine builds is a FHIR `Quantity` whose elements navigate

- **WHEN** a member is navigated on a quantity literal, or on the result of
  quantity `*` or `/`
- **THEN** the quantity is the FHIR `Quantity` the engine built
  (`FHIRPathEngine.java:1132` for a literal, `pairToQty` `:2314-2316` for a
  `*` or `/` result), and its elements `value`, `unit`, `system` and `code`
  navigate as on a `Quantity` read from a resource, an element the engine
  did not set being empty
- **AND** for a literal with a quoted UCUM code (`:1130-1132`), under the
  suite's worker:
  - `(1 'cm').value` is `decimal:1`
  - `(1 'cm').code` is `code:cm`
  - `(1 'cm').system` is `uri:http://unitsofmeasure.org`
  - `(1 'cm').unit` is empty, because only a calendar keyword sets `unit`
    (`:1109-1110`), as `path.compare.002` and `path.quantity.017` state
- **AND** for a calendar-duration literal, `unit` is the keyword as written
  and `code` and `system` are set only for the keywords with a UCUM code
  (`:1109-1132`): `(1 year).unit` is `string:year`, while `(1 year).code` and
  `(1 year).system` are empty; `(1 week).unit` is `string:week`,
  `(1 week).code` is `code:wk` and `(1 week).system` is
  `uri:http://unitsofmeasure.org`
- **AND** for a `*` or `/` result, `value`, `system` and the canonical `code`
  of `path.quantity.021` are set and `unit` never is: `(2 'cm' * 1 'm').code`
  is `code:m2`, `(2 'cm' * 1 'm').unit` is empty, and
  `(1 '%' * 1 '1').code` is empty (a dimensionless result has no code,
  `path.quantity.021`)
- **AND** the code of a literal is the unit text as `path.literal.016` decodes
  it: `(1 '[hp\'_X]').code` is `code:[hp''_X]`
- **AND** navigation consults no worker, so the server-facing worker, HAPI's
  and Frevo's, answers the same for a literal; a `*` or `/` result raises
  `HAPI-0274: ` there before any member is navigated (`path.quantity.019`,
  `path.quantity.037`, `path.quantity.041`, `DEV-0029`)
- **AND** every value above is the **evaluation** answer, with the static
  check skipped, as in `path.navigation.019`. When the check runs (with a
  context type), it **rejects** the same navigation. It types a quantity
  literal as `System.Quantity` (`resolveConstantType`,
  `FHIRPathEngine.java:3118-3119`; `TypeDetails.FP_Quantity`,
  `TypeDetails.java:69`). `getChildTypesByName` returns no child type for a
  `System.` type (`:6335-6336`), and the member name is typed with
  `canBeNone` false (`:1617-1618`), so `executeType` raises
  `FHIRPATH_UNKNOWN_NAME` (`:1590-1593`, `Messages.properties:369`):
  `(1 'cm').code` fails the check with
  `Error evaluating FHIRPath expression: The name 'code' is not valid for any of the possible types: [http://hl7.org/fhirpath/System.Quantity] (@char 11)`.
  A `*` or `/` result has **no** type (`operateTypes`, `case Times` and
  `case DivideBy`, `:2028-2045`, add a type only for `integer` and `decimal`
  operands), so `(2 'cm' * 1 'm').code` fails the check with
  `Error evaluating FHIRPath expression: The name 'code' is not valid for any of the possible types: [] (@char 22)`.
  The positions are HAPI's lexer columns of the member name, each
  whitespace character counting 2 (`FHIRLexer.java:321-324`, as
  `path.errors.*` states). Both messages and both positions are derived from
  the source, not observed; the owed probes with a `contextType` (task 4b) confirm them. A
  `Quantity` read from a resource is typed as the FHIR `Quantity` and passes
  the check
- **AND** Frevo's check pass rejects exactly what HAPI's rejects here: making
  these elements navigable at evaluation does **not** make the check accept
  them
- **AND** no live case grades it, so it is differential-only, graded
  in-process against the values stated (`path.quantity.021#41`-`#46` and
  `path.quantity.023#25`, all run with no `contextType`, so with the check
  skipped; the `1 week`, `(1 year).code`, `(1 year).system`,
  `(2 'cm' * 1 'm').unit` and `(1 '%' * 1 '1').code` cases and the two check
  rejections are owed probes)

#### Scenario: [path.quantity.026] an empty quoted unit makes a UCUM quantity with no code

- **WHEN** a quantity literal with an empty quoted unit, `1 ''`, is evaluated
- **THEN** it is one `Quantity` with value `1` and the UCUM system and **no**
  `code`: the literal passes the empty string to `setCode`
  (`FHIRPathEngine.java:1130-1132`; the system is set because the unit text
  is not `null`), and `Quantity.setCode` leaves the code absent for an empty
  string (`Quantity.java:620-629`, `Utilities.noString`)
- **AND** it therefore behaves in every operation as the UCUM quantity with no
  `code` that `path.quantity.021` describes, under the suite's worker:
  - `1 ''.toString()` is `string:1 'null'` (`convertToString`, `:898-900`)
  - `1 '' = 1 '1'` is `true`, the missing code being read as `1` (`:2293`)
  - `1 ''.comparable(1 '1')` is `false`: a quantity with no code is not
    comparable (`funcComparable`, `:4622-4627`)
  - `1 '' * 1 'm'` fails with
    `Error processing unit 'null.m': The unit 'null' is unknown' at position 0 (@char 8)`
    and `1 'm' * 1 ''` with
    `Error processing unit 'm.null': The unit 'null' is unknown' at position 2 (@char 9)`
    (the joined string spells the missing code `null`,
    `UcumEssenceService.java:316`)
  - `1 '' / 1 'm'` fails with
    `Cannot invoke "String.contains(java.lang.CharSequence)" because the return value of "org.fhir.ucum.Pair.getCode()" is null`
    and no offset (`path.errors.002`), the `NullPointerException` the `/` arm
    does not catch (`UcumEssenceService.java:322-323`)
  - `(1 '').code` is empty and `(1 '').system` is
    `uri:http://unitsofmeasure.org` (`path.quantity.025`), with the check
    skipped. When the check runs (with a context type), both fail it as
    `path.quantity.025` states for a literal typed `System.Quantity`:
    `Error evaluating FHIRPath expression: The name 'code' is not valid for any of the possible types: [http://hl7.org/fhirpath/System.Quantity]`,
    followed by ` (@char 9)`, and the same text naming `system`, also
    ` (@char 9)` (the member name's lexer column, whitespace counting 2,
    `FHIRLexer.java:321-324`). The messages and positions are derived from
    the source, not observed; they are owed probes (task 4b)
- **AND** under the server-facing worker, HAPI's and Frevo's, every one of
  these that consults the UCUM service raises `HAPI-0274: ` instead
  (`path.quantity.019`, `path.quantity.030` to `.038`, `DEV-0029`)
- **AND** these are consequences of the no-code rule that `path.quantity.021`
  states and `DEV-0030` records (the `'null'` string and the failures of a
  UCUM quantity with no `code`); this scenario states them for a literal and
  adds no deviation
- **AND** no live case grades it, so it is differential-only, graded
  in-process against the values stated (`path.quantity.021#37`-`#40`,
  `path.quantity.024#33`, `#34`; the `.code` and `.system` cases are owed
  probes)

#### Scenario: [path.quantity.027] `children()` and `descendants()` of an engine-built quantity list its set elements

- **WHEN** `children()` or `descendants()` is evaluated on a quantity literal
  or on the result of quantity `*` or `/`
- **THEN** `funcChildren` and `funcDescendants` call
  `getChildrenByName(item, "*")` (`FHIRPathEngine.java:4810-4836`, `:255-278`),
  which is `Base.listChildrenByName("*")` (`Base.java:226-233`): every value
  of every property `Quantity.listChildren` declares, in declaration order —
  `id` and `extension` (`Element.java:235-240`), then `value`, `comparator`,
  `unit`, `system`, `code` (`Quantity.java:631-643`) — an unset property
  contributing nothing
- **AND** so, with the check skipped, under the suite's worker:
  - `(1 'cm').children()` is `decimal:1`, `uri:http://unitsofmeasure.org`,
    `code:cm`, and `(1 'cm').children().count()` is `integer:3`
  - `(1 year).children()` is `decimal:1`, `string:year`
  - `(1 week).children()` is `decimal:1`, `string:week`,
    `uri:http://unitsofmeasure.org`, `code:wk`
  - `(1 '').children()` is `decimal:1`, `uri:http://unitsofmeasure.org`
    (no code, `path.quantity.026`)
  - `(2 'cm' * 1 'm').children()` is `decimal:0.02`,
    `uri:http://unitsofmeasure.org`, `code:m2` (no `unit`,
    `path.quantity.021`)
- **AND** `descendants()` answers the same items as `children()` for each of
  these, because the children are primitives with no `id` or `extension`
  set, so the next round adds nothing (`:4816-4825`):
  `(1 'cm').descendants().count()` is `integer:3`
- **AND** the static check, when it runs (with a context type), does **not**
  reject `children()` or `descendants()` here, unlike a named member
  (`path.quantity.025`): it types them with `childTypes(focus, "*")` and
  `"**"` (`:3512-3515`, `:3902-3908`), which for `System.Quantity`, or for the
  untyped `*` and `/` result, collects no type and raises nothing. So
  `(1 'cm').children().count()` passes the check and is `integer:3`. The
  result is unordered under the check (`childTypes` builds it `UNORDERED`,
  `:3902-3903`), so `(1 'cm').children().first()` fails the check, as
  `path.navigation.022` states (`checkOrdered`, `:3407-3408`, `:3845-3847`),
  with
  `Error evaluating FHIRPath expression: The function first can only be used on ordered collections (@char 22)`.
  A named step after it has no types to resolve against (`:1591-1593`), so
  `(1 'cm').children().code` fails the check with
  `Error evaluating FHIRPath expression: The name 'code' is not valid for any of the possible types: [] (@char 22)`.
  Both tokens start at byte offset 20, and the one space before them counts
  2, so the column is 22. The texts and positions are derived from the
  source, not observed, and are owed probes (task 4c)
- **AND** the server-facing worker, HAPI's and Frevo's, answers the same for a
  literal, since no worker is consulted; a `*` or `/` result raises
  `HAPI-0274: ` there first (`path.quantity.019`, `path.quantity.037`,
  `DEV-0029`)
- **AND** this is the specification's `children()` and adds no deviation
- **AND** no live case grades it, so it is differential-only, graded
  in-process against the values stated. Every value is derived from the
  source, and the `(1 'cm').children()` items were seen by the implementer
  of task 44a; all are owed probes (task 4c)

## ADDED Requirements

### Requirement: Quantity operations under the server-facing worker

The engine SHALL evaluate under a server-facing worker (HAPI's `HapiWorkerContext`, the default) or a suite worker (the suite's UCUM-equipped worker), and under the server-facing worker SHALL raise HAPI's `java.lang.UnsupportedOperationException` `HAPI-0274: ` exactly where HAPI's engine asks `HapiWorkerContext` for UCUM; the worker affects nothing but those UCUM call sites (`path.quantity.028`).

#### Scenario: [path.quantity.028] the server-facing worker is the default and the suite worker is an explicit choice

Sources for `path.quantity.028` to `.043`. `ENGINE` is
`reference/org.hl7.fhir.core/org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/fhirpath/FHIRPathEngine.java`
at `73c432b5f43ddbce979978a760ec4aa81e929094`; `HWC` is
`reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/ctx/HapiWorkerContext.java`
and `FP4` is
`reference/hapi-fhir/hapi-fhir-structures-r4/src/main/java/org/hl7/fhir/r4/hapi/fluentpath/FhirPathR4.java`,
both at `7ab4c7c7c49281496faa1b3c2498a652457669ae`. `HWC:372-374` is the
whole mechanism: `getUcumService()` throws
`new UnsupportedOperationException(Msg.code(274))`. A probe id such as
`path.quantity.019#01` names an outcome recorded under the named worker in
`harness/fhirpath-compare/differential/hapi-observed.json` (HAPI 8.12.0's R4
`FHIRPathEngine` in-process, `harness/hapi-fhirpath-differential/`); those
outcomes are **observed**. A value marked **UNVERIFIED** is derived from the
source and not yet observed; the probe that owes it is named, and it is
added to `harness/fhirpath-compare/differential/probes.py` by tasks.md task 1.
If an owed probe records something else, the probe's record wins and the
scenario is corrected before implementation.

- **WHEN** an engine is created with no explicit worker and `1 'mg' = 1 'mg'`
  is evaluated
- **THEN** evaluation fails with `HAPI-0274: ` (`path.quantity.029`), as
  HAPI's `FhirPathR4` does (probe `path.quantity.019#01`, `server`)
- **WHEN** the same expression is evaluated by an engine created with the suite
  worker selected
- **THEN** the result is `true` (probe `path.quantity.019#01`, `suite`)
- **AND** the default follows the rule of the strictness configuration, that
  an engine created with no explicit configuration is the one `FhirPathR4`
  builds (`path.strictness.001`): `FhirPathR4` creates its engine over
  `new HapiWorkerContext(theCtx, validationSupport)` (`FP4:34-36`), and
  `SearchParamExtractorR4.initFhirPath` does the same
  (`hapi-fhir-jpaserver-searchparam/src/main/java/ca/uhn/fhir/jpa/searchparam/extractor/SearchParamExtractorR4.java:99-101`)
- **AND** the worker is independent of every other engine setting: the
  strictness settings (`path.strictness.*`), the host service
  (`ServerHostServices` or another, `path.api.007`), the application context
  and the time zone change nothing in `path.quantity.029` to `.042`, and the
  worker changes nothing outside the UCUM call sites those scenarios list
- **AND** HAPI's two workers also differ outside UCUM, and this change does not
  split those by worker. Type-name lookup retries an upper-case initial
  lower-cased under both Frevo workers (`path.strictness.005`, `DEV-0026`),
  although the suite's `BaseWorkerContext` does not. `memberOf` validates under
  both Frevo workers as under the suite's worker, so
  `Patient.name.use memberOf 'http://hl7.org/fhir/ValueSet/name-use'` is
  `true` under both, although `HapiWorkerContext` (over
  `FhirContext.forR4()`'s default validation support) answers `false`
  (probes `path.utility.024#01`, `#03`; `HWC:231-305` delegates to
  `IValidationSupport`). That difference is proposed as `DEV-0051`, owned by
  `add-terminology-operations`, and these probes stay graded under the
  `suite` worker
- **AND** no `hapi.fhir.*` key, environment variable or other setting of the
  server selects the worker, because no HAPI configuration changes what
  `HapiWorkerContext.getUcumService()` does. The suite worker is chosen only by
  the code that builds an engine: the oracle harness (`path.quantity.043`), the
  differential probes graded `suite`, and the tests of the scenarios that
  state the suite worker's answers. It is not a configuration flag in the sense
  of the owner's rule of 2026-11-08: it stands for a second HAPI worker, not for
  the specification's behaviour
- **AND** this is graded in-process in `frevo-path` and by the differential
  probes, each run under the worker its probe names

#### Scenario: [path.quantity.029] the server-facing failure is an execution error whose message is exactly `HAPI-0274: `

- **WHEN** any operation that `path.quantity.030` to `.041` says raises is
  evaluated under the server-facing worker
- **THEN** evaluation fails at the evaluation stage, not at parse or check
  (the probe outcome's `stage` is `eval`), with the message exactly
  `HAPI-0274: `: `Msg.code(274)`, the code and a colon and one space, with
  nothing after it (`HWC:372-374`; every probe of `path.quantity.015`,
  `.017` to `.019` and `.020` to `.027` that differs between the workers
  records exactly this text under `server`)
- **AND** the error identifies its kind as HAPI's: it reports the Java class
  `java.lang.UnsupportedOperationException`, distinct from every other
  failure kind the engine reports. HAPI records that class for all 238
  `HAPI-0274: ` outcomes in `hapi-observed.json` (the `exception` field,
  `server`), and the differential compares that field for exactly those
  outcomes, every probe whose HAPI outcome is `HAPI-0274: `. The other
  failures of `path.quantity.*` carry other classes in HAPI's record
  (`java.lang.NullPointerException` for the `qtyEquivalent` unboxing, the
  `isPrimitive()`, `Pair.getValue()`/`getCode()` and `lunit` failures,
  24 probes under `suite` and 2 under `server`;
  `java.lang.NumberFormatException` for 9 probes of `path.quantity.024`).
  This scenario does not specify those classes, and their class is not
  graded here; their messages remain graded as their scenarios state.
  A Frevo `HAPI-0274: ` error with the right message but any other kind does
  not satisfy this scenario: the callers that map
  the failure (`FhirPathR4`, `FhirPathFilterInterceptor`,
  `BaseSearchParamExtractor`) behave differently by class (design.md
  section 4)
- **AND** the error carries no offset (`path.errors.002`): the exception is
  thrown by the worker, not built from an expression node
- **AND** evaluation never panics (`path.errors.003`) and returns no partial
  result: the failure ends the whole evaluation wherever the operation sits,
  for example inside a `where()` criterion. `Parameters.parameter.where(value = 1 'mg').count()`
  over `parameters-example-quantities.xml` fails with `HAPI-0274: `, because
  the first parameter's `value` is a quantity with a value. UNVERIFIED, owed
  probe `path.quantity.029#01`
- **AND** the message is not prefixed `HAPI-0255: `: `FhirPathR4.evaluate`
  wraps only a `FHIRException` (`FP4:66-70`), and
  `UnsupportedOperationException` is not one. The evaluate, evaluate-first and
  typed-evaluate operations of `path.api.001` to `.005` all fail with the
  same message, and the result-type check that produces `HAPI-0256: ` is never
  reached
- **AND** the static check pass never asks the worker for UCUM, so checking
  `1 'mg' = 1 'mg'` with a context type passes under both workers and the
  failure is the evaluation's. UNVERIFIED, owed probe `path.quantity.029#02`
  (`check="run"`, over `patient-example.xml`)

#### Scenario: [path.quantity.030] `=` and `!=` raise for every pair of quantities that both have a value, whatever their units

- **WHEN** `=` or `!=` compares two single items that are both quantities and
  both have a `value`, under the server-facing worker
- **THEN** evaluation fails with `HAPI-0274: `, because `doEquals` hands two
  quantities to `qtyEqual` (`ENGINE:2190-2192`), which asks the worker
  (`ENGINE:2265`) after checking only that both values are present
  (`ENGINE:2259-2264`) and **before** it reads any system, code or unit
- **AND** that holds whatever the units are. Observed (`server`):
  - the same UCUM unit: `1 'mg' = 1 'mg'` and `1 'mg' != 2 'mg'`
    (`path.quantity.019#01`, `#03`);
  - commensurable UCUM units: `4.0000 'g' = 4000.0 'mg'`, `1 'L' = 1000 'mL'`,
    `4 'g' = 4040 'mg'`, `60.0 '/min' = 1 '/s'` and the other probes
    `path.quantity.022#04` to `#20`;
  - incommensurable UCUM units: `1 'cm' = 1 's'` and `1 'g' != 1 'm'`
    (`path.quantity.022#01`, `#02`);
  - an unknown unit: `1 'zzz' = 1 'zzz'`, `1 'zzz' = 1 'cm'`,
    `1 'zzz' = 2 'zzz'`, `1 'zzz' != 1 'cm'`, `1 'cm' = 1 'zzz'`
    (`path.quantity.017#01` to `#05`, `path.quantity.019#10`);
  - quantities with no system: `1 year = 1 year` and `1 week = 7 days`
    (`path.quantity.018#10`, `#11`), and the non-UCUM quantities of
    `parameters-quantities-nonucum.xml` (`path.quantity.018#13` to `#15`)
- **AND** so every `=` and `!=` that `path.quantity.001` to `.004`, `.009` to
  `.011`, `.017`, `.018`, `.022` and `.023` state for two valued quantities
  raises under the server-facing worker, the suite's `testQuantity1` to `6`,
  `9` to `11` and `testQuantityUnitComparison` equality cases included
- **AND** the owner's ruling of 2026-11-22 names "two quantities whose units
  differ"; HAPI raises for equal units too, and the ruling's own words, "Do as
  hapi does", govern: Frevo raises for equal units too
- **AND** the rule applies to every item that is a FHIR `Quantity` or a type
  derived from it (`path.quantity.040`), not only to literals

#### Scenario: [path.quantity.031] `~` and `!~` raise for every pair of quantities that both have a value, whatever their units

- **WHEN** `~` or `!~` compares a quantity item with a quantity item, both with
  a `value`, under the server-facing worker, directly or as children of the
  complex items compared
- **THEN** evaluation fails with `HAPI-0274: `: `doEquivalent` hands two
  quantities to `qtyEquivalent` (`ENGINE:2204-2206`), which asks the worker
  (`ENGINE:2338`) after the same value checks (`ENGINE:2332-2337`).
  Observed for `~` (`server`): `1 'mg' ~ 1 'mg'` (`path.quantity.019#02`),
  `1 'cm' ~ 1 's'` (`path.quantity.022#03`), `1 'kg' ~ 1000 'g'`
  (`path.quantity.022#26`), `1 'zzz' ~ 1 'zzz'` and `1 'zzz' ~ 1 'cm'`
  (`path.quantity.017#06`, `#07`), and the non-UCUM quantities
  (`path.quantity.018#16`, `#17`)
- **AND** `!~` runs the same loop as `~` and negates it
  (`opNotEquivalent`, `ENGINE:2385-2405`), so `1 'mg' !~ 1 'mg'`,
  `1 'mg' !~ 2 'mg'` and `1 'cm' !~ 1 's'` fail with `HAPI-0274: `.
  UNVERIFIED, owed probes `path.quantity.031#01` to `#03`
- **AND** the same holds when the quantities are **children** of the items
  compared. When neither item is primitive, `doEquivalent` merges their child
  properties and calls itself on each pair of values (`ENGINE:2228-2250`), so
  a pair of valued `Quantity` children reaches `qtyEquivalent` and the worker
  (`ENGINE:2205-2206`, `:2338`), unless an earlier child pair has already
  answered `false`. Over `parameters-example-quantities.xml`:
  - `Parameters.parameter[2] ~ Parameters.parameter[2]` (the `1 'tablets'`
    unit-text parameter) fails with `HAPI-0274: ` under the server-facing
    worker and is `true` under the suite worker (the unit-text rule,
    `ENGINE:2349-2358`);
  - `Parameters.parameter[0] ~ Parameters.parameter[0]` (value `1`, no unit)
    fails with `HAPI-0274: ` under the server-facing worker and with
    `path.quantity.009`'s `NullPointerException` under the suite worker;
  - `Parameters.parameter[2] !~ Parameters.parameter[2]` fails as the `~`
    form does;
  - and, the converse, `Parameters.parameter[2] = Parameters.parameter[2]` is
    `true` under **both** workers, because `doEquals` compares complex items
    with `Base.compareDeep` (`ENGINE:2199-2200`), which never reaches
    `qtyEqual`. The same holds for `!=`, `|`, `distinct()` and the other
    `doEquals` callers of `path.quantity.039` over complex items.
  The same rule applies to any resource, backbone element or data type that
  holds a valued quantity (`Range`, `Ratio`, `Observation.referenceRange`, a
  whole `Observation`). `Observation ~ Observation` over
  `observation-example.xml` (`185 '[lb_av]'` in `value`) fails with
  `HAPI-0274: ` under the server-facing worker, provided no child pair before
  `value` fails or answers `false` first; under the suite worker it is
  whatever HAPI records. All UNVERIFIED, owed probes `path.quantity.031#04` to
  `#08` under both workers, in the order listed (`#04` and `#05` the two `~`
  cases, `#06` the `!~`, `#07` the `=` converse, `#08` the `Observation`
  case), each graded against HAPI's record for the same worker
- **AND** a pair the suite worker fails on for another reason fails with
  `HAPI-0274: ` instead, because the worker is asked first: `1 'zzz' ~ 1 'cm'`
  fails with `path.quantity.009`'s `NullPointerException` under the suite
  worker and with `HAPI-0274: ` under the server-facing worker
  (`path.quantity.017#07`)

#### Scenario: [path.quantity.032] equality and equivalence that never reach two valued quantities answer as under the suite worker

- **WHEN** `=`, `!=`, `~` or `!~` is evaluated under the server-facing worker
  and evaluation never hands two valued quantities to `qtyEqual` or
  `qtyEquivalent`
- **THEN** the result is the suite worker's, with no failure. Every case below
  is UNVERIFIED and owed as probe `path.quantity.032#nn` in the order listed,
  each under both workers:
  - an empty operand: `1 'mg' = {}` and `{} != 1 'mg'` are empty
    (`ENGINE:2104-2106`, `:2133-2135`); `{} ~ 1 'mg'` is `false` and
    `{} !~ 1 'mg'` is `true` (the sizes differ, `ENGINE:2364-2366`,
    `:2386-2388`) (`#01` to `#04`);
  - collections of different sizes:
    `(1 'mg').combine(2 'mg') = 1 'mg'` is `false`, the same with `!=` is
    `true`, with `~` is `false` and with `!~` is `true` (`ENGINE:2108-2110`,
    `:2137-2139`, `:2364-2366`, `:2386-2388`) (`#05` to `#08`);
  - a quantity against a non-quantity: `1 'mg' = 1` is `false`
    (`Base.compareDeep`, `ENGINE:2199-2200`) and `1 'mg' ~ 1` is `false`
    (`ENGINE:2253-2254`) (`#09`, `#10`);
  - a pair whose values are both absent is `true` under `=` and `~`, and a pair
    with one value absent is empty under `=` and fails under `~` with
    `path.quantity.009`'s `NullPointerException` message
    (`ENGINE:2259-2264`, `:2332-2337`), over the owed input
    `parameters-quantities-novalue.xml` (two quantities with `unit`, `system`
    `http://unitsofmeasure.org` and `code` `mg` and no `value`, and one
    `1 'mg'` quantity) (`#11` to `#14`);
  - a pair decided before the quantities are reached:
    `(1).combine(1 'mg') = (2).combine(1 'mg')` is `false`, because `opEquals`
    stops at the first `false` pair (`ENGINE:2114-2121`), and
    `(2).combine(1 'mg') ~ (1 'mg').combine(3)` is `false` and the same with
    `!~` is `true`, because the left item `2` matches neither right item and
    the loop stops there (`ENGINE:2369-2380`) (`#15` to `#17`);
  - an operation whose operand is never evaluated: `true or (1 'mg' = 1 'mg')`
    is `true`, `false and (1 'mg' = 1 'mg')` is `false` and
    `false implies (1 'mg' = 1 'mg')` is `true` (`preOperate`,
    `ENGINE:1542-1557`), and `iif(false, 1 'mg' = 1 'mg', 'x')` is `'x'`
    (`funcIif`, `ENGINE:5007-5021`) (`#18` to `#21`)
- **AND** the converse also holds and is part of this scenario:
  `(1).combine(1 'mg') != (2).combine(1 'mg')` and
  `(1).combine(1 'mg') = (1).combine(1 'mg')` fail with `HAPI-0274: `,
  because `opNotEquals` stops only at a `true` pair and `opEquals` only at a
  `false` one, so both reach the quantity pair (`ENGINE:2114-2121`,
  `:2143-2150`). UNVERIFIED, owed probes `path.quantity.032#22`, `#23`

#### Scenario: [path.quantity.033] `<` raises when the two `code` lists differ and compares the values when they are equal

- **WHEN** `<` compares two single items whose FHIR type is `Quantity`, under
  the server-facing worker
- **THEN** when their `code` lists differ (`Base.compareDeep` of the `code`
  children, `ENGINE:2438-2440`), evaluation fails with `HAPI-0274: `
  (`ENGINE:2443`). Observed (`server`): `1 'cm' < 1 's'`
  (`path.quantity.015#01`, `path.quantity.019#06`), `6 days < 1 week`
  (`path.quantity.019#04`), `1 'kg' < 2000 'g'`, `4 'g' < 4040 'mg'`,
  `1 'mo' < 30 'd'` (`path.quantity.022#21` to `#25`), `1 'zzz' < 1 'cm'` and
  `1 'cm' < 1 'zzz'` (`path.quantity.017#09`, `#10`), `1 year < 2 'a'`
  (`path.quantity.018#01`, no code on the left, `a` on the right) and the
  non-UCUM pair `path.quantity.018#18`; `1 'cm' < 1 'm'` and
  `1 'kg' < 1 'cm'` (`DEV-0005` confirmation, 2026-11-21)
- **AND** when the `code` lists are equal the values are compared and no worker
  is asked, so the answer is the suite worker's. Observed (`server`, the same
  under `suite`): `1 'cm' < 2 'cm'` is `true` (`path.quantity.019#16`),
  `1 'zzz' < 2 'zzz'` is `true` (`path.quantity.017#08`), `1 year < 2 years`
  is `true` (both lists empty, `path.quantity.018#03`) and the non-UCUM pair
  `path.quantity.018#20` is `true`; `1 'cm' < 1 'cm'` is `false` (`DEV-0005`
  confirmation)
- **AND** a pair the suite worker fails on with the `isPrimitive()`
  `NullPointerException` of `path.quantity.013` fails with `HAPI-0274: `
  instead, because the worker is asked before the canonical decimal is
  dereferenced: `testLessThan/testLessThan33`'s expression over
  `parameters-quantity-unit-text.xml`, and `path.quantity.017#09`, `#10` and
  `path.quantity.018#01`. For `testLessThan33` UNVERIFIED, owed probe
  `path.quantity.033#01`

#### Scenario: [path.quantity.034] `>` and `>=` raise when the two `unit` lists differ and compare the values when they are equal

- **WHEN** `>` or `>=` compares two single items whose FHIR type is
  `Quantity`, under the server-facing worker
- **THEN** when their `unit` lists differ (`Base.compareDeep` of the `unit`
  children, `ENGINE:2485-2487`, `:2583-2585`), evaluation fails with
  `HAPI-0274: ` (`ENGINE:2490`, `:2588`). Observed (`server`):
  `8 days > 1 week` (`path.quantity.019#05`, units `days` and `week`) and
  `1 year > 1 'a'` (`path.quantity.018#02`, unit `year` against none).
  `1 year >= 1 'a'` and `8 days >= 1 week` are UNVERIFIED, owed probes
  `path.quantity.034#01`, `#02`
- **AND** the `unit` element is set only by a calendar-duration literal
  (`1 year`, `2 days`) or by data, never by a quoted-code literal
  (`path.quantity.025`), so two quoted-code literals always have equal (empty)
  `unit` lists, compare by value, and never raise, however their codes differ.
  Observed (`server`, the same under `suite`): `2 'cm' > 1 'cm'` is `true`
  (`path.quantity.019#15`), `1 'kg' > 999 'g'` is `false` and
  `1 'kg' >= 1000 'g'` is `false` (`path.quantity.022#27`, `#28`),
  `2 'zzz' > 1 'cm'` is `true` and `1 'zzz' >= 1 'cm'` is `true`
  (`path.quantity.017#11`, `#12`), the non-UCUM pair `path.quantity.018#19` is
  `false`, and `1 'cm' > 1 's'` is `false` and `1 'cm' >= 1 's'` is `true`
  (`DEV-0005` confirmation)
- **AND** `testGreaterThan/testGreaterThan30` (`path.quantity.013`), whose
  `unit` lists are equal, is `true` under both workers

#### Scenario: [path.quantity.035] `<=` raises when the left `unit` is present and differs from the right one

- **WHEN** `<=` compares two single items whose FHIR type is `Quantity`, under
  the server-facing worker
- **THEN** with `lunit` and `runit` the single `unit` value of each side, or
  none (`ENGINE:2533-2536`):
  - both absent, or equal: the values are compared and no worker is asked.
    Observed (`server`, the same under `suite`): `1 'cm' <= 2 'cm'` is `true`
    (`path.quantity.019#14`), `1 'kg' <= 1000 'g'` is `true`
    (`path.quantity.022#29`), `1 'zzz' <= 2 'cm'` is `true`
    (`path.quantity.017#13`), `1 'cm' <= 1 's'` is `true` (`DEV-0005`
    confirmation), and `testLessOrEqual/testLessOrEqual30` is `true`
    (`path.quantity.013`);
  - the left present and different from the right, the right present or not:
    evaluation fails with `HAPI-0274: ` (`ENGINE:2540`). Observed (`server`):
    `1 year <= 2 'a'` (`path.quantity.018#04`). `2 days <= 1 week` is
    UNVERIFIED, owed probe `path.quantity.035#01`;
  - the left absent and the right present: evaluation fails **before** the
    worker is asked, under both workers, with
    `Cannot invoke "String.equals(Object)" because "lunit" is null`
    (`ENGINE:2537`). Observed: `1 'kg' <= 1 year` and the
    `parameters-example-quantities.xml` pair (`path.quantity.019#17`, `#18`,
    the same under `suite`; `path.compare.014`)

#### Scenario: [path.quantity.036] ordered comparisons that do not reach the unit test answer as under the suite worker

- **WHEN** `<`, `<=`, `>` or `>=` is evaluated under the server-facing worker
  with an empty operand, with an operand of more than one item, or with an
  item whose FHIR type is not exactly `Quantity`
- **THEN** no worker is asked and the result is the suite worker's: an empty
  operand is empty (`ENGINE:2410-2411`, `:2458-2459`, `:2505-2507`,
  `:2555-2557`); two single quantities are required for the quantity branch
  (`ENGINE:2437`, `:2484`, `:2532`, `:2582`), so
  `(1 'mg').combine(2 'mg') < 3 'mg'` is empty and `1 'mg' < 2` is empty
  (neither branch applies, `ENGINE:2454`). UNVERIFIED, owed probes
  `path.quantity.036#01` to `#03` (`{} < 1 'mg'`, then the two above)
- **AND** an item of a type derived from `Quantity` (`Age`, `Count`,
  `Distance`, `Duration`, `SimpleQuantity`, `MoneyQuantity`) has that type
  name, not `Quantity`, so the ordered operators answer empty for it under
  both workers (`path.quantity.040`)

#### Scenario: [path.quantity.037] `*` and `/` of two quantities raise; the size and type checks come first

- **WHEN** `*` or `/` has a single quantity item on each side, under the
  server-facing worker
- **THEN** evaluation fails with `HAPI-0274: ` (`ENGINE:2793`, `:3013`), before
  either operand is converted. Observed (`server`): `2.0 'cm' * 2.0 'm'` and
  `4.0 'g' / 2.0 'm'` (`path.quantity.019#07`, `#08`), `1 'zzz' * 1 'm'`,
  `1 'm' * 1 'zzz'` and `1 'zzz' / 1 'm'` (`path.quantity.017#15` to `#17`),
  the non-UCUM operands of `path.quantity.018#05` to `#08`, `#24`, `#25`, and
  every `*` and `/` of two quantities in `path.quantity.020`, `.021`, `.023`
  and `.024`
- **AND** so does any expression that uses such a product or quotient: its
  members (`(2 'cm' * 1 'm').unit`, `(1 '%' * 1 '1').code`,
  `path.quantity.025#06`, `#07`), its `children()` and `descendants()`
  (`path.quantity.027#17` to `#20`) and its `toString()`
  (`path.quantity.020`)
- **AND** the checks that precede the worker call fail first, under both
  workers, with the suite worker's message: an operand that is not a
  primitive or a quantity, more than one item on either side
  (`ENGINE:2772-2783`, `:2987-2998`), and a quantity against a number:
  `1 'm' * 2`, `1 'm' / 2` and `2 * 1 'm'` fail with the incompatible-types
  message (`path.quantity.021#28` to `#30`, observed, the same under both)
- **AND** `+` and `-` never ask the worker (`opPlus`, `opMinus`,
  `ENGINE:2677-2766`, `:2940-2981`), so every `path.math.*` and
  `path.datetime.*` answer with a quantity operand is the same under both
  workers

#### Scenario: [path.quantity.038] `comparable()` raises only for two different UCUM codes

- **WHEN** `comparable()` is evaluated under the server-facing worker
- **THEN** it fails with `HAPI-0274: ` only when the focus and the argument are
  each one `Quantity`, both systems are `http://unitsofmeasure.org`, both
  codes are present, and the codes differ (`ENGINE:4609-4631`). Observed
  (`server`): `1 'cm'.comparable(1 '[in_i]')` (`path.quantity.019#09`) and
  `1 'zzz'.comparable(1 'cm')` (`path.quantity.017#14`, which is `false` under
  `suite`). So the suite cases `Comparable/Comparable1` to `3`
  (`path.quantity.014`) fail with it; UNVERIFIED, owed probes
  `path.quantity.038#01` to `#03`
- **AND** every other case answers without asking, the same under both
  workers. Observed: equal codes are `true` (`1 'cm'.comparable(2 'cm')`,
  `1 'cm'.comparable(1 'cm')`, `path.quantity.019#11`, `#12`); no system, or
  different systems, or no code are `false` (`1 year.comparable(1 'a')`,
  `2 months.comparable(2 months)`, `1 ''.comparable(1 '1')` and the non-UCUM
  probes: `path.quantity.019#13`, `path.quantity.018#09`, `#12`, `#21` to
  `#23`, `path.quantity.021#40`)

#### Scenario: [path.quantity.039] the collection operations that test equality raise when they compare two valued quantities

- **WHEN** one of the operations that test items with `doEquals` meets two
  valued quantities, under the server-facing worker: `|` and `union()`
  (`doContains`, `ENGINE:2831-2855`, `:5036-5049`), `distinct()` and
  `isDistinct()` (`ENGINE:5659-5681`, `:5313-5335`), `intersect()` and
  `exclude()` (`ENGINE:5062-5085`), `in` and `contains` (`ENGINE:2630-2675`)
- **THEN** evaluation fails with `HAPI-0274: `, because each comparison goes
  through `qtyEqual` (`path.quantity.030`): `1 'mg' | 2 'mg'`,
  `(1 'mg').union(2 'mg')`, `(1 'mg').combine(2 'mg').distinct()`,
  `(1 'mg').combine(2 'mg').isDistinct()`, `(1 'mg').intersect(2 'mg')`,
  `(1 'mg').exclude(2 'mg')`, `1 'mg' in 2 'mg'` and `2 'mg' contains 1 'mg'`
  all fail. UNVERIFIED, owed probes `path.quantity.039#01` to `#08`
- **AND** the same operations answer as under the suite worker when they never
  compare two quantities: `1 'mg' | {}` is the one quantity, because the first
  item of a union is added to an empty result without a comparison;
  `(1 'mg').distinct()` is the one quantity and `(1 'mg').isDistinct()` is
  `true` (a single item, `ENGINE:5660-5662`, `:5314-5319`);
  `1 'mg' in {}` is `false` (`ENGINE:2634-2636`). UNVERIFIED, owed probes
  `path.quantity.039#09` to `#12`
- **AND** `combine()` compares nothing, `subsetOf()` and `supersetOf()`
  compare with `Base.compareDeep` and `repeat()` with `equalsDeep`, not
  `doEquals` (`ENGINE:5051-5060`, `:5337-5381`, `:5280`), so they never ask
  the worker:
  `(1 'mg').combine(2 'mg').count()` is `2`, `(1 'mg').subsetOf(1 'mg')` is
  `true` and `(1 'mg').supersetOf(2 'mg')` is `false` under both workers.
  UNVERIFIED, owed probes `path.quantity.039#13` to `#15`
- **AND** a search-parameter expression whose `|` would join two quantities is
  not evaluated as one expression by HAPI's extractor, which splits on `|`
  first (`BaseSearchParamExtractor.split`, `:1683-1686`); that is
  `add-search-core`'s, not this change's

#### Scenario: [path.quantity.040] quantities from resource data, and types derived from `Quantity`, follow the same rules

- **WHEN** the operands of `path.quantity.030` to `.039` are elements of a
  resource rather than literals, under the server-facing worker
- **THEN** the same rules apply: `Observation.value = Observation.value` and
  `Observation.value ~ Observation.value` over `observation-example.xml`
  (`185 '[lb_av]'`) fail with `HAPI-0274: `, while
  `Observation.value < Observation.value` is `false`, because the `code` lists
  are equal and no worker is asked. UNVERIFIED, owed probes
  `path.quantity.040#01` to `#03`
- **AND** equality and equivalence test `instanceof Quantity`
  (`ENGINE:2191`, `:2205`), which every type derived from `Quantity` passes,
  while the ordered operators test that the FHIR type name is exactly
  `Quantity` (`ENGINE:2437`, `:2484`, `:2532`, `:2582`). So over the owed input
  `parameters-quantities-age.xml` (parameters `a1` and `a2`, each a `valueAge`
  of `1 'a'` with the UCUM system, and `d1`, a `valueDuration` of `1 'a'`;
  `a1` below stands for `Parameters.parameter.where(name = 'a1').value`),
  `a1 = a2`, `a1 ~ a2` and `a1 = d1` fail with `HAPI-0274: `, and `a1 < a2`
  and `a1 <= a2` are empty, under the server-facing worker; under the suite
  worker the first three are `true` and the last two empty. UNVERIFIED, owed
  probes `path.quantity.040#04` to `#08`

#### Scenario: [path.quantity.041] operations that never ask for UCUM are the same under both workers

- **WHEN** an expression is evaluated under the server-facing worker and none
  of its operations reaches a UCUM call site that `path.quantity.030` to
  `.039` list, including `~` and `!~` over complex items whose children hold
  valued quantities (`path.quantity.031`)
- **THEN** its outcome, a result or a failure, is the suite worker's, apart
  from the non-UCUM differences `path.quantity.028` names (`DEV-0026`,
  `DEV-0051`), which this change does not split by worker
- **AND** in particular a quantity literal and its members, `children()` and
  `descendants()` (`path.quantity.021#39`, `#41` to `#45`,
  `path.quantity.025#01` to `#05`, `#10`, `path.quantity.026#01` to `#05`,
  `path.quantity.027#01` to `#16`, `#21` to `#23`), `toString()` of a literal,
  `lowBoundary()`, `highBoundary()` and `precision()` of a quantity
  (`path.boundary.*`), `toQuantity()`, `convertsToQuantity()`, `is` and `as`,
  date arithmetic with a calendar duration, and the static check pass are the
  same under both workers. Every probe outside `path.quantity.*`,
  `path.strictness.005` (`DEV-0026`) and `path.utility.024#01`, `#03`
  (`DEV-0051`) records the same outcome under both of HAPI's workers in
  `hapi-observed.json`
- **AND** HAPI's own JUnit case agrees: `FhirPathEngineR4Test.testComponentCode`
  (`hapi-fhir-validation/src/test/java/org/hl7/fhir/r4/utils/FhirPathEngineR4Test.java:74-88`,
  at `7ab4c7c7`) evaluates `(Observation.component.value.ofType(FHIR.Quantity))`
  through `FhirContext.newFhirPath()`, that is under `HapiWorkerContext`, over
  two components with quantities of system `http://bar`, and expects two
  results with no failure; the same expression over the same two components
  yields two quantities under Frevo's server-facing worker, graded by an
  in-process test that builds the same Observation (tasks.md task 3)
- **AND** this is graded by running every `path.quantity.*` probe under both
  workers on Frevo and comparing each with HAPI's record for the same worker

#### Scenario: [path.quantity.042] the server-facing worker reads no UCUM data

- **WHEN** the engine evaluates under the server-facing worker and no UCUM
  data is available — the file `FREVO_UCUM_ESSENCE` names does not exist,
  and none has been installed
- **THEN** `1 'mg' = 1 'mg'` fails with `HAPI-0274: `, not with a UCUM load
  error, and `1 'cm' < 2 'cm'` is `true`: the server-facing worker never reads
  the file, as `HapiWorkerContext` holds no UCUM service at all
  (`HWC:372-379`; `setUcumService` throws `HAPI-0275: `)
- **WHEN** the same two expressions are evaluated under the suite worker in
  the same process state
- **THEN** `1 'mg' = 1 'mg'` fails with the load error of `path.quantity.016`,
  naming the file, and `1 'cm' < 2 'cm'` is `true`, because equal codes need no
  UCUM data
- **AND** so a server deployment needs no `ucum-essence.xml`, and the UCUM
  data, which may not be modified or embedded (`oracles/PINS.md`), is needed
  only where the suite worker runs
- **AND** this is Frevo's own behaviour with no HAPI counterpart beyond
  `HWC:372-379`; it is graded in-process in `frevo-path`

#### Scenario: [path.quantity.043] the oracle harness runs the suite under the suite worker, and the suite's results are unchanged

- **WHEN** the oracle harness runs the pinned suite (`path.oracle.*`)
- **THEN** every case is evaluated under the suite worker, with the UCUM data
  of `path.quantity.016`, as `FHIRPathTests` evaluates under
  `TestingUtilities.context()`'s worker
  (`org.hl7.fhir.r4/src/main/java/org/hl7/fhir/r4/test/utils/TestingUtilities.java:89`)
- **AND** every case's status is the one it had before this change: the
  `testQuantity`, `testQuantityUnitComparison`, `Comparable`, `testLessThan`,
  `testLessOrEqual`, `testGreaterThan`, `testGreatorOrEqual`, `testMultiply`
  and `testDivide` cases keep the statuses `path.oracle.012` grades against
  `oracles/fhirpath/hapi-8.12.0-results.json`, and the pass rate is unchanged
- **AND** an oracle run under the server-facing worker is not a run of the
  suite and is not graded by `path.oracle.012`
