//! The gallery shell: the nav, the route contract, and nothing else.
//!
//! Routing is a single `String` signal synchronised with the url hash. In
//! both directions. The signal writes the hash when a tab is pressed, and a
//! `hashchange` listener writes the signal when the hash moves underneath it,
//! which is what makes the browser's back button work. That listener is
//! installed through [`ui_dioxus::surface::Listeners`] so it is removed when
//! the shell unmounts; a raw `add_event_listener` is a leak with no owner.
//!
//! Nine static routes still do not justify a routing framework: the router is
//! a `match` in [`crate::routes::render`] and the nav is a walk over
//! [`NAV`]. The second caller that would justify an abstraction does not
//! exist.
//!
//! The shell owns no scene state and does no per-frame work. Switching routes
//! swaps one subtree; an idle gallery runs no Rust at all.

use dioxus::prelude::*;
use ui_dioxus::surface::{self, Listeners};
use web_sys::wasm_bindgen::JsCast as _;

use crate::routes::{self, DEFAULT_PATH, Kind, NAV, NavGroup, NavItem};

/// Styles owned by the shell and the two document routes. Every value is a
/// `var(--token)` reference; there is no hex literal and no magic duration in
/// this string.
///
/// Focus rings here are `box-shadow`, never `outline`. v0.1 shipped square
/// focus boxes on pill-shaped buttons because `outline` in the browsers that
/// mattered did not follow `border-radius`; the fix is not to be undone, and
/// `focus_rings_are_box_shadow_not_outline` fails if it is.
const SHELL_CSS: &str = r#"
.gallery { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: var(--space-4); width: min(1180px, 100%); margin-inline: auto; }
.gnav { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; padding-bottom: var(--space-2); border-bottom: 1px solid var(--line); }
.gnav .brand { margin-right: auto; }
.brandlink { border: 0; background: none; color: inherit; font: inherit; cursor: pointer; padding: 0; border-radius: var(--radius-chip); }
.brandlink:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.tab { padding: 0.5rem 0.9rem; border: 1px solid var(--line); border-radius: var(--radius-chip); background: var(--surface-2); color: var(--muted); font-family: var(--mono); font-size: 0.7rem; cursor: pointer; transition: color var(--motion-fast) ease, border-color var(--motion-fast) ease, transform var(--motion-fast) ease; }
.tab:hover { color: var(--text); border-color: var(--accent); transform: translateY(-1px); }
.tab:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.tab[aria-current="page"] { background: var(--accent); color: var(--surface-0); border-color: var(--accent); font-weight: 600; }
.tab[data-built="false"] { opacity: 0.55; }
.tab[data-built="false"]::after { content: " · pending"; }
.navdisc { position: relative; display: inline-flex; }
.navdisc .tab[aria-expanded="true"] { color: var(--text); border-color: var(--accent); }
.navcaret { margin-left: 0.35rem; display: inline-block; transition: transform var(--motion-fast) ease; }
.navdisc .tab[aria-expanded="true"] .navcaret { transform: rotate(180deg); }
.navmenu { position: absolute; top: calc(100% + var(--space-1)); left: 0; z-index: 20; display: grid; gap: 2px; min-width: 232px; padding: var(--space-1); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-1); box-shadow: var(--shadow); backdrop-filter: blur(14px); animation: view-in var(--motion-fast) cubic-bezier(0.22, 1, 0.36, 1) both; }
.navitem { display: flex; align-items: baseline; justify-content: space-between; gap: var(--space-2); width: 100%; padding: 0.45rem 0.7rem; border: 0; border-radius: var(--radius-control); background: none; color: var(--muted); font-family: var(--mono); font-size: 0.7rem; text-align: left; cursor: pointer; transition: color var(--motion-fast) ease, background-color var(--motion-fast) ease; }
.navitem:hover { color: var(--text); background: var(--surface-2); }
.navitem:focus-visible { box-shadow: 0 0 0 2px var(--accent); outline: none; color: var(--text); }
.navitem[aria-current="page"] { color: var(--accent); font-weight: 600; }
.navitem[data-built="false"] { opacity: 0.55; }
.navitem[data-built="false"]::after { content: "pending"; color: var(--muted); font-size: 0.55rem; letter-spacing: 0.1em; text-transform: uppercase; }
.route { animation: view-in var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1) both; }
@keyframes view-in { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: none; } }
.hero { display: grid; gap: var(--space-4); align-content: start; }
.hero-head { display: grid; gap: var(--space-2); max-width: 74ch; }
.hero-thesis { margin: 0; font-size: clamp(1.7rem, 4.4vw, 2.7rem); line-height: 1.04; letter-spacing: -0.035em; }
.hero-bound { display: grid; grid-template-columns: repeat(auto-fit, minmax(228px, 1fr)); gap: var(--space-2); }
.hero-part { display: grid; gap: 6px; align-content: start; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); border-top: 2px solid var(--accent); }
.hero-part h2 { margin: 0; font-size: 0.95rem; letter-spacing: -0.015em; }
.hero-carries { margin: 0; color: var(--accent-2); font-family: var(--mono); font-size: 0.6rem; letter-spacing: 0.1em; text-transform: uppercase; }
.hero-rule { margin: 0; color: var(--muted); font-size: 0.78rem; line-height: 1.55; }
.hero-band { display: grid; gap: var(--space-2); }
.hero-band .statestrip { margin-top: 0; grid-template-columns: repeat(auto-fit, minmax(148px, 1fr)); }
.hero-stat { display: grid; gap: 3px; }
.hero-from { color: var(--muted); font-family: var(--mono); font-size: 0.55rem; line-height: 1.4; word-break: break-word; }
.hero-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(248px, 1fr)); gap: var(--space-2); }
.hero-card { display: grid; gap: 7px; align-content: start; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); color: inherit; text-decoration: none; transition: transform var(--motion-fast) cubic-bezier(0.22, 1, 0.36, 1), border-color var(--motion-fast) ease; }
.hero-card:hover { transform: translateY(-4px); border-color: var(--accent); }
.hero-card:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.hero-card h3 { margin: 0; font-size: 1rem; letter-spacing: -0.015em; }
.hero-card p { margin: 0; color: var(--muted); font-size: 0.74rem; line-height: 1.5; }
.hero-card .kname { color: var(--accent); }
.hero-card[data-built="false"] { opacity: 0.6; }
.doc { display: grid; gap: var(--space-3); align-content: start; }
.doc-hero { display: grid; grid-template-columns: minmax(0, 1fr) minmax(200px, 268px); gap: var(--space-4); padding: var(--space-4); }
.doc-name { max-width: 20ch; margin: 0 0 var(--space-2); font-size: clamp(2rem, 6vw, 2.9rem); line-height: 0.96; letter-spacing: -0.05em; }
.contact { display: grid; gap: var(--space-1); align-content: start; font-size: 0.78rem; color: var(--muted); }
.ph { color: var(--accent-2); font-family: var(--mono); font-size: 0.72rem; }
.statestrip { display: grid; grid-template-columns: repeat(auto-fit, minmax(96px, 1fr)); gap: var(--space-1); margin-top: var(--space-3); }
.stat { padding: var(--space-2); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); }
.stat .l { display: block; margin-bottom: 3px; color: var(--muted); font-size: 0.56rem; letter-spacing: 0.1em; text-transform: uppercase; }
.stat .v { font-size: 1.3rem; font-weight: 600; font-variant-numeric: tabular-nums; }
.doc-cols { display: grid; grid-template-columns: minmax(0, 1.62fr) minmax(220px, 0.85fr); gap: var(--space-3); align-items: start; }
.khead { display: flex; align-items: baseline; gap: var(--space-2); margin-bottom: var(--space-2); }
.khead h2 { margin: 0; font-size: 1.05rem; letter-spacing: -0.015em; }
.khead .c { font-family: var(--mono); font-size: 0.62rem; color: var(--muted); }
.stack { display: grid; gap: var(--space-2); }
.entry { overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); }
.ehead { display: flex; gap: var(--space-3); align-items: flex-start; justify-content: space-between; width: 100%; padding: var(--space-2) var(--space-3); border: 0; background: none; text-align: left; cursor: pointer; transition: background-color var(--motion-fast) ease; }
.ehead:hover { background: var(--surface-1); }
.ehead:focus-visible { box-shadow: inset 0 0 0 3px var(--accent); outline: none; }
.etitle { display: grid; gap: 3px; min-width: 0; }
.eorg { color: var(--accent); font-family: var(--mono); font-size: 0.7rem; }
.ewhen { color: var(--muted); font-family: var(--mono); font-size: 0.65rem; white-space: nowrap; }
.entry[data-open="true"] .ehead { background: var(--surface-1); }
.edetail { display: grid; gap: var(--space-2); padding: 0 var(--space-3) var(--space-3); animation: view-in var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1) both; }
.edetail ul, .qlist { display: grid; gap: 5px; margin: 0; padding-left: 1rem; }
.edetail li, .qlist li { color: var(--muted); font-size: 0.8rem; line-height: 1.55; }
.edetail li::marker, .qlist li::marker { color: var(--accent); }
.tags { display: flex; flex-wrap: wrap; gap: 5px; }
.tag { padding: 3px 8px; border: 1px solid currentColor; border-radius: var(--radius-chip); font-family: var(--mono); font-size: 0.6rem; }
.doc-side { display: grid; gap: var(--space-3); align-content: start; padding: var(--space-3); }
.skills { display: grid; gap: var(--space-2); }
.skill { display: grid; gap: 5px; }
.skilltop { display: flex; justify-content: space-between; align-items: baseline; font-size: 0.78rem; }
.skilltop span:last-child { color: var(--muted); font-family: var(--mono); font-size: 0.62rem; }
.bar { display: block; height: 5px; overflow: hidden; border-radius: var(--radius-chip); background: var(--surface-2); }
.bar i { display: block; height: 100%; border-radius: var(--radius-chip); background: linear-gradient(90deg, var(--accent), var(--accent-2)); transform-origin: left center; animation: quantity-fill var(--motion-quantity-fill) cubic-bezier(0.22, 1, 0.36, 1) both; }
@keyframes quantity-fill { from { transform: scaleX(0.02); } to { transform: scaleX(1); } }
.invlist { display: grid; gap: var(--space-1); }
.inv { display: flex; gap: 8px; align-items: flex-start; color: var(--muted); font-size: 0.74rem; line-height: 1.45; }
.inv::before { content: ""; flex: none; width: 5px; height: 5px; margin-top: 6px; border-radius: 50%; background: var(--invariant); }
.filters { display: flex; gap: 7px; flex-wrap: wrap; align-items: center; }
.f { padding: 0.45rem 0.85rem; border: 1px solid var(--line); border-radius: var(--radius-chip); background: var(--surface-2); color: var(--muted); font-family: var(--mono); font-size: 0.68rem; cursor: pointer; transition: color var(--motion-fast) ease, border-color var(--motion-fast) ease, transform var(--motion-fast) ease; }
.f:hover { color: var(--text); border-color: var(--accent); transform: translateY(-1px); }
.f:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.f[aria-pressed="true"] { background: var(--accent); color: var(--surface-0); border-color: var(--accent); font-weight: 600; }
.count { margin-left: auto; color: var(--muted); font-family: var(--mono); font-size: 0.68rem; }
.cardgrid { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: var(--space-2); align-content: start; }
.card { display: grid; gap: var(--space-2); align-content: start; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-control); background: linear-gradient(145deg, var(--surface-1), var(--surface-0)); text-align: left; cursor: pointer; transition: transform var(--motion-fast) cubic-bezier(0.22, 1, 0.36, 1), border-color var(--motion-fast) ease; }
.card:hover { transform: translateY(-4px); border-color: var(--accent); }
.card:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.card[aria-expanded="true"] { border-color: var(--accent); }
.card h3 { margin: 0; font-size: 0.92rem; line-height: 1.3; letter-spacing: -0.015em; }
.card p { margin: 0; color: var(--muted); font-size: 0.78rem; line-height: 1.55; }
.kind { display: flex; align-items: center; gap: 6px; }
.kdot { flex: none; width: 8px; height: 8px; border-radius: 50%; }
.kname { font-family: var(--mono); font-size: 0.6rem; letter-spacing: 0.09em; text-transform: uppercase; }
.bound { display: grid; gap: 7px; padding-top: var(--space-2); border-top: 1px solid var(--line); animation: view-in var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1) both; }
.brow { display: grid; gap: 3px; }
.blabel { color: var(--muted); font-family: var(--mono); font-size: 0.55rem; letter-spacing: 0.1em; text-transform: uppercase; }
.bval { font-size: 0.74rem; line-height: 1.45; }
.bval.miss { color: var(--claim); }
@media (max-width: 900px) { .doc-hero, .doc-cols { grid-template-columns: 1fr; } }
"#;

