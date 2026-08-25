//! Route: the fork guide. `AGENTS.md`, rendered.
//!
//! # Why this is authored rsx and not a rendered document
//!
//! Turning `AGENTS.md` into DOM at runtime needs a markdown parser, and a
//! markdown parser is a new dependency. Invariant 5 says the pinned set is the
//! set, so there is no parser here and there will not be one: the content is
//! authored as `rsx!` and a gate in `just check` asserts that every `##`
//! heading in `AGENTS.md` appears in this file. The gate is what keeps the two
//! honest. A section added to `AGENTS.md` and not to this route fails the
//! build by name, which is the same guarantee a parser would have given and
//! costs nothing at runtime.
//!
//! The route is DOM-only: no canvas, no camera, no animation frame. Idle costs
//! nothing because there is nothing running.
//!
//! Every heading below is written as a raw string expression rather than a
//! plain literal. That is deliberate: one heading contains double quotes, and a
//! plain literal would put backslashes into the file where the gate is looking
//! for the heading verbatim.

use dioxus::prelude::*;

use super::{Kind, ROUTES};

pub const TITLE: &str = "Guide Doc";
pub const PATH: &str = "/guide";

/// One section of the guide: its `AGENTS.md` heading, and the one line that
/// says why the section exists.
///
/// The headings are the anti-drift surface. They are held in one table so the
/// contents list and the sections themselves cannot disagree about what the
/// document contains.
struct Section {
    heading: &'static str,
    lede: &'static str,
}

const SECTIONS: [Section; 10] = [
    Section {
        heading: r#"What this is"#,
        lede: "One authoritative kernel, a token-driven theme, and a WASM gallery of canvas composites.",
    },
    Section {
        heading: r#"Architecture boundaries"#,
        lede: "Six boundaries. Each names the test that holds it up.",
    },
    Section {
        heading: r#"Performance invariants"#,
        lede: "Violations are bugs, not preferences. The proofs run in cargo test -p ui-dioxus.",
    },
    Section {
        heading: r#"How to re-skin from tokens.json"#,
        lede: "Edit values. Nothing else. Everything downstream resolves through the theme at load.",
    },
    Section {
        heading: r#"How to swap the corpus or fixture"#,
        lede: "The composite is the template. The fixture is the instance. Swapping the fixture is the whole customisation path.",
    },
    Section {
        heading: r#"How to add a composite against the camera contract"#,
        lede: "Four steps. Step two is the one that costs people a rendered frame.",
    },
    Section {
        heading: r#"Build and test"#,
        lede: "One gate command runs everything the rest of this document claims.",
    },
    Section {
        heading: r#"Deliberate omissions (do not "fix")"#,
        lede: "Known, disclosed gaps. Each is a decision with a reason behind it.",
    },
    Section {
        heading: r#"Agent workspace policy"#,
        lede: "Track durable contributions. Keep operational agent material in the ignored workspace.",
    },
    Section {
        heading: r#"Agent orchestration policy"#,
        lede: "Cap fan-out, cheap models for mechanical stages, the strongest model for verification.",
    },
];

pub fn route() -> Element {
    rsx! { GuideRoute {} }
}

