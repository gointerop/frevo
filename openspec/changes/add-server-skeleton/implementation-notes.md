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

## Task 5 (66bee68)

1. server.start.011 (SSL): rule says "other than the Spring default" but
   `Ssl.enabled` defaults true; implemented as "SSL is on" (refusal names
   `server.ssl.enabled`, else `key-store`, else `certificate`). Other
   `server.ssl.*` keys without key store are not refused; HAPI unrecorded.
2. server.start.011: the `'<value>'` shown is the configured text after
   placeholders (`framework`, not `FRAMEWORK`); check order within .011 is
   the scenario's listing order; `max-http-request-header-size` compared by
   byte count against 8 KB. Unrecorded.
3. server.start.018/.019: a null `hapi.fhir.logger` bean (HAPI NPE) not covered.
4. server.start.012/.013/.024: null elements in class lists and an empty
   `spring.main.sources` entry not covered.
5. server.start.015: several version gates on at once: first in
   `FhirVersionEnum` order taken; not covered.
6. `none` never runs the binary; design's "no listener" wording is dead.
7. Remaining red after task 5 and their owners: header-only differences on
   `/fhir/metadata` (tasks 9, 14, 16); 005-c/d/g and listen.005-a (task 7);
   023-a/b/c (7, 9, 10, 11). start_020 stays red until task 7.