/// The disclosure button's id. `NAV` holds exactly one menu, proven by
/// [`the_nav_holds_exactly_one_menu`], so the id is a constant rather than a
/// per-group generated string. When a second menu appears, that test fails
/// first and this becomes a function of the group.
const MENU_BTN_ID: &str = "nav-lib-btn";

/// Prefix for the roving-focus ids on the menu items.
const MENU_ITEM_PREFIX: &str = "nav-lib-item-";

/// What counts as "inside the disclosure" for the outside-pointerdown test.
/// The button is inside on purpose: a pointerdown on it must not close the
/// menu, because the click that follows is the toggle.
const MENU_SCOPE: &str = ".navmenu, #nav-lib-btn";

/// Read the initial route from the url hash so a gallery link is shareable.
/// Falls back to the default route when the hash names nothing.
fn initial_path() -> String {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    let candidate = hash.trim_start_matches('#');
    // `resolve` also honours retired urls, so a link someone already has keeps
    // landing on the page it named rather than silently falling to the default.
    routes::resolve(candidate)
        .unwrap_or(DEFAULT_PATH)
        .to_owned()
}

/// Write the route into the url hash. Best effort: a browser that refuses is
/// not a reason to fail the navigation.
fn publish_path(path: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_hash(path);
    }
}

