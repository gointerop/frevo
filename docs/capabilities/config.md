# Capability: config

> **Phase 0 stub.** This records what the capability is for, where its behaviour
> is defined upstream, and how it will be graded. It carries **no requirements**
> on purpose.
>
> Requirements live in `openspec/specs/config/spec.md`, and they get there in
> exactly one way: written in an OpenSpec change under
> `openspec/changes/<id>/`, reviewed, implemented, gated, and then promoted by
> `openspec archive`. That is why this register is under `docs/` -- a
> hand-written file in `openspec/specs/` would both fail
> `openspec validate --strict` (no requirements) and contradict the rule that
> settled specs change only through archiving.

## Purpose

`application.yaml`-compatible configuration with the starter's `hapi.fhir.*` key names and semantics.

Implemented by `crates/frevo-config`.

## Upstream source

`hapi-fhir-jpaserver-starter/.../AppProperties.java`, plus the starter's `application.yaml`.

Pinned commits are in [`reference/PINS.md`](../../reference/PINS.md). Any Rust
file derived from upstream source carries a provenance header and a row in
[`docs/provenance.md`](../provenance.md).

## Oracles

Every key in `docs/inventory.md` (220 rows since the correction of 2026-11-22, which follows `keys.md` of `add-config-application-yaml`) round-trips: parsed from the starter's own configuration files and observably affecting behaviour.

HAPI FHIR 8.12.0 is the reference behaviour. A difference from HAPI is a bug
unless it is recorded in [`docs/deviations.md`](../deviations.md).

## Answered questions

Both are answered by `add-config-application-yaml`, in its
[spec delta](../../openspec/changes/add-config-application-yaml/specs/config/spec.md)
(promoted to `openspec/specs/config/spec.md` when the change is archived).

1. **Which spellings of a key must be supported?** (Spring relaxed binding:
   kebab-case, snake_case, camelCase, environment variables.) Every form Spring
   Boot 3.5.14 binds in the starter, and no other: `config.relaxed.001`-`.006`
   for files and arguments, `config.env.001`-`.014` for environment variables.
   The starter's named reads do not use relaxed names (`config.read.*`,
   [DEBT-0022](../tech-debt.md)). One difference: two non-kebab spellings of one
   property in one source fail to start (`config.relaxed.007`,
   [DEV-0032](../deviations.md)).
2. **Which keys are accepted but ignored, and does Frevo accept them too?**
   Yes, the same ones: unknown keys, the packaged `search-coord-*` keys and keys
   written at the wrong level are ignored (`config.unknown.001`-`.003`; see also
   `config.relaxed.004`, [DEBT-0025](../tech-debt.md)). A bound key whose
   feature is not implemented yet is accepted silently (`config.unknown.007`).
   A property with no setter is not ignored: setting it to a new value fails to
   start, as in HAPI (`config.unknown.005`, `.006`, `.008`).

## Related records

- [ADR 0007](../adr/0007-yaml-event-parser.md): `yaml-rust2` event parser plus Frevo's own SnakeYAML 1.1 resolver.

## Scenario ID namespace

Scenario IDs for this capability are `config.<area>.<nnn>`. IDs are allocated
once and never renumbered or reused, because tests reference them by ID.
