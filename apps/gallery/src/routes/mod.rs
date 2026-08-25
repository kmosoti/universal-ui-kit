//! Every route in the gallery, declared in one place.
//!
//! ## The route contract (frozen, run `showcase-v030` §1.2)
//!
//! A composite mounts as three items and nothing else:
//!
//! ```ignore
//! pub fn route() -> Element;   // renders the composite
//! pub const TITLE: &str;       // nav label
//! pub const PATH: &str;        // url path
//! ```
//!
//! Data is passed in as props. A route never fetches its own data.
//!
//! ## Two lists, one truth
//!
//! [`ROUTES`] is the flat truth: the router and every test read it. [`NAV`] is
//! presentation order only, and names routes by path rather than repeating
//! them. Two tests prove the lists cannot drift — every route except the hero
//! is reachable from the nav, and every path the nav names resolves.
//!
//! ## Silo ownership during this run
//!
//! **This file is frozen.** It was written in step 0 precisely so five silos
//! could add routes without merging into one file. A silo does not edit it:
//! landing a route means replacing that route's own module and telling the
//! synthesizer to strike it from [`STUBBED`].

pub mod composites;
pub mod guide;
pub mod hero;
pub mod library;
pub mod portfolio;
pub mod resume;

// Ordinary modules. These were `include!` blocks while the two files were
// absent, because rustfmt resolves every `mod` item regardless of `cfg` and
// `cargo fmt --check` fails for the whole workspace on a missing one. Both
// files now exist, and `include!` cost more than it bought: an included file
// is a fragment, not a module, so its `//!` header is a compile error (E0753).
// A `mod` item imposes nothing on a peer's file.
#[cfg(feature = "scenes")]
pub mod node_plane;
#[cfg(feature = "scenes")]
pub mod observatory;

use dioxus::prelude::*;

/// Which surface a route belongs to. Structure, not state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The overview. DOM-only, and deliberately animates nothing: an idle
    /// landing page costs no Rust at all.
    Overview,
    /// DOM-only. No canvas, no camera, no per-frame work.
    Document,
    /// Rendered from `tokens.json`, so it cannot drift from the tokens.
    Library,
    /// A scene composite over the frozen `ui_dioxus::iso` camera.
    Scene,
}

/// One entry in the nav. `path` is the url, `title` is the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub title: &'static str,
    pub path: &'static str,
    pub kind: Kind,
}

/// Routes whose module is still the step-0 stub.
///
/// [`Route::built`] is *derived* from this rather than stored beside it. A
/// stored flag is a second list to keep in sync, and the way that fails is the
/// nav claiming a composite the build does not have — which is exactly the
/// failure the flag exists to prevent. One list, one truth.
///
/// The synthesizer strikes an entry when the owning silo's route lands.
// All nine routes have landed. The list stays so the mechanism (and its
// tests) survive to the next run that stubs a route.
const STUBBED: &[&str] = &[];

/// The panel a route renders when its fixture refuses to load.
///
/// Every composite in the gallery validates at the edge, so every one of them
/// has this branch, and before this component each wrote it out again. Three
/// of the four were the same six lines with a different noun; the fourth, the
/// node-plane's, used `np-`prefixed classes that live in `NODE_PLANE_CSS` —
/// which is mounted *inside* the `NodePlane` component and therefore is not in
/// the document at the moment this panel is on screen, because the component
/// never mounted. That panel rendered unstyled, and one of its class names
/// (`np-load-error`) was not defined in any stylesheet at all.
///
/// So this is not only four copies collapsed into one: it is the copies
/// agreeing on the version that works. `.panel`, `.eyebrow` and `.note` come
/// from `base.css`, which the shell mounts globally, so the panel is styled no
/// matter which composite refused. `role="alert"` — which only the node-plane
/// had — now applies to all four, so a screen reader is told in every case.
#[component]
pub fn FixturePanel(
    /// The composite whose fixture refused, for the eyebrow.
    composite: &'static str,
    /// One sentence, in this composite's own words.
    headline: &'static str,
    /// The loader's own error. Shown verbatim: a refused fixture says why.
    reason: String,
) -> Element {
    rsx! {
        section { class: "panel", role: "alert",
            p { class: "eyebrow", "{composite}" }
            h1 { "{headline}" }
            // Never a half-render. A partially drawn composite asserts
            // relations, entries or projects that were silently dropped.
            p { class: "note", "{reason}" }
        }
    }
}

