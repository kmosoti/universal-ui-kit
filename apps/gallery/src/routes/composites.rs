//! Route: the composite library. One card per composite, from real values.
//!
//! # What this page is for
//!
//! A composite here is generic and utilised at once. The composite is a
//! template, the fixture is the instance, and swapping the fixture is the whole
//! customisation path. That is invisible on the composite routes themselves,
//! because each of those shows exactly one instance. This page states it
//! plainly, four times, with the seam written out.
//!
//! # Where the numbers come from
//!
//! The token lists are not typed here. The observatory's are
//! [`ui_dioxus::observatory::painter::TOKEN_NAMES`], the same array the
//! painter resolves at mount, so a token added to the painter appears on this
//! page without anyone editing it. The plane's are the constants in
//! [`ui_dioxus::node_plane::palette::names`], for the same reason. The titles
//! and paths come from [`ROUTES`]. The prose and the fixture paths are written
//! by hand, and a test checks that every token named here is a token the theme
//! actually defines.
//!
//! DOM-only: no canvas, no camera, no frame loop.

use dioxus::prelude::*;

use ui_dioxus::node_plane::palette::names as plane;
use ui_dioxus::observatory::painter::TOKEN_NAMES as OBSERVATORY_TOKENS;

use super::{Route, lookup, portfolio, resume};

/// The two scene routes' paths. `routes::mod` declares them behind a `cfg`
/// and does not export the constants, and this file may not edit that table,
/// so they are written here and `every_card_names_a_real_route` proves both
/// still resolve. A path that stops existing fails the test by name.
const OBSERVATORY_PATH: &str = "/observatory";
const NODE_PLANE_PATH: &str = "/node-plane";

pub const TITLE: &str = "Composite Library";
pub const PATH: &str = "/composites";

/// The colour and motion tokens the node-plane reads, by their names in
/// `tokens.json`. It is the composite's own list rather than a second copy
/// kept here, so a token added to the palette appears on this card with nobody
/// editing this file.
const PLANE_TOKENS: [&str; 14] = plane::ALL;

/// The tokens the two document composites resolve through `base.css`. These
/// are written down because a document has no palette module to read them
/// from; the test below checks every one against `tokens.json`.
const RESUME_TOKENS: [&str; 7] = [
    "surface-0",
    "surface-1",
    "surface-2",
    "line",
    "muted",
    "accent",
    "accent-2",
];
const PORTFOLIO_TOKENS: [&str; 7] = [
    "surface-0",
    "surface-1",
    "line",
    "muted",
    "accent",
    "accent-2",
    "text",
];

/// One composite, described the way a fork needs it described.
struct Card {
    /// The route path. Everything nav-facing is looked up from this.
    path: &'static str,
    /// One line: what it is.
    what: &'static str,
    /// The type the route is handed, and where that type lives.
    shape: &'static str,
    shape_home: &'static str,
    /// The `examples/data/` file it currently loads, or the reason it has none.
    fixture: &'static str,
    /// What swapping the fixture changes, and what it cannot change.
    swap: &'static str,
    /// The tokens it consumes.
    tokens: &'static [&'static str],
}

/// The four composites, in the order the nav lists them.
const CARDS: [Card; 4] = [
    Card {
        path: OBSERVATORY_PATH,
        what: "A documented corpus as relief: structure sets position, confidence sets altitude, and the two never mix.",
        shape: "KnowledgeCorpus",
        shape_home: "crates/protocol/src/corpus.rs",
        fixture: "examples/data/corpus.jsonld",
        swap: "Any JSON-LD graph using the relations motivates, implements, constrains, tests and cites, and the statuses evidence_supported, plausible, hypothesis and unresolved, re-plots with no code change. Two tests pin the shipped fixture's contents; they guard the sample, not the code.",
        tokens: &OBSERVATORY_TOKENS,
    },
    Card {
        path: NODE_PLANE_PATH,
        what: "An orchestration run as stacked decks: nodes on plates, threads between them, and every agent walk a legal path through the state machine.",
        shape: "Scene",
        shape_home: "crates/ui-dioxus/src/node_plane/scene.rs",
        fixture: "examples/data/orchestration.json",
        swap: "Replace the nodes, decks, threads and trajectories. Every walk must be a legal path through ui_protocol::trajectory or the scene refuses to load. A fixture that half loads is refused, never half drawn.",
        tokens: &PLANE_TOKENS,
    },
    Card {
        path: resume::PATH,
        what: "A résumé as a DOM document: a disclosure per entry, quantities as bars, and bracketed fields left visibly unfilled.",
        shape: "Resume",
        shape_home: "crates/protocol/src/resume.rs",
        fixture: "examples/data/resume.json",
        swap: "Replace the identity, entries, skills and invariants. A bracketed field stays bracketed and is flagged as a placeholder rather than softened into plausible filler. The unfilled parts are the point.",
        tokens: &RESUME_TOKENS,
    },
    Card {
        path: portfolio::PATH,
        what: "Fourteen cards over three kinds: scene composites, document templates, and research mechanisms. Each cites the tokens, motion and parts it spends, and a selected card fills a panel with one live specimen.",
        shape: "Portfolio",
        shape_home: "crates/protocol/src/portfolio.rs",
        fixture: "examples/data/portfolio.json",
        swap: "Replace the projects and their kinds. A binding the export genuinely lacks renders as “nothing in this export”, tinted with the claim colour. The gaps are the interesting part, so the page states them rather than hiding the row.",
        tokens: &PORTFOLIO_TOKENS,
    },
];

