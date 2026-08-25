# Contributing

## Dependency rule

Dependencies point inward:

```text
apps and bindings -> UI adapters -> kernel -> protocol
GPU adapter ---------------------> protocol
```

The kernel may not import Dioxus, egui, wgpu, web-sys, or PyO3.

## Change sequence

1. Add or revise a protocol command/event when the public behavior changes.
2. Implement the deterministic transition in `ui-kernel`.
3. Add kernel tests.
4. Adapt only the renderers that need the behavior.
5. Update the Python contract when the command is externally useful.
6. Measure before adding a performance-specific abstraction.

## Local checks

```bash
just check
```

Use `just lock` after changing dependencies and commit both lockfiles.