#[component]
fn GuideRoute() -> Element {
    // Read live rather than typed in. A number in a document is a number
    // that goes stale, so this one is counted from the route table it
    // describes rather than copied out of AGENTS.md.
    let route_count = ROUTES.len();
    let scene_count = ROUTES.iter().filter(|r| r.kind == Kind::Scene).count();
    let doc_count = ROUTES.iter().filter(|r| r.kind == Kind::Document).count();
    let lib_count = ROUTES.iter().filter(|r| r.kind == Kind::Library).count();

    rsx! {
        section { class: "lib",
            header { class: "lib-head",
                p { class: "eyebrow", "Fork guide · mirrors AGENTS.md" }
                h1 { style: "font-size: clamp(1.6rem, 4vw, 2.4rem); max-width: 24ch;",
                    "Everything here is enforced by a command."
                }
                p { class: "lede",
                    "This is "
                    code { style: "font-family: var(--mono); font-size: 0.85em;", "AGENTS.md" }
                    ", the vendor-neutral instructions for any coding agent and any human forking this repository, rendered as a route so it is readable without a checkout. This build has no markdown parser. A parser would be a new dependency and the pinned set is the set, so the content is authored and a gate asserts that every section heading in "
                    code { style: "font-family: var(--mono); font-size: 0.85em;", "AGENTS.md" }
                    " appears here. Nothing on this page is aspirational."
                }
                div { class: "statestrip", style: "margin: 0;",
                    div { class: "stat",
                        span { class: "l", "Routes" }
                        span { class: "v", "{route_count}" }
                    }
                    div { class: "stat",
                        span { class: "l", "Scenes" }
                        span { class: "v", "{scene_count}" }
                    }
                    div { class: "stat",
                        span { class: "l", "Documents" }
                        span { class: "v", "{doc_count}" }
                    }
                    div { class: "stat",
                        span { class: "l", "Inventories" }
                        span { class: "v", "{lib_count}" }
                    }
                    div { class: "stat",
                        span { class: "l", "Sections" }
                        span { class: "v", "{SECTIONS.len()}" }
                    }
                }
            }

            nav { class: "panel", style: "padding: var(--space-3);", aria_label: "Guide contents",
                p { class: "eyebrow", style: "margin: 0 0 var(--space-2);", "Contents" }
                div { class: "filters",
                    for (i , section) in SECTIONS.iter().enumerate() {
                        a {
                            key: "{section.heading}",
                            class: "f",
                            href: "#guide-{i}",
                            {section.heading}
                        }
                    }
                }
            }

            GuideSection { index: 0,
                p { class: "note",
                    "A Rust-first UI scaffold with one authoritative kernel, a token-driven theme, and a WASM gallery of canvas composites. Routes load data and hand it in. Composites never fetch."
                }
                CrateMap {}
            }

            GuideSection { index: 1,
                Rule {
                    n: "1",
                    title: "Data validates at the edge, or it does not draw.",
                    body: "ui_protocol::corpus and ui_protocol::trajectory reject unknown vocabulary, dangling targets, illegal state transitions, non-finite or reversed time, and unbounded geometry at load. Renderers assume validated input.",
                    proof: "Load-bearing: tests in both modules and in the scene loaders prove every rejection.",
                }
                Rule {
                    n: "2",
                    title: "Position is structure. State is height and colour, never position.",
                    body: "In the observatory, epistemic status can change a stem's altitude but can never move a plot. Structure is sealed in a private module so layout code cannot even name a confidence.",
                    proof: "Load-bearing: a compile error, not review discipline.",
                }
                Rule {
                    n: "3",
                    title: "One camera.",
                    body: "crates/ui-dioxus/src/iso.rs owns projection, the Dirty redraw gate, Visibility, and the shared Camera::depth sort key. Composites consume it; nobody reimplements any of it.",
                    proof: "Load-bearing: a second projection is a second scene that disagrees about depth.",
                }
                Rule {
                    n: "4",
                    title: "One colour parser, and one adapter onto it.",
                    body: "ui_theme::parse_color handles every form a token, stylesheet, or computed style can produce, and surface::Rgb::from_token_value is the single adapter that turns a token value into the triple a canvas paints from. Composites call them; neither is reimplemented.",
                    proof: "Load-bearing: ui-theme's parser tests.",
                }
                Rule {
                    n: "5",
                    title: "Routes are the seam.",
                    body: "A composite mounts as route() -> Element, TITLE, PATH, registered once in apps/gallery/src/routes/mod.rs::ROUTES. That slice is both the nav and the router. Data is passed in as props.",
                    proof: "Load-bearing: the route table's own tests prove the nav and the router cannot drift.",
                }
                Rule {
                    n: "6",
                    title: "Kernel boundary.",
                    body: "UI adapters depend inward on the kernel; the kernel knows nothing about renderers. Python native and fallback backends stay contract-equivalent; batched FFI crossings only; no .unwrap() in library paths.",
                    proof: "Pre-existing, unchanged.",
                }
            }

            GuideSection { index: 2,
                Rule {
                    n: "A",
                    title: "Zero per-frame heap allocation in render code.",
                    body: "No gradients, arrays, strings, or closures built inside a frame. Colour strings are rewritten in fixed buffers; label and draw lists are cleared keeping capacity; depth sorts are in-place sort_unstable_by.",
                    proof: "Counting-allocator tests: a_warm_frame_allocates_nothing, and the observatory adversary suite.",
                }
                Rule {
                    n: "B",
                    title: "Idle costs nothing.",
                    body: "Redraw only when Dirty::take() says one is owed. With animation off and nothing changed, a frame does no canvas calls, no allocation, and on the node-plane not even a layout read. Off-screen or Visibility::Dormant means no draw, and dormancy never consumes the dirty flag, so a change made off-screen is still owed on return.",
                    proof: "Load-bearing: the idle tests in both composites.",
                }
                Rule {
                    n: "C",
                    title: "No hex literals, no magic durations, outside crates/theme/assets/.",
                    body: "Rust and CSS both. just check scans every *.rs and *.css under crates/, apps/gallery/ and apps/web/; test modules are exempt, and base.css is exempt because it is the token mirror that three ui-theme tests pin to the tokens.",
                    proof: "A planted hex literal fails with file and line, including in this sentence, which is why it does not contain one.",
                }
                Rule {
                    n: "D",
                    title: "No abstraction without a second caller.",
                    body: "Two callers justify a shared function; they do not justify a framework.",
                    proof: "Load-bearing at review, and at the size budget.",
                }
                Rule {
                    n: "E",
                    title: "No new dependencies.",
                    body: "The pinned set in the root Cargo.toml is the set. Widening a feature list on an already-pinned crate is allowed; adding a crate is not.",
                    proof: "This route is the standing example: it renders a document with no markdown parser.",
                }
            }

            GuideSection { index: 3,
                p { class: "note",
                    "crates/theme/assets/tokens.json is the only place a colour or a duration is written down. Each colour token carries value, family, role, use and avoid; each motion token carries duration_ms, easing, iterations and means."
                }
                Steps {
                    steps: &[
                        "Edit the value (or duration_ms) fields. Nothing else.",
                        "Run just check. The ui-theme tests force the base.css custom properties, --<name> and the derived --<name>-rgb channel triples, to match, so a fork that edits only half fails by name.",
                        "Rebundle. Every swatch, canvas halo, chip, contrast ratio and meta theme-colour follows, because everything resolves through ui_theme::tokens(), color_pairs() and motion_pairs() at load.",
                    ],
                }
                p { class: "note",
                    "Renaming or adding tokens: the asset library derives its groups from the family field, and composites name tokens in one place each (node_plane/palette.rs::names and the observatory's TOKEN_NAMES). A missing token is a load error, never a grey fallback."
                }
            }

            GuideSection { index: 4,
                p { class: "note",
                    "Observatory: replace examples/data/corpus.jsonld with any JSON-LD graph using relations motivates, implements, constrains, tests, cites and statuses evidence_supported, plausible, hypothesis, unresolved. It re-plots with no code change. Two tests pin the shipped fixture's contents. Update those two when you swap; they guard the sample, not the code."
                }
                p { class: "note",
                    "Node-Plane: replace examples/data/orchestration.json. Every walk must be a legal path through the state machine in ui_protocol::trajectory or the scene refuses to load."
                }
                p { class: "note",
                    "Sample data stays labelled. Provenance fails closed: a fixture that omits \"sample\" is treated as sample and badged; a real feed opts out with \"sample\": false."
                }
            }

            GuideSection { index: 5,
                Steps {
                    steps: &[
                        "Create crates/ui-dioxus/src/<name>/ and add pub mod <name>; to lib.rs. Consume iso::{Camera, Dirty, Visibility}, never reimplementing projection, depth sorting or the redraw gate, and drive the canvas with surface::{Listeners, Frames, Gesture, context_2d, fit_canvas, backing_for, apply_backing, visibility, nearest, dash_path, halo_sprite, ColorBuf, Rgb}. A second spelling of \"get the 2d context\" is how two composites stop agreeing about device-pixel ratio: get_context and device_pixel_ratio each appear exactly once in the tree.",
                        "Keep the browser seam thin. Compute frames as data on the host side, touch the DOM in one driver, and put that driver in <name>/driver.rs, never in the app route. Mount from a use_effect plus get_element_by_id rather than an element onmounted handler. onmounted does not fire in the browser build, and that cost node-plane its first rendered frame.",
                        "Resolve every colour through ui_theme at load; obey the allocation and idle rules; ship a <name>.css inlined by the component using only var(--token) and var(--motion-*) values.",
                        "Add apps/gallery/src/routes/<name>.rs with route(), TITLE and PATH, load the data there, register it in ROUTES, and add the module's tests to the gate.",
                    ],
                }
            }

            GuideSection { index: 6,
                Commands {
                    lines: &[
                        ("just check", "the whole gate: fmt, clippy -D warnings, every test suite, the token/hex/duration scans, the bundle, and a 325 KiB brotli budget on the served wasm"),
                        ("cargo test -p ui-dioxus", "composites, host-side"),
                        ("cargo test -p ui-protocol", "loaders and the trajectory state machine"),
                        ("cargo test -p ui-theme", "the token document, the parser, base.css pinning"),
                        ("just gallery-dev", "this gallery, from the repository root"),
                    ],
                }
                p { class: "note",
                    "Machine-specific setup lives in docs/development.md. Exact toolchain pins live in versions.toml and docs/compatibility.md. Do not float versions."
                }
            }

            GuideSection { index: 7,
                p { class: "note",
                    "No resize listener re-derives the canvas backing store after mount; no pinch-zoom on touch; no IntersectionObserver, because dormancy is a rect test. The back button works through the shared hashchange listener. Each remaining gap is documented in docs/known-gaps.md."
                }
                p { class: "note",
                    "Also unchanged from the base scaffold: no global state framework beyond the kernel contract, no async runtime until an adapter needs one, no JS component framework, and no premature cross-renderer widget abstraction."
                }
            }

            GuideSection { index: 8,
                p { class: "note",
                    "AGENTS.md and portable skills under skills/ are tracked guidance. Direct code, documentation, tests and fixtures belong in their normal tracked paths. Agent transcripts, plans, run manifests, screenshots, scratch attacks, temporary evidence and vendor-specific wrappers belong under ignored .agents/. Build output belongs only under .build."
                }
                p { class: "note",
                    "Generate the local Codex wrapper with just agent-plugin. Do not add a vendor-specific control file or directory at the repository root."
                }
            }

            GuideSection { index: 9,
                p { class: "note",
                    "Be conservative with models and tokens when fanning out agents: cap fan-out to what the question needs, run mechanical stages on the cheapest adequate model, reserve the strongest model for verification and synthesis, and prefer single-vote verification unless asked for audit-grade depth."
                }
                p { class: "note",
                    "Every claim an agent makes must be provable by a command; paste real output."
                }
            }
        }
    }
}

