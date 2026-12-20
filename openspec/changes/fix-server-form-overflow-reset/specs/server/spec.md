## ADDED Requirements

### Requirement: An over-limit form body is swallowed

When the container does not read a form body because it is over `max-http-form-post-size`, the server SHALL read and discard the body, up to 2 MiB, before the exchange ends, so that the answer HAPI gives is delivered and not replaced by a connection reset. A request carrying `Expect` is not read, so no `100 Continue` is sent.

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
  (server.oracle.001), repeated 30 times by
  `tests/body_swallow.rs`
- **AND** a body over the swallow size is read only that far, and a request
  carrying `Expect` is not read, as Tomcat does (UNVERIFIED against HAPI,
  Tomcat 10.1 `Http11Processor`/`IdentityInputFilter`; not recorded)
