# 9. A bench-only counting allocator for allocation budgets

- **Status:** proposed, for the owner's review. The practice is already in use
  in `frevo-config` (merged, `config.perf.002`) and `frevo-server`
  (`add-server-skeleton`, `server.perf.004`); this ADR records the decision
  that `tasks/blockers.md` (2026-12-16, task 22 of `add-config-application-yaml`,
  decision 3) and `implementation-notes.md` (task 21 of `add-server-skeleton`,
  note 5) left open. It takes number 0009 because 0008
  (`http-support-crates`) is on the `add-server-skeleton` branch.
- **Date:** 2026-12-19
- **Context phase:** Phase 1, `add-config-application-yaml` and `add-server-skeleton`

## Context

Two performance budgets are stated in allocations, not time: `config-get`
(`config.perf.002`) and `server-negotiate` (`server.perf.004`, "no
allocation"). Constitution section 6 makes allocation behaviour a design
constraint, and a median over a few hundred nanoseconds cannot show that an
operation allocates nothing; a count can.

Counting needs a `#[global_allocator]`, and implementing `GlobalAlloc` is
`unsafe` (`unsafe impl` and `unsafe fn`). Constitution section 5 allows
`unsafe` only with a `// SAFETY:` comment and a test that exercises it, and
every crate carries `#![forbid(unsafe_code)]` in `src/`. The question is how
the bench counts without weakening that.

## Options considered

1. **A counting allocator written in the bench target.** About 40 lines in
   `benches/<name>.rs`: a unit struct that forwards `alloc`, `alloc_zeroed`,
   `realloc` and `dealloc` to `System` and adds a relaxed atomic increment.
   A bench target is a separate crate root, so `forbid(unsafe_code)` in the
   library does not apply to it and the library keeps the attribute. No new
   dependency.
2. **A dev-dependency such as `stats_alloc` or `dhat`.** Less code of our own,
   but a new crate to audit and keep current, with its own `unsafe`, for 40
   lines; a dev-dependency is outside constitution section 5's runtime list
   but the project has so far kept dev-dependencies to what tests need.
3. **Count in the library**, behind a feature or `cfg`. Puts `unsafe` and a
   global allocator into a shipped crate; rejected because section 6 asks for
   the measurement, not for the product to carry it.
4. **Infer from time, or from a profiler run by hand.** Not repeatable in CI,
   and a time cannot prove zero.
5. **Drop the allocation budgets.** Loses the only check that the negotiation
   path stays allocation-free.

## Decision

Option 1, under these rules, which both existing benches already follow:

- The counting allocator lives only in a `benches/*.rs` target of the crate it
  measures, never in `src/`, `tests/` or a shared crate, and is the bench
  target's only `unsafe`. Library crates keep `#![forbid(unsafe_code)]`.
- Each of its methods forwards unchanged to `System` and adds one relaxed
  atomic increment; it neither allocates nor reads the memory it hands out.
  A `// SAFETY:` comment on the `unsafe impl` and on each `unsafe` call says
  so (constitution section 5).
- The bench runs a self-test before it records any figure: it allocates a
  `Box` and asserts the counter moved (`counting_allocator_counts`), so a
  reported zero is a measurement and not a counter that never counts. This is
  the "test exercising it" section 5 requires.
- The count covers every thread of the process, so a measured region must
  start no thread and a figure records allocations per operation over many
  operations, rounded up.
- Copying the 40 lines between bench targets is accepted for now; a shared
  `bench/micro/` module is the first step if a third crate needs it.

## Consequences

- Good: allocation budgets are enforceable and graded
  (`crates/frevo-server/tests/bench.rs` reads the recorded count); no runtime
  or dev dependency is added; shipped code is unaffected and still forbids
  `unsafe`.
- Bad: each bench target repeats the allocator; `unsafe` exists in the
  repository (in `benches/` only) and has to be kept sound by review; a
  process-wide count is blind to which thread allocated.
- `cargo clippy --workspace --all-targets -D warnings` lints bench targets,
  so the `unsafe` stays under the same lints as the rest.

## What would make us revisit this

A third bench target needing the allocator (move it to a shared module), a
need to attribute allocations to call sites (adopt `dhat` as a dev-dependency
with its own ADR), or the bench harness moving to a dependency that already
counts.
