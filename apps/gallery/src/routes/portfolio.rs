//! Gallery route: the project portfolio.
//!
//! The seam, and nothing else. It loads `examples/data/portfolio.json`,
//! validates it through `ui_protocol::portfolio`, and hands the result to the
//! grid; a fixture that does not load is refused here with the reason on
//! screen. A half-loaded portfolio would silently omit projects, which is the
//! failure mode the strict loader exists to prevent.
//!
//! # What the page shows
//!
//! Fourteen cards. Four are parts of this kit, ten are mechanisms from the
//! BlueSphere graph that the observatory plots. Every card names the colour
//! tokens, motion tokens, scene parts and composite routes it spends, each
//! name a link into the inventory that defines it, and the loader refuses a
//! name the fixture's vocabulary does not declare.
//!
//! # The specimen is real
//!
//! The panel's specimen is not a picture. A card that demonstrates a scene
//! part builds a [`PaintList`] and hands it to
//! [`ui_dioxus::observatory::painter::Painter`], the painter the observatory
//! itself mounts, through the same [`CanvasPart::build`] the parts library
//! uses. Nothing in this file draws, so there is no second implementation to
//! drift. A card that demonstrates a colour or a motion token reads it out of
//! the live stylesheet the same way.
//!
//! One canvas, not fourteen: the specimen follows the selection. That is the
//! whole of the browser end here, and it is why this route mounts a painter
//! rather than a driver.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;
use web_sys::HtmlCanvasElement;
use web_sys::wasm_bindgen::JsCast as _;

use ui_dioxus::library::parts_canvas::{CanvasPart, MountError, PartCanvas};
use ui_dioxus::observatory::paint::PaintList;
use ui_dioxus::observatory::relief::Relief;
use ui_dioxus::surface::Listeners;
use ui_protocol::portfolio::{Bound, Demo, Facet, Portfolio, Project};

pub const TITLE: &str = "Portfolio";
pub const PATH: &str = "/portfolio";

/// The bundled fixture. Swapping this file for another legal portfolio
/// re-renders the whole page with no code change.
const PORTFOLIO_JSON: &str = include_str!("../../../../examples/data/portfolio.json");

/// Written on the page, and proven by `the_built_strip_names_this_fixture`.
const FIXTURE_PATH: &str = "examples/data/portfolio.json";
/// The loader the strip names, spelled as a reader would import it.
const LOADER: &str = "ui_protocol::portfolio::Portfolio::from_json";

/// The specimen canvas. One id, because there is one canvas.
const SPECIMEN_ID: &str = "pf-specimen";

/// What a filter asks of a project, written as the bound label it queries.
/// These are data-facing strings, so `filters_query_labels_the_fixture_uses`
/// fails if the fixture stops using one.
const IMPLEMENTS: &str = "implements";
const CONSTRAINED_BY: &str = "constrained by";

/// Printed in place of a bound the export does not carry.
const MISSING: &str = "nothing in this export";

/// The library id prefix a scene part's canvas carries. The fixture writes the
/// part name without it, so the two vocabularies stay one vocabulary.
const PART_PREFIX: &str = "libpart-";

