# Tasks — fix-server-form-overflow-reset

No file under `crates/` is edited before `review.md` reads `APPROVED`.

- [ ] 1. (oracle-builder) `crates/frevo-server/tests/body_swallow.rs`: the
  `005-f` request 30 times against one `frevo`, failing on current code
  (`server.params.010`).
- [ ] 2. (implementer) `params::swallow` and its unit tests; use it in both
  over-limit arms of `Pipeline::serve`, skipped with `Expect`
  (`server.params.010`, `.005`).
- [ ] 3. Gates: filtered `params_005_f` 50 times in Docker, the `frevo-server`
  tests, clippy, fmt.
