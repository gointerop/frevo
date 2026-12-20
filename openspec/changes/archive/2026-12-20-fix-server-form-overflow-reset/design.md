# Design — fix-server-form-overflow-reset

## 1. The cause

`server.params.005-f` posts a form body with `Content-Length: 2097153`. In
`Pipeline::serve` (`BodyUse::ContainerForm`), `params::container_reads_form` is
false for a declared length over `MAX_FORM_POST_SIZE`, so the arm
`_ => (Body::ContainerForm(None), body)` runs: the body is not read and is
handed on to the handler, which never reads it. The request is answered and
dropped with the body unread. hyper then closes the connection (it cannot reuse
it) while the client is still writing; closing a socket that holds unread
received data sends a TCP reset, which can discard the answer before the client
reads it. Which one the client sees depends on timing: 5 of 20 runs fail (Docker,
9034e1c). (A chunked or undeclared-length body goes through
`to_bytes(body, MAX_FORM_POST_SIZE)`, which drops its tail the same way.)

Tomcat's `Http11Processor` swallows the unread rest of a request body, up to
`maxSwallowSize` (2 MB default), before it ends the exchange; HAPI's answer
is therefore delivered.

## 2. The fix

Tomcat answers first and swallows afterwards (`Http11InputBuffer.endRequest`,
`IdentityInputFilter.end`): the answer is never delayed by the client's
remaining body. Frevo does the same. In the arm of `Pipeline::serve` that does
not read a body declared over `MAX_FORM_POST_SIZE`, the unread `Body` is handed
to a spawned task, `params::swallow`, which polls its frames
(`axum::body::HttpBody::poll_frame`; no new dependency) and discards them until
the body ends or more than `MAX_SWALLOW_SIZE` (2 MiB) bytes were discarded
(counted from zero, so the 2 MiB + 1 bytes of `005-f` are all consumed), or a
10 s idle timeout passes (a stalled client holds neither the answer nor the
server). The handler gets an empty body. A body larger than the bound is left
unread beyond it; hyper closes the connection then, as Tomcat does.

A request carrying `Expect` is left as it is today (not swallowed).

## 3. Scope

Only a `Content-Length` form body declared over the limit (the framing of
`005-f`) is in scope and has a scenario. Unrecorded, so owed to a later change
when HAPI records exist (`DEBT-0044`, proposed): the chunked over-limit read,
a partial or stalled body, `Expect: 100-continue` (Tomcat 10.1's
`continueResponseTiming`), swallowing of other unread bodies, and
`server.tomcat.max-swallow-size`, which is bound and ignored. The last needs
the owner's approval of an amendment to `DEV-0047` (register-entries.md); until
then it is in `DEBT-0044` only.

## 4. Tests

- `server.params.010`: `crates/frevo-server/tests/body_swallow.rs` posts the
  `005-f` request (2097153 bytes, `Content-Length`, whole body written before
  any read) 30 times to 30 freshly started `frevo` processes (the reset shows on a fresh process; one process passed 30 of 30) and requires `005-f`'s recorded
  answer each time. It fails on the current code (reproduced).
- Unit tests for `swallow`: ends at the body's end; stops past the bound;
  consumes exactly 2 MiB + 1 bytes.
- `005-f` and `005-f-at` stay graded against HAPI, unmodified.

## 5. Alternatives rejected

A lingering close in hyper (axum's `serve` has no such knob); swallowing before
answering (delays the answer; a stalled client would block it); `Connection:
close` plus a write shutdown (changes headers HAPI does not send).
