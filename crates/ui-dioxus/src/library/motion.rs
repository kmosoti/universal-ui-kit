//! The motion inventory, rendered from `tokens.json` with a replayable preview.
//!
//! The detail preview replays by being re-keyed. Dioxus tears that node down
//! and builds a fresh one, so the browser starts the CSS animation over. The
//! preview sits in a keyed list of one, because the differ reads a key only
//! when it diffs keyed children; a key on a lone child is dropped and the
//! replay reaches nothing. No timer, no `requestAnimationFrame`, no Rust work
//! between clicks, so an idle motion page costs nothing.
//!
//! # Why the specimen cards are keyed by name alone
//!
//! Until run refine-v040 every card in the grid was keyed by the motion name
//! plus one shared counter, and every click bumped that counter. Selecting one
//! motion re-keyed all sixteen cards, Dioxus replaced all sixteen nodes, and
//! the browser started all sixteen CSS animations over. The grid now keys on
//! the motion name, which never changes, and the counter reaches only the
//! detail preview. `a_replay_rebuilds_only_the_preview` in the test module
//! guards that. It bumps the counter and fails if any card is rebuilt.

use dioxus::prelude::*;
use ui_theme::{MotionToken, tokens};

pub const TITLE: &str = "Animations";
pub const PATH: &str = "/animations";

const DEFAULT_SELECTED: &str = "view-in";

/// Which specimen shape depicts a motion. Shape is structure, not data, so it
/// is decided here; the duration, easing and iteration count all come from the
/// token document.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A dot travelling left to right. Direction is the payload.
    Travel,
    /// A dot breathing in place. Presence rather than position.
    Breathe,
    /// A bar arriving at a value.
    Fill,
    /// A damped lateral shake. The only motion that means no.
    Shake,
    /// A glint climbing. Results rise.
    Rise,
}

impl Shape {
    fn keyframes(self) -> &'static str {
        match self {
            Shape::Travel => "lib-travel",
            Shape::Breathe => "lib-breathe",
            Shape::Fill => "lib-fill",
            Shape::Shake => "lib-shake",
            Shape::Rise => "lib-rise",
        }
    }

    fn element_class(self) -> &'static str {
        match self {
            Shape::Fill => "mover bar",
            _ => "mover",
        }
    }
}

/// The specimen shape for each motion in the library. A motion with no entry
/// here is still rendered, falling back to `Breathe`, so adding a token never
/// removes it from the page.
fn shape_for(name: &str) -> Shape {
    match name {
        "command-packet" | "edge-flow" | "surface-sheen" | "field-drift" => Shape::Travel,
        "quantity-fill" => Shape::Fill,
        "reject-shake" => Shape::Shake,
        "rising-pulse" | "view-in" | "hover-lift" | "press-settle" => Shape::Rise,
        _ => Shape::Breathe,
    }
}

/// A CSS `animation` shorthand built entirely from the token.
///
/// `iterations` is text in the token document because "ambient" and "idle
/// only" are not numbers. A numeric count is honoured. Anything else replays
/// once here, and the page states the authored intent beside it.
fn animation_css(token: &MotionToken, shape: Shape) -> String {
    let count = token.iterations.parse::<u32>().unwrap_or(1);
    format!(
        "animation: {} {}ms {} {} both;",
        shape.keyframes(),
        token.duration_ms,
        token.easing,
        count
    )
}

#[component]
pub fn MotionLibrary() -> Element {
    let selected = use_signal(|| DEFAULT_SELECTED.to_owned());
    // Bumping this re-keys the detail preview, which recreates that one node,
    // which restarts its animation. One integer is the entire replay
    // machinery. Measured: a bump emits 5 mutations, one node built, one
    // removed, and the sixteen cards are untouched.
    let nonce = use_signal(|| 0_u32);
    rsx! {
        MotionPage { selected, nonce }
    }
}

/// The page body. It reads neither signal, so a selection change re-renders
/// the two components that do read one and leaves the rest of the page alone.
#[component]
fn MotionPage(selected: Signal<String>, nonce: Signal<u32>) -> Element {
    let t = tokens();

    rsx! {
        section { class: "lib",
            header { class: "lib-head",
                p { class: "eyebrow", "Asset library · motion" }
                h1 { style: "font-size: clamp(1.6rem, 4vw, 2.4rem); max-width: 22ch;",
                    "{t.motion.len()} motions, each with a meaning."
                }
                p { class: "lede",
                    "Duration, easing and iteration count are read from the token document. Only the specimen shape is decided in code. Select a motion to read what it means, then replay the preview as many times as you like. A replay rebuilds one node, so nothing animates until you ask."
                }
            }

            div { class: "lib-split",
                div { class: "mgrid",
                    for (motion_name , token) in t.motion.iter() {
                        Specimen {
                            key: "{motion_name}",
                            motion_name: motion_name.clone(),
                            token: token.clone(),
                            selected,
                        }
                    }
                }

                MotionDetail { selected, nonce }
            }
        }
    }
}

