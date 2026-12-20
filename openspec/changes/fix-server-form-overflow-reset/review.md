APPROVED

Fourth review. All three findings from the third review are resolved, and I found no
new contradiction in proposal.md, specs/server/spec.md, design.md, tasks.md,
register-entries.md or `DEBT-0044` (`docs/tech-debt.md`).

1. tasks.md task 2 now limits the swallow to the declared-over-limit arm of
   `Pipeline::serve` and says the chunked arm stays as it is today. This matches
   design.md section 3 and the chunked entry in `DEBT-0044`.
2. The requirement now has the `Expect` exception, as design.md section 2 does. It
   also states the bound as "until the body ends or more than 2 MiB have been
   discarded (counted from zero)". That consumes all 2097153 bytes of `005-f`, as
   Tomcat's `swallowed > maxSwallowSize` does.
3. Task 2 now requires a unit test for the 10 s idle timeout, using paused tokio time.
   The scenario's UNVERIFIED note says the limit is Frevo's own. `DEBT-0044` names the
   10 s value, so the change that records the stalled case has a value to compare.

Non-blocking: the unit-test list in design.md section 4 does not include the
idle-timeout test that task 2 requires. Task 2 is the instruction the implementer
follows, so nothing is lost. The narrowed scope, `DEBT-0044` and the proposed
`DEV-0047` amendment are still for the owner to accept, as recorded in
register-entries.md.
