//! The reader panel, the type-filter chips, and the legend.
//!
//! Semantic DOM, not canvas: a definition, two gauges, and a set of walkable
//! typed relations are text and buttons, so they are selectable, focusable, and
//! readable by a screen reader. The canvas draws the plate; the DOM says what a
//! body *is*.
//!
//! Every colour here is a `var(--token)` reference. No hex literal appears in
//! this crate; the values live in `tokens.json`.

use dioxus::prelude::*;
use ui_protocol::corpus::{BodyKind, Direction, EpistemicStatus, Relation};

use super::altitude::Altitude;
use super::relief::Relief;

/// Structural load is read against this many dependents: at four, a body is
/// carrying as much of the plate as the gauge can show.
const LOAD_FULL: f32 = 4.0;

/// Reader panel. Shows whichever body is selected, and lets the viewer walk
/// out of it along any typed relation, including into a ring or a survey
/// marker, which have no stem of their own but are bodies all the same.
#[component]
pub fn ObservatoryReader(relief: Signal<Relief>, selected: Signal<Option<usize>>) -> Element {
    let scene = relief.read();
    // A selection is view state that arrives from outside this component, and an
    // index that names no body must not index a `Vec`. `Relief` already refuses
    // a stale anchor rather than panicking; the panel has to do the same, because
    // `wasm32` is `panic = "abort"` and a stale index would take the page down.
    let picked = selected().filter(|&i| i < scene.len());
    let Some(i) = picked else {
        return rsx! {
            div { class: "obs-reader",
                p { class: "obs-eyebrow", "Observatory" }
                h2 { "Nothing selected" }
                p { class: "obs-defn",
                    "Click any body to read it and walk its typed relations. That "
                    "includes a ring stacked on a stem and a survey marker set beside "
                    "one. Drag to rotate the table, wheel or pinch to zoom, "
                    "double-click to reset the camera."
                }
                p { class: "obs-defn obs-fognote",
                    "{scene.in_fog()} of {scene.len()} bodies stand below the hypothesis "
                    "line. Nothing about them is wrong. They are located and typed, and "
                    "they have not risen yet."
                }
            }
        };
    };

    let body = &scene.corpus().bodies()[i];
    let kind = body.kind;
    let token = kind.color_token();
    let load = scene.structural_load(i);
    let altitude = scene.altitude(i);
    let confidence = scene.confidence(i);
    let resolution = body
        .status
        .map_or("inherited from its host", EpistemicStatus::sharpness);
    let dependents = if load == 1 { "dependent" } else { "dependents" };
    // Grouped up front: an rsx block is an expression, and a `return` inside
    // one would leave the component, not the group.
    let walk = scene.walk(i);
    let mut groups: Vec<(Relation, Direction, Vec<usize>)> = Vec::new();
    for rel in Relation::ALL {
        for dir in [Direction::Out, Direction::In] {
            let members: Vec<usize> = walk
                .iter()
                .filter(|(r, d, _)| *r == rel && *d == dir)
                .map(|(_, _, other)| *other)
                .collect();
            if !members.is_empty() {
                groups.push((rel, dir, members));
            }
        }
    }
    let has_relations = !groups.is_empty();

    rsx! {
        div { class: "obs-reader",
            div { class: "obs-bodyline",
                span { class: "obs-dot", style: "background: var(--{token})" }
                span { class: "obs-kind", style: "color: var(--{token})", "{kind.label()}" }
            }
            h2 { "{body.label}" }
            p { class: "obs-uri", "{body.uri} · {kind.key()}" }
            p { class: "obs-defn", "{kind.definition()}" }

            Gauge {
                label: "structural load".to_string(),
                reading: format!("{load} {dependents}"),
                fraction: (load as f32 / LOAD_FULL).min(1.0),
                token: token.to_string(),
            }
            Gauge {
                label: "altitude · confidence".to_string(),
                reading: resolution.to_string(),
                fraction: altitude.fraction(),
                token: "accent".to_string(),
            }

            if confidence.in_fog() && !kind.is_ring() {
                p { class: "obs-defn obs-fognote",
                    "Below the hypothesis line. Located and typed; not yet made out."
                }
            }

            if !has_relations {
                p { class: "obs-defn",
                    "No typed relations in this export. Unbound material in the fog."
                }
            }

            for (rel, dir, members) in groups {
                div { key: "{rel.key()}-{dir == Direction::In}", class: "obs-relgroup",
                    span {
                        class: "obs-rellabel",
                        style: "color: var(--{rel.color_token()})",
                        if dir == Direction::In { "← " }
                        "{rel.key()}"
                    }
                    for other in members {
                        button {
                            key: "{other}",
                            r#type: "button",
                            class: "obs-rel",
                            onclick: move |_| selected.set(Some(other)),
                            span {
                                class: "obs-reldot",
                                style: "background: var(--{scene.corpus().bodies()[other].kind.color_token()})",
                            }
                            "{scene.corpus().bodies()[other].id}"
                        }
                    }
                }
            }
        }
    }
}

