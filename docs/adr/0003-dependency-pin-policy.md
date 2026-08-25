# ADR 0003: Exact direct pins plus generated lockfiles

- Status: Accepted
- Date: 2026-08-22

## Context

Rust UI and graphics ecosystems move quickly. Compatible semver ranges can resolve to a transitive combination that has not been tested as a unit. Exact-only manifests alone still leave transitive dependencies mutable.

## Decision

- Pin every direct runtime and development dependency exactly.
- Keep compatibility clusters visible in `versions.toml`.
- Generate and commit `Cargo.lock` and `uv.lock` on a networked machine.
- Update one compatibility cluster at a time.
- Reject pre-release framework versions from the default branch.

## Consequences

Upgrades become explicit work rather than ambient drift. Security updates require active review, but Dependabot and CI make that work visible.