/// A section wrapper. The heading text comes from [`SECTIONS`], so the
/// contents list above and the section itself are the same string.
#[component]
fn GuideSection(index: usize, children: Element) -> Element {
    let section = &SECTIONS[index];
    rsx! {
        section { class: "panel", id: "guide-{index}", style: "padding: var(--space-4); display: grid; gap: var(--space-2);",
            h2 { style: "margin: 0; font-size: 1.15rem; letter-spacing: -0.02em;", {section.heading} }
            p { class: "prole", style: "margin: 0;", "{section.lede}" }
            hr { class: "lib-rule" }
            {children}
        }
    }
}

/// One numbered rule: what it says, and what makes it load-bearing.
#[component]
fn Rule(n: &'static str, title: &'static str, body: &'static str, proof: &'static str) -> Element {
    rsx! {
        div { class: "entry", "data-open": "true",
            div { class: "ehead", style: "cursor: default;",
                span { class: "etitle",
                    span { "{title}" }
                    span { class: "eorg", "{proof}" }
                }
                span { class: "ewhen", "{n}" }
            }
            div { class: "edetail",
                p { class: "note", style: "margin: 0;", "{body}" }
            }
        }
    }
}

/// An ordered procedure. Numbered because the order is the content.
#[component]
fn Steps(steps: &'static [&'static str]) -> Element {
    rsx! {
        ol { class: "qlist",
            for step in steps {
                li { key: "{step}", "{step}" }
            }
        }
    }
}