/// A labelled bar. Two callers, structural load and altitude, which is
/// exactly the bar for extracting it.
#[component]
fn Gauge(label: String, reading: String, fraction: f32, token: String) -> Element {
    let width = (fraction.clamp(0.0, 1.0) * 100.0).max(4.0);
    rsx! {
        div { class: "obs-gauge",
            div { class: "obs-glabel",
                span { "{label}" }
                span { "{reading}" }
            }
            div { class: "obs-gbar",
                role: "meter",
                aria_valuenow: "{fraction:.2}",
                aria_valuemin: "0",
                aria_valuemax: "1",
                aria_label: "{label}",
                i { style: "width: {width:.1}%; background: var(--{token})" }
            }
        }
    }
}

/// Type-filter chips. Filtering dims; it never removes, so the plate keeps its
/// shape and a filter can never be mistaken for missing data.
#[component]
pub fn ObservatoryChips(relief: Signal<Relief>, filter: Signal<Option<BodyKind>>) -> Element {
    let scene = relief.read();
    let present: Vec<(BodyKind, usize)> = BodyKind::ALL
        .into_iter()
        .map(|k| {
            (
                k,
                scene
                    .corpus()
                    .bodies()
                    .iter()
                    .filter(|b| b.kind == k)
                    .count(),
            )
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    rsx! {
        div { class: "obs-chips", role: "group", aria_label: "Filter bodies by type",
            button {
                r#type: "button",
                class: "obs-chip",
                aria_pressed: "{filter().is_none()}",
                onclick: move |_| filter.set(None),
                "everything"
            }
            for (kind, count) in present {
                button {
                    key: "{kind.key()}",
                    r#type: "button",
                    class: "obs-chip",
                    style: "color: var(--{kind.color_token()})",
                    aria_pressed: "{filter() == Some(kind)}",
                    onclick: move |_| {
                        filter.set(if filter() == Some(kind) { None } else { Some(kind) });
                    },
                    "{kind.label().to_lowercase()} · {count}"
                }
            }
        }
    }
}

/// What each body means, with its population. The legend is the key to the
/// plate; without it the relief is a picture rather than a reading.
#[component]
pub fn ObservatoryLegend(relief: Signal<Relief>) -> Element {
    let scene = relief.read();
    let rows: Vec<(BodyKind, usize, String)> = BodyKind::ALL
        .into_iter()
        .map(|k| {
            (
                k,
                scene
                    .corpus()
                    .bodies()
                    .iter()
                    .filter(|b| b.kind == k)
                    .count(),
            )
        })
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| {
            let swatch = if k.is_ring() {
                format!("border: 2px solid var(--{})", k.color_token())
            } else {
                format!("background: var(--{})", k.color_token())
            };
            (k, n, swatch)
        })
        .collect();
    rsx! {
        div { class: "obs-legend",
            for (kind, count, swatch) in rows {
                div { key: "{kind.key()}", class: "obs-legend-row",
                    span { class: "obs-swatch", style: "{swatch}" }
                    "{kind.label()} · {count}"
                }
            }
        }
    }
}

/// The one-line reading of the whole plate: how much is documented, how much is
/// joined up, and how much is still in the fog.
#[component]
pub fn ObservatoryCounts(relief: Signal<Relief>) -> Element {
    let scene = relief.read();
    let ceiling = Altitude::hypothesis_line();
    rsx! {
        div { class: "obs-counts",
            span { b { "{scene.len()}" } " bodies" }
            span { b { "{scene.corpus().edges().len()}" } " relations" }
            span { b { "{scene.in_fog()}" } " in the fog" }
            span { class: "obs-sr", "hypothesis line at {ceiling:.0} units" }
        }
    }
}
