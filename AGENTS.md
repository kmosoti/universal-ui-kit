# AGENTS.md, Universal UI Kit

Vendor-neutral instructions for any coding agent and any human forking this
repository. Everything here is enforced by a command in `just check`;
nothing is aspirational.

## What this is

A Rust-first UI scaffold with one authoritative kernel, a token-driven theme,
and a WASM gallery of canvas composites. The gallery ships nine routes:

| Route | What it is |
|---|---|
| `/` | Overview hero: what the kit is, the boundary rules, live measured numbers |
| `/assets` | Colour tokens, plus the parts library: 15 DOM primitives and 15 canvas scene-parts, each a live specimen drawn by the real classes and the real painter ops |
| `/animations` | Motion tokens |
| `/guide` | This document as a route. A gate fails if any `##` heading here is missing from it |
| `/composites` | One card per composite: data shape, fixture path, tokens consumed, the three-line mount contract |
| `/resume` `/portfolio` | Document templates driven by validated JSON fixtures. The resume renders an ATS-classic PDF on demand; the portfolio shows live specimens painted by the real painter |
| `/node-plane` `/observatory` | Isometric scene composites drawn on 2D canvas from typed, validated data |

The nav renders from `routes::NAV`: one `Library ▾` disclosure (Assets,
Animations, Guide Doc, Composite Library) plus the four composites as
top-level tabs. The hero is reached from the brand mark. `NAV` names routes
by path and tests prove it cannot drift from `ROUTES`.

```text
crates/protocol      Wire types. Command/Event/StateSnapshot, plus four typed
                     loaders: corpus.rs (JSON-LD knowledge corpus),
                     trajectory.rs (agent state-machine walks), resume.rs and
                     portfolio.rs (the document templates). resume.rs carries
                     the full ATS shape: summary, location, links, education,
                     certifications, and per-entry quantified outcomes.
                     portfolio.rs carries a closed citation vocabulary: every
                     project names the tokens, motion, parts and composites it
                     exercises, and a citation outside the declared vocabulary
                     or a declared name no project cites is a typed load
                     error. All four read JSON through json.rs, which is
                     the workspace's one reader and public for that reason:
                     ui-theme and the node-plane scene loader read fixtures
                     through it too. Malformed or illegal input is a typed
                     Err. Never a silent drop, never a drawing.
crates/kernel        Deterministic state transitions; saturating arithmetic.
crates/theme         tokens.json (the single source of truth for every
                     colour and duration), base.css (its CSS mirror), and
                     typed accessors incl. the kit's one colour parser. The
                     document is read with ui_protocol::json, so an unknown
                     key in a token stops the load rather than loading as an
                     empty field.
crates/ui-dioxus     iso.rs (the frozen camera), surface.rs (the canvas
                     plumbing every canvas in the kit is built on: listeners,
                     frame loops, the 2d context, backing-store sizing, the
                     drift threshold, the halo sprite, the token to Rgb
                     parse), pdf.rs (a hand-written PDF 1.4 emitter: pure
                     `ats_pdf(&Resume) -> Vec<u8>`, core-font Helvetica,
                     WinAnsi text, uncompressed streams, no dependency),
                     node_plane/, observatory/, library/. Composites are
                     testable on the host.
apps/gallery         The shippable surface: shell, hash router, nine routes.
                     Routes load data and hand it in; composites never fetch.
apps/web|desktop|devtools  Older Dioxus/egui surfaces; kernel demo.
bindings/python + python/  PyO3 extension and contract-equivalent fallback.
```

## Architecture boundaries

Six boundaries. Each names the test that holds it up.

1. **Data validates at the edge, or it does not draw.** `ui_protocol::corpus`
   and `ui_protocol::trajectory` reject unknown vocabulary, dangling targets,
   illegal state transitions, non-finite or reversed time, and unbounded
   geometry at load. Renderers assume validated input. Load-bearing: tests in
   both modules and in the scene loaders prove every rejection.
2. **Position is structure; state is height and colour, never position.** In
   the observatory, epistemic status can change a stem's altitude but can
   never move a plot: `Structure` is sealed in a private module so layout
   code cannot even name a confidence (compile error, not review discipline).
   The plate is a field: a standing swell displaces the grid and a new body
   rises out of the surface, but a settled body sits at exactly the altitude
   its confidence buys, and the field never moves data.
3. **One camera.** `crates/ui-dioxus/src/iso.rs` owns projection, the
   `Dirty` redraw gate, `Visibility`, and the shared `Camera::depth` sort
   key. Composites consume it; nobody reimplements any of it.
4. **One colour parser, and one adapter onto it.** `ui_theme::parse_color`
   handles every form a token, stylesheet, or computed style can produce.
   `surface::Rgb::from_token_value` is the single adapter that turns a token
   value into the resolved triple a canvas paints from. Composites call it;
   neither is reimplemented.
5. **Routes are the seam.** A composite mounts as `route() -> Element`,
   `TITLE`, `PATH`, registered once in `apps/gallery/src/routes/mod.rs::ROUTES`
   (the slice is both the nav and the router). Data is passed in as props.