/// Command lines, each with what it proves.
#[component]
fn Commands(lines: &'static [(&'static str, &'static str)]) -> Element {
    rsx! {
        div { class: "plines",
            for (cmd , what) in lines {
                div { class: "sect", key: "{cmd}",
                    span { class: "slabel", style: "font-size: 0.68rem; text-transform: none; letter-spacing: 0; color: var(--accent-2);",
                        "{cmd}"
                    }
                    p { class: "prole", style: "margin: 0;", "{what}" }
                }
            }
        }
    }
}

/// The crate map, verbatim from the document it mirrors.
#[component]
fn CrateMap() -> Element {
    const MAP: [(&str, &str); 7] = [
        (
            "crates/protocol",
            "Wire types: Command, Event, StateSnapshot, plus four typed loaders (corpus, trajectory, resume, portfolio) all reading JSON through json.rs, the crate's one reader. Malformed or illegal input is a typed Err, never a silent drop and never a drawing.",
        ),
        (
            "crates/kernel",
            "Deterministic state transitions; saturating arithmetic.",
        ),
        (
            "crates/theme",
            "tokens.json, base.css as its CSS mirror, and typed accessors including the kit's one colour parser.",
        ),
        (
            "crates/ui-dioxus",
            "iso.rs (the frozen camera), surface.rs (the canvas plumbing both scene drivers share), node_plane/, observatory/, library/. Composites, testable on the host.",
        ),
        (
            "apps/gallery",
            "The shippable surface: shell, hash router, the routes. Routes load data and hand it in.",
        ),
        (
            "apps/web | desktop | devtools",
            "Older Dioxus and egui surfaces; the kernel demo.",
        ),
        (
            "bindings/python + python/",
            "PyO3 extension and the contract-equivalent fallback.",
        ),
    ];
    rsx! {
        div { class: "plines",
            for (path , what) in MAP {
                div { class: "sect", key: "{path}",
                    span { class: "pname", "{path}" }
                    p { class: "prole", style: "margin: 0;", "{what}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The route contract: three items, and the path is root-relative.
    #[test]
    fn the_guide_mounts_on_the_route_contract() {
        assert_eq!(PATH, "/guide");
        assert!(!TITLE.trim().is_empty());
        assert!(super::super::lookup(PATH).is_some());
    }

    /// Every section this route renders is a heading `AGENTS.md` actually has.
    ///
    /// The gate in `check.sh` proves the other direction: no heading in
    /// `AGENTS.md` is missing here. Together they are an equality, and either
    /// one alone lets the pair drift.
    #[test]
    fn every_section_heading_is_in_agents_md() {
        let doc = include_str!("../../../../AGENTS.md");
        let headings: Vec<&str> = doc
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .collect();
        for section in &SECTIONS {
            assert!(
                headings.contains(&section.heading),
                "guide renders a section AGENTS.md does not have: {}",
                section.heading
            );
        }
        assert_eq!(
            headings.len(),
            SECTIONS.len(),
            "AGENTS.md has {} sections and the guide renders {}",
            headings.len(),
            SECTIONS.len()
        );
    }

    #[test]
    fn every_section_says_why_it_exists() {
        for section in &SECTIONS {
            assert!(!section.lede.trim().is_empty(), "{}", section.heading);
        }
    }
}