/// Id of the menu item at `index`.
fn menu_item_id(index: usize) -> String {
    format!("{MENU_ITEM_PREFIX}{index}")
}

#[component]
pub fn Shell() -> Element {
    let mut path = use_signal(initial_path);
    // Held only so it is dropped, and its listener removed, when the shell
    // unmounts. Invariant 10: every listener is registered and torn down.
    let mut hash_listener = use_signal(|| None::<Listeners>);

    // The back button. Setting the hash from `publish_path` also fires
    // `hashchange`, so the handler compares before writing: without the peek
    // every navigation would set the signal twice and re-render for nothing.
    use_effect(move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        let mut listeners = Listeners::new();
        let target: &web_sys::EventTarget = window.as_ref();
        listeners.on(target, "hashchange", move |_| {
            // Read the raw hash rather than `initial_path`: a hash that
            // resolves to no route is an in-page anchor (the guide's section
            // links render `#guide-3`), and falling back to the default here
            // would yank the reader off the page they are scrolling. Leave
            // the route alone and let the browser do the scrolling.
            let hash = web_sys::window()
                .and_then(|w| w.location().hash().ok())
                .unwrap_or_default();
            let Some(next) = routes::resolve(hash.trim_start_matches('#')) else {
                return;
            };
            if *path.peek() != next {
                path.set(next.to_owned());
            }
        });
        hash_listener.set(Some(listeners));
    });

    let current = path.read().clone();
    let kind = routes::lookup(&current).map_or(Kind::Overview, |r| r.kind);

    rsx! {
        style { {ui_theme::BASE_CSS} }
        style { {SHELL_CSS} }
        style { {crate::routes::library::LIBRARY_CSS} }

        div { class: "app-shell",
            div { class: "ambient-field", aria_hidden: "true" }

            div { class: "gallery",
                nav { class: "gnav", aria_label: "Gallery sections",
                    button {
                        class: "brand brandlink",
                        r#type: "button",
                        aria_label: "Universal UI Kit, overview",
                        aria_current: if current == DEFAULT_PATH { "page" } else { "false" },
                        onclick: move |_| {
                            path.set(DEFAULT_PATH.to_owned());
                            publish_path(DEFAULT_PATH);
                        },
                        span { class: "brand-mark", aria_hidden: "true" }
                        span { "Universal UI Kit" }
                    }
                    for item in NAV {
                        match item {
                            NavItem::Link(target) => rsx! {
                                Tab { path, current: current.clone(), target: *target }
                            },
                            NavItem::Menu(group) => rsx! {
                                NavMenu { key: "{group.label}", path, current: current.clone(), group: *group }
                            },
                        }
                    }
                }

                main {
                    class: "route",
                    key: "{current}",
                    "data-kind": match kind {
                        Kind::Overview => "overview",
                        Kind::Document => "document",
                        Kind::Library => "library",
                        Kind::Scene => "scene",
                    },
                    {routes::render(&current)}
                }
            }
        }
    }
}

