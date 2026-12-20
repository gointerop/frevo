APPROVED

Third review, at `54ee131`. The last finding (exception-class grading against
`.029`'s claim about other failures) is resolved by option (a). Exactly the
238 `HAPI-0274: ` outcomes now have their `exception` field compared
(`java.lang.UnsupportedOperationException`). `.029`, design.md sections 4 and
6, and task 2 say the same thing. The 24 + 2 `NullPointerException` and 9
`NumberFormatException` failures named in `hapi-observed.json` are explicitly
not class-graded. Their messages are still graded by their scenarios.

Findings 1 and 2 of the first review stay resolved:
- `~`/`!~` over complex items is covered (`.031#04` to `#08`), with the
  `compareDeep` converse for `=`.
- The worker split is limited to the UCUM call sites, with `DEV-0026`
  amended and `DEV-0051` proposed and held back for the owner.

The earlier checks also still hold: operator raise points and ordering,
short-circuits, the static check, scenario IDs `.028` to `.043`, the register
rewrites, and an owed probe for every UNVERIFIED item.

One condition carries into implementation, as tasks.md already states. Each
owed probe (`.015#02` to `#08`, `.029` to `.040`) must record the outcome its
scenario states before the scenario's code is written. Where a probe records
something else, the probe wins and the scenario returns to the proposer.