/// The three-line route contract, verbatim, with the composite's own title
/// and path substituted. There is no fourth line: a composite that needs one
/// is a composite that has stopped being a mount point.
///
/// Two pages print it, the composite library and the portfolio's
/// how-this-page-is-built strip, which is why it lives here beside
/// [`FixturePanel`] rather than in either route.
#[component]
pub fn RouteContract(title: &'static str, path: &'static str) -> Element {
    rsx! {
        pre {
            style: "margin: 0; padding: var(--space-2); overflow-x: auto; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); font-family: var(--mono); font-size: 0.66rem; line-height: 1.7;",
            code {
                "pub fn route() -> Element;\n"
                "pub const TITLE: &str = \"{title}\";\n"
                "pub const PATH: &str = \"{path}\";"
            }
        }
    }
}

impl Route {
    /// Whether this route's composite is actually in this build.
    ///
    /// A route that is declared but not built says so in the nav rather than
    /// 404ing or, worse, rendering an empty page that looks finished.
    #[must_use]
    pub fn built(&self) -> bool {
        if STUBBED.contains(&self.path) {
            return false;
        }
        self.kind != Kind::Scene || cfg!(feature = "scenes")
    }
}

const HERO: Route = Route {
    title: hero::TITLE,
    path: hero::PATH,
    kind: Kind::Overview,
};
const ASSETS: Route = Route {
    title: library::color::TITLE,
    path: library::color::PATH,
    kind: Kind::Library,
};
const ANIMATIONS: Route = Route {
    title: library::motion::TITLE,
    path: library::motion::PATH,
    kind: Kind::Library,
};
const GUIDE: Route = Route {
    title: guide::TITLE,
    path: guide::PATH,
    kind: Kind::Document,
};
const COMPOSITES: Route = Route {
    title: composites::TITLE,
    path: composites::PATH,
    kind: Kind::Document,
};
const RESUME: Route = Route {
    title: resume::TITLE,
    path: resume::PATH,
    kind: Kind::Document,
};
const PORTFOLIO: Route = Route {
    title: portfolio::TITLE,
    path: portfolio::PATH,
    kind: Kind::Document,
};

// The two scene routes. When their source files are compiled, the nav label
// and url come from the composite's own `TITLE`/`PATH` constants, exactly as
// the route contract says. When they are not, the entry still exists — with
// the same url, so a link never breaks — and `Route::built` reports false.
#[cfg(feature = "scenes")]
const NODE_PLANE: Route = Route {
    title: node_plane::TITLE,
    path: node_plane::PATH,
    kind: Kind::Scene,
};
#[cfg(not(feature = "scenes"))]
const NODE_PLANE: Route = Route {
    title: "Node-Plane",
    path: "/node-plane",
    kind: Kind::Scene,
};

#[cfg(feature = "scenes")]
const OBSERVATORY: Route = Route {
    title: observatory::TITLE,
    path: observatory::PATH,
    kind: Kind::Scene,
};
#[cfg(not(feature = "scenes"))]
const OBSERVATORY: Route = Route {
    title: "Observatory",
    path: "/observatory",
    kind: Kind::Scene,
};

/// All nine routes. This slice is the router; there is no second list to keep
/// in sync with it.
pub const ROUTES: &[Route] = &[
    HERO,
    ASSETS,
    ANIMATIONS,
    GUIDE,
    COMPOSITES,
    RESUME,
    PORTFOLIO,
    NODE_PLANE,
    OBSERVATORY,
];

// ---------------------------------------------------------------------------
// Nav
// ---------------------------------------------------------------------------

/// A nav dropdown: a label, and the routes it holds, named by path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavGroup {
    pub label: &'static str,
    pub items: &'static [&'static str],
}

