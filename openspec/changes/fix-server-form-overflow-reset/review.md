CHANGES_REQUESTED

Second review. Checked against `crates/frevo-server/src/pipeline.rs`
(`Pipeline::serve`, lines 292-325), `crates/frevo-server/src/params/mod.rs`
(`MAX_FORM_POST_SIZE`, `container_reads_form`), `crates/frevo-server/src/listen.rs`,
`server.params.005` and `server.start.006`/`.023` in `openspec/specs/server/spec.md`,
`DEV-0047` (`docs/deviations.md:1743-1766`), the new `DEBT-0044`, the corpus cases
`server.params.005-f`/`-f-at` and HAPI's record of `005-f` in
`harness/server-probe/hapi-8.12.0-results.json`. `reference/` holds no Tomcat source
(`reference/PINS.md` pins none), so Tomcat 10.1 is cited by class and method.
`harness/scripts/check-registries.sh` passes.

The revision fixes the diagnosis (the declared-over-limit arm, `pipeline.rs:322`),
adds an oracle line, and scopes the wider swallow out to `DEBT-0044`. Four of the
earlier findings remain open or have been replaced by new defects. One is new.

1. **The swallow runs before the answer. Tomcat writes the answer first and then
   swallows.** proposal.md ("swallows ... before answering") and design.md section 2
   put the swallow inside `Pipeline::serve`, ahead of `self.run(...)`, so the `400`
   is not built until the swallow has finished. In Tomcat,
   `Http11Processor.service` calls `getAdapter().service(...)`. Through
   `CoyoteAdapter`/`Response.finishResponse` (the `CLOSE` action, then
   `Http11Processor.finishResponse`), that writes and ends the whole response.
   Only afterwards does `endRequest()` call `Http11InputBuffer.endRequest()`, which
   runs `IdentityInputFilter.end`/`ChunkedInputFilter.end`. The comment in
   `IdentityInputFilter.end` ("We do not fail early so the client has a chance to
   read the response before the connection is closed") depends on this order.
   HAPI's `005-f` record shows `elapsed_ms: 4.1` for a 2 MiB body. Here is what
   differs. A client that declares `Content-Length: 2097153` and then sends the
   body slowly, or stops after part of it, gets HAPI's `400` at once. With this
   design Frevo answers only after up to 2 MiB more has arrived. If the client
   stalls, Frevo never answers, because `listen.rs` sets no read or connection
   timeout. The requirement says "before the exchange ends", which fits Tomcat;
   the proposal and design say "before answering", which does not. Fix: state in
   the requirement that the answer is written without waiting for the swallow (the
   swallow runs after the answer or alongside it), and add a scenario that sends
   the headers plus a partial body (for example the first 64 KiB of `005-f`) and
   gets `005-f`'s answer without sending the rest. The HAPI side needs a recorded
   probe case.

2. **The swallow bound is open to an off-by-one exactly at the scenario's own
   edge.** The requirement says "up to 2 MiB". design.md section 2 says "until
   `MAX_SWALLOW_SIZE` (2 MiB) bytes were discarded". Tomcat's
   `IdentityInputFilter.end` sets
   `maxSwallowSizeExceeded = maxSwallowSize > -1 && remaining > maxSwallowSize`.
   It then keeps reading, and throws only once `swallowed > maxSwallowSize`. A
   remainder of 2 MiB or less is therefore read to its end. A longer one is read
   until more than 2 MiB has been discarded. `005-f`'s remainder is 2097153 bytes,
   one more than the bound, so Tomcat reads all of it. Under the design's wording,
   an implementation that stops once 2097152 bytes are discarded (when a frame
   boundary lands there) leaves one byte unread. That brings back the reset this
   change exists to remove. Restate the bound as Tomcat's: stop only after the
   discarded count exceeds 2 MiB. Name the unit-test cases at remainders of
   2097152 and 2097153 (both read to the end) and 2 MiB plus one frame or more
   (stops). For chunked bodies, `ChunkedInputFilter.end` starts `swallowed` at 0,
   so the bytes `Request.readChunkedPostBody` already read do not count. The
   design's `swallow(body, already_read)` counts them, which makes Frevo's chunked
   total about 2 MiB where Tomcat's is about 4 MiB. State the chunked bound
   explicitly.

3. **The chunked arm is changed but no scenario grades it** (finding 1 of the
   first review, still open). design.md section 2 changes "the chunked read that
   exceeded the limit" (`pipeline.rs:315-321`, which hands the body to `to_bytes`,
   so the body has to be kept back to be swallowed). `server.params.010` covers
   only `Content-Length: 2097153`. Add a scenario and a corpus case for an
   over-limit `application/x-www-form-urlencoded` `POST /fhir/_history` sent with
   `Transfer-Encoding: chunked`. HAPI's answer is owed: `Request.parseParameters`
   catches `readChunkedPostBody`'s `IllegalStateException` and sets
   `POST_TOO_LARGE`, so the expected answer is presumably `[[]]`, but it is not
   recorded.

4. **The `Expect` clause asserts HAPI behaviour that is unverified and probably
   wrong, and no test grades it.** The final AND says "a request carrying `Expect`
   is not read, as Tomcat does (UNVERIFIED ...)", and the requirement says "no
   `100 Continue` is sent". In Tomcat 10.1 the Connector's `continueResponseTiming`
   defaults to `immediately`, and Spring Boot does not override it. With that
   setting `Http11Processor.ack` sends `100 Continue` before the servlet runs,
   whether or not the body is read. It does not clear the expectation, so
   `checkExpectationAndResponseStatus` (expectation set, body not fully read,
   status `400`) later calls `setSwallowInput(false)` and sets `keepAlive = false`.
   The likely HAPI behaviour is therefore `100 Continue`, then the `400`, then no
   swallow. Frevo skips the poll, so hyper sends no `100 Continue`, and that is a
   wire diff. Also, "carrying `Expect`" is broader than `Expect: 100-continue`.
   Any other value takes a different Tomcat path (`417` in
   `Http11Processor.prepareRequest`). The scenario must not assert an UNVERIFIED
   HAPI behaviour. Record a differential case (`Expect: 100-continue`, over-limit
   form body, `Content-Length`) and state the scenario from that record. If that
   is not possible, remove the `Expect` special case from this change and record
   the open question in `DEBT-0044`. The same applies to "a body over the swallow
   size is read only that far". tasks.md has no test for either clause, so as
   written neither is graded.

5. **`server.tomcat.max-swallow-size`: the registers contradict each other, and
   the deviation entry is missing** (finding 5 of the first review, still open).
   design.md section 3 says "`DEV-0047` ... the entry gains this key". proposal.md
   and register-entries.md say "No deviation", and `docs/deviations.md` is
   unchanged: `DEV-0047` and `server.start.023` still do not list the key.
   `DEBT-0044` says the key is covered by `server.start.006`, but that scenario
   covers binding and type-checking only, not ignoring a key. In HAPI the key
   changes observable behaviour: `0` swallows nothing, `-1` swallows without
   limit, and a custom size moves the bound of finding 2. Frevo ignores it. Under
   CLAUDE.md section 1 that difference needs a `DEV` entry, and tech debt alone
   does not cover it. Fix: extend `DEV-0047` with the key and with this change's
   scenario ID; add a scenario, or a MODIFIED `server.start.023`, stating that
   Frevo binds the key and swallows with the 2 MiB default whatever its value;
   and link `DEBT-0044` and `DEV-0047` in both directions as
   `check-registries.sh` requires.