/// One nav tab.
///
/// One call site: the `NavItem::Link` arm above. The disclosure's rows are
/// [`MenuItem`] rather than this. A `role="menuitem"` with a roving `tabindex` is a
/// different control, not a `.tab` with extra attributes. Kept as a component
/// rather than inlined so each tab is its own reactive scope and a route
/// change re-renders one button instead of the whole nav.
#[component]
fn Tab(path: Signal<String>, current: String, target: &'static str) -> Element {
    let mut path = path;
    // `routes::nav_paths_all_resolve` proves every NAV path is a route, so this
    // cannot miss. It is still written as a fallible lookup rather than an
    // `expect`: `wasm32` is `panic = "abort"`, and losing one tab beats losing
    // the page.
    let Some(route) = routes::lookup(target) else {
        return rsx! {};
    };
    rsx! {
        button {
            class: "tab",
            r#type: "button",
            "data-built": if route.built() { "true" } else { "false" },
            aria_current: if current == route.path { "page" } else { "false" },
            onclick: move |_| {
                path.set(route.path.to_owned());
                publish_path(route.path);
            },
            "{route.title}"
        }
    }
}

/// Close the disclosure and put focus back on the button that owns it.
///
/// A free function rather than a closure in [`NavMenu`]: two `move` closures
/// need it, the keyboard handler and the item's choose handler, and a
/// `FnMut` closure cannot be moved into both. `Signal` is `Copy`, so the
/// signal itself travels by value.
fn close_menu(mut open: Signal<bool>) {
    open.set(false);
    surface::focus_by_id(MENU_BTN_ID);
}

