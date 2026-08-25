//! Node-Plane — the orchestration composite.
//!
//! Four decks, each a trust boundary. Intent descends; results climb the same
//! threads. The plane answers *authority*, not chronology; the trajectory
//! overlay answers chronology for one agent at a time.
//!
//! Layering:
//!
//! | module | responsibility |
//! |---|---|
//! | [`scene`] | fixture → validated scene, deck buckets, adjacency |
//! | [`palette`] | tokens → resolved colours and rates; no literals |
//! | [`render`] | the canvas frame: sprite halos, dirty gate, batched labels |
//! | [`driver`] | canvas sizing, pointer camera, animation frame |
//! | [`overlay`] | trajectory geometry and the time-in-state strip |
//!
//! The composite never fetches its own data: the route hands it a loaded
//! [`scene::Scene`].

pub mod driver;
pub mod overlay;
pub mod palette;
pub mod render;
pub mod scene;

use std::rc::Rc;

use dioxus::prelude::*;
use ui_protocol::trajectory::AgentState;
use wasm_bindgen::JsCast as _;

use driver::Driver;
use overlay::Outcome;
use palette::{Palette, Rates};
use scene::{LinkDir, RunStatus, Scene};

/// The composite's stylesheet: layout only, every colour and duration a
/// token custom property. Inlined by the component exactly as the
/// observatory does it.
pub const NODE_PLANE_CSS: &str = include_str!("node_plane.css");

/// Id of the canvas, so focus can return to it after the overlay closes.
const CANVAS_ID: &str = "np-canvas";
/// Id of the overlay's close control, which takes focus on open.
const CLOSE_ID: &str = "np-traj-close";
/// The two lists that render agent rows. They are id scopes, not classes.
const FLEET_LIST: &str = "fleet";
const DECK_LIST: &str = "deckrow";

/// The DOM id of one agent row, scoped to the list it is in.
///
/// Two lists can hold the same node at the same time: every agent standing on
/// a focused deck is also in the always-present fleet panel. Before the list
/// was part of the id, opening the fleet deck's roster minted nine duplicate
/// `np-agent-*` ids and `getElementById` returned whichever the document
/// happened to reach first.
fn row_id(list: &str, node_id: &str) -> String {
    format!("np-{list}-{node_id}")
}

/// What the viewer is looking at, as one value.
///
/// A selected node and a selected deck as two signals would let "deck 2
/// focused" and "node 7 focused" both be true, which is not a state this UI
/// has. One enum makes it unrepresentable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    None,
    Deck(usize),
    Node(usize),
}

impl Focus {
    /// Escape walks up one level: Node → its deck → None.
    #[must_use]
    pub fn up(self, scene: &Scene) -> Focus {
        match self {
            Focus::Node(node) => scene
                .nodes
                .get(node)
                .map_or(Focus::None, |n| Focus::Deck(n.deck)),
            Focus::Deck(_) | Focus::None => Focus::None,
        }
    }

    /// What a click means, given what the two pick scans found.
    ///
    /// `node` is the topmost painted node under the pointer, as
    /// `(index, its deck, whether it was lit)`. `deck` is the topmost plate.
    ///
    /// Three rules, in order:
    ///
    /// 1. A node sits on its plate, so a node always wins over the plate
    ///    under it (§4.2.3).
    /// 2. A lit node focuses itself.
    /// 3. A node the frame dimmed focuses the deck it stands on. Dimmed means
    ///    the viewer is standing somewhere else, so the click is a request to
    ///    go there: one click reaches the deck, a second reaches the node.
    ///
    /// Rule 3 replaces an accident. Dimmed nodes used to be unpickable, so a
    /// click on one fell through to the plate quad beneath the pointer, which
    /// gave the right deck when the node sat well inside its plate and gave a
    /// neighbouring deck or nothing when it did not.
    ///
    /// Split out of the driver's pointer-up closure because that closure needs
    /// a live canvas and this needs three plain values, which is what a host
    /// test can hand it. `render::pick_quad` made the same split.
    #[must_use]
    pub const fn from_pick(node: Option<(usize, usize, bool)>, deck: Option<usize>) -> Focus {
        match (node, deck) {
            (Some((node, _, true)), _) => Focus::Node(node),
            (Some((_, node_deck, false)), _) => Focus::Deck(node_deck),
            (None, Some(deck)) => Focus::Deck(deck),
            (None, None) => Focus::None,
        }
    }
}