/// One item in the nav bar: a plain tab, or a disclosure holding several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavItem {
    Link(&'static str),
    Menu(&'static NavGroup),
}

/// The library disclosure. Four items, in the order they were asked for.
pub const LIBRARY_GROUP: NavGroup = NavGroup {
    label: "Library",
    items: &[
        library::color::PATH,
        library::motion::PATH,
        guide::PATH,
        composites::PATH,
    ],
};

/// Presentation order. The hero is reached from the brand mark, not a tab, so
/// it is deliberately absent — the tests know that and check for it.
pub const NAV: &[NavItem] = &[
    NavItem::Menu(&LIBRARY_GROUP),
    NavItem::Link(OBSERVATORY.path),
    NavItem::Link(NODE_PLANE.path),
    NavItem::Link(RESUME.path),
    NavItem::Link(PORTFOLIO.path),
];

/// The route shown when the url names nothing.
pub const DEFAULT_PATH: &str = hero::PATH;

/// Urls that used to be routes, and where they went.
///
/// The library pages moved from `/library/*` to the nav's own vocabulary. A
/// link someone already has must not break, so the old paths resolve rather
/// than falling through to the default.
const LEGACY: &[(&str, &str)] = &[
    ("/library/colour", library::color::PATH),
    ("/library/motion", library::motion::PATH),
    ("/colour", library::color::PATH),
    ("/motion", library::motion::PATH),
];

/// Resolve a url path to a route, or `None` if no route claims it.
#[must_use]
pub fn lookup(path: &str) -> Option<&'static Route> {
    ROUTES.iter().find(|r| r.path == path)
}

/// Where a retired url now points, or `None` if it was never a url here.
#[must_use]
pub fn legacy(path: &str) -> Option<&'static str> {
    LEGACY
        .iter()
        .find(|(old, _)| *old == path)
        .map(|(_, new)| *new)
}

/// Resolve any url the shell might be handed: a live route, a retired one, or
/// nothing — in which case the caller falls back to [`DEFAULT_PATH`].
#[must_use]
pub fn resolve(path: &str) -> Option<&'static str> {
    if let Some(route) = lookup(path) {
        return Some(route.path);
    }
    legacy(path)
}

/// Which nav item, if any, holds `path`. The shell uses this to mark a
/// disclosure as current when the visitor is on one of its pages.
#[must_use]
pub fn nav_group_of(path: &str) -> Option<&'static NavGroup> {
    NAV.iter().find_map(|item| match item {
        NavItem::Menu(group) if group.items.contains(&path) => Some(*group),
        _ => None,
    })
}

/// Render the composite mounted at `path`.
pub fn render(path: &str) -> Element {
    match path {
        p if p == hero::PATH => hero::route(),
        p if p == library::color::PATH => library::color_route(),
        p if p == library::motion::PATH => library::motion_route(),
        p if p == guide::PATH => guide::route(),
        p if p == composites::PATH => composites::route(),
        p if p == resume::PATH => resume::route(),
        p if p == portfolio::PATH => portfolio::route(),
        #[cfg(feature = "scenes")]
        p if p == node_plane::PATH => node_plane::route(),
        #[cfg(feature = "scenes")]
        p if p == observatory::PATH => observatory::route(),
        other => pending(other),
    }
}

