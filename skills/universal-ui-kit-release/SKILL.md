---
name: universal-ui-kit-release
description: Prepare, publish, or diagnose the Universal UI Kit GitHub Pages release. Use for repository hygiene, production Pages builds, Git history preparation, GitHub publication, deployment monitoring, or live-site verification; not for ordinary feature work.
---

# Release Universal UI Kit

Read the repository-root `AGENTS.md` and inspect the worktree, branch, remotes,
GitHub authentication, and existing repository state before any external write.

## Release Gate

1. Run `just clean`, `just bootstrap`, and `just check` from the repository root.
2. Build the production artifact with `just pages-build /universal-ui-kit`.
   Deploy only `.build/pages`; never commit a bundle or publish Dioxus's
   internal staging directory.
3. Confirm the history and tracked tree contain no `.agents` data, build output,
   archives, private session links, workstation paths, or unintended identity
   metadata.
4. Require explicit authorization before creating a repository, rewriting
   published history, pushing, changing Pages settings, or triggering a remote
   deployment. Stop if the named remote repository already exists unexpectedly.
5. After a push, wait for both quality and native jobs before accepting the
   Pages deployment. Verify the reported Pages URL, static resources, WASM,
   service worker, and every hash route.

History rewriting is never an ordinary cleanup step. Perform it only when the
user explicitly requests it, create a recoverable bundle first, and verify the
replacement history before pruning unreachable objects.