/// Every node standing on a deck, in fixture order — the roster's rows.
///
/// The panel renders exactly this slice and the acceptance test measures
/// exactly this slice, so a row cannot go missing without the test seeing it.
/// `deck_nodes` is precomputed at load, so this is a lookup, not a scan.
#[must_use]
pub fn roster_rows(scene: &Scene, deck: usize) -> &[usize] {
    scene.deck_nodes.get(deck).map_or(&[], Vec::as_slice)
}

/// How many nodes on `deck` carry `status`. Used for the roster's header
/// pills; a panel render, never a frame.
#[must_use]
pub fn deck_count(scene: &Scene, deck: usize, status: RunStatus) -> usize {
    roster_rows(scene, deck)
        .iter()
        .filter(|&&i| scene.nodes[i].status == status)
        .count()
}

#[derive(Clone, Props)]
pub struct NodePlaneProps {
    /// Loaded and validated by the route. The composite never fetches.
    pub scene: Rc<Scene>,
    pub palette: Palette,
    pub rates: Rates,
    /// Ambient motion. Off means the plane draws only when something changed.
    #[props(default = true)]
    pub animate: bool,
}

impl PartialEq for NodePlaneProps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.scene, &other.scene) && self.animate == other.animate
    }
}

/// The signal set the composite steers itself with. `Signal` is `Copy`, so this
/// bundle can be handed to every event closure without cloning anything.
#[derive(Clone, Copy)]
struct Handles {
    focus: Signal<Focus>,
    open: Signal<Option<usize>>,
    opener: Signal<String>,
    plane: Signal<Option<Rc<Driver>>>,
}

impl Handles {
    /// Move focus. An agent opens its trajectory; anything else closes an
    /// open overlay.
    ///
    /// Focus is *not* moved here when the overlay opens. Writing `open`
    /// schedules a render, it does not perform one, so the close control does
    /// not exist in the document until after this handler returns — the close
    /// control focuses itself from `onmounted` instead. The one case
    /// `onmounted` cannot cover is swapping agents while the card is already
    /// mounted, which is why that branch focuses explicitly.
    fn choose(self, scene: &Scene, focus: Focus, from: String) {
        let mut selected = self.focus;
        let mut open = self.open;
        let mut opener = self.opener;
        selected.set(focus);
        if let Some(driver) = self.plane.read().as_ref() {
            driver.focus(focus);
        }
        let node = match focus {
            Focus::Node(i) => Some(i),
            Focus::None | Focus::Deck(_) => None,
        };
        if node.is_some_and(|i| scene.nodes[i].walk.is_some()) {
            let already_mounted = open.read().is_some();
            opener.set(from);
            open.set(node);
            if already_mounted {
                crate::surface::focus_by_id(CLOSE_ID);
            }
        } else {
            open.set(None);
        }
    }

    /// Escape walks focus up one level. At the top, keyboard focus returns to
    /// the canvas so the next Escape has somewhere to come from.
    fn escape(self, scene: &Scene) {
        let now = *self.focus.read();
        if now == Focus::None {
            return;
        }
        let next = now.up(scene);
        self.choose(scene, next, String::new());
        if next == Focus::None {
            crate::surface::focus_by_id(CANVAS_ID);
        }
    }

    /// Close the overlay and hand focus back to whatever opened it.
    fn close(self) {
        let mut open = self.open;
        if open.read().is_none() {
            return;
        }
        open.set(None);
        let back = self.opener.read().clone();
        crate::surface::focus_by_id(if back.is_empty() { CANVAS_ID } else { &back });
    }
}

