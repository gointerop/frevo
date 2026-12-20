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

A helper `params::swallow(body, already_read)` polls the body's frames
(`axum::body::HttpBody::poll_frame`; no new dependency) and discards them until
the end of the body or until `MAX_SWALLOW_SIZE` (2 MiB) bytes were discarded.
It runs in the two over-limit arms of `Pipeline::serve`: the declared-over-limit
arm (all of the body is unread) and the chunked read that exceeded the limit.
Polling the body is skipped when the request carries `Expect` (hyper would send
`100 Continue`, which Tomcat does not send for a refused expectation).

A body larger than the swallow size is left unread beyond it; hyper closes the
connection then, as Tomcat does.

## 3. Scope

Only the form body path is changed. Tomcat swallows every unread request body;
the same reset can hit other early answers (a large body to a route that does
not read it). That is recorded as `DEBT-0044` with the trigger "a recorded
case, or an operator report, where an early answer to a body over a few
hundred KiB is reset". `server.tomcat.max-swallow-size` is bound and ignored
(`DEV-0047` lists the keys that do nothing; the entry gains this key).

## 4. Tests

- `server.params.010`: `crates/frevo-server/tests/body_swallow.rs` posts the
  `005-f` request (2097153 bytes, `Content-Length`, whole body written before
  any read) 30 times to one running `frevo` and requires the recorded answer
  of `005-f` (status `400`, `not-supported`, `parameters [[]]`) each time. It
  fails on the current code (reproduced).
- A unit test for `swallow` (ends at the body's end; stops at the bound).
- `005-f` and `005-f-at` stay graded against HAPI, unmodified.

## 5. Alternatives rejected

A lingering close in hyper (axum's `serve` has no such knob); `Connection:
close` plus a write shutdown before reading (changes headers HAPI does not send).
