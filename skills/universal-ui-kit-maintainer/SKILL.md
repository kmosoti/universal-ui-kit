---
name: universal-ui-kit-maintainer
description: Maintain or extend Universal UI Kit while preserving its Rust, theme, canvas, fixture, and clean-build contracts. Use for repository changes, composite work, re-skinning, fixture swaps, debugging, or validation; use the release skill for publication.
---

# Maintain Universal UI Kit

Read the repository-root `AGENTS.md` completely before changing code. It is the
authority for architecture, performance, fixtures, and deliberate omissions.

## Workflow

1. Inspect the worktree and preserve unrelated user changes.
2. Use the smallest relevant focused tests while iterating.
3. Put every generated file under `.build`. Put agent-only notes, screenshots,
   transcripts, and temporary evidence under `.agents`; never track them.
4. Use the root `Justfile` rather than invoking old scripts or inventing a
   parallel command path.
5. Run `just check-quality` for portable changes and `just check` when native
   system dependencies are available.

For theme, fixture, or composite changes, follow the matching procedure in
`AGENTS.md`. Do not duplicate the camera, colour parser, JSON reader, canvas
driver plumbing, route table, or redraw gate. A renderer receives validated
data; it does not fetch or repair invalid input.

Treat direct code, documentation, fixtures, tests, and these portable skills as
normal contributions. The `.agents` rule applies only to agent-operational
material that is not part of the product.
