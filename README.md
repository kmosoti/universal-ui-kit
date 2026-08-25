# Universal UI Kit

A Rust-first project skeleton for building one product across **web, PWA, desktop, native engineering tools, and Python automation** without forcing every surface through the same renderer.

The governing rule is simple:

> Share authoritative state and behavior. Specialize rendering by workload.

- **Dioxus** owns semantic application UI: navigation, text, forms, accessibility, CSS, PWA, and WebView desktop.
- **wgpu** owns dense visual surfaces: graphs, plots, timelines, particles, and future 2D/3D scenes.
- **egui/eframe** owns fast native engineering and diagnostic tools.
- **PyO3 + maturin** expose a compact Python command API over the Rust kernel.
- **Rust/WASM** performs browser-side computation without making Python part of the browser runtime.

This repository is a reference with a showcase. The scaffold gives each subsystem a stable boundary, pinned direct dependencies, CI, a PWA shell, documentation, and ADRs. The showcase is `apps/gallery`: a nine-route WASM gallery whose composites are drawn by the code the reference ships, from data validated at the edge.

Forking to build your own UI? Read [AGENTS.md](AGENTS.md) first. It is the vendor-neutral contract for humans and coding agents: the boundaries, the invariants, how to re-skin from `tokens.json`, how to swap a fixture, and how to mount a new composite. Everything it claims is enforced by `just check`.

## Architecture

```mermaid
flowchart LR
    PY[Python API] -->|PyO3 commands| K[Authoritative Rust kernel]
    K --> P[Versioned protocol]
    K --> D[Dioxus component adapter]
    K --> E[egui devtools adapter]
    K --> G[wgpu surface adapter]
    D --> WEB[DOM / CSS / PWA]
    D --> DESK[System WebView desktop]
    E --> NATIVE[Native engineering UI]
    G --> GPU[WebGPU or native GPU]
```

The UI adapters depend inward on the kernel. The kernel does not know Dioxus, egui, wgpu, Web APIs, or Python.

## Repository map

```text
apps/
  gallery/             The showcase: shell, hash router, nine routes (WASM)
  web/                 Dioxus web/PWA executable (kernel demo)
  desktop/             Dioxus WebView desktop executable
  devtools/            Native egui/eframe engineering executable
bindings/python/       PyO3 extension module
crates/
  protocol/            Versioned commands, events, snapshots, one JSON reader,
                       and four typed fixture loaders (corpus, trajectory,
                       resume, portfolio)
  kernel/              Authoritative deterministic state transitions
  theme/               tokens.json, its CSS mirror, typed accessors
  gpu-surface/         GPU-safe types and opt-in wgpu backend
  ui-dioxus/           The frozen camera, shared canvas plumbing, the PDF
                       emitter, both scene composites, the parts library
examples/data/         The gallery's JSON fixtures (corpus, orchestration,
                       resume, portfolio)
styles/Deslop/         Prose lint rules used by `just prose`
skills/                Portable maintenance and release Agent Skills
docs/
  adr/                  Architectural decisions
python/universal_ui/   Python package and pure-Python fallback
scripts/               Portable Python helpers behind the Just recipes
tests/python/          Python contract tests
Justfile               The developer and CI command surface
versions.toml          Human-readable version ledger
```

## Pinned compatibility set

Verified on **2026-08-24**. Alpha and release-candidate versions are excluded.

| Layer | Pin | Why |
|---|---:|---|
| Rust | `1.98.0` | Current stable compiler and project floor; one toolchain avoids an untested split |
| Python dev runtime | `3.14.7` | Current stable Python 3.14 maintenance release |
| Dioxus + `dx` | `0.7.10` | Latest stable framework and matching CLI |
| egui/eframe | `0.36.1` | Latest stable native/WASM immediate-mode UI line |
| wgpu | `30.0.0` | Matches the `wgpu ^30.0` requirement in egui-wgpu 0.36.1 |
| PyO3 | `0.29.2` | Current stable binding layer with Python 3.14 support |
| maturin | `1.14.1` | Current stable Python/Rust builder |
| uv | `0.12.5` | Current stable project/environment manager |
| Just | `1.57.0` | Cross-platform developer and CI command runner |
| Ruff | `0.16.4` | Current stable formatter/linter |
| pytest | `9.1.1` | Current stable test runner |
| ty | `0.0.74` | Current pinned type checker |

See [`docs/compatibility.md`](docs/compatibility.md) for the complete matrix and update policy. The checks actually executed while creating this archive are recorded in [`docs/validation.md`](docs/validation.md).

## Bootstrap

Prerequisites: `rustup`, Cargo, `uv`, and Just 1.57.0.

```bash
just bootstrap
```