#[component]
pub fn NodePlane(props: NodePlaneProps) -> Element {
    let scene = props.scene.clone();
    let mut filter = use_signal(|| None::<RunStatus>);
    let handles = Handles {
        focus: use_signal(Focus::default),
        open: use_signal(|| None::<usize>),
        opener: use_signal(String::new),
        plane: use_signal(|| None::<Rc<Driver>>),
    };
    let Handles {
        focus, open, plane, ..
    } = handles;

    let mount_scene = scene.clone();
    let mount_palette = props.palette;
    let mount_rates = props.rates;
    let animate = props.animate;

    // Mount the canvas driver once the element is in the document. An effect
    // runs after the DOM is written, which `use_effect` guarantees and an
    // `onmounted` handler on the element does not: in the browser build that
    // event never fired, leaving a silent black stage. The effect reads no
    // signals, so it runs exactly once per mount.
    use_effect(move || {
        let element = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(CANVAS_ID))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = element else {
            web_sys::console::error_1(&"node-plane: no canvas to mount on".into());
            return;
        };
        let scene = Rc::clone(&mount_scene);
        // The stage caption says a click on an agent opens its trajectory, so a
        // canvas pick goes through the same path as the roster. An empty opener
        // sends focus back to the canvas when the card closes.
        let picked = Rc::clone(&scene);
        let sink: Rc<dyn Fn(Focus)> = Rc::new(move |hit| {
            handles.choose(&picked, hit, String::new());
        });
        match Driver::mount(canvas, scene, mount_palette, mount_rates, animate, sink) {
            Ok(driver) => {
                let mut plane = handles.plane;
                plane.set(Some(Rc::new(driver)));
            }
            // A plane that cannot mount must say so, not render a silent
            // black stage.
            Err(e) => {
                web_sys::console::error_1(&format!("node-plane: mount failed: {e}").into());
            }
        }
    });

    rsx! {
        style { {NODE_PLANE_CSS} }
        div {
            class: "np-wrap",
            onkeydown: {
                let scene = scene.clone();
                move |event: KeyboardEvent| {
                    if event.key() == Key::Escape {
                        event.prevent_default();
                        handles.escape(&scene);
                    }
                }
            },
            div { class: "np-stage",
                canvas {
                    id: CANVAS_ID,
                    class: "np-canvas",
                    role: "img",
                    tabindex: "0",
                    aria_label: "Agent orchestration decks. Use the fleet list for keyboard access.",
                }

                div { class: "np-hud", role: "group", aria_label: "Filter agents by status",
                    button {
                        r#type: "button",
                        class: "np-pill",
                        aria_pressed: filter.read().is_none().to_string(),
                        onclick: move |_| {
                            filter.set(None);
                            if let Some(d) = plane.read().as_ref() { d.filter(None); }
                        },
                        "all"
                    }
                    for status in RunStatus::ALL {
                        button {
                            key: "{status.as_str()}",
                            r#type: "button",
                            class: "np-pill np-st-{status.as_str()}",
                            aria_pressed: (*filter.read() == Some(status)).to_string(),
                            onclick: move |_| {
                                let next = if *filter.read() == Some(status) { None } else { Some(status) };
                                filter.set(next);
                                if let Some(d) = plane.read().as_ref() { d.filter(next); }
                            },
                            "{status.as_str()}"
                        }
                    }
                }

                if scene.sample {
                    span { class: "np-sample", title: "{scene.note}", "{scene.sample_label}" }
                }
                span { class: "np-camhint",
                    "drag rotate · wheel zoom · double-click reset · click an agent for its trajectory · click a deck, or any dimmed node, for that deck's roster"
                }
                span { class: "np-stage-tag", "node-plane" }

                if let Some(index) = *open.read() {
                    TrajectoryOverlay {
                        scene: scene.clone(),
                        node: index,
                        on_close: move |()| handles.close(),
                    }
                }
            }

            div { class: "np-side",
                section { class: "np-panel",
                    p { class: "np-eyebrow", "{scene.run.eyebrow}" }
                    h1 { class: "np-title", "{scene.run.title}" }
                    p { class: "np-sub", "{scene.run.summary}" }
                    dl { class: "np-counts",
                        dt { "agents" }
                        dd { "{scene.agents.len()}" }
                        dt { "running" }
                        dd { "{scene.count(RunStatus::Running)}" }
                        dt { "blocked" }
                        dd { "{scene.count(RunStatus::Blocked)}" }
                        dt { "decks" }
                        dd { "{scene.decks.len()}" }
                    }
                }

                section { class: "np-panel np-scroll",
                    if let Focus::Node(index) = *focus.read() {
                        NodeReader {
                            scene: scene.clone(),
                            node: index,
                            on_pick: {
                                let scene = scene.clone();
                                move |(target, from): (Focus, String)| {
                                    handles.choose(&scene, target, from)
                                }
                            },
                        }
                    } else if let Focus::Deck(deck) = *focus.read() {
                        DeckRoster {
                            scene: scene.clone(),
                            deck,
                            on_pick: {
                                let scene = scene.clone();
                                move |(target, from): (Focus, String)| {
                                    handles.choose(&scene, target, from)
                                }
                            },
                        }
                    } else {
                        span { class: "np-rellabel", "Event stream" }
                        ol { class: "np-log",
                            for (i, row) in scene.stream.iter().enumerate() {
                                li { key: "{i}", class: "np-log-row",
                                    span { class: "np-log-t", "{row.t}" }
                                    span { class: "np-log-{row.tone:?}".to_lowercase(), "{row.text}" }
                                }
                            }
                        }
                        p { class: "np-defn",
                            "Click any agent, on the decks or in the fleet list, to open its trajectory. "
                            "The state machine it walked is lit, and the path it never took is dashed. "
                            "Clicking a dimmed node moves the view to the deck that node stands on."
                        }
                    }
                }

                section { class: "np-panel np-scroll",
                    span { class: "np-rellabel", id: "np-fleet-label", "Agent fleet" }
                    ul { class: "np-roster", aria_labelledby: "np-fleet-label",
                        for &index in scene.agents.iter() {
                            AgentRow {
                                key: "{scene.nodes[index].id}",
                                scene: scene.clone(),
                                index,
                                list: FLEET_LIST,
                                detail: scene.nodes[index].task.clone().unwrap_or_default(),
                                // This list is always mounted, so a row can
                                // hand focus back to itself when the overlay
                                // it opened closes.
                                opener: row_id(FLEET_LIST, &scene.nodes[index].id),
                                on_pick: {
                                    let scene = scene.clone();
                                    move |(target, from): (Focus, String)| {
                                        handles.choose(&scene, target, from);
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The reader panel for one selected node.
#[component]
fn NodeReader(scene: Rc<Scene>, node: usize, on_pick: EventHandler<(Focus, String)>) -> Element {
    let n = &scene.nodes[node];
    let deck = n.deck;
    rsx! {
        button {
            r#type: "button",
            class: "np-back",
            onclick: move |_| on_pick.call((Focus::Deck(deck), String::new())),
            "← {scene.decks[deck].name} roster"
        }
        div { class: "np-reader-head",
            span { class: "np-dot np-st-{n.status.as_str()}", aria_hidden: "true" }
            span { class: "np-chip np-st-{n.status.as_str()}", "{n.status.as_str()}" }
        }
        h2 { class: "np-reader-title", "{n.label}" }
        p { class: "np-idline", "{n.kind.as_str()} · deck {scene.decks[n.deck].id}" }
        p { class: "np-defn", "{n.defn}" }
        dl { class: "np-kv",
            dt { "task" }
            dd { "{n.task.as_deref().unwrap_or(\"—\")}" }
            dt { "elapsed" }
            dd { "{n.elapsed}" }
            dt { "tokens" }
            dd { "{n.tokens}" }
        }
        for (label, dir) in [("dispatches to", LinkDir::Dispatches), ("reports to", LinkDir::Reports)] {
            if scene.links[node].iter().any(|l| l.dir == dir) {
                span { key: "{label}", class: "np-rellabel", "{label}" }
                ul { class: "np-rel-list",
                    for link in scene.links[node].iter().filter(|l| l.dir == dir) {
                        li { key: "{scene.nodes[link.node].id}",
                            button {
                                r#type: "button",
                                class: "np-rel",
                                onclick: {
                                    let target = link.node;
                                    move |_| on_pick.call((Focus::Node(target), String::new()))
                                },
                                span {
                                    class: "np-dot np-st-{scene.nodes[link.node].status.as_str()}",
                                    aria_hidden: "true",
                                }
                                "{scene.nodes[link.node].label}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One agent row: name, status pill, and one line of detail.
///
/// Two lists render this and they used to render it twice, character for
/// character apart from the third line and which handle they called. The
/// third line is now a prop, and the id carries the list — see [`row_id`].
#[component]
fn AgentRow(
    scene: Rc<Scene>,
    index: usize,
    /// Which list this row is in. Part of the id, so the two lists cannot
    /// mint the same one for a node they both hold.
    list: &'static str,
    /// The row's third line. The fleet list shows the agent's current task;
    /// a deck roster shows what a roster is for — kind, elapsed, tokens.
    detail: String,
    /// The id focus returns to when the overlay this row opened closes.
    /// Empty means the canvas.
    opener: String,
    on_pick: EventHandler<(Focus, String)>,
) -> Element {
    let n = &scene.nodes[index];
    rsx! {
        li {
            button {
                id: "{row_id(list, &n.id)}",
                r#type: "button",
                class: "np-agent",
                onclick: move |_| on_pick.call((Focus::Node(index), opener.clone())),
                span { class: "np-agent-name", "{n.label}" }
                span { class: "np-chip np-st-{n.status.as_str()}", "{n.status.as_str()}" }
                span { class: "np-agent-task", "{detail}" }
            }
        }
    }
}

/// The roster for one focused deck: every node standing on it, with status,
/// elapsed and tokens. Clicking a row drills into that node.
///
/// It reuses the panel's existing classes — this is the same panel wearing a
/// different list, not a second panel style.
#[component]
fn DeckRoster(scene: Rc<Scene>, deck: usize, on_pick: EventHandler<(Focus, String)>) -> Element {
    let d = &scene.decks[deck];
    let rows = roster_rows(&scene, deck);
    rsx! {
        button {
            r#type: "button",
            class: "np-back",
            onclick: move |_| on_pick.call((Focus::None, String::new())),
            "← event stream"
        }
        h2 { class: "np-reader-title", "{d.name}" }
        p { class: "np-idline", "{d.sub} · {rows.len()} on this deck" }
        div { class: "np-reader-head",
            for status in RunStatus::ALL {
                if deck_count(&scene, deck, status) > 0 {
                    span {
                        key: "{status.as_str()}",
                        class: "np-chip np-st-{status.as_str()}",
                        "{deck_count(&scene, deck, status)} {status.as_str()}"
                    }
                }
            }
        }
        span { class: "np-rellabel", id: "np-roster-{deck}", "Deck roster" }
        ul { class: "np-roster", aria_labelledby: "np-roster-{deck}",
            for &index in rows.iter() {
                AgentRow {
                    key: "{scene.nodes[index].id}",
                    scene: scene.clone(),
                    index,
                    list: DECK_LIST,
                    detail: format!(
                        "{} · {} · {} tokens",
                        scene.nodes[index].kind.as_str(),
                        scene.nodes[index].elapsed,
                        scene.nodes[index].tokens,
                    ),
                    // Picking a row swaps this whole panel for the node
                    // reader, so this row is gone by the time the overlay
                    // closes. An empty opener means "the canvas", which is
                    // always there. It used to pass its own id, which landed
                    // focus on the fleet list's duplicate of the same row —
                    // and on nothing at all for the eight nodes on the decks
                    // that are not agents and so have no fleet-list twin.
                    opener: String::new(),
                    on_pick,
                }
            }
        }
    }
}

/// The trajectory overlay: the whole state machine, with the walked path lit
/// and the unwalked path dashed.
#[component]
fn TrajectoryOverlay(scene: Rc<Scene>, node: usize, on_close: EventHandler<()>) -> Element {
    let n = &scene.nodes[node];
    let Some(walk) = n.walk.as_ref() else {
        return rsx! {};
    };
    // Focus must land inside the dialog for Escape and the Tab trap to
    // receive keys. `onmounted` never fires in the browser build (the canvas
    // mount below documents the same failure), so focus is moved by an effect,
    // which Dioxus runs after the DOM is written. No signals are read, so it
    // runs exactly once per mount; swapping agents while the card is already
    // open is covered by the explicit branch in `Handles::choose`.
    use_effect(move || crate::surface::focus_by_id(CLOSE_ID));

    let bands = overlay::strip(walk);
    let current = overlay::current(walk);
    let outcome = Outcome::of(walk);
    let entered = walk
        .entered_at()
        .map_or_else(|| "—".to_owned(), |t| format!("t+{t:.1}s"));

    rsx! {
        div {
            class: "np-traj",
            role: "dialog",
            aria_modal: "true",
            aria_label: "Trajectory of {n.label}",
            tabindex: "-1",
            onkeydown: move |event| {
                match event.key() {
                    Key::Escape => {
                        event.prevent_default();
                        // The wrapper's Escape walks focus up a level. Closing
                        // the card is already one level, so this key stops
                        // here rather than doing both at once.
                        event.stop_propagation();
                        on_close.call(());
                    }
                    // `aria-modal` claims the page behind this card is
                    // unreachable, so Tab must not walk out of it. The card
                    // holds exactly one focusable control, so the trap is to
                    // keep focus on it.
                    Key::Tab => {
                        event.prevent_default();
                        crate::surface::focus_by_id(CLOSE_ID);
                    }
                    _ => {}
                }
            },
            div {
                class: "np-traj-scrim",
                aria_hidden: "true",
                onclick: move |_| on_close.call(()),
            }
            div { class: "np-traj-card",
                div { class: "np-traj-head",
                    h3 { class: "np-traj-name", "{n.label}" }
                    span { class: "np-chip np-st-{n.status.as_str()}", "{n.status.as_str()}" }
                    button {
                        id: CLOSE_ID,
                        r#type: "button",
                        class: "np-traj-close",
                        onclick: move |_| on_close.call(()),
                        "close ✕"
                    }
                }
                p { class: "np-traj-sub", "{n.defn}" }

                div { class: "np-sm",
                    svg {
                        view_box: overlay::VIEWBOX,
                        preserve_aspect_ratio: "xMidYMid meet",
                        role: "img",
                        "aria-label": "State machine for {n.label}; the walked path is solid, the path not taken is dashed.",
                        for (from, to) in AgentState::EDGES {
                            path {
                                key: "{from.as_str()}-{to.as_str()}",
                                d: overlay::edge_path(from, to),
                                fill: "none",
                                class: if overlay::edge_walked(walk, from, to) {
                                    "np-sm-edge np-sm-walked"
                                } else {
                                    "np-sm-edge np-sm-unwalked"
                                },
                            }
                        }
                        for state in AgentState::ALL {
                            g {
                                key: "{state.as_str()}",
                                class: if current == Some(state) {
                                    "np-sm-node np-sm-current"
                                } else if walk.first_entry_of(state).is_some() {
                                    "np-sm-node np-sm-visited"
                                } else {
                                    "np-sm-node np-sm-unvisited"
                                },
                                rect {
                                    x: "{overlay::box_x(state)}",
                                    y: "{overlay::box_y(state)}",
                                    width: "{overlay::BOX_W}",
                                    height: "{overlay::BOX_H}",
                                    rx: "{overlay::BOX_R}",
                                }
                                text {
                                    x: "{overlay::position(state).0}",
                                    y: "{overlay::label_y(state)}",
                                    text_anchor: "middle",
                                    class: "np-sm-label",
                                    "{state.label()}"
                                }
                                if let Some(t) = walk.first_entry_of(state) {
                                    text {
                                        x: "{overlay::position(state).0}",
                                        y: "{overlay::stamp_y(state)}",
                                        text_anchor: "middle",
                                        class: "np-sm-stamp",
                                        "t+{t:.1}s"
                                    }
                                }
                            }
                        }
                    }
                }

                span { class: "np-strip-label", "trajectory · time in each state" }
                ol { class: "np-strip",
                    for (i, band) in bands.iter().enumerate() {
                        li {
                            key: "{i}",
                            class: if band.pending { "np-band np-band-pending" } else { "np-band" },
                            style: "width:{band.percent}%",
                            title: "{band.state.meaning()}",
                            span { class: "np-band-name", "{band.state.label()}" }
                            if let Some(seconds) = band.seconds {
                                if seconds >= 0.5 {
                                    span { class: "np-band-time", " · {seconds:.1}s" }
                                }
                            }
                        }
                    }
                }

                dl { class: "np-traj-meta",
                    dt { "states visited" }
                    dd { "{walk.steps.len()}" }
                    dt { "entered" }
                    dd { "{entered}" }
                    dt { "elapsed" }
                    dd { "{n.elapsed}" }
                    dt { "tokens" }
                    dd { "{n.tokens}" }
                    dt { "outcome" }
                    dd { class: if outcome.is_adverse() { "np-adverse" } else { "" }, "{outcome.label()}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use palette::Tokens;

    const FIXTURE: &str = include_str!("../../../../examples/data/orchestration.json");

    fn scene() -> Scene {
        Scene::load(
            FIXTURE,
            &Tokens {
                colors: ui_theme::color_pairs(),
                motion_ms: ui_theme::motion_pairs(),
            },
        )
        .expect("the shipped fixture must validate")
    }

    /// The fleet panel and a focused deck's roster are on screen together,
    /// and the fleet panel holds every agent, so any agent on the focused
    /// deck is rendered by both lists at once. Their ids must not collide:
    /// `getElementById` returns one element, and focus restore uses it.
    #[test]
    fn the_two_lists_cannot_mint_the_same_row_id() {
        let scene = scene();
        let mut seen = std::collections::BTreeSet::new();
        for &index in &scene.agents {
            assert!(
                seen.insert(row_id(FLEET_LIST, &scene.nodes[index].id)),
                "the fleet list mints {} twice",
                scene.nodes[index].id
            );
        }
        let mut rows = 0;
        for deck in 0..scene.decks.len() {
            for &index in roster_rows(&scene, deck) {
                rows += 1;
                assert!(
                    seen.insert(row_id(DECK_LIST, &scene.nodes[index].id)),
                    "the roster for deck {deck} mints the same id as another \
                     list for {} — the document would hold it twice",
                    scene.nodes[index].id
                );
            }
        }
        // The fixture must actually exercise the overlap, or this proves
        // nothing: the agent fleet all stands on one deck.
        assert!(
            !scene.agents.is_empty() && rows > scene.agents.len(),
            "the fixture no longer has agents on a deck; this test is vacuous"
        );
    }

    /// The pick rule, stated once and proven here.
    ///
    /// A lit node focuses itself. A dimmed node focuses the deck it stands on,
    /// which is the whole point of the change: the viewer clicks a node they
    /// can see but cannot reach, and the view walks to the deck holding it.
    /// A plate with no node on it is that deck. Nothing under the pointer is
    /// nothing focused.
    #[test]
    fn a_dimmed_node_focuses_its_own_deck() {
        // Node 7 stands on deck 2 and the frame lit it.
        assert_eq!(Focus::from_pick(Some((7, 2, true)), None), Focus::Node(7));
        // Same node, dimmed. The plate under the pointer says deck 0, and the
        // node still wins: the answer is the deck the *node* stands on.
        assert_eq!(
            Focus::from_pick(Some((7, 2, false)), Some(0)),
            Focus::Deck(2)
        );
        // Dimmed with no plate under the pointer at all. This is the case the
        // old rule lost: it returned None and the click did nothing.
        assert_eq!(Focus::from_pick(Some((7, 2, false)), None), Focus::Deck(2));
        // A lit node still wins over the plate beneath it.
        assert_eq!(
            Focus::from_pick(Some((3, 1, true)), Some(0)),
            Focus::Node(3)
        );
        // No node: the plate is the deck.
        assert_eq!(Focus::from_pick(None, Some(3)), Focus::Deck(3));
        assert_eq!(Focus::from_pick(None, None), Focus::None);
    }

    /// One click reaches the deck, a second reaches the node. The second click
    /// works because focusing the deck lights every node standing on it, which
    /// `render::lit` decides and `a_deck_focus_dims_every_other_deck` pins.
    #[test]
    fn two_clicks_reach_a_node_on_a_deck_the_viewer_is_not_standing_on() {
        let scene = scene();
        let deck = scene.nodes[0].deck;
        let peer = scene
            .nodes
            .iter()
            .position(|n| n.deck != deck)
            .expect("the fixture must have more than one populated deck");
        let peer_deck = scene.nodes[peer].deck;

        // Standing on `deck`, the peer node is dimmed. First click.
        let first = Focus::from_pick(Some((peer, peer_deck, false)), None);
        assert_eq!(first, Focus::Deck(peer_deck));
        // Now standing on the peer's deck, the same node is lit. Second click.
        let second = Focus::from_pick(Some((peer, peer_deck, true)), None);
        assert_eq!(second, Focus::Node(peer));
        // And Escape walks back out along the same two steps.
        assert_eq!(second.up(&scene), Focus::Deck(peer_deck));
        assert_eq!(first.up(&scene), Focus::None);
    }

    #[test]
    fn escape_walks_focus_up_one_level() {
        let scene = scene();
        for (index, node) in scene.nodes.iter().enumerate() {
            assert_eq!(Focus::Node(index).up(&scene), Focus::Deck(node.deck));
        }
        for deck in 0..scene.decks.len() {
            assert_eq!(Focus::Deck(deck).up(&scene), Focus::None);
        }
        assert_eq!(Focus::None.up(&scene), Focus::None);
    }

    #[test]
    fn every_roster_row_belongs_to_its_deck() {
        let scene = scene();
        for deck in 0..scene.decks.len() {
            for &index in roster_rows(&scene, deck) {
                assert_eq!(
                    scene.nodes[index].deck, deck,
                    "{} is listed on the wrong deck",
                    scene.nodes[index].label
                );
            }
        }
    }

    #[test]
    fn the_roster_lists_every_node_on_the_deck() {
        let scene = scene();
        let mut listed = 0;
        for deck in 0..scene.decks.len() {
            let rows = roster_rows(&scene, deck);
            assert_eq!(
                rows.len(),
                scene.deck_nodes[deck].len(),
                "deck {deck} roster truncated"
            );
            assert!(!rows.is_empty(), "deck {deck} has no rows at all");
            let counted: usize = RunStatus::ALL
                .iter()
                .map(|&s| deck_count(&scene, deck, s))
                .sum();
            assert_eq!(counted, rows.len(), "deck {deck} header pills lose a node");
            listed += rows.len();
        }
        assert_eq!(
            listed,
            scene.nodes.len(),
            "the four rosters must account for every node in the scene"
        );
        // A deck index that does not exist lists nothing rather than panicking.
        assert!(roster_rows(&scene, scene.decks.len()).is_empty());
    }

    /// One rule's declarations, by the selector that opens it.
    ///
    /// The needle carries the leading newline and the trailing brace so
    /// `.np-stage` cannot match `.np-stage-tag` and the top-level `.np-wrap`
    /// cannot match the indented one inside the media query.
    fn rule<'a>(css: &'a str, selector: &'a str) -> &'a str {
        let open = css
            .find(&format!("\n{selector} {{"))
            .unwrap_or_else(|| panic!("{selector} has no rule of its own"));
        let body = &css[open + selector.len() + 3..];
        let close = body.find('}').expect("a rule closes");
        &body[..close]
    }

    /// Invariant 12: the stage owns its height, the side panels do not.
    ///
    /// A guard over the stylesheet, in the idiom `shell.rs` uses for its focus
    /// rings. It proves the mechanism is written down, not that a browser lays
    /// it out; the measurement is the silo report's stage-stability probe.
    /// Without this, putting `.np-stage` back on `min-height` and letting the
    /// side column size to its content leaves every other test in the crate
    /// green, which is how the squash shipped in the first place.
    #[test]
    fn the_stage_owns_its_height_and_the_side_panels_scroll() {
        let css = NODE_PLANE_CSS;
        let height = "height: var(--np-stage-h)";

        // The height is one viewport-derived value, declared on the wrap.
        assert!(
            rule(css, ".np-wrap").contains("--np-stage-h: clamp("),
            "the stage height is no longer derived from the viewport"
        );
        // Both columns take it, so neither can size the row they share.
        for selector in [".np-stage", ".np-side"] {
            assert!(
                rule(css, selector).contains(height),
                "{selector} does not take the stage height; the taller column \
                 sizes the row again and the canvas stretches"
            );
        }
        // The side column's two list panels split what is left and can shrink
        // to nothing. An `auto` row here is a panel pushing on the wrap.
        assert!(
            rule(css, ".np-side")
                .contains("grid-template-rows: auto minmax(0, 1fr) minmax(0, 1fr)"),
            "a side panel can grow the column again"
        );
        // A panel that cannot scroll has to grow instead.
        assert!(
            rule(css, ".np-scroll").contains("overflow: auto"),
            "the list panels no longer scroll inside themselves"
        );
        // The trajectory card is taken out of flow, so its length never
        // reaches the stage either.
        assert!(
            rule(css, ".np-traj").contains("position: fixed"),
            "the trajectory overlay is back in the layout"
        );
    }
}