6. **Kernel boundary (pre-existing, unchanged).** UI adapters depend inward on
   the kernel; the kernel knows nothing about renderers. Python native and
   fallback backends stay contract-equivalent; batched FFI crossings only;
   no `.unwrap()` in library paths.

## Performance invariants

Violations are bugs; the proofs run in `cargo test -p ui-dioxus`:

- **Zero per-frame heap allocation in render code.** No gradients, arrays,
  strings, or closures built inside a frame. Colour strings are rewritten in
  fixed buffers; label and draw lists are `clear()`ed keeping capacity; depth
  sorts are in-place `sort_unstable_by`. Counting-allocator tests
  (`a_warm_frame_allocates_nothing`, the observatory adversary suite) keep
  this true.
- **Idle costs nothing.** Redraw only when `Dirty::take()` says one is owed.
  With animation off and nothing changed, a frame does no canvas calls, no
  allocation, and (node-plane) not even a layout read: the driver peeks
  `owes_frame()` before probing visibility. Off-screen or hidden
  (`Visibility::Dormant`) means no draw, and dormancy never consumes the
  dirty flag, so a change made off-screen is still owed on return.
- **A stage settles; it never refits every frame.** Both scene drivers
  compare their fitted size to the live client box through
  `surface::drifted`, which applies the `MIN_SIDE` fit floor. A box under
  the floor draws at the floor and stays put. Comparing raw sizes there
  reallocated a backing store on every animating frame.
- **No hex literals, no magic durations, outside `crates/theme/assets/`.**
  Rust and CSS both. `just check` scans every `*.rs` and `*.css` under
  `crates/`, `apps/gallery/`, and `apps/web/` (test modules exempt;
  `base.css` exempt because it is the token mirror and three ui-theme tests
  pin it to the tokens). A planted `#ff0000` fails with file:line.
- **No abstraction without a second caller.** Two callers justify a shared
  function; they do not justify a framework.
- **No new dependencies, and one implementation per problem.** The pinned
  set in the root `Cargo.toml` is the set. Widening a *feature list* on an
  already-pinned crate is allowed; adding a crate is not. The PDF emitter is
  hand-written for this reason. A pinned crate is not a licence to use it
  twice over: `ui-theme` and one node-plane loader read their fixtures with
  `serde_json` while `ui_protocol::json` sat beside them, so the gallery
  shipped two JSON parsers and paid 12.7 KiB brotli for the spare. Both read
  through `ui_protocol::json` now, `just check` fails on the word `serde_json`
  in our source or our manifests, and the strictness came with it: an unknown
  key is a load error in both, where serde dropped it in silence.
- **The release profile is fat LTO.** Thin left cross-crate duplicates that
  `wasm-opt -Oz` cannot see. Measured on the served wasm: thin 349,696 bytes
  brotli, fat 315,544. Same code, 33.4 KiB less over the wire, about 40
  seconds more in `dx bundle`.

## How to re-skin from tokens.json

`crates/theme/assets/tokens.json` is the only place a colour or duration is
written down. Each colour token carries `value/family/role/use/avoid`; each
motion token `duration_ms/easing/iterations/means`. To re-skin:

1. Edit the `value` (or `duration_ms`) fields. Nothing else.
2. `just check`. The ui-theme tests force `base.css` custom
   properties (`--<name>` and the derived `--<name>-rgb` channel triples) to
   match, so a fork that edits only half fails by name.
3. Rebundle. Every swatch, canvas halo, chip, contrast ratio, and meta
   theme-colour follows, because everything resolves through
   `ui_theme::tokens()` / `color_pairs()` / `motion_pairs()` at load. The
   inventory pages are generated from the document, never copied from it.