/// The `Library ▾` disclosure.
///
/// Seven behaviours, all required by the run contract §5.2: the button
/// toggles and `aria-expanded` tracks the signal; `Escape` closes and returns
/// focus to the button; choosing an item navigates and closes; a pointerdown
/// outside closes; `ArrowDown`/`ArrowUp` rove focus with wrap; and the button
/// carries `aria-current="page"` when the visitor is on one of its pages.
///
/// The outside-pointerdown listener goes through
/// [`ui_dioxus::surface::Listeners`], not a raw `add_event_listener`, so it is
/// removed when this component unmounts. v0.2.0 shipped seven leaked closures
/// by attaching directly; there is one way to attach here and this is it.
#[component]
fn NavMenu(path: Signal<String>, current: String, group: &'static NavGroup) -> Element {
    let mut path = path;
    let mut open = use_signal(|| false);
    let mut focused = use_signal(|| 0usize);
    let mut outside = use_signal(|| None::<Listeners>);

    let count = group.items.len();
    let holds_current = routes::nav_group_of(&current) == Some(group);

    // Outside pointerdown. Installed once and left installed: the handler is a
    // cheap `closest` test that returns immediately while the menu is shut,
    // and re-attaching on every open would be a listener churn with a
    // teardown path per open instead of one per mount.
    use_effect(move || {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let mut listeners = Listeners::new();
        let target: &web_sys::EventTarget = document.as_ref();
        listeners.on_pointer(target, "pointerdown", move |event| {
            if !*open.peek() {
                return;
            }
            let inside = event
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .and_then(|el| el.closest(MENU_SCOPE).ok().flatten())
                .is_some();
            if !inside {
                open.set(false);
            }
        });
        outside.set(Some(listeners));
    });

    // Roving focus. The effect reads `open` and `focused`, so it re-runs when
    // either moves, and only then. `onmounted` does not fire in the browser
    // build, which is why focus is moved from an effect and not from the
    // element.
    use_effect(move || {
        if *open.read() {
            surface::focus_by_id(&menu_item_id(*focused.read()));
        }
    });

    rsx! {
        div {
            class: "navdisc",
            onkeydown: move |event| {
                match event.key() {
                    Key::Escape => {
                        if *open.peek() {
                            event.prevent_default();
                            close_menu(open);
                        }
                    }
                    Key::ArrowDown => {
                        event.prevent_default();
                        if *open.peek() {
                            let at = *focused.peek();
                            focused.set((at + 1) % count);
                        } else {
                            focused.set(0);
                            open.set(true);
                        }
                    }
                    Key::ArrowUp => {
                        event.prevent_default();
                        if *open.peek() {
                            let at = *focused.peek();
                            focused.set((at + count - 1) % count);
                        } else {
                            focused.set(count - 1);
                            open.set(true);
                        }
                    }
                    _ => {}
                }
            },

            button {
                class: "tab",
                id: MENU_BTN_ID,
                r#type: "button",
                aria_haspopup: "menu",
                aria_expanded: if open() { "true" } else { "false" },
                // A visitor on /guide can see which group they are in.
                aria_current: if holds_current { "page" } else { "false" },
                onclick: move |_| {
                    let next = !*open.peek();
                    focused.set(0);
                    open.set(next);
                    if !next {
                        surface::focus_by_id(MENU_BTN_ID);
                    }
                },
                "{group.label}"
                span { class: "navcaret", aria_hidden: "true", "▾" }
            }

            if open() {
                div {
                    class: "navmenu",
                    role: "menu",
                    aria_labelledby: MENU_BTN_ID,
                    for (index , target) in group.items.iter().enumerate() {
                        MenuItem {
                            key: "{target}",
                            index,
                            target: *target,
                            current: current.clone(),
                            focused: *focused.read() == index,
                            onchoose: move |chosen: &'static str| {
                                path.set(chosen.to_owned());
                                publish_path(chosen);
                                close_menu(open);
                            },
                        }
                    }
                }
            }
        }
    }
}

