APPROVED

Fourteenth review, at `7f6e490` over `3e2a688` (2026-12-18). Only approval
status changed, and the delta's behaviour did not.

- **The `DEV-0032` extension.** The scenario text of config.relaxed.007 and
  config.args.014 is the same apart from approval status: two relaxed
  spellings in one source still fail, and HAPI still starts with its
  `HashSet` pick. `docs/deviations.md` now lists `config.args.014` under
  Scenario IDs. Its added HAPI, Chosen behaviour and Reviewed text matches
  `register-entries.md` word for word. proposal.md row 10, design.md section
  3.4, spec.md and tasks.md task 23 all say the same thing.
  `harness/scripts/check-registries.sh` reports "registers agree".
- **GAP-0001, config.oracle.002 and config.placeholder.016.**
  - The new AND clause names exactly one case, `config.placeholder.016-d`, and
    so does `docs/known-gaps.md`. `KNOWN_NONDETERMINISTIC` in
    `tests/oracle.rs`, which `self_test_two_runs_are_identical` asserts
    `differing` equals, holds the same single case. The test is not weakened:
    a different case differing fails it, and so does 016-d becoming stable.
  - The added clause in config.placeholder.016 adds no expectation: 016-d
    stays graded by `placeholder.rs:331`.
  - "Standard error is not compared" in that clause means the trace. The
    harness still compares the JVM notices (`jvm_notices`, as for every case),
    which is what GAP-0001 says. The two texts agree.
- **Tasks.** Task 27 is now ticked.
- **Note, not a finding:** `tests/args.rs:204` and `tests/relaxed.rs:121`
  still say the extension is "awaiting the owner's confirmation". These are
  stale comments in tests, outside this file's scope, and they change no
  behaviour. Correct them on the next pass over those files.

---

Thirteenth review: the two delta edits made since `94f1cb5`, both checked against
the record.

- **config.error.011, the failing application-name read.** The record of case
  `config.error.011-b` (`spring.application.name: ${nope}` beside
  `hapi.fhir.default_page_size: abc`) shows HAPI failing on the name, not on the
  page size. The output is the run-failed form, with `<pid>` and the
  `[${nope}] ` field, no `WARN` or `INFO` line, and the single exception line
  `PlaceholderResolutionException: Could not resolve placeholder 'nope' in value
  "${nope}"`. That is exactly what the new clause says.
- **config.read.010, recorded versus source-derived.** The clause now says which
  parts are recorded and which are read from the source, and both claims hold:
  - The failures are recorded. Cases `-c` and `-d` show the real `Application`
    failing with F-18, and the probe failing on the placeholder, so the record
    has no HAPI document for these cases.
  - The document value is source-derived. The read `scheduling_disabled` is
    `null` and the gate is `false`, from hapi-fhir `7ab4c7c7`
    `BaseSchedulerServiceImpl.java`: `:67` defines the key and `:319` is its only
    read.
- **The `!!timestamp` zone.** The record of config.yaml.024-e prints `"Sat Dec
  15 02:59:43 GMT 2001"`. The delta never says UTC anywhere; config.coerce.037
  says only "its `Date.toString()`", which is correct.

---

Twelfth review, at `94f1cb5` over `5644c83`. The eleventh review's four
findings are resolved.

1. **config.error.012's bean order.** The order clause now puts `cqlProperties`
   before `cqlTerminologyProperties`. The `BEAN_ORDER` fix is owed by task 31.
2. **Record counts and section 7.**
   - config.oracle.001, design.md and proposal.md state 89 failures in 799
     cases, against 425 that start. That agrees with `tests/oracle.rs:154`.
   - I cross-checked the section 7 table against `application_failures`. All 89
     cases are listed, and the 23 marked † are exactly the new ones.
   - The 23 new cases are F-7 (2), F-9 (2), F-11 (1), F-20 (12), F-21 (2),
     F-22 (1), F-23 (1) and F-24 (2).
   - **F-24 is right to be in scope.** In config.gate.026-c and -d, the second,
     strict resolution of `custom-bean-packages` is a configuration-layer read
     that the probe does not make. The record shows `Failed to process import
     candidates … FhirServerConfigR4` (-c) and `Failed to parse configuration class
     [ca.uhn.fhir.jpa.starter.Application]` (-d). config.gate.026 states both
     texts, and config.oracle.001 grades them on the `"application"` member.
   - F-21 and F-22 are wiring failures, correctly assigned.