/// A declared route whose composite is not in this build. It states that
/// plainly; it never pretends to be finished.
fn pending(path: &str) -> Element {
    let title = lookup(path).map_or("Unknown route", |r| r.title);
    rsx! {
        section { class: "lib",
            header { class: "lib-head",
                p { class: "eyebrow", "Route declared · composite not in this build" }
                h1 { style: "font-size: clamp(1.6rem, 4vw, 2.4rem);", "{title}" }
                p { class: "lede",
                    "This route is part of the frozen route contract and is listed in the nav, but its composite source file is not compiled into this build. Rebuild with "
                    code { style: "font-family: var(--mono); font-size: 0.85em;", "--features scenes" }
                    " once it lands. Nothing here is sample content standing in for the real thing."
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every route that validates a fixture at the edge, with its source.
    /// Read from the files rather than retyped: a copy would let the two
    /// drift and this test would still pass.
    const REFUSING_ROUTES: [(&str, &str); 4] = [
        ("node_plane", include_str!("node_plane.rs")),
        ("observatory", include_str!("observatory.rs")),
        ("resume", include_str!("resume.rs")),
        ("portfolio", include_str!("portfolio.rs")),
    ];

    /// A refusal panel must be styled by a stylesheet that is in the document
    /// at the moment it renders.
    ///
    /// This is a regression test for a defect no silo could see, because it
    /// spanned two of them. The node-plane's refusal branch wrote its own
    /// markup in `np-`prefixed classes, which live in `NODE_PLANE_CSS` — and
    /// `NODE_PLANE_CSS` is mounted *inside* the `NodePlane` component, which
    /// by definition has not mounted when its fixture was refused. The panel
    /// rendered unstyled, and one of its classes, `np-load-error`, was
    /// defined in no stylesheet anywhere in the tree.
    #[test]
    fn every_fixture_refusal_is_the_shared_panel() {
        for (name, src) in REFUSING_ROUTES {
            assert!(
                src.contains("FixturePanel"),
                "{name} writes its own refusal panel instead of the shared one"
            );
            assert!(
                !src.contains("np-load-error"),
                "{name} names np-load-error, which no stylesheet defines"
            );
        }
        // `.panel`, `.eyebrow` and `.note` come from base.css, which the shell
        // mounts globally, so the panel is styled whichever composite refused.
        for rule in [".panel {", ".eyebrow {", ".note {"] {
            assert!(
                ui_theme::BASE_CSS.contains(rule),
                "{rule} is not in the globally mounted stylesheet"
            );
        }
    }

    /// The two floating cards in the kit, sliced out of the files that
    /// declare them. Read rather than retyped, for the same reason
    /// `REFUSING_ROUTES` is.
    const MODAL_CARDS: [(&str, &str, &str); 2] = [
        (
            "the ATS PDF window",
            "fn PdfWindow(",
            include_str!("resume.rs"),
        ),
        (
            "the trajectory overlay",
            "fn TrajectoryOverlay(",
            include_str!("../../../../crates/ui-dioxus/src/node_plane/mod.rs"),
        ),
    ];

    /// One item's source, from its signature to the next item.
    fn item<'a>(src: &'a str, signature: &str) -> &'a str {
        let at = src
            .find(signature)
            .unwrap_or_else(|| panic!("`{signature}` is not in this file any more"));
        let rest = &src[at..];
        &rest[..rest.find("\n#[").unwrap_or(rest.len())]
    }

    /// Both floating cards answer the keyboard the same way.
    ///
    /// They are not one component and this test is not asking them to be: one
    /// holds a state machine and one control, the other holds a preview frame
    /// and two, and their markup and classes have nothing in common. What they
    /// share is a contract, and a contract is what drifted. The résumé's card
    /// shipped without the focus handback its stated pattern, the node-plane
    /// overlay, has carried since v030; the verifier found it by reading both
    /// files side by side, which is not a thing a gate does. This is that gate.
    #[test]
    fn every_floating_card_answers_the_keyboard_the_same_way() {
        for (name, signature, src) in MODAL_CARDS {
            let card = item(src, signature);
            for (needle, why) in [
                (
                    "role: \"dialog\"",
                    "it must be a dialog to be announced as one",
                ),
                ("aria_modal: \"true\"", "it claims the page behind it"),
                ("tabindex: \"-1\"", "an unfocusable card receives no keys"),
                ("Key::Escape", "Escape must close it"),
                ("Key::Tab", "aria-modal claims the page; Tab must not leave"),
                (
                    "prevent_default()",
                    "the browser's own Tab and Escape must not also run",
                ),
                (
                    "focus_by_id",
                    "focus is moved by id, because onmounted does not fire",
                ),
                (
                    "use_effect(move ||",
                    "focus lands by effect, after the DOM is written",
                ),
                (
                    "aria_hidden: \"true\"",
                    "the scrim is decoration, not content",
                ),
                ("on_close.call(())", "the scrim closes the card"),
            ] {
                assert!(card.contains(needle), "{name} is missing `{needle}`: {why}");
            }
        }
    }

    #[test]
    fn all_nine_routes_are_declared() {
        assert_eq!(ROUTES.len(), 9, "the route contract names nine routes");
    }

    #[test]
    fn paths_are_unique_and_rooted() {
        for (i, r) in ROUTES.iter().enumerate() {
            assert!(r.path.starts_with('/'), "{} is not root-relative", r.path);
            assert!(!r.title.trim().is_empty());
            for other in &ROUTES[i + 1..] {
                assert_ne!(r.path, other.path, "duplicate route path {}", r.path);
            }
        }
    }

    #[test]
    fn the_default_route_is_the_hero() {
        assert_eq!(DEFAULT_PATH, hero::PATH);
        assert!(lookup(DEFAULT_PATH).is_some());
    }

    #[test]
    fn unknown_path_does_not_resolve() {
        assert!(lookup("/nope").is_none());
        assert!(resolve("/nope").is_none());
    }

    /// Scene routes are built exactly when the feature carrying their source
    /// files is on — the nav can never claim a composite it lacks.
    #[test]
    fn built_tracks_the_feature_and_the_stub_list() {
        for r in ROUTES.iter().filter(|r| r.kind == Kind::Scene) {
            assert_eq!(
                r.built(),
                cfg!(feature = "scenes") && !STUBBED.contains(&r.path),
                "{}",
                r.path
            );
        }
        for r in ROUTES.iter().filter(|r| r.kind != Kind::Scene) {
            assert_eq!(r.built(), !STUBBED.contains(&r.path), "{}", r.path);
        }
    }

    #[test]
    fn every_stubbed_path_is_a_real_route() {
        for path in STUBBED {
            assert!(lookup(path).is_some(), "{path} is stubbed but not declared");
        }
    }

    /// The nav and the router cannot drift: everything but the hero, which is
    /// reached from the brand mark, is reachable from a nav item.
    #[test]
    fn every_route_is_reachable_from_nav() {
        for route in ROUTES.iter().filter(|r| r.path != hero::PATH) {
            let reachable = NAV.iter().any(|item| match item {
                NavItem::Link(path) => *path == route.path,
                NavItem::Menu(group) => group.items.contains(&route.path),
            });
            assert!(reachable, "{} is not reachable from the nav", route.path);
        }
    }

    #[test]
    fn nav_paths_all_resolve() {
        for item in NAV {
            match item {
                NavItem::Link(path) => assert!(lookup(path).is_some(), "{path}"),
                NavItem::Menu(group) => {
                    assert!(!group.label.trim().is_empty());
                    for path in group.items {
                        assert!(lookup(path).is_some(), "{path}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_hero_is_not_a_nav_tab() {
        let tabbed = NAV.iter().any(|item| match item {
            NavItem::Link(path) => *path == hero::PATH,
            NavItem::Menu(group) => group.items.contains(&hero::PATH),
        });
        assert!(!tabbed, "the hero is reached from the brand mark");
    }

    /// A retired url resolves to a live route, and is not itself a route.
    #[test]
    fn legacy_paths_redirect() {
        for (old, new) in LEGACY {
            assert!(lookup(old).is_none(), "{old} is still a live route");
            assert_eq!(lookup(new).map(|r| r.path), Some(*new), "{old} -> {new}");
            assert_eq!(resolve(old), Some(*new));
        }
    }

    #[test]
    fn the_library_group_holds_the_four_asked_for() {
        assert_eq!(LIBRARY_GROUP.items.len(), 4);
        assert_eq!(nav_group_of(guide::PATH), Some(&LIBRARY_GROUP));
        assert_eq!(nav_group_of(observatory_path()), None);
    }

    fn observatory_path() -> &'static str {
        OBSERVATORY.path
    }
}
