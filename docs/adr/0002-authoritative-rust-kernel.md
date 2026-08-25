# ADR 0002: Rust kernel is authoritative

- Status: Accepted
- Date: 2026-08-22

## Context

Mirroring state across Python, WASM, Dioxus components, egui, and GPU resources creates copies, synchronization bugs, and opaque ownership.

## Decision

A Rust kernel owns authoritative domain state. External layers issue versioned commands and receive events/snapshots. UI-local ephemeral state remains in the adapter when it does not alter domain truth.

## Consequences

- Python APIs stay compact and batch-friendly.
- Replays and tests can operate without a renderer.
- GPU and DOM projections can be rebuilt from a snapshot.
- The kernel cannot depend on platform concerns.
- Long-running Python callbacks must not block the render thread; future async work belongs behind explicit ports.