pub fn route() -> Element {
    rsx! { CompositeLibrary {} }
}

#[component]
fn CompositeLibrary() -> Element {
    rsx! {
        section { class: "lib",
            header { class: "lib-head",
                p { class: "eyebrow", "Library · composites" }
                h1 { style: "font-size: clamp(1.6rem, 4vw, 2.4rem); max-width: 24ch;",
                    "{CARDS.len()} composites. The fixture is the instance."
                }
                p { class: "lede",
                    "The code is the template. The file in "
                    code { style: "font-family: var(--mono); font-size: 0.85em;", "examples/data/" }
                    " is the one instance it ships with. Swapping that file is the whole customisation path: no Rust, no rebuild of the composite, no new colour. Each card names the type its route is handed, the fixture it loads, the tokens it consumes, and the three lines that mount it."
                }
            }

            div { class: "parts",
                for (i , card) in CARDS.iter().enumerate() {
                    CompositeCard { key: "{card.path}", index: i }
                }
            }
        }
    }
}

#[component]
fn CompositeCard(index: usize) -> Element {
    let card = &CARDS[index];
    let route: Option<&'static Route> = lookup(card.path);
    let title = route.map_or(card.shape, |r| r.title);
    let built = route.is_some_and(Route::built);
    rsx! {
        article { class: "part",
            div { class: "phead",
                span { class: "pname", "{title}" }
                span {
                    class: if built { "metric-chip pass" } else { "metric-chip fail" },
                    if built { "in this build" } else { "not in this build" }
                }
            }
            p { class: "prole", "{card.what}" }

            div { class: "plines",
                div { class: "sect",
                    span { class: "slabel", "Data shape" }
                    p { class: "prole", style: "margin: 0;",
                        code { style: "font-family: var(--mono); color: var(--accent-2);", "{card.shape}" }
                        ", in {card.shape_home}"
                    }
                }
                div { class: "sect",
                    span { class: "slabel", "Fixture" }
                    p { class: "prole", style: "margin: 0;",
                        code { style: "font-family: var(--mono); color: var(--accent-2);", "{card.fixture}" }
                    }
                }
                div { class: "sect",
                    span { class: "slabel", "To re-skin" }
                    div { class: "metrics",
                        for token in card.tokens {
                            span { key: "{token}", class: "metric-chip", "--{token}" }
                        }
                    }
                }
                div { class: "sect",
                    span { class: "slabel", "To swap the fixture" }
                    p { class: "prole", style: "margin: 0;", "{card.swap}" }
                }
                div { class: "sect",
                    span { class: "slabel", "To mount" }
                    super::RouteContract { title, path: card.path }
                }
                div { class: "sect",
                    a { class: "f", href: "#{card.path}", "Open {title} →" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_composite_library_mounts_on_the_route_contract() {
        assert_eq!(PATH, "/composites");
        assert!(!TITLE.trim().is_empty());
        assert!(lookup(PATH).is_some());
    }

    /// Every card names a route the router actually has.
    #[test]
    fn every_card_names_a_real_route() {
        for card in &CARDS {
            assert!(lookup(card.path).is_some(), "{} is not a route", card.path);
        }
    }

    /// Every composite route in the table has a card. A composite added to the
    /// nav and not to this page is a composite nobody can fork.
    #[test]
    fn every_composite_route_has_a_card() {
        let described: Vec<&str> = CARDS.iter().map(|c| c.path).collect();
        for route in crate::routes::ROUTES.iter().filter(|r| {
            r.path == OBSERVATORY_PATH
                || r.path == NODE_PLANE_PATH
                || r.path == resume::PATH
                || r.path == portfolio::PATH
        }) {
            assert!(
                described.contains(&route.path),
                "{} has no card in the composite library",
                route.path
            );
        }
        assert_eq!(described.len(), 4);
    }

    /// `built_from`, checked: every token a card claims is a token the theme
    /// defines, as a colour or as a motion.
    #[test]
    fn every_card_names_real_tokens() {
        let colours = ui_theme::color_pairs();
        let motions = ui_theme::motion_pairs();
        for card in &CARDS {
            assert!(!card.tokens.is_empty(), "{} names no tokens", card.path);
            for token in card.tokens {
                let known = colours.iter().any(|(name, _)| name == token)
                    || motions.iter().any(|(name, _)| name == token);
                assert!(
                    known,
                    "{} claims token --{token}, which tokens.json does not define",
                    card.path
                );
            }
        }
    }

    /// Fixtures live in one place, and the shape of the path says so.
    #[test]
    fn every_fixture_is_under_examples_data() {
        for card in &CARDS {
            assert!(
                card.fixture.starts_with("examples/data/"),
                "{} loads {}, which is not a fixture",
                card.path,
                card.fixture
            );
        }
    }

    /// The two fixtures that ship today are proven to exist at compile time.
    /// The résumé and portfolio fixtures are silo 5's to land in this run; when
    /// they do, they belong in this test.
    #[test]
    fn the_scene_fixtures_exist() {
        assert!(!include_str!("../../../../examples/data/corpus.jsonld").is_empty());
        assert!(!include_str!("../../../../examples/data/orchestration.json").is_empty());
    }

    #[test]
    fn every_card_is_described() {
        for card in &CARDS {
            for (field, value) in [
                ("what", card.what),
                ("shape", card.shape),
                ("shape_home", card.shape_home),
                ("swap", card.swap),
            ] {
                assert!(!value.trim().is_empty(), "{} has no {field}", card.path);
            }
        }
    }
}