/// One specimen card.
///
/// The card reads `selected` itself rather than being handed a `pressed` flag.
/// That keeps the signal read out of the page body, so a click re-renders the
/// cards in place instead of rebuilding the grid. The key is the motion name
/// and nothing else: a key that changed on every click was what made one click
/// restart every specimen's animation, because Dioxus tears a re-keyed node
/// down and the browser starts the CSS animation over on the fresh one.
#[component]
fn Specimen(motion_name: String, token: MotionToken, mut selected: Signal<String>) -> Element {
    let shape = shape_for(&motion_name);
    let anim = animation_css(&token, shape);
    let element_class = shape.element_class();
    let pressed = *selected.read() == motion_name;
    let pick = motion_name.clone();
    rsx! {
        button {
            class: "spec",
            r#type: "button",
            aria_pressed: "{pressed}",
            onclick: move |_| selected.set(pick.clone()),
            span { class: "stage", aria_hidden: "true",
                span { class: "{element_class}", style: "{anim}" }
            }
            span { class: "mname", "{motion_name}" }
            span { class: "mspec", "{token.duration_ms}ms · ×{token.iterations}" }
        }
    }
}

/// The detail panel. It reads both signals and resolves the token itself, so
/// the lookup and the replay counter live in the one component they change.
#[component]
fn MotionDetail(selected: Signal<String>, mut nonce: Signal<u32>) -> Element {
    let motion_name = selected.read().clone();
    let replays = nonce();
    let Some(token) = tokens().motion(&motion_name).cloned() else {
        return rsx! {
            aside { class: "detail",
                p { class: "stext", "No motion named “{motion_name}” is in the library." }
            }
        };
    };
    let shape = shape_for(&motion_name);
    let anim = animation_css(&token, shape);
    let element_class = shape.element_class();
    rsx! {
        aside { class: "detail",
            div { class: "preview",
                // A keyed list of one. A `key` on a lone child is not read by
                // the differ, which compares templates; only keyed-children
                // diffing removes a node whose key changed. Wrapping the
                // preview in a one-item loop is what makes the replay counter
                // reach the DOM, and `a_replay_rebuilds_only_the_preview`
                // fails if it stops reaching it.
                for run in [replays] {
                    span {
                        class: "stage",
                        key: "{motion_name}-{run}",
                        style: "position: absolute; inset: 0; height: auto;",
                        aria_hidden: "true",
                        span { class: "{element_class}", style: "{anim}" }
                    }
                }
            }
            button {
                class: "control replay",
                r#type: "button",
                onclick: move |_| nonce += 1,
                "Replay"
            }
            div {
                p { class: "dtitle", "{motion_name}" }
                p { class: "dval", "{token.duration_ms}ms · {token.easing}" }
            }
            div { class: "sect",
                span { class: "slabel", "What it means" }
                p { class: "stext", "{token.means}" }
            }
            div { class: "sect",
                span { class: "slabel", "Use it for" }
                ul { class: "uses",
                    for line in token.use_for.iter() {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Do not use it for" }
                ul { class: "uses avoid",
                    for line in token.avoid.iter() {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Authored spec" }
                div { class: "metrics",
                    span { class: "metric-chip", "{token.duration_ms}ms" }
                    span { class: "metric-chip", "{token.easing}" }
                    span { class: "metric-chip", "iterations {token.iterations}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::Cell;

    use dioxus::core::{Mutation, VirtualDom};

    thread_local! {
        /// The harness's two signals, handed out so a test can change the page
        /// state the way the page's own buttons change it.
        static PROBE: Cell<Option<(Signal<String>, Signal<u32>)>> = const { Cell::new(None) };
    }

    /// The real page, mounted on the host with its signals reachable.
    ///
    /// `MotionPage` is the whole page body, so this measures the component the
    /// browser runs and not a stand-in.
    fn harness() -> Element {
        let selected = use_signal(|| DEFAULT_SELECTED.to_owned());
        let nonce = use_signal(|| 0_u32);
        PROBE.with(|cell| cell.set(Some((selected, nonce))));
        rsx! {
            MotionPage { selected, nonce }
        }
    }

    /// Some motion that is not the default selection.
    fn other_motion() -> String {
        tokens()
            .motion
            .keys()
            .find(|name| *name != DEFAULT_SELECTED)
            .expect("the library has more than one motion")
            .clone()
    }

    /// `(mutations on first paint, mutations the change emits, nodes created,
    /// nodes removed)` for one change to the page's state.
    fn change_cost(
        change: impl FnOnce(Signal<String>, Signal<u32>),
    ) -> (usize, usize, usize, usize) {
        let mut dom = VirtualDom::new(harness);
        let first = dom.rebuild_to_vec().edits.len();
        let (selected, nonce) = PROBE
            .with(Cell::take)
            .expect("the harness published its signals");
        dom.in_runtime(|| change(selected, nonce));
        let edits = dom.render_immediate_to_vec().edits;
        let created = edits
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Mutation::LoadTemplate { .. }
                        | Mutation::CreateTextNode { .. }
                        | Mutation::CreatePlaceholder { .. }
                )
            })
            .count();
        let removed = edits
            .iter()
            .filter(|e| matches!(e, Mutation::Remove { .. } | Mutation::ReplaceWith { .. }))
            .count();
        (first, edits.len(), created, removed)
    }

    /// The grid must be updated in place, never rebuilt. A rebuilt card is a
    /// fresh DOM node, and the browser starts a fresh node's CSS animation
    /// over. The bounds are ceilings rather than equalities so that adding a
    /// motion token does not fail the test.
    fn assert_the_grid_stood(what: &str, cost: (usize, usize, usize, usize)) {
        let cards = tokens().motion.len();
        let (first, edits, created, removed) = cost;
        assert!(first > cards, "the first paint built no grid: {first}");
        assert!(
            edits < first / 4,
            "{what} emitted {edits} of the first paint's {first} mutations"
        );
        assert!(
            created < cards,
            "{what} built {created} nodes for {cards} cards; the grid is being rebuilt"
        );
        assert!(
            removed < cards,
            "{what} removed {removed} nodes for {cards} cards"
        );
    }

    /// Half of the P3 from run refine-v040: selecting a motion.
    ///
    /// Measured on 16 motion tokens. A selection change emits 25 mutations
    /// against the first paint's 197, builds 7 nodes and removes 4, and all of
    /// them belong to the detail panel.
    ///
    /// This probe alone does not reproduce the shipped defect. The old click
    /// handler set the selection and bumped the shared replay counter, and it
    /// was the counter that every card carried in its key. Setting the
    /// selection by itself never changed a key, so `a_replay_rebuilds_only_the_preview`
    /// below is the half that fails on the old code.
    #[test]
    fn a_selection_change_rebuilds_no_specimen() {
        assert_the_grid_stood(
            "a selection change",
            change_cost(|mut selected, _| selected.set(other_motion())),
        );
    }

    /// The other half, and the one that catches the defect.
    ///
    /// Clicking Replay bumps the counter that keys the detail preview. Until
    /// run refine-v040 every specimen card was keyed on that same counter, so
    /// bumping it tore down and rebuilt all 16 cards: 181 mutations, 49 nodes
    /// created, 17 removed, which is most of the first paint again, and every CSS
    /// animation on the page started over. Reinstating the old key fails the
    /// ceilings below on all three counts.
    ///
    /// The floor is the other half of the same measurement. A replay that
    /// rebuilds nothing at all also leaves every grid animation running, and
    /// the ceilings alone call that a pass. It is not one: the preview has to
    /// restart. Measured on 16 motion tokens, a replay emits 5 mutations and
    /// builds and removes exactly one node, the preview stage.
    ///
    /// The Rust cost was small either way. 181 mutations on a page that renders
    /// once per click is not a frame budget problem, and there is no
    /// `requestAnimationFrame` loop on this route. The restart was the defect;
    /// the mutation count is how it is detected from the host.
    #[test]
    fn a_replay_rebuilds_only_the_preview() {
        let cost = change_cost(|_, mut nonce| nonce += 1);
        assert_the_grid_stood("a replay", cost);
        let (_, edits, created, removed) = cost;
        assert!(
            created >= 1 && removed >= 1,
            "a replay emitted {edits} mutations, built {created} nodes and removed \
             {removed}; the preview never restarts"
        );
    }

    #[test]
    fn default_selection_exists() {
        assert!(tokens().motion(DEFAULT_SELECTED).is_some());
    }

    /// Every motion must produce a specimen. A token with no shape falls back
    /// rather than disappearing, and this proves the fallback holds.
    #[test]
    fn every_motion_gets_an_animation() {
        for (name, token) in &tokens().motion {
            let css = animation_css(token, shape_for(name));
            assert!(css.contains(&format!("{}ms", token.duration_ms)), "{name}");
            assert!(css.contains(&token.easing), "{name}");
            assert!(css.starts_with("animation: lib-"), "{name}");
        }
    }

    /// Non-numeric iteration counts ("ambient", "idle only", "per event") must
    /// never reach CSS as a bare word. They replay once on demand instead.
    #[test]
    fn text_iteration_counts_do_not_leak_into_css() {
        for (name, token) in &tokens().motion {
            if token.iterations.parse::<u32>().is_err() {
                let css = animation_css(token, shape_for(name));
                assert!(
                    !css.contains(&token.iterations),
                    "{name} leaked “{}” into the animation shorthand",
                    token.iterations
                );
                assert!(
                    css.contains(" 1 both;"),
                    "{name} did not fall back to one run"
                );
            }
        }
    }
}
