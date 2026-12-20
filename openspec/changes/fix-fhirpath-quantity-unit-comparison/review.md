CHANGES_REQUESTED

Re-review at `29b9fcf`, against the same sources and
`harness/fhirpath-compare/differential/hapi-observed.json`. Findings 1 and 2 of
the previous review are resolved:

- `path.quantity.031` now covers `~`/`!~` over complex items. It names owed
  probes `#04` to `#08` and states the `=` converse through `compareDeep`.
  This matches `FHIRPathEngine.java:2199-2200` and `:2228-2250`. `!~` reaches
  the same recursion through `opNotEquivalent`.
- The worker split is scoped to the UCUM call sites (requirement text,
  `.028`, `.041`). `DEV-0026` is amended. `DEV-0051` is proposed for
  `path.utility.024#01`, `#03`, and it is held back for the owner in task 11.
  `DEV-0051` is unused in `docs/deviations.md`, whose highest entry is
  `DEV-0050`. `add-terminology-operations` exists in `tasks/graph.yaml`.

Finding 3 introduced a contradiction, so one finding remains.

1. **The exception-class grading conflicts with `.029`'s claim about every
   other failure.** `.029` says the `HAPI-0274: ` error is "distinct from the
   `FHIRException`-class errors (`PathEngineException`, `FHIRLexerException`)
   every other evaluation failure of the engine reports". design.md
   section 6 and task 2 then compare the `exception` field "for every
   `path.quantity.*` probe whose HAPI outcome is a failure".
   `hapi-observed.json` shows that many of those failures are not
   `FHIRException`-class:

   | Worker | Exception | Probes | Includes |
   |---|---|---|---|
   | suite | `java.lang.NullPointerException` | 24 | the `qtyEquivalent` unboxing (`.009`, `.012`, `.017#07`, `.018#17`); `isPrimitive()` (`.013`, `.017#09`, `#10`, `.018#01`, `#02`, `#04`, `#18`); `Pair.getValue()` / `getCode()` (`.018#05`-`#08`, `#24`, `#25`, `.021#38`) |
   | suite | `java.lang.NumberFormatException` | 9 | `.024` |
   | server | `java.lang.NullPointerException` | 2 | the `lunit` failure (`.019#17`, `#18`, `.035`) |

   Under the grading as written, Frevo would have to report those Java
   classes for those cases, but no scenario says so, and `.029` says the
   opposite. Either an implementer follows `.029`, and the differential
   disagrees on 35 probes, or they invent class names the spec does not
   state.

   Fix, one of:
   - (a) Restrict the class comparison to the `HAPI-0274: ` outcomes, and
     correct `.029`'s wording to "distinct from every other failure kind".
   - (b) Keep the comparison for all failures. Then state the class
     (`java.lang.NullPointerException`, `java.lang.NumberFormatException`)
     in each scenario that states those messages (`.009`, `.012`, `.013`,
     `.017`, `.018`, `.021`, `.024`, `.026`, `.035`), and correct `.029`'s
     wording to match.

   Whichever you choose, apply it the same way in design.md section 6,
   task 2 and `.029`.

No other new problems were found. The rest of the earlier review's checks
still hold.