/// One row of the disclosure. Split out so the roving `tabindex` and the id
/// live beside the button they belong to rather than inside a `for` body that
/// also owns the menu's keyboard handling.
#[component]
fn MenuItem(
    index: usize,
    target: &'static str,
    current: String,
    focused: bool,
    onchoose: EventHandler<&'static str>,
) -> Element {
    let Some(route) = routes::lookup(target) else {
        return rsx! {};
    };
    rsx! {
        button {
            class: "navitem",
            id: menu_item_id(index),
            r#type: "button",
            role: "menuitem",
            // Roving focus: one item is in the tab order, the rest are
            // reachable only by arrow key. That is what `role="menu"` promises.
            tabindex: if focused { "0" } else { "-1" },
            "data-built": if route.built() { "true" } else { "false" },
            aria_current: if current == route.path { "page" } else { "false" },
            onclick: move |_| onchoose.call(route.path),
            "{route.title}"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`MENU_BTN_ID`] and [`MENU_ITEM_PREFIX`] are single constants rather
    /// than per-group strings. That is only sound while there is one menu.
    #[test]
    fn the_nav_holds_exactly_one_menu() {
        let menus = NAV
            .iter()
            .filter(|item| matches!(item, NavItem::Menu(_)))
            .count();
        assert_eq!(menus, 1, "MENU_BTN_ID assumes exactly one disclosure");
    }

    #[test]
    fn menu_item_ids_are_distinct_and_prefixed() {
        let group = match NAV.iter().find(|i| matches!(i, NavItem::Menu(_))) {
            Some(NavItem::Menu(g)) => *g,
            _ => panic!("the nav has a menu"),
        };
        let ids: Vec<String> = (0..group.items.len()).map(menu_item_id).collect();
        for id in &ids {
            assert!(id.starts_with(MENU_ITEM_PREFIX), "{id}");
            assert_eq!(ids.iter().filter(|other| *other == id).count(), 1, "{id}");
        }
        assert_eq!(ids.len(), 4);
    }

    /// The outside-pointerdown test must treat the button as inside, or the
    /// pointerdown closes the menu and the click that follows re-opens it.
    #[test]
    fn the_menu_scope_covers_the_button_and_the_panel() {
        assert!(MENU_SCOPE.contains(".navmenu"));
        assert!(MENU_SCOPE.contains(MENU_BTN_ID));
    }

    /// v0.1 shipped square focus boxes on pill-shaped buttons. Every focus
    /// ring in this stylesheet is a `box-shadow`; a reintroduced `outline`
    /// ring fails here with the rule that carries it.
    #[test]
    fn focus_rings_are_box_shadow_not_outline() {
        // Both stylesheets the shell mounts, so the rule is one policy, not a
        // per-file habit: LIBRARY_CSS shipped `outline` rings on rounded
        // controls while every SHELL_CSS ring was already a box-shadow.
        let mounted = [SHELL_CSS, crate::routes::library::LIBRARY_CSS];
        for rule in mounted.iter().flat_map(|css| css.split('}')) {
            let Some((selector, body)) = rule.split_once('{') else {
                continue;
            };
            if !selector.contains(":focus-visible") {
                continue;
            }
            assert!(
                body.contains("box-shadow"),
                "{} draws no box-shadow focus ring",
                selector.trim()
            );
            assert!(
                !body.contains("outline:") || body.contains("outline: none"),
                "{} draws an outline focus ring",
                selector.trim()
            );
        }
    }

    /// The disclosure has to be stylable at all: a `role="menu"` panel with no
    /// rule of its own renders as an inline stack under the nav.
    #[test]
    fn the_disclosure_is_styled() {
        for selector in [".navdisc", ".navmenu", ".navitem", ".navcaret"] {
            assert!(SHELL_CSS.contains(selector), "{selector} has no rule");
        }
    }

    /// Invariant 4, applied to the one stylesheet this crate writes by hand.
    #[test]
    fn the_shell_stylesheet_writes_no_colour_of_its_own() {
        assert!(!SHELL_CSS.contains('#'), "a hex literal is in SHELL_CSS");
        for keyword in ["rgb(", "rgba(", "hsl("] {
            assert!(!SHELL_CSS.contains(keyword), "{keyword} is in SHELL_CSS");
        }
    }

    // -----------------------------------------------------------------------
    // The rendered disclosure
    //
    // `NavMenu` renders on the host through a `VirtualDom`: a rebuild does not
    // run `use_effect` bodies, so nothing here reaches `web_sys` (which aborts
    // off `wasm32`). Only the closed state is reachable this way. Opening it
    // needs a dispatched `MouseData`, and `dioxus-html`'s constructible event
    // data sits behind a `serialize` feature this build does not enable. The
    // closed state is the scaffolding all seven behaviours stand on: the
    // id `Escape` refocuses and `MENU_SCOPE` matches, the `aria-expanded` the
    // toggle writes, the `aria-current` a visitor reads, and the two handlers
    // themselves. Without this, the whole component can be replaced by a bare
    // `button.tab` and every other test in this module still passes.
    // -----------------------------------------------------------------------

    /// `(dynamic attributes, event names)` of the disclosure as first rendered.
    fn disclosure(app: fn() -> Element) -> (Vec<(String, String)>, Vec<String>) {
        use dioxus::core::{AttributeValue, Mutation, VirtualDom};

        let mut dom = VirtualDom::new(app);
        let mut attrs = Vec::new();
        let mut events = Vec::new();
        for edit in &dom.rebuild_to_vec().edits {
            match edit {
                Mutation::SetAttribute {
                    name,
                    value: AttributeValue::Text(value),
                    ..
                } => attrs.push(((*name).to_owned(), value.clone())),
                Mutation::NewEventListener { name, .. } => events.push(name.clone()),
                _ => {}
            }
        }
        (attrs, events)
    }

    fn menu_group() -> &'static NavGroup {
        match NAV.iter().find(|item| matches!(item, NavItem::Menu(_))) {
            Some(NavItem::Menu(group)) => group,
            _ => panic!("the nav has a menu"),
        }
    }

    fn harness(current: &'static str) -> Element {
        let path = use_signal(|| current.to_owned());
        rsx! {
            NavMenu { path, current: current.to_owned(), group: menu_group() }
        }
    }

    fn on_a_page_the_group_holds() -> Element {
        harness(menu_group().items[0])
    }

    fn on_a_page_the_group_does_not_hold() -> Element {
        harness("/not-a-route")
    }

    #[test]
    fn the_closed_disclosure_is_a_labelled_button_with_both_handlers() {
        let (attrs, events) = disclosure(on_a_page_the_group_holds);
        let has = |name: &str, value: &str| attrs.iter().any(|(n, v)| n == name && v == value);
        assert!(
            has("id", MENU_BTN_ID),
            "the button does not carry {MENU_BTN_ID}: {attrs:?}"
        );
        assert!(
            has("aria-expanded", "false"),
            "a shut menu must say so: {attrs:?}"
        );
        assert!(
            events.iter().any(|e| e == "click"),
            "no toggle handler: {events:?}"
        );
        assert!(
            events.iter().any(|e| e == "keydown"),
            "no keyboard handler: {events:?}"
        );
    }

    /// A visitor on one of the group's pages can see which group they are in,
    /// and a visitor anywhere else must not.
    #[test]
    fn the_button_is_current_only_for_its_own_pages() {
        let (inside, _) = disclosure(on_a_page_the_group_holds);
        assert!(
            inside
                .iter()
                .any(|(n, v)| n == "aria-current" && v == "page"),
            "the group holding the active route is not marked current: {inside:?}"
        );
        let (outside, _) = disclosure(on_a_page_the_group_does_not_hold);
        assert!(
            outside
                .iter()
                .any(|(n, v)| n == "aria-current" && v == "false"),
            "the group is marked current on a page it does not hold: {outside:?}"
        );
    }
}