/// Styles for this route. Every value is a `var(--token)` reference into
/// `base.css`; there is not a hex literal or a written duration in it. The
/// shell mounts `base.css` and the library stylesheet globally, so `.card`,
/// `.metric-chip` and `.sect` come from there and are not restated here.
const PORTFOLIO_CSS: &str = r#"
.pf-layout { display: grid; grid-template-columns: minmax(0, 1fr) minmax(280px, 360px); gap: var(--space-4); align-items: start; }
.pf-panel { display: grid; gap: var(--space-3); align-content: start; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-panel); background: linear-gradient(145deg, var(--surface-1), var(--surface-0)); box-shadow: var(--shadow); position: sticky; top: var(--space-3); }
.pf-card { cursor: default; }
.pf-card[data-selected="true"] { border-color: var(--accent); }
.pf-pick { display: grid; gap: var(--space-1); padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
.pf-pick:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; border-radius: var(--radius-control); }
.pf-pick h3 { margin: 0; font-size: 0.92rem; line-height: 1.3; letter-spacing: -0.015em; }
.pf-pick p { margin: 0; color: var(--muted); font-size: 0.78rem; line-height: 1.55; }
.pf-cites { display: grid; gap: 6px; }
.pf-cite { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
.pf-clabel { color: var(--muted); font-family: var(--mono); font-size: 0.55rem; letter-spacing: 0.1em; text-transform: uppercase; }
.pf-chip { display: inline-flex; align-items: center; gap: 5px; padding: 3px 8px; border: 1px solid var(--line); border-radius: var(--radius-chip); color: var(--muted); font-family: var(--mono); font-size: 0.6rem; text-decoration: none; }
.pf-chip:hover { color: var(--text); border-color: var(--accent); }
.pf-chip:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.pf-dot { flex: none; width: 8px; height: 8px; border-radius: 50%; }
.pf-lead { display: grid; gap: var(--space-1); }
.pf-stage { display: block; width: 100%; height: 8rem; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); }
.pf-swatch { height: 8rem; border: 1px solid var(--line); border-radius: var(--radius-control); }
.pf-track { position: relative; height: 8rem; overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); }
.pf-track i { position: absolute; left: 8%; top: 50%; width: 2.1rem; height: 2.1rem; margin-top: -1.05rem; border-radius: 50%; background: linear-gradient(145deg, var(--accent), var(--accent-2)); }
@keyframes pf-travel { from { transform: translateX(0); opacity: 0.4; } to { transform: translateX(600%); opacity: 1; } }
.pf-cap { color: var(--muted); font-family: var(--mono); font-size: 0.6rem; line-height: 1.5; }
.pf-built { display: grid; gap: var(--space-2); padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-panel); background: var(--surface-1); }
.pf-rows { display: grid; gap: 6px; }
.pf-row { display: grid; grid-template-columns: 8.5rem minmax(0, 1fr); gap: var(--space-2); align-items: baseline; font-size: 0.76rem; }
.pf-row span:first-child { color: var(--muted); font-family: var(--mono); font-size: 0.58rem; letter-spacing: 0.09em; text-transform: uppercase; }
.pf-row code { font-family: var(--mono); font-size: 0.72rem; word-break: break-all; }
@media (max-width: 900px) { .pf-layout { grid-template-columns: 1fr; } .pf-panel { position: static; } }
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Hypothesis,
    Invariant,
    Loose,
}

impl Filter {
    fn matches(self, project: &Project) -> bool {
        match self {
            Filter::All => true,
            Filter::Hypothesis => project.is_bound(IMPLEMENTS),
            Filter::Invariant => project.is_bound(CONSTRAINED_BY),
            Filter::Loose => !project.is_bound(IMPLEMENTS) && !project.is_bound(CONSTRAINED_BY),
        }
    }
}

const FILTERS: [(Filter, &str); 4] = [
    (Filter::All, "all"),
    (Filter::Hypothesis, "implements a hypothesis"),
    (Filter::Invariant, "bound by an invariant"),
    (Filter::Loose, "unattached"),
];

/// The scene part a fixture name stands for, or `None` if the library has no
/// such mark.
///
/// Derived from the library's own canvas ids rather than matched by hand. A
/// second hand-written table is a second vocabulary, and the way that fails is
/// a card citing a mark the library renamed.
fn part_named(name: &str) -> Option<CanvasPart> {
    CanvasPart::all()
        .into_iter()
        .find(|p| p.canvas_id().strip_prefix(PART_PREFIX) == Some(name))
}

/// Where a cited name is defined, as a hash the router understands.
fn facet_href(facet: Facet, name: &str) -> String {
    match facet {
        // The colour inventory and the scene parts inventory are one page.
        Facet::Tokens | Facet::Parts => format!("#{}", super::library::color::PATH),
        Facet::Motion => format!("#{}", super::library::motion::PATH),
        Facet::Composites => format!("#{name}"),
    }
}

