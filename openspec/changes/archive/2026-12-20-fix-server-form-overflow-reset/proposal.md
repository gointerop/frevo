# fix-server-form-overflow-reset

## Why

The differential case `server.params.005-f` (a `POST /fhir/_history` with a form
body of 2097153 bytes) fails intermittently, on `main` too: Frevo's side records
`{"transport_error":true}` where HAPI 8.12.0 answers `400` with an
`OperationOutcome` (`not-supported`). Reproduced in Docker at 9034e1c: 5 of 20
runs of the filtered test.

Cause (design.md section 1): the body is declared over the form limit, so
`Pipeline::serve` does not read it; the request is answered with the body
unread and the connection closed, and the client's still-unsent body turns the
close into a reset that can discard the answer. Tomcat swallows the unread rest
of a body (up to `maxSwallowSize`, 2 MB) before it ends the exchange.

## What changes

`crates/frevo-server` answers a `Content-Length` form body declared over the
limit as today, and reads and discards that body, up to 2 MiB, after the answer
(in a spawned task), as Tomcat does. The answer is unchanged; it is now always
delivered (`server.params.010`). Chunked bodies, `Expect`, partial bodies,
wider swallowing and `server.tomcat.max-swallow-size` are unrecorded and go to
`DEBT-0044` (proposed); a `DEV-0047` amendment is proposed to the owner
(register-entries.md).

No deviation and no known gap: Frevo matches the answer `server.params.005`
already requires. Tests and oracle are untouched.

## ADDED Requirements

See `specs/server/spec.md`.

## Performance

Only the over-limit branch of a form `POST` changes; no read, search or ingest
path. Budget: no change on any bench workload; the swallow streams, bounded at
2 MiB, without buffering.
