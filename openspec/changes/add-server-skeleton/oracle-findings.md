# Oracle findings: add-server-skeleton

Written by the oracle-builder (tasks 1 to 3). Each finding is a place where the
HAPI 8.12.0 record (`harness/server-probe/hapi-8.12.0-results.json`,
`harness/config-roundtrip/hapi-8.12.0-results.json`) contradicts or refines the
spec delta. The spec is not edited here: per server.start.020 and
design.md section 9, where the record differs, the record wins and the
scenario is corrected by the proposer. The tests grade against the record, so
none of them encodes the spec text below where it disagrees.

| # | Scenario | Spec says | HAPI 8.12.0 records |
|---|---|---|---|
| O-1 | server.metadata.007 | `date` is the instant of generation, millisecond precision, `+00:00` offset, unless the image supplies a manifest `Build-Time` | `date` is the constant `2026-10-02T19:32:18Z`: identical in two generations 61 s apart (case `server.metadata.007-a`), second precision and `Z`, not `+00:00`. The "Build-Time" branch applies; the scenario should name the form (seconds, `Z`) Frevo writes its own build time in. |
| O-2 | server.metadata.014 | the OperationDefinition entry has `supportedProfile` | No `supportedProfile` member at all (cases `-a`, `-b`): the R4 core package has no non-base resource-kind StructureDefinition on OperationDefinition, and HAPI omits the empty list. The scenario should say "absent when the list is empty". |
| O-3 | server.start.003 | an integer outside `-1` to `65535` fails to start; cases `-d` (`70000`) and `-e` (`-2`) | `70000` fails (`port out of range:70000`). `-2` **starts**: Tomcat logs `Tomcat initialized with port 0 (http)` then `Tomcat started on port -1 (http)`, so no socket is bound and the process keeps running, exactly as for `-1`. Only values above `65535` fail; every negative value behaves as `-1`. |
| O-4 | server.start.008, server.start.025 | `web-application-type: none` starts with no listener and keeps running (008-a); with F-1/F-3/F-18/F-20 it fails with that failure's lines without the web-server wrapper (025) | With the packaged configuration `none` **fails to start** (exit 1): `Parameter 1 of constructor in ca.uhn.fhir.jpa.starter.validation.VersionedUrlFallbackConfig required a bean of type 'org.hl7.fhir.common.hapi.validation.support.ValidationSupportChain' that could not be found.` (WARN line from `s.c.a.AnnotationConfigApplicationContext`). 025-a (F-1) and 025-b (F-3) record that same failure, not the owned one; 025-c (F-18) records `Parameter 4 of method entityManagerFactory in ... StarterJpaConfig required a bean of type 'ca.uhn.fhir.context.FhirContext'`; 025-d (F-20) records an `UnsatisfiedDependencyException`. There is no "runs with no listener" outcome for `none`. |
| O-5 | server.start.008 (oracle) | case `-c` (`servlet`) is recordable by config-roundtrip | The non-web probe runner cannot run with `web-application-type: servlet` (the probe exits 1 with no servlet container), while the Application starts normally. The runner records the Application outcome anyway (`runner_disagreements: ["server.start.008-c"]`); config.oracle.001's invariant "a probe-runner case exits 0" now has this one documented exception. |

## Observations that agree with the spec but are worth stating

- An echoed `X-Request-ID` is written with the lower-case name `x-request-id`;
  a generated one as `X-Request-ID`. Header-name case is not compared
  (`header_name_case`), so this is recorded only.
- server.address.008: `X-Forwarded-Proto: https, http` (not every part
  `https`) gives `http` and port 80, so `Content-Location` is
  `http://localhost/fhir/...`, as the scenario's "for a comma-separated value,
  when every part does" rule predicts.
- server.listen.009: with the default graceful shutdown an in-flight request
  is answered (`400`) and the process exits `143` about 5 s after `SIGTERM`.
- Every literal `HAPI-nnnn` message the spec quotes occurs verbatim in a record.

## Harness defects found and fixed while recording

- Both runners counted the trailing empty element of `docker logs` output as a
  line, so the first line a request wrote was taken for already seen and its
  access line was lost (most second and later requests recorded no access
  line). Fixed in `harness/server-probe/run.py` (`Server.stdout_lines`) and
  `harness/config-roundtrip/run.py` (`complete_lines_of`); records re-taken.
- The probe's `unregisterProviders` left the server-level bindings
  (transaction, system history, system operations) in place; the probe now
  removes them, so the probe serves only what this change wires.
- The probe self-test (server.oracle.001) found the per-request values of
  HAPI's HTML response page; rule `highlighter_page` masks exactly those three
  values, on the two DEV-0039 cases only.
