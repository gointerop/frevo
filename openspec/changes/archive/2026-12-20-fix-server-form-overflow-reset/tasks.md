# Tasks — fix-server-form-overflow-reset

No file under `crates/` is edited before `review.md` reads `APPROVED`.

- [x] 1. (oracle-builder) `crates/frevo-server/tests/body_swallow.rs`: the
  `005-f` request 30 times against one `frevo`, failing on current code
  (`server.params.010`).
- [x] 2. (implementer) `params::swallow` and its unit tests; use it in the
  declared-over-limit arm of `Pipeline::serve` only (the chunked arm and a request carrying `Expect` stay as today), with a unit test for the 10 s idle timeout (a short real wait)
  (`server.params.010`, `.005`).
- [x] 3. Gates: filtered `params_005_f` 50 times in Docker, the `frevo-server`
  tests, clippy, fmt.

All tasks done; PR gointerop/frevo#57, CI green. DEBT-0044 and the DEV-0047 amendment were approved by the owner on 2026-12-20 (applied to docs/).