3. **The two clauses with no recordable input.** U+0000 is dropped from
   config.placeholder.018, and the unmapped-failure clause from config.yaml.017.
   Both are kept as notes in design.md, not as scenarios.
4. **Task 33.** It is ticked, with pointers to the code.

**One note, not a finding.** F-23 (config.placeholder.017-c) is assigned to
`add-observability` "as proposed, to be confirmed by the owner". The entry for
that confirmation is not yet in `tasks/blockers.md`, and it should be, so that the
owner sees it. The case is graded on the probe's document either way, so the
differential gate is not affected.

---

Eleventh review of `add-config-application-yaml`, at `5644c83` over `639ae81`.
I reviewed `git diff 639ae81 -- openspec/changes/add-config-application-yaml`
(the twelve corrected clauses, tasks 32 and 33). I checked it against:
- `harness/config-roundtrip/hapi-8.12.0-results.json` (799 cases), case by case,
  together with each case's inputs under `cases/`;
- `tasks/blockers.md`, entry "task 27 findings";
- `crates/frevo-config/src`.

## The twelve corrected clauses

Eleven match the record exactly:

| Clause | Record |
|---|---|
| config.source.034 | `Range [0, -1) out of bounds for length 4` (034-c) |
| config.source.038 | `'classpath*:/conf/application.yaml'`, `'file:./conf/*x/application.yaml'` (038-c, -d) |
| config.source.039 | `a,b,a` gives `1`; `classpath:/x.yaml,y,file:/app/extra-classes/x.yaml` gives `9` |
| config.env.016 | `Origin: System Environment Property "--hapi.fhir.default_page_size"` (016-c) |
| config.error.013 | `INFO` line in 008-cdshooks, 008-cr and read.007-c; none in read.007-b, -d |
| config.gate.026 | `Failed to process import candidates … FhirServerConfigR4` (-c); `Failed to parse configuration class [ca.uhn.fhir.jpa.starter.Application]` (-d) |
| config.object.006 | 006-d fails as config.gate.005 does; 006-e is accepted |
| config.placeholder.017 | the profile-validation failure (`-`, `-b`, `-d`, `-e`); `["${nope}"]` and the others with validation off (`-f` to `-i`); `-c` accepted |
| config.profile.022 | `Invalid profile expression []: must contain text` (022-c) |
| config.profile.023 | 023-c starts with `["-x"]` |
| config.read.010 | `custom-bean-packages` fails as gate.026-d (plain, `-b`); `scheduling_disabled` fails as F-18 (`-c`, `-d`) |

The twelfth, config.error.012's corrected AND clause (the `cqlProperties` bean
name and the description), is also exact. It makes the scenario contradict
itself, though: see finding 1.

**Task 32**'s text is right. It now skips only `scheduling_disabled` and cites item
12.

## Findings

1. **config.error.012's order clause contradicts its corrected example.**
   - **The order clause.** The THEN clause orders the beans `… cqlData,
     cqlTerminologyProperties, cqlProperties, …`.
   - **The example.** `hapi.fhir.cr.cql.terminology.code_lookup_mode: Bogus` is
     bound by both of those beans with the same type:
     - `CqlTerminologyProperties.setCodeLookupMode(CODE_LOOKUP_MODE)` at prefix
       `hapi.fhir.cr.cql.terminology`;
     - `CqlProperties.terminology`, a `TerminologySettings`.

     With `ignoreInvalidFields=false`, whichever bean is created first fails. The
     record has `cqlProperties` (the `WARN` line of config.error.012). So
     `cqlProperties` is created before `cqlTerminologyProperties`, and the order
     list is wrong. The record does pair `cqlTerminologyProperties` with nothing:
     config.unknown.008-c is its only failure.
   - **The code.** `crates/frevo-config/src/binder/mod.rs:876-885` (`BEAN_ORDER`)
     uses the same wrong order. Frevo will report `cqlTerminologyProperties`, and
     `tests/error.rs` `which_properties_bean_fails_first` expects `cqlProperties`.
   - **Fix.** Put `cqlProperties` before `cqlTerminologyProperties` in the clause,
     and add the `BEAN_ORDER` fix to task 31.