The bootstrap installs the pinned Rust toolchain and WASM target, Python 3.14.7, `dx` 0.7.10, and Python development tools. Native wheels are built and installed only by `just check-native`, never into the source package.

## Run each target

### Gallery (the showcase)

Run `dx` from the workspace root. `dx` 0.7.10 resolves workspace
`default_members` against the current directory and panics when started from
inside an app directory on some setups (observed under WSL2).

```bash
just gallery-dev
```

Release bundle, then serve the output directory with any static server:

```bash
just pages-build
# output: .build/pages
```

Nine routes: `/` overview, `/assets`, `/animations`, `/guide`, `/composites`,
`/resume` (with an ATS-classic PDF built in WASM on demand), `/portfolio`,
`/node-plane`, `/observatory`. The guide route mirrors AGENTS.md and a gate
fails the build if the two drift.

### Web and PWA

```bash
cd apps/web
dx serve --web
```

Release bundle:

```bash
just bundle-web
```

The PWA files live in `apps/web/public`. The service worker uses network-first fetching for navigation and executable assets so a stale HTML shell does not pin an obsolete WASM bundle; non-critical assets use stale-while-revalidate. Release builds also run Dioxus's size-oriented `wasm-opt` pass and pre-compress assets with Brotli.

### Dioxus desktop

```bash
cd apps/desktop
dx serve --desktop
```

Release bundle:

```bash
cd apps/desktop
dx bundle --desktop --release --features bundle
```

On Linux, install WebKitGTK and the packages documented in [`docs/development.md`](docs/development.md).

### Native engineering UI

```bash
cargo run -p universal-ui-devtools
```

This path uses eframe's wgpu renderer and deliberately avoids requesting continuous repaint while idle. The standalone GPU adapter keeps its heavyweight backend behind `--features backend`, so core tests do not compile a graphics stack they never execute.

### Python

```bash
uv run python examples/python/basic.py
```

The public Python API issues commands to the Rust kernel. A small pure-Python fallback keeps documentation and contract tests usable before the extension is built.

## Validate

```bash
just check
```

One command, every claim. It formats, lints, and tests the workspace; checks
the WASM targets; runs the Python contract tests; and then proves the
gallery's specific claims: the tokens contract (every colour and duration
lives in `tokens.json` with semantics), the observatory optics gate (the halo
is one sprite blit), the one-implementation gates (one JSON reader, one 2d
context, one colour parser across the whole artefact), the ATS PDF offset
walk, the guide/AGENTS.md heading sync, the wasm size budget against the
figure the hero page claims, and a prose gate (`just prose`, using
[vale](https://vale.sh) with the rules in `styles/Deslop`; skipped with a
notice when vale is not installed). The native lane is part of `just check`;
CI gives it a separate job because Linux WebView dependencies are platform
packages.

## Reproducibility locks

Direct dependencies are exact-pinned and `Cargo.lock` and `uv.lock` are
committed. After changing a pin, regenerate both and commit them together:

```bash
just lock
```

## Performance invariants

1. **Rust owns authoritative state.** Python and UI components send commands rather than mirroring the full object graph.
2. **DOM for semantic UI.** Text, forms, layout, accessibility, and routine motion stay in DOM/CSS.
3. **GPU for density.** Large graphs, plots, particles, and timelines become packed buffers, not thousands of components.
4. **No perpetual repaint.** Rendering sleeps when state is stable and the page is hidden.
5. **Virtualize collections.** Large tables, trees, and lists project only visible rows.
6. **Batch boundaries.** Python/Rust, WASM/JS, and CPU/GPU crossings operate on commands or contiguous buffers, never one primitive at a time.
7. **Animate transforms and opacity first.** Layout and paint animations require a measured reason.
8. **Capability detection over browser detection.** WebGPU and reduced-motion behavior are selected by available features and user preferences.

Detailed budgets and browser-specific failure modes are in [`docs/performance.md`](docs/performance.md) and [`docs/browser-support.md`](docs/browser-support.md).

## Customization

The sample UI is intentionally visual, but its animation path is conservative:

- CSS variables define color, spacing, radius, typography, and motion.
- Ambient effects animate `transform` and `opacity`, run for a finite number of cycles, then let the GPU sleep.
- `prefers-reduced-motion` and the in-app motion toggle both stop ambient animation.
- GPU-heavy effects have a separate adapter and are not started by the application shell.

Start with `crates/theme/assets/base.css` and [`docs/customization.md`](docs/customization.md).

## Deliberate omissions

- No global state framework beyond the kernel contract.
- No Arrow dependency until a real columnar workload exists.
- No async runtime until an adapter needs one.
- No JavaScript component framework.
- No attempt to embed Python in the browser.
- No premature cross-renderer widget abstraction.

These are guardrails against building a cathedral for a button.