Renaming or adding tokens: the library page derives its groups from the
`family` field; composites name tokens in one place each
(`node_plane/palette.rs::names`, `observatory`'s `TOKEN_NAMES`, the
observatory field's `MOTION_NAMES`) and a missing token is a load error,
never a grey fallback.

## How to swap the corpus or fixture

- Observatory: replace `examples/data/corpus.jsonld` with any JSON-LD graph
  using relations `motivates|implements|constrains|tests|cites` and statuses
  `evidence_supported|plausible|hypothesis|unresolved`. It re-plots with no
  code change (`a_different_corpus_replots_with_no_code_change`). Two tests
  pin the *shipped* fixture's contents (33 bodies, named survey markers).
  Update those two assertions when you swap; they guard the sample, not the
  code.
- Node-Plane: replace `examples/data/orchestration.json` (nodes, decks,
  threads, agent trajectories). Every walk must be a legal path through the
  state machine in `ui_protocol::trajectory` or the scene refuses to load.
- Resume / Portfolio: replace `examples/data/resume.json` or
  `examples/data/portfolio.json`. The loaders in `ui_protocol::{resume,
  portfolio}` are strict. An unknown field, an undeclared kind, a duplicate
  id, a link that is not a URL, a citation outside the portfolio's declared
  vocabulary, malformed JSON, or a blank provenance note is a typed error
  rendered as an error panel, never a half document. The resume's PDF is
  emitted from the same validated `Resume` the page renders, so the two
  cannot disagree. Re-skinning a composite is swapping its JSON; the Rust
  does not change.
- **Sample data stays labelled.** Provenance fails closed: a fixture that
  omits `"sample"` is treated as sample and badged; a real feed opts out
  with `"sample": false`; placeholder resume rows keep their bracketed text
  and must carry `"placeholder": true` or the fixture refuses to load.

## How to add a composite against the camera contract

1. Create `crates/ui-dioxus/src/<name>/` and add `pub mod <name>;` to
   `crates/ui-dioxus/src/lib.rs`. Consume `iso::{Camera, Dirty, Visibility}`
   and never reimplement projection, depth sorting (`Camera::depth`), or the
   redraw gate. Drive the canvas with `surface::{Listeners, Frames,
   Gesture, context_2d, fit_canvas, backing_for, apply_backing, drifted,
   visibility, nearest, dash_path, halo_sprite, ColorBuf, Rgb}`. A second
   listener registry or a second animation-frame chain is how two composites
   stop agreeing about teardown. A second spelling of "get the 2d context" or
   "what backing store does this box need" is how they stop agreeing about
   device-pixel ratio. `grep -c get_context` and `grep -c
   device_pixel_ratio` over the tree must each be 1.
2. Keep the browser seam thin. Compute frames as data on the host side
   (testable), touch the DOM in one driver, and put that driver in
   `crates/ui-dioxus/src/<name>/driver.rs`, never in the app route. The route
   is a mount point: fixture, load, error panel, signals. **Mount the canvas
   driver from a `use_effect` + `get_element_by_id`, not an element
   `onmounted` handler. `onmounted` does not fire in the browser build**
   (verified; it cost node-plane its first rendered frame). Log mount
   failures to the console; never leave a silent black stage.
3. Resolve every colour through `ui_theme` at load; obey the allocation and
   idle rules above; ship a `<name>.css` inlined by the component using only
   `var(--token)` and `var(--motion-*)` values.
4. Give the stage its own height. A scene stage's height is owned by the
   stage (a viewport-derived clamp in the route's CSS), never by a side
   panel's content; panels scroll internally. The per-frame drift refit is
   the safety net, never the mechanism.
5. Add `apps/gallery/src/routes/<name>.rs` with `route()/TITLE/PATH`, load
   the data there, register it in `ROUTES`, and add the module's tests to
   the gate if they are not already reachable from `cargo test -p ui-dioxus`.

## Build and test

```bash
just check                # the whole gate: fmt, clippy -D warnings, all
                          # test suites, token/hex/duration scans, the PDF
                          # offset walk, production Pages bundle, the brotli
                          # budget on the served wasm, and the prose gate
just check-quality        # portable gate without native system UI libraries
just check-native         # desktop/devtools and installed-wheel contract
just prose                # vale over docs and extracted UI strings
just pages-build          # verified artifact at .build/pages
just pages-serve          # serve that artifact at its Pages base path
just gallery-dev          # live-reload gallery from the repository root
```

Machine-specific setup (PATH exports, WSL quirks, headless-browser
verification) lives in `docs/development.md`. Exact toolchain pins live in
`versions.toml` / `docs/compatibility.md`. Do not float versions.

## Deliberate omissions (do not "fix")

No resize listener re-derives the canvas backing store after mount; no
pinch-zoom on touch; no IntersectionObserver (dormancy is a rect test);
`RunStatus` has no failure member. (The back button works: a `hashchange`
listener landed in run showcase-v030, registered through
`surface::Listeners` like every other listener.) A stage narrower than
`surface::MIN_SIDE` draws at the floor and squashes rather than refitting
every frame; the coherent repair spans both drivers and waits for a real
device that needs it. Each is a known, disclosed gap (see
`docs/known-gaps.md`), never an invitation to add a framework. Also
unchanged from the base scaffold: no global state framework beyond the
kernel contract, no async runtime until an adapter needs one, no JS
component framework, no premature cross-renderer widget abstraction.

## Agent workspace policy

`AGENTS.md` and the portable skills under `skills/` are tracked product
guidance. Direct code, documentation, tests, fixtures, and other durable
contributions also belong in their normal tracked paths.

Agent-operational material does not. Put transcripts, plans, run manifests,
screenshots, scratch attacks, temporary evidence, and vendor-specific wrappers
under `.agents/`; the whole directory is ignored. Do not add `CLAUDE.md`,
`.claude/`, `.codex/`, or another vendor-specific control surface at the
repository root. Generate the local Codex wrapper with `just agent-plugin`.
Build output belongs only under `.build`.

## Agent orchestration policy

Be conservative with models and tokens when fanning out agents: cap fan-out
to what the question needs, run mechanical stages on the cheapest adequate
model, reserve the strongest model for verification and synthesis, and
prefer single-vote verification unless asked for audit-grade depth. Every
claim an agent makes must be provable by a command; paste real output.