2. **The record has 89 `application_failures` in 799 cases. The delta still
   states and classifies 66 of 453.**
   - **Stale counts.**
     - config.oracle.001 says "66 cases in the record of 453, against 274 that
       start". `tests/oracle.rs:154` asserts `(799, 425, 89)`.
     - design.md section 7 (lines 140-152, 588 and 629) says 66, and so does
       proposal.md "Out of scope".
   - **Unclassified failures.** Section 7's F-1 to F-20 table does not classify
     the 23 new failures. The owner rule of 2026-11-23 needs each group classified
     as wiring or subsystem, with its owning change. Most of the 23 fall into
     existing groups:
     - F-20: object.006, -b, -c, -e; collection.007-b, -c; gate.025-b;
       placeholder.014-b; and others.
     - F-9: coerce.028-k, coerce.035.
     - F-7: coerce.030-i, coerce.032.
     - F-11: coerce.036-h.

     These would only need listing. Three groups are new:
     - **config.coerce.034 and -b**: `NullPointerException: Cannot invoke
       "java.lang.Integer.intValue()" because "nextInt" is null`, and a bare
       `NullPointerException`. The `[1, null, 2]` prefetch list fails in wiring.
     - **config.placeholder.018**: `URISyntaxException: Illegal character in path
       at index 1: ${x}`. `custom_content_path` becomes the literal `${x}`.
     - **config.placeholder.017-c**: `HealthEndpointAutoConfiguration` →
       `CloudFoundryEndpointExposureOutcomeContributor` →
       `PlaceholderResolutionException: Could not resolve placeholder 'nope'`.
       Actuator reads `spring.main.cloud-platform` strictly.

     The third is a strict placeholder read of a configuration value. That is the
     kind of failure config.read.007 reproduces, so it needs an explicit decision:
     either it is an actuator wiring failure owned by `add-observability`, or the
     configuration layer reproduces it. The decision must be made before
     config.placeholder.017's "accepted by the configuration layer" can stand.
   - **Fix.** Update config.oracle.001, design.md section 7 and proposal.md to the
     record, classify the three new groups, and list the new cases in the existing
     groups.

3. **Rulings on the two clauses with no recordable input.**
   - **config.placeholder.018, U+0000: drop it.** The value can reach HAPI only
     as a `-D` token of an option variable. Neither an environment variable nor an
     argument can hold NUL, so the input cannot be made for HAPI or for Frevo. It
     is not a behaviour anyone can observe, and a scenario must have a test. The
     two-units clause stays: it is recordable. If design.md wants the
     `AbstractPropertyResolver.java:369-371` text, it may keep it as a
     source-derived note, not as a THEN clause.
   - **config.yaml.017, "an unmapped parser failure": drop it from the scenario.**
     It names no input, and the record has no YAML failure that lacks a mapping.
     A THEN clause no test can drive is untestable. Keep it as an implementation
     note in design.md section 4. `DEV-0038`'s text is the owner's and may stay as
     it is. The scenario keeps its U+0085/U+2028/U+2029 and long-line clauses,
     which are recordable.

4. **Task 33 is already implemented. Tick it with a pointer to the code, or
   remove it.**
   - `src/config_data/mod.rs:469-491` already runs `process_imports(None)`
     (`processInitial`) and only then binds `spring.main.cloud-platform` over
     every contributor, with the inactive-source check (`check_inactive`,
     `unwrap_inactive`).
   - The fallback reads `self.environment.get_property`, which holds the initial
     sources only.
   - `CloudPlatform::deduce` and `is_detected` (`src/config_data/profiles.rs:645-695`)
     port `deduceCloudPlatform` and `getActive`: Cloud Foundry, Heroku, SAP, Nomad
     and Azure are detected from every initial source, Kubernetes from the
     system environment only.

   That is what task 33 asks for. Left unticked, it asks an implementer to redo
   code that already passes the config.profile.019 tests.
