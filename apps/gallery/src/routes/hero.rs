//! Route: the overview hero. `/`, `Kind::Overview`.
//!
//! The repository is the reference and the gallery is the showcase. The hero
//! carries three bands: what the kit is and where its four boundaries are,
//! what is measured about it, and where to go next.
//!
//! ## Every number is read from the thing it describes
//!
//! Nothing on the strip is typed in by hand. Token counts come from
//! [`ui_theme::color_pairs`] and [`ui_theme::motion_pairs`]; route and
//! composite counts come from [`super::ROUTES`]. A figure that could drift
//! from its source will drift. One figure the page cannot read at runtime is
//! the brotli payload, and that one is a `const` and a gate rather than a
//! claim.
//!
//! ## The hero animates nothing
//!
//! No canvas, no camera, no animation frame. An idle overview costs no Rust
//! at all: the only motion on the page is the shell's shared `view-in`
//! keyframe, which runs once on mount and then stops.

use dioxus::prelude::*;

use super::{Kind, NAV, NavItem, ROUTES};

pub const TITLE: &str = "Overview";
pub const PATH: &str = "/";

/// Brotli-compressed size of the shipped wasm payload, in KiB.
///
/// This is the one figure on the hero that cannot be read at runtime, so it is
/// a constant and a gate. `just check` measures the built `.wasm.br`
/// and fails if it drifts from this by more than 3%, or exceeds
/// [`BUNDLE_KIB_MAX`]. A claim on the page is a claim in the gate.
///
/// The gate deliberately lives in the build helper rather than in a Rust test:
/// a host test comparing two constants proves nothing, and only the build
/// output can settle what the payload actually weighs.
pub const BUNDLE_KIB: f32 = 308.1;

/// The brotli ceiling on the served wasm.
///
/// History, all measured by `just check` on the file the page actually
/// fetches: v020 288.3, v030 332.8, v040 354.6 as its five silos left it,
/// 341.5 with the second JSON parser and the second specimen mount deleted,
/// 308.1 with the release profile on fat LTO instead of thin. The 340 the
/// v030 contract froze was raised to 380 mid-run rather than the payload
/// being examined; the reconciliation examined it, found 46.5 KiB that was
/// not feature, and set the ceiling below every figure the repository has
/// ever enforced. 325 leaves 16.9 KiB of headroom, which is nearly two runs
/// at v040's honest rate of growth (8.7 KiB). Moving it is a decision to
/// write down, not a default.
pub const BUNDLE_KIB_MAX: f32 = 325.0;

// ---------------------------------------------------------------------------
// Band 1: what it is
// ---------------------------------------------------------------------------

/// The thesis, in one sentence.
const THESIS: &str = "One Rust kernel holds the state. Four surfaces draw it.";

/// The boundary, in four named parts: what the part is, what it carries, and
/// the single rule that governs it. Text only. There is no diagram library
/// here and there is not going to be one.
const BOUNDARY: &[(&str, &str, &str)] = &[
    (
        "Rust kernel",
        "state and commands",
        "Deterministic transitions on saturating arithmetic. The kernel knows nothing about renderers; adapters depend inward, never the reverse.",
    ),
    (
        "Semantic DOM",
        "meaning",
        "A document renders as a document, with headings, lists, roles, and real focus order. Nothing a reader must read is painted into a canvas.",
    ),
    (
        "Canvas surface",
        "density",
        "One camera, one redraw gate, one listener registry. Zero heap allocation inside a frame, and an idle scene draws nothing at all.",
    ),
    (
        "Python binding",
        "control",
        "Native extension and pure-Python fallback stay contract-equivalent, and every crossing is batched. A behaviour that differs is a test failure.",
    ),
];

// ---------------------------------------------------------------------------
// Band 2: what is true, measured
// ---------------------------------------------------------------------------

