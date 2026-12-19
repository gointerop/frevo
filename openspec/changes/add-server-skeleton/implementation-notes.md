# Implementation notes: add-server-skeleton

Findings of the implementers that the spec does not cover. Each goes to the
proposer/oracle-builder before the change is archived.

## Task 4 (f994b0f)

1. Order of config-layer failures against `spring.main` binding: HAPI binds
   `spring.main` in `prepareEnvironment`, before `AppProperties` binds in the
   refresh, so a file with both failures shows the `spring.main` one first.
   The spec (server.start.001, .020) says config-layer failures first. No case
   records the pair: oracle-builder to record, proposer to correct.
2. JDK behaviour approximated without an oracle (candidates for DEV entries
   or recorded cases): charset list hand-written (not JDK 21
   `availableCharsets()`); `Map<Locale, Charset>` keys not validated as
   Locales; `DataSize` overflow messages approximate; legacy IPv4 literal
   forms not reproduced; `server.port` with converter-not-found (boolean) not
   treated as F-17.
3. design.md section 5 wants the `ServerProperties` tables unit-tested
   against the probe's `properties` dump of those classes; the record dumps
   only the nine starter beans. Oracle-builder to record the dump.
4. Task 4 box stays unticked until the later-task cases (003-a/-f, 004-a,
   006-e, 007-e headers; 003-g and 015-a..d in task 5) pass.
