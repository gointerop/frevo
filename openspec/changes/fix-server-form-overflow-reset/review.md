CHANGES_REQUESTED

Third review. I checked the change against `crates/frevo-server/src/pipeline.rs`
(`Pipeline::serve`), `crates/frevo-server/src/params/mod.rs` (`MAX_FORM_POST_SIZE`,
`container_reads_form`), the corpus cases `server.params.005-f`/`-f-at`
(`harness/corpus/server-probe.yaml:261-272`), HAPI's record of them in
`harness/server-probe/hapi-8.12.0-results.json` (rules include `framing_headers`, so
`Connection` and keep-alive are not compared and Tomcat's `Connection: close` on a `400`
is not a diff), `DEV-0047`, and the new `DEBT-0044`. `check-registries.sh` passes, and
`server.params.010` collides with nothing.

The revision resolves the earlier findings. The swallow now runs after the answer; the
bound is counted from zero, so all 2097153 bytes of `005-f` are consumed, as in
Tomcat's `IdentityInputFilter.end`; and the unrecorded cases are honestly in `DEBT-0044`.
The `max-swallow-size` deviation was already there before this change, and this change
does not widen it, so proposing the `DEV-0047` amendment to the owner is acceptable. Three
self-consistency defects remain. Each would let an implementer build behaviour that the
narrowed scope says is out of scope or unrecorded.

1. **tasks.md says to swallow in both over-limit arms; the design limits it to one.**
   tasks.md task 2: "use it in both over-limit arms of `Pipeline::serve`". design.md
   section 3 says only the `Content-Length` arm (`pipeline.rs`, the
   `_ => (Body::ContainerForm(None), body)` arm) is in scope, and lists "the chunked
   over-limit read" as unrecorded, in `DEBT-0044`. The other arm is the
   `container_reads_form` arm, which reads with `to_bytes(body, MAX_FORM_POST_SIZE)`.
   Swallowing there changes how an over-limit chunked or undeclared-length body is
   handled on the wire, and no HAPI record grades that. Task 2 must name only the
   declared-over-limit arm and must state that the chunked/undeclared arm is unchanged.

2. **The normative requirement contradicts the design in two places.**
   (a) The requirement in `specs/server/spec.md` has no condition: whenever the
   `Content-Length` is over the limit, the server "SHALL ... read and discard the body".
   design.md section 2 and task 2 skip the swallow when the request carries `Expect`, so
   that request is left as it is today. Polling the body would make hyper send
   `100 Continue`, which is unrecorded behaviour (`DEBT-0044`). Add the exception to
   the requirement, for example "a request without `Expect`". As written, an
   implementer who follows the spec swallows `Expect` requests too.
   (b) The requirement says "up to 2 MiB". The design and the scenario's own case need
   the swallow to continue until *more than* 2 MiB has been discarded, counted from
   zero, which is Tomcat's `swallowed > maxSwallowSize`. Read literally, "up to 2 MiB"
   allows stopping at 2097152 bytes. That leaves one byte of `005-f` unread and brings
   the reset back. State the bound in the requirement the way design.md section 2 does.

3. **The idle timeout is new behaviour with no test, and the register does not
   record it.** design.md section 2 adds a 10 s idle timeout to the swallow. This
   changes what is observable: today the connection closes right after the answer. With
   the change, a stalled client keeps it open for up to 10 s, and then the connection is
   closed. Tomcat bounds the same wait with the connector's socket timeout, not 10 s.
   That case ("a partial or stalled body") is unrecorded, so it is right to leave the
   value unmatched for now. But the unit tests in design.md section 4 and task 2 do not
   cover the timeout. That breaks CLAUDE.md section 7, and a regression that removes it
   would leave a stalled client holding a task and connection with no limit
   (`listen.rs` sets no other timeout). Add a `swallow` unit test that stops at the idle
   timeout, for example with paused tokio time, under `server.params.010`. Also name the
   10 s value in `DEBT-0044`, so the change that records the stalled case knows which
   Frevo value it is comparing.