/// The live figures, each read from the thing it describes.
///
/// This exists as a struct rather than as five expressions inline in the
/// markup so a test can assert every field against its own source. A number on
/// a page nobody can check is a number that has already drifted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub color_tokens: usize,
    pub motion_tokens: usize,
    pub routes: usize,
    pub composites: usize,
    pub bundle_kib: f32,
}

/// Read every figure from its source. No cache: this runs once per mount of a
/// page that then does nothing, and a cache would be a second copy to keep
/// honest.
#[must_use]
pub fn measured() -> Measured {
    Measured {
        color_tokens: ui_theme::color_pairs().len(),
        motion_tokens: ui_theme::motion_pairs().len(),
        routes: ROUTES.len(),
        composites: ROUTES
            .iter()
            .filter(|r| matches!(r.kind, Kind::Scene | Kind::Document))
            .count(),
        bundle_kib: BUNDLE_KIB,
    }
}

// ---------------------------------------------------------------------------
// Band 3: where to go
// ---------------------------------------------------------------------------

/// Where a composite's content actually comes from.
///
/// Prose rather than a number, so it is written here rather than read. It is
/// still pinned: [`every_card_names_its_data_source`] fails if a top-level nav
/// route ever appears without one, and the paths are proven to be real routes
/// rather than typos. "No sample content dressed as real" is the rule, so a
/// fixture says it is a fixture.
fn data_source(path: &str) -> Option<&'static str> {
    match path {
        "/observatory" => Some(
            "examples/data/corpus.jsonld, a sample JSON-LD graph validated by ui_protocol::corpus",
        ),
        "/node-plane" => Some(
            "examples/data/orchestration.json, a sample run whose every walk is legal in ui_protocol::trajectory",
        ),
        p if p == super::resume::PATH => {
            Some("Authored content passed in as props; unfilled fields stay bracketed")
        }
        p if p == super::portfolio::PATH => Some(
            "This kit plus the BlueSphere export, cited by token and part; a missing binding renders as a stated gap",
        ),
        _ => None,
    }
}

/// The composites a visitor should go and look at: exactly the top-level nav
/// tabs, in nav order. Derived rather than listed, so a route added to the nav
/// cannot be missing from the hero.
fn cards() -> impl Iterator<Item = (&'static super::Route, &'static str)> {
    NAV.iter().filter_map(|item| match item {
        NavItem::Link(path) => {
            let route = super::lookup(path)?;
            Some((route, data_source(path).unwrap_or("Source not declared")))
        }
        NavItem::Menu(_) => None,
    })
}

// ---------------------------------------------------------------------------
// Render
// ---------------------------------------------------------------------------

pub fn route() -> Element {
    let m = measured();
    rsx! {
        section { class: "hero",

            header { class: "hero-head",
                p { class: "eyebrow", "Universal UI Kit · overview" }
                h1 { class: "hero-thesis", "{THESIS}" }
                p { class: "lede",
                    "The repository is the reference. One authoritative kernel, one token document, one camera. This gallery is the showcase. Every page below is drawn by the code the reference ships, from data that validated at the edge or was refused."
                }
            }

            div { class: "hero-bound",
                for (part , carries , rule) in BOUNDARY {
                    article { class: "hero-part", key: "{part}",
                        h2 { "{part}" }
                        p { class: "hero-carries", "{carries}" }
                        p { class: "hero-rule", "{rule}" }
                    }
                }
            }

            section { class: "hero-band", aria_label: "Measured facts",
                div { class: "khead",
                    h2 { "What is true, measured" }
                    span { class: "c", "each figure read from its own source" }
                }
                div { class: "statestrip",
                    Figure { label: "colour tokens", value: "{m.color_tokens}", from: "ui_theme::color_pairs()" }
                    Figure { label: "motion tokens", value: "{m.motion_tokens}", from: "ui_theme::motion_pairs()" }
                    Figure { label: "routes", value: "{m.routes}", from: "routes::ROUTES" }
                    Figure { label: "composites", value: "{m.composites}", from: "ROUTES, by kind" }
                    Figure {
                        label: "KiB brotli",
                        value: "{m.bundle_kib}",
                        from: "measured by just check",
                    }
                }
                p { class: "note",
                    "A running page cannot weigh itself, so the payload is a constant and a gate. The build measures the shipped .wasm.br and fails if it drifts from this page by more than three percent, or exceeds "
                    "{BUNDLE_KIB_MAX}"
                    " KiB."
                }
            }

            section { class: "hero-band", aria_label: "Where to go",
                div { class: "khead",
                    h2 { "Where to go" }
                    span { class: "c", "each names the data it draws" }
                }
                div { class: "hero-cards",
                    for (route , source) in cards() {
                        a {
                            class: "hero-card",
                            key: "{route.path}",
                            href: "#{route.path}",
                            "data-built": if route.built() { "true" } else { "false" },
                            span { class: "kname", "{kind_label(route.kind)}" }
                            h3 { "{route.title}" }
                            p { "{source}" }
                        }
                    }
                }
            }
        }
    }
}

