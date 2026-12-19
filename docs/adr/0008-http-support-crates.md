# 8. Two support crates for the HTTP server: flate2 and getrandom

- **Status:** accepted by the owner on 2026-12-18, relayed by the
  coordinator. Constitution section 5 requires an ADR and the owner's approval
  for any new runtime dependency; both exist. The dependencies are added by
  `add-server-skeleton`.
- **Date:** 2026-12-18
- **Context phase:** Phase 1, `add-server-skeleton`

## Context

HAPI FHIR 8.12.0 compresses a successful response with gzip when the
request's `Accept-Encoding` lists `gzip` (`RestfulServer.handleRequest`,
`ServletRestfulResponse.getResponseWriter`), generates a 16-character
alphanumeric request id when the client sends none
(`RestfulServer.newRequestId`, `RandomStringUtils.randomAlphanumeric`), and
gives every generated CapabilityStatement a random version-4 UUID
(`ServerCapabilityStatementProvider`, `UUID.randomUUID()`). The workspace has
no compression crate and no source of randomness.

## Options considered

1. **`flate2` (pure-Rust `miniz_oxide` backend) and `getrandom`.** Both are
   small, widely used, and pull no C code with the chosen features.
2. **`tower-http`'s compression layer.** It negotiates by its own rules
   (`q` values, `br`, `deflate`), which differ from HAPI's exact-token
   `gzip` rule and would compress error responses HAPI leaves plain;
   bending it to HAPI's rules costs more than calling `flate2` directly. It
   also uses `flate2` underneath.
3. **Writing deflate by hand.** Not justified.
4. **`uuid` and `rand`.** Two crates for what is 16 random bytes with fixed
   bits and a 62-symbol draw; `getrandom` suffices.
5. **Time-seeded pseudo-random ids.** Request ids and statement ids would be
   predictable and could collide across processes started together.

## Decision

Option 1: `flate2 = { default-features = false, features = ["rust_backend"] }`
and `getrandom`, as `frevo-server` dependencies only.

## Consequences

- Good: gzip matches HAPI's decision rule exactly because Frevo decides it;
  ids are unpredictable as HAPI's are.
- Bad: two more crates to audit and keep current; the compressed bytes are
  not byte-identical to Java's `GZIPOutputStream` (the oracle compares
  decompressed bodies, server.negotiate.014).
- Neither is a runtime service: PostgreSQL remains the only runtime
  dependency (constitution section 5).

## What would make us revisit this

A consumer requiring byte-identical gzip streams, or `getrandom` being
unavailable on a target platform.