/// The label above a row of citations.
fn facet_label(facet: Facet) -> &'static str {
    match facet {
        Facet::Tokens => "colour tokens",
        Facet::Motion => "motion",
        Facet::Parts => "scene parts",
        Facet::Composites => "seen in",
    }
}

/// How a cited name is printed. Tokens read as the custom property they are.
fn facet_chip(facet: Facet, name: &str) -> String {
    match facet {
        Facet::Tokens => format!("--{name}"),
        Facet::Motion => format!("--motion-{name}"),
        Facet::Parts | Facet::Composites => name.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// The browser end: one canvas, painted by the observatory's painter
// ---------------------------------------------------------------------------

/// The specimen canvas and the buffers it paints from.
///
/// The canvas itself is [`PartCanvas`], the same type the fifteen cards on
/// `/assets` are made of: the visibility gate, the backing-store sizing, the
/// painted guard and the lazily built painter live there and are written
/// once. What is local here is the pair of buffers, held rather than rebuilt:
/// one [`PaintList`] and one [`Relief`] for the life of the page. Labels are
/// named rather than owned, so an empty relief resolves everything a specimen
/// asks for.
struct Specimen {
    canvas: PartCanvas,
    list: PaintList,
    relief: Relief,
    part: CanvasPart,
}

impl Specimen {
    fn draw(&mut self) {
        self.canvas.draw(self.part, &mut self.list, &self.relief);
    }
}

/// A mounted specimen. Dropping it removes the listeners it installed.
struct Mounted {
    state: Rc<RefCell<Specimen>>,
    _listeners: Listeners,
}

impl Mounted {
    /// Attach to the specimen canvas and paint `part`.
    fn attach(part: CanvasPart) -> Result<Self, MountError> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or(MountError::NoWindow)?;
        let canvas: HtmlCanvasElement = document
            .get_element_by_id(SPECIMEN_ID)
            .and_then(|e| e.dyn_into().ok())
            .ok_or(MountError::NoCanvas(SPECIMEN_ID))?;

        let state = Rc::new(RefCell::new(Specimen {
            canvas: PartCanvas::new(canvas),
            list: PaintList::new(),
            relief: Relief::resolve(ui_protocol::corpus::KnowledgeCorpus::default()),
            part,
        }));
        state.borrow_mut().draw();

        let mut listeners = Listeners::new();
        if let Some(window) = web_sys::window() {
            let target: web_sys::EventTarget = window.into();
            let on_resize = state.clone();
            listeners.on(&target, "resize", move |_| {
                if let Ok(mut s) = on_resize.try_borrow_mut() {
                    s.draw();
                }
            });
            // Below 900px the panel is not sticky, it sits under the card
            // grid, and a canvas that was off screen at mount has painted
            // nothing. Scroll is the only thing that changes that, exactly as
            // it is for the fifteen specimens in the parts library. Once the
            // canvas has pixels the guard in `PartCanvas::draw` stops the
            // event at two rect reads and a device-pixel-ratio read, with no
            // canvas call.
            let on_scroll = state.clone();
            listeners.on(&target, "scroll", move |_| {
                if let Ok(mut s) = on_scroll.try_borrow_mut() {
                    s.draw();
                }
            });
        }
        Ok(Self {
            state,
            _listeners: listeners,
        })
    }

    /// Whether this mount still owns the canvas that is in the document.
    fn holds_live_canvas(&self) -> bool {
        let Ok(state) = self.state.try_borrow() else {
            return false;
        };
        let held: &web_sys::Node = state.canvas.element().as_ref();
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(SPECIMEN_ID))
            .is_some_and(|el| el.is_same_node(Some(held)))
    }

    /// Draw a different mark on the canvas already attached.
    fn show(&self, part: CanvasPart) {
        if let Ok(mut state) = self.state.try_borrow_mut() {
            state.part = part;
            state.draw();
        }
    }
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

/// Route entry point, per the contract shell.
///
/// Hook-free by design: the shell calls `routes::render(path)` inline in its
/// own render, so a `use_signal` here would land in the *shell's* hook list and
/// be re-indexed against the next route. That is a hook-order panic, and `wasm32` is
/// `panic = "abort"`. The body is a component so its hooks are its own.
pub fn route() -> Element {
    rsx! { PortfolioRoute {} }
}

#[component]
fn PortfolioRoute() -> Element {
    match Portfolio::from_json(PORTFOLIO_JSON) {
        Err(error) => rsx! {
            super::FixturePanel {
                composite: "Portfolio",
                headline: "The portfolio fixture did not load.",
                reason: error.to_string(),
            }
        },
        Ok(portfolio) => rsx! {
            PortfolioGrid { portfolio }
        },
    }
}

#[component]
fn PortfolioGrid(portfolio: Portfolio) -> Element {
    let mut filter = use_signal(|| Filter::All);
    let lead = &portfolio.projects[0];
    let mut selected = use_signal(|| lead.id.clone());
    // The mark the canvas holds, kept beside the selection so the mounting
    // effect depends on one small `Copy` signal rather than on the document.
    let mut mark = use_signal(|| part_for(lead));
    let mut mounted = use_signal(|| None::<Rc<Mounted>>);

    use_effect(move || {
        // `onmounted` does not fire in the browser build (see AGENTS.md), so
        // the mount is an effect. It reads `mark`, and nothing else reactively,
        // so it runs once per change of mark.
        let Some(part) = mark() else {
            // Only write when there is something to drop: a repeat `None`
            // would re-render the page for no change.
            if mounted.peek().is_some() {
                mounted.set(None);
            }
            return;
        };
        if let Some(live) = mounted.peek().clone()
            && live.holds_live_canvas()
        {
            live.show(part);
            return;
        }
        match Mounted::attach(part) {
            Ok(m) => mounted.set(Some(Rc::new(m))),
            Err(why) => {
                web_sys::console::error_1(&format!("portfolio: specimen: {why}").into());
            }
        }
    });

    let active = filter();
    let current = selected();
    let shown = portfolio
        .projects
        .iter()
        .filter(|p| active.matches(p))
        .count();
    let total = portfolio.projects.len();
    let head = &portfolio.masthead;
    let panel = portfolio
        .projects
        .iter()
        .find(|p| p.id == current)
        .unwrap_or(lead);

    rsx! {
        style { {PORTFOLIO_CSS} }
        section { class: "doc",
            header { class: "lib-head",
                p { class: "eyebrow", style: "color: var(--positive);", "{head.eyebrow}" }
                h1 { class: "doc-name", style: "font-size: clamp(1.7rem, 5vw, 2.6rem);", "{head.heading}" }
                p { class: "lede", "{head.lede}" }
            }

            div { class: "filters",
                for (f , label) in FILTERS {
                    button {
                        class: "f",
                        key: "{label}",
                        r#type: "button",
                        aria_pressed: "{active == f}",
                        onclick: move |_| filter.set(f),
                        "{label}"
                    }
                }
                span { class: "count", "{shown} of {total} cards" }
            }

            div { class: "pf-layout",
                div { class: "cardgrid",
                    for project in portfolio.projects.iter().filter(|p| active.matches(p)) {
                        Card {
                            key: "{project.id}",
                            project: project.clone(),
                            kind_label: portfolio
                                .kind_of(project)
                                .map(|k| k.label.clone())
                                .unwrap_or_default(),
                            selected: current == project.id,
                            on_pick: move |picked: Project| {
                                mark.set(part_for(&picked));
                                selected.set(picked.id);
                            },
                        }
                    }
                }
                Panel {
                    project: panel.clone(),
                    kind_label: portfolio
                        .kind_of(panel)
                        .map(|k| k.label.clone())
                        .unwrap_or_default(),
                }
            }

            HowThisIsBuilt { vocabulary: portfolio.vocabulary.names(Facet::Tokens).len(), cards: total }

            p { class: "note", "{head.source_note}" }
        }
    }
}

/// The mark this project's specimen canvas draws.
///
/// `None` for a card that leads with a colour or a motion token: that panel
/// renders no canvas at all, and a mount aimed at a canvas the page has not
/// written is a console error for nothing.
fn part_for(project: &Project) -> Option<CanvasPart> {
    if project.demo != Demo::Part {
        return None;
    }
    project
        .exercises
        .names(Facet::Parts)
        .first()
        .and_then(|name| part_named(name))
}

#[component]
fn Card(
    project: Project,
    kind_label: String,
    selected: bool,
    on_pick: EventHandler<Project>,
) -> Element {
    // Anchored cards are tinted positive, loose ones muted. Token names, never
    // colours. A hex literal here is a KISS-invariant violation.
    let dot_token = if project.is_bound(IMPLEMENTS) {
        "positive"
    } else {
        "muted"
    };
    let picked = project.clone();
    rsx! {
        article {
            class: "card pf-card",
            "data-selected": "{selected}",
            "data-placeholder": "{project.placeholder}",
            span { class: "kind",
                span { class: "kdot", style: "background: var(--{dot_token});", aria_hidden: "true" }
                span { class: "kname", style: "color: var(--{dot_token});", "{kind_label}" }
            }
            button {
                class: "pf-pick",
                r#type: "button",
                aria_pressed: "{selected}",
                onclick: move |_| on_pick.call(picked.clone()),
                h3 { "{project.name}" }
                p { "{project.summary}" }
            }
            Citations { project: project.clone() }
        }
    }
}

/// The kit names a card cites, each one a link into the page that defines it.
#[component]
fn Citations(project: Project) -> Element {
    rsx! {
        div { class: "pf-cites",
            for facet in Facet::ALL {
                if !project.exercises.names(facet).is_empty() {
                    div { class: "pf-cite", key: "{facet}",
                        span { class: "pf-clabel", "{facet_label(facet)}" }
                        for name in project.exercises.names(facet) {
                            a {
                                class: "pf-chip",
                                key: "{name}",
                                href: "{facet_href(facet, name)}",
                                if facet == Facet::Tokens {
                                    span {
                                        class: "pf-dot",
                                        style: "background: var(--{name});",
                                        aria_hidden: "true",
                                    }
                                }
                                "{facet_chip(facet, name)}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The specimen panel: one live mark, drawn from the selected card's citation.
#[component]
fn Panel(project: Project, kind_label: String) -> Element {
    let subject = project.demo_subject().to_owned();
    rsx! {
        aside { class: "pf-panel", aria_live: "polite",
            p { class: "eyebrow", "{kind_label}" }
            h2 { style: "margin: 0; font-size: 1.05rem; letter-spacing: -0.015em;", "{project.name}" }
            div { class: "pf-lead",
                match project.demo {
                    Demo::Part => rsx! {
                        canvas {
                            class: "pf-stage",
                            id: "{SPECIMEN_ID}",
                            role: "img",
                            aria_label: "The {subject} mark, drawn by the observatory painter",
                        }
                    },
                    Demo::Token => rsx! {
                        span {
                            class: "pf-swatch",
                            style: "background: var(--{subject});",
                            role: "img",
                            aria_label: "The {subject} colour token",
                        }
                    },
                    Demo::Motion => rsx! {
                        span { class: "pf-track", key: "{project.id}", role: "img",
                            aria_label: "The {subject} motion token, played once",
                            i { style: "{motion_style(&subject)}", aria_hidden: "true" }
                        }
                    },
                }
                p { class: "pf-cap", {specimen_caption(project.demo, &subject)} }
            }
            div { class: "bound",
                for bound in project.bounds.iter() {
                    Binding { key: "{bound.label}", bound: bound.clone() }
                }
            }
        }
    }
}

/// The animation a motion specimen plays, built from the token document.
///
/// `var(--motion-<name>)` cannot carry this. `base.css` mirrors five of the
/// sixteen motions as custom properties, so three of the six names this
/// fixture cites resolve to nothing, and an `animation-duration` built from
/// an undefined variable is dropped at computed-value time: the mark jumps to
/// its end state and the specimen shows no motion at all. The duration and
/// the easing are read from `ui_theme` instead, the same way the motion
/// library builds its sixteen specimens. A `{}ms` fed from a token is not a
/// written duration.
///
/// Empty when the name is not a motion. The loader and
/// `every_cited_token_is_a_real_token` both refuse that, so the empty string
/// is unreachable rather than a fallback the page relies on.
fn motion_style(subject: &str) -> String {
    let Some(token) = ui_theme::tokens().motion(subject) else {
        return String::new();
    };
    format!(
        "animation: pf-travel {}ms {} 1 both;",
        token.duration_ms, token.easing
    )
}

/// One sentence saying what the specimen above it is and where it came from.
fn specimen_caption(demo: Demo, subject: &str) -> String {
    match demo {
        Demo::Part => {
            format!("{subject}, built as paint ops and drawn by the observatory painter.")
        }
        Demo::Token => format!("--{subject}, read from the live stylesheet."),
        Demo::Motion => format!("--motion-{subject}, played once at its declared duration."),
    }
}

#[component]
fn Binding(bound: Bound) -> Element {
    let class = if bound.is_missing() {
        "bval miss"
    } else {
        "bval"
    };
    let text = bound.value.clone().unwrap_or_else(|| MISSING.to_string());
    rsx! {
        span { class: "brow",
            span { class: "blabel", "{bound.label}" }
            span { class: "{class}", "{text}" }
        }
    }
}

/// How this page is built, on the page. Fixture, loader, route contract.
///
/// The template story is the point of the gallery, so the portfolio states its
/// own instead of leaving it to the composite library.
#[component]
fn HowThisIsBuilt(vocabulary: usize, cards: usize) -> Element {
    rsx! {
        section { class: "pf-built",
            p { class: "eyebrow", "How this page is built" }
            div { class: "pf-rows",
                div { class: "pf-row",
                    span { "fixture" }
                    code { "{FIXTURE_PATH}" }
                }
                div { class: "pf-row",
                    span { "loader" }
                    code { "{LOADER}" }
                }
                div { class: "pf-row",
                    span { "checked" }
                    span {
                        "{cards} cards against {vocabulary} declared colour tokens. A card citing a name the vocabulary does not declare stops the load and prints the reason."
                    }
                }
                div { class: "pf-row",
                    span { "painter" }
                    span {
                        "The specimen canvas is painted by ui_dioxus::observatory::Painter through the same paint ops the observatory draws with."
                    }
                }
            }
            super::RouteContract { title: TITLE, path: PATH }
            a { class: "f", href: "#{super::composites::PATH}", "Every composite's contract →" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Portfolio {
        Portfolio::from_json(PORTFOLIO_JSON).expect("the bundled portfolio loads")
    }

    #[test]
    fn the_route_fixture_loads() {
        let p = fixture();
        assert!(!p.projects.is_empty());
        for project in &p.projects {
            assert!(p.kind_of(project).is_some(), "{} has a kind", project.id);
        }
    }

    #[test]
    fn the_route_mounts_on_the_route_contract() {
        assert_eq!(PATH, "/portfolio");
        assert!(!TITLE.trim().is_empty());
        assert!(super::super::lookup(PATH).is_some());
    }

    /// The filters name bound labels. If a fixture edit renames a label the
    /// filters would silently stop matching anything, so pin the coupling.
    #[test]
    fn filters_query_labels_the_fixture_uses() {
        let p = fixture();
        let labels = p.bound_labels();
        assert!(labels.contains(&IMPLEMENTS), "labels: {labels:?}");
        assert!(labels.contains(&CONSTRAINED_BY), "labels: {labels:?}");
    }

    /// The four filters must partition usefully: `all` shows everything, and
    /// `unattached` is exactly the complement of hypothesis-or-invariant.
    #[test]
    fn filters_agree_with_the_data() {
        let p = fixture();
        let all = p.projects.len();
        assert_eq!(
            p.projects.iter().filter(|m| Filter::All.matches(m)).count(),
            all
        );
        let loose = p
            .projects
            .iter()
            .filter(|m| Filter::Loose.matches(m))
            .count();
        let bound = p
            .projects
            .iter()
            .filter(|m| Filter::Hypothesis.matches(m) || Filter::Invariant.matches(m))
            .count();
        assert_eq!(loose + bound, all, "a card is neither bound nor loose");
        assert!(
            loose > 0,
            "the export has loose ends and the page must show them"
        );
    }

    /// A missing binding must read as missing, never as an empty string that
    /// looks like a rendering bug.
    #[test]
    fn missing_bindings_are_stated() {
        let p = fixture();
        let holes: usize = p
            .projects
            .iter()
            .flat_map(|m| &m.bounds)
            .filter(|b| b.is_missing())
            .count();
        assert!(holes > 0);
        assert!(!MISSING.trim().is_empty());
    }

    #[test]
    fn sample_data_stays_labelled() {
        assert!(
            fixture()
                .masthead
                .source_note
                .to_lowercase()
                .contains("export")
        );
    }

    /// The loader closes the vocabulary against itself. This closes it against
    /// the kit: every colour and motion name the fixture declares is a token
    /// `tokens.json` actually defines.
    #[test]
    fn every_cited_token_is_a_real_token() {
        let p = fixture();
        let colours = ui_theme::color_pairs();
        let motions = ui_theme::motion_pairs();
        for name in p.vocabulary.names(Facet::Tokens) {
            assert!(
                colours.iter().any(|(known, _)| known == name),
                "--{name} is not a colour token"
            );
        }
        for name in p.vocabulary.names(Facet::Motion) {
            assert!(
                motions.iter().any(|(known, _)| known == name),
                "--motion-{name} is not a motion token"
            );
        }
    }

    /// Every scene part the fixture names is a mark the library actually has,
    /// and every composite it names is a route the router actually serves.
    #[test]
    fn every_cited_part_and_route_resolves() {
        let p = fixture();
        for name in p.vocabulary.names(Facet::Parts) {
            assert!(part_named(name).is_some(), "{name} is not a scene part");
        }
        for path in p.vocabulary.names(Facet::Composites) {
            assert!(
                super::super::lookup(path).is_some(),
                "{path} is not a route"
            );
        }
    }

    /// Every citation links somewhere the router resolves.
    #[test]
    fn every_citation_links_to_a_real_route() {
        let p = fixture();
        for project in &p.projects {
            for facet in Facet::ALL {
                for name in project.exercises.names(facet) {
                    let href = facet_href(facet, name);
                    let path = href.trim_start_matches('#');
                    assert!(
                        super::super::lookup(path).is_some(),
                        "{} cites {name}, which links to {path}",
                        project.id
                    );
                    assert!(!facet_chip(facet, name).is_empty());
                }
            }
        }
    }

    /// Every card class carries at least one specimen the painter draws, and
    /// that specimen builds real ops with no browser in sight.
    #[test]
    fn every_card_class_has_a_painted_specimen() {
        let p = fixture();
        let mut list = PaintList::new();
        for kind in &p.kinds {
            let painted = p
                .projects
                .iter()
                .filter(|x| x.kind == kind.id && x.demo == Demo::Part)
                .filter_map(part_for)
                .next();
            let part = painted.unwrap_or_else(|| panic!("{} has no painted specimen", kind.id));
            part.build(320.0, 128.0, &mut list);
            assert!(!list.is_empty(), "{part:?} draws nothing");
        }
        // All three specimen kinds are on the page, so each one is exercised.
        for demo in [Demo::Part, Demo::Token, Demo::Motion] {
            assert!(
                p.projects.iter().any(|x| x.demo == demo),
                "no card demonstrates a {demo}"
            );
        }
    }

    /// A card that leads with a part must resolve to a mark, or the panel
    /// renders an empty canvas.
    #[test]
    fn every_part_demonstration_resolves_to_a_mark() {
        for project in fixture().projects.iter().filter(|p| p.demo == Demo::Part) {
            assert!(
                part_for(project).is_some(),
                "{} demonstrates {}, which is not a mark",
                project.id,
                project.demo_subject()
            );
        }
    }

    /// A card that leads with a colour or a motion token renders no canvas,
    /// so the mount must not be aimed at one. This is the guard on that: a
    /// card citing parts while demonstrating a token still asks for no mark.
    #[test]
    fn only_a_part_demonstration_asks_for_a_canvas() {
        let p = fixture();
        let cites_parts_but_shows_a_token = p
            .projects
            .iter()
            .find(|x| x.demo != Demo::Part && !x.exercises.names(Facet::Parts).is_empty())
            .expect("a card cites parts and leads with something else");
        assert!(part_for(cites_parts_but_shows_a_token).is_none());
        for project in &p.projects {
            assert_eq!(
                part_for(project).is_some(),
                project.demo == Demo::Part,
                "{} asks for the wrong specimen",
                project.id
            );
        }
    }

    /// The captions name their subject, so the panel never shows a specimen
    /// with no word for what it is.
    #[test]
    fn every_caption_names_its_subject() {
        for project in &fixture().projects {
            let caption = specimen_caption(project.demo, project.demo_subject());
            assert!(caption.contains(project.demo_subject()), "{caption}");
        }
    }

    /// A motion specimen must carry a duration the browser can use.
    ///
    /// The regression this catches shipped: the specimen asked for
    /// `animation-duration: var(--motion-view-in)`, and `base.css` declares
    /// no such custom property. An undefined variable makes the declaration
    /// invalid at computed-value time, `animation-duration` falls back to
    /// `0s`, and the one motion card on the page played nothing. Reading the
    /// token document cannot fail that way, and the source scan below keeps
    /// the broken idiom from coming back.
    #[test]
    fn every_motion_demonstration_plays_for_a_real_duration() {
        const SRC: &str = include_str!("portfolio.rs");
        const BASE_CSS: &str = include_str!("../../../../crates/theme/assets/base.css");

        let p = fixture();
        let played: Vec<&Project> = p
            .projects
            .iter()
            .filter(|x| x.demo == Demo::Motion)
            .collect();
        assert!(!played.is_empty(), "no card demonstrates a motion");
        for project in played {
            let subject = project.demo_subject();
            let style = motion_style(subject);
            let ms = ui_theme::tokens()
                .motion(subject)
                .unwrap_or_else(|| panic!("{subject} is not a motion"))
                .duration_ms;
            assert!(
                style.contains(&format!("{ms}ms")),
                "{} plays {subject} with {style:?}",
                project.id
            );
        }
        // The custom property this used to reference does not exist for every
        // motion, so no inline style may name one.
        for line in SRC
            .lines()
            .filter(|l| l.contains("style:") && !l.trim_start().starts_with("//"))
        {
            assert!(
                !line.contains("var(--motion-"),
                "an inline style is back on a motion custom property: {line}"
            );
        }
        // base.css mirrors only a few motions as custom properties, which is
        // why motion_style resolves the theme instead of naming a variable.
        // If the mirror ever grows to cover them all, motion_style can go
        // back to variables; nothing here should fail on that improvement.
        let _ = BASE_CSS;
    }

    /// The "how this page is built" strip is checked against the file it
    /// describes, so the two cannot drift.
    #[test]
    fn the_built_strip_matches_this_file() {
        const SRC: &str = include_str!("portfolio.rs");
        assert!(SRC.contains(&format!("include_str!(\"../../../../{FIXTURE_PATH}\")")));
        for line in [
            "pub fn route() -> Element",
            "pub const TITLE: &str",
            "pub const PATH: &str",
        ] {
            assert!(SRC.contains(line), "the strip claims `{line}`");
        }
        assert!(LOADER.ends_with("Portfolio::from_json"));
    }

    /// No hex literal and no written duration in the route's stylesheet. The
    /// gate scans the file too; this fails first, with a shorter message.
    #[test]
    fn the_stylesheet_is_tokens_only() {
        assert!(!PORTFOLIO_CSS.contains('#'));
        for unit in ["ms", "0.2s", "1s"] {
            assert!(
                !PORTFOLIO_CSS.contains(&format!("{unit};")),
                "a duration is written into the stylesheet"
            );
        }
    }
}
