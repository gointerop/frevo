APPROVED

Tenth review, at `639ae81` over `0544fe9`. The ninth review's one finding is
resolved:
- config.args.014's two-spellings clause now carries the "awaits the owner's
confirmation … not an approved deviation" marker, worded like config.relaxed.007's.
- register-entries.md says that `DEV-0031` and `DEV-0037` are applied in
`docs/deviations.md`, that `DEV-0032` is at its approved scope, and that the
extension is the only open item.

The artifacts now agree on the pending status. Nothing else changed. The ninth
review follows for the record.

---


Ninth review of `add-config-application-yaml`, at `0544fe9` over `cc973d0`. I
re-checked the six findings of the eighth review and read
`git diff cc973d0..HEAD`: the delta, design.md, spec.md, tasks.md,
register-entries.md and `docs/deviations.md`. I also checked the new claims
against the pinned SnakeYAML and Spring Boot sources and against the runs on the
pinned image recorded in the eighth review.

## The eighth review's findings

1. **`\<TAB>`: resolved.**
   - config.yaml.020's accepted list now equals SnakeYAML's `ESCAPE_REPLACEMENTS`
     and `ESCAPE_CODES`.
   - `\<TAB>` is refused with `found unknown escape character <TAB>(9)` and the
     tab's mark, as the image printed.
   - Task 30 says the same.
2. **`spring.main.cloud-platform`: resolved.**
   - config.profile.019 states that the value is bound after the defaults and
     their imports, over every contributor, so a plain document enforces the
     platform.
   - It states that detection reads only the initial sources, and that a `foo` in
     a file leaves detection on.
   - It states the per-platform detection sources (`--DYNO=1`,
     `-DDYNO=1`; Kubernetes from the environment only).
   - All of this matches `ConfigDataEnvironment.java:238-240`,
     `ConfigDataActivationContext.java:58-64` and `CloudPlatform.java:178-180`,
     and the two image runs.
   - Task 27 owes the cases, and the new task 33 owes the code. design.md
     section 3.2 agrees.
3. **`-Djava.class.path`: resolved.**
   - config.args.013 now names only `java.home`, with the
     `ExceptionInInitializerError` and `NoSuchFileException` texts.
   - The `java.class.path` case is graded by equality under config.source.040.
   - `DEV-0037`'s HAPI paragraph in `docs/deviations.md` is corrected to match.
4. **`.xml` under optional and directory locations: resolved.**
   - config.source.041 covers `./application.xml`, `./config/application.xml`, a
     profile `.xml` and `optional:x.xml`. Frevo ignores each one and HAPI loads it.
   - It also covers `conf/application.xml` under a mandatory `file:./conf/`, where
     Frevo fails. The text agrees with `resolver.rs:493-495`.
   - It cites `DEV-0031`, which now lists the ID. Task 27 lists the five cases.
5. **`DEV-0032`: the scope is resolved, the HAPI wording is resolved, but the
   pending status is not stated consistently** (finding 1 below).
   - `docs/deviations.md` is back at the 2026-11-22 approved scope and lists
     config.relaxed.007 only.
   - config.relaxed.007 now describes HAPI correctly: no exception, the
     `HashSet`-first spelling's value, and the oracle records HAPI's pick.
   - config.relaxed.007 marks the extension as awaiting the owner, and so does the
     table in spec.md.
6. **Nesting depth: resolved.**
   - config.yaml.025 states the boundary in nodes, and gives examples that load
     and examples that fail.
   - I checked them against `Composer.java:402-405`. 51 flow sequences ending in
     `[]` load and 52 fail. 51 nested mappings fail. 50 nested mappings holding
     `a: 1` load.

## Findings

1. **The pending `DEV-0032` extension and the state of `docs/deviations.md` are
   not stated the same way everywhere.**
   - **config.args.014 cites the extension as if it were approved.** Its
     second-last AND clause ("two relaxed spellings in one source fail as
     config.relaxed.007 does (`DEV-0032`)") is the extension. That is how the
     spec.md table classes it. But the clause has no "awaiting the owner's
     confirmation" marker, and `DEV-0032`'s `Scenario IDs` no longer list
     config.args.014.
     - As written, a test of config.args.014 would cite `DEV-0032` for a
       behaviour the entry does not cover.
     - Mark the clause as config.relaxed.007's last clause is marked: "extension
       awaiting the owner's confirmation; until it is confirmed it is not an
       approved deviation".
   - **register-entries.md's opening paragraph describes a register that no longer
     exists.**
     - It says `docs/deviations.md` "already carries an extended `DEV-0032` whose
       `Reviewed:` line … records no owner approval … it should be replaced …
       or reverted". The entry has already been reverted.
     - It presents the `DEV-0031` changes (config.source.041 in the
       `Scenario IDs`, the 2026-12-16 `Reviewed:` note) and the `DEV-0037`
       correction as proposals "not yet confirmed". Both are already applied in
       `docs/deviations.md`. The applied `DEV-0031` `Reviewed:` wording also
       differs slightly from the proposed one.
     - Restate the section so that the `DEV-0032` extension is the only open
       item, and say that the `DEV-0031` and `DEV-0037` corrections are applied.
       As it stands, a coordinator following it would try to replace or revert
       text that has already changed.

No other new claim is wrong. Once these two places agree, I would approve.
