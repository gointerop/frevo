## ADDED Requirements

### Requirement: An over-limit form body is swallowed after the answer

When the container does not read a form body because its `Content-Length` is over `max-http-form-post-size`, the server SHALL answer as usual and read and discard the body after it, until the body ends or more than 2 MiB have been discarded (counted from zero), except that a request carrying `Expect` is not swallowed, so that the answer HAPI gives is delivered and not replaced by a connection reset.

#### Scenario: [server.params.010] the answer to an over-limit form body is delivered

- **WHEN** `POST /fhir/_history` carries
  `Content-Type: application/x-www-form-urlencoded`, `Content-Length: 2097153`
  and a body of that many bytes (one over `max-http-form-post-size`), and the
  client writes the whole body before it reads
- **THEN** every attempt gets the answer of record `server.params.005-f`:
  `400`, `Content-Type: application/fhir+json;charset=UTF-8`, an
  `OperationOutcome` with `code` `not-supported` and diagnostics
  `...with parameters [[]]`, never a reset connection
- **AND** oracle: server-probe, case `server.params.005-f`
  (server.oracle.001), sent to 30 fresh processes by `tests/body_swallow.rs`
- **AND** UNVERIFIED, not recorded (`DEBT-0044`): chunked bodies, a partial
  or stalled body, a request carrying `Expect`, and a body over 2 MiB
  beyond what is read; the 10 s idle limit of the swallow is Frevo's own