/// One measured figure. Two callers would be five call sites here; the reason
/// it is a component rather than five copies of the same six lines is that the
/// label/value/source triple has to stay in the same shape across all of them.
#[component]
fn Figure(label: &'static str, value: String, from: &'static str) -> Element {
    rsx! {
        div { class: "stat hero-stat",
            span { class: "l", "{label}" }
            span { class: "v", "{value}" }
            span { class: "hero-from", "{from}" }
        }
    }
}

const fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Overview => "overview",
        Kind::Document => "document",
        Kind::Library => "library",
        Kind::Scene => "scene composite",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §5.3. Every figure on the strip equals the thing it claims to describe.
    #[test]
    fn hero_numbers_come_from_their_sources() {
        let m = measured();
        assert_eq!(m.color_tokens, ui_theme::color_pairs().len());
        assert_eq!(m.motion_tokens, ui_theme::motion_pairs().len());
        assert_eq!(m.routes, ROUTES.len());
        assert_eq!(m.routes, 9, "the route contract names nine routes");
        assert_eq!(
            m.composites,
            ROUTES
                .iter()
                .filter(|r| matches!(r.kind, Kind::Scene | Kind::Document))
                .count()
        );
        assert!(m.color_tokens > 0 && m.motion_tokens > 0);
    }

    /// §5.3. The declared payload is inside the ceiling agreed for the run.
    /// That it matches the *built* artefact is settled by `just check`;
    /// a host test can only prove the claim is not already out of bounds.
    #[test]
    fn bundle_const_is_within_budget() {
        // Read through `measured()` rather than naming the consts directly:
        // an assertion over two constants is a tautology the compiler folds
        // away, and clippy is right to reject it. This asserts the figure the
        // page actually renders.
        let declared = measured().bundle_kib;
        assert!(declared > 0.0, "the page declares no payload");
        assert!(declared <= BUNDLE_KIB_MAX, "{declared} KiB is over ceiling");
    }

    #[test]
    fn the_boundary_has_four_named_parts() {
        assert_eq!(BOUNDARY.len(), 4);
        for (part, carries, rule) in BOUNDARY {
            assert!(!part.trim().is_empty());
            assert!(!carries.trim().is_empty());
            assert!(rule.len() > 40, "{part} has no real rule");
        }
        assert!(!THESIS.trim().is_empty());
    }

    /// Band 3 is derived from the nav, so it cannot omit a top-level route.
    /// Every path it names has to be a real route, which is what catches a
    /// typo in `data_source`.
    #[test]
    fn every_card_names_its_data_source() {
        let listed: Vec<_> = cards().collect();
        assert_eq!(listed.len(), 4, "four composites are shown");
        for (route, source) in listed {
            assert!(
                data_source(route.path).is_some(),
                "{} has no declared data source",
                route.path
            );
            assert!(source.len() > 20);
        }
    }

    /// `data_source` matches two scene paths as literals because the scene
    /// modules are behind a feature flag and their `PATH` consts are not
    /// always compiled. This is the assertion that keeps those literals real.
    #[test]
    fn the_literal_scene_paths_are_real_routes() {
        for path in ["/observatory", "/node-plane"] {
            assert!(super::super::lookup(path).is_some(), "{path}");
            assert!(data_source(path).is_some(), "{path}");
        }
        assert!(data_source("/nope").is_none());
    }

    #[test]
    fn the_hero_is_the_default_route() {
        assert_eq!(PATH, "/");
        assert_eq!(super::super::DEFAULT_PATH, PATH);
        assert_eq!(
            super::super::lookup(PATH).map(|r| r.kind),
            Some(Kind::Overview)
        );
    }

    // -----------------------------------------------------------------------
    // The rendered page
    //
    // `route()` takes no hooks and touches no `web_sys`, so it renders on the
    // host through a `VirtualDom`, with no browser and no new dependency.
    // Without this, every test above passes against a `route()` gutted to an empty
    // `<section class="hero">`: they check the data the bands are built from,
    // not that the bands are built.
    // -----------------------------------------------------------------------

    /// Every text node and every `href` the hero emits on first render.
    fn rendered() -> (Vec<String>, Vec<String>) {
        use dioxus::core::{AttributeValue, Mutation, VirtualDom};

        let mut dom = VirtualDom::new(route);
        let mut texts = Vec::new();
        let mut hrefs = Vec::new();
        for edit in &dom.rebuild_to_vec().edits {
            match edit {
                Mutation::CreateTextNode { value, .. } => texts.push(value.clone()),
                Mutation::SetAttribute {
                    name: "href",
                    value: AttributeValue::Text(value),
                    ..
                } => hrefs.push(value.clone()),
                _ => {}
            }
        }
        (texts, hrefs)
    }

    /// Band 1 renders all four parts, not just declares them.
    #[test]
    fn the_rendered_page_carries_the_whole_boundary() {
        let (texts, _) = rendered();
        assert!(
            texts.iter().any(|t| t == THESIS),
            "the thesis is not on the page"
        );
        for (part, carries, rule) in BOUNDARY {
            for piece in [part, carries, rule] {
                assert!(
                    texts.iter().any(|t| t == piece),
                    "{part}: {piece} is not on the page"
                );
            }
        }
    }

    /// Band 2 renders every figure *and* the source it claims to read it from.
    #[test]
    fn the_rendered_strip_prints_every_measured_figure() {
        let m = measured();
        let (texts, _) = rendered();
        let expected = [
            (m.color_tokens.to_string(), "ui_theme::color_pairs()"),
            (m.motion_tokens.to_string(), "ui_theme::motion_pairs()"),
            (m.routes.to_string(), "routes::ROUTES"),
            (m.composites.to_string(), "ROUTES, by kind"),
            (BUNDLE_KIB.to_string(), "measured by just check"),
        ];
        for (value, from) in expected {
            assert!(texts.contains(&value), "{value} is not on the strip");
            assert!(
                texts.iter().any(|t| t == from),
                "{from} is not on the strip"
            );
        }
    }

    /// Band 3 renders one linked card per top-level nav route, each carrying
    /// the data source `data_source` declares for it.
    #[test]
    fn the_rendered_cards_link_every_composite() {
        let (texts, hrefs) = rendered();
        let listed: Vec<_> = cards().collect();
        assert_eq!(listed.len(), 4);
        for (route, source) in listed {
            let href = format!("#{}", route.path);
            assert!(hrefs.contains(&href), "no card links {href}");
            assert!(
                texts.iter().any(|t| t == route.title),
                "{} has no card title",
                route.path
            );
            assert!(
                texts.iter().any(|t| t == source),
                "{} does not name its source",
                route.path
            );
        }
        assert_eq!(hrefs.len(), 4, "the hero links exactly the four nav routes");
    }
}
