//! The knowledge observatory — a documented corpus rendered as relief.
//!
//! # The invariant this composite exists to protect
//!
//! > **Structure sets position. Confidence sets altitude. The two never mix.**
//!
//! Evidence arriving re-renders a body — it grows brighter, it rises, it leaves
//! the fog. It must never move where the stem is planted, because a stem that
//! moves when evidence lands makes the plate unreadable: you could no longer
//! tell a change in what we know from a change in where a thing sits.
//!
//! The invariant is enforced by the type system rather than by discipline:
//!
//! * [`structure::Plot`] has private fields and exactly one constructor,
//!   [`structure::Plot::table`], whose only argument is a
//!   [`structure::Structure`] — a view over the corpus with **no** accessor for
//!   status or confidence. A layout routine cannot read evidence, because there
//!   is nothing to read it from.
//! * [`altitude::Altitude`] likewise has one constructor, [`altitude::Altitude::of`],
//!   whose only argument is a [`ui_protocol::corpus::Confidence`] — a value that
//!   carries no coordinates.
//! * The two meet in exactly one place, `Relief::top`, which does nothing but
//!   hand both to the frozen [`crate::iso::Camera`].
//!
//! Breaking the invariant is therefore not a slip; it requires widening a public
//! API, which is visible in review.
//!
//! # What is drawn
//!
//! Light-stems whose height is confidence; invariant rings stacked down the stem
//! they bound; survey markers set beside the hypothesis they test; the fog band
//! at the hypothesis line; and a calibrated altitude gauge whose ticks are the
//! four epistemic statuses at the exact heights the bodies use.
//!
//! # How it is driven
//!
//! The renderer produces a frame as data — a [`paint::PaintList`] — and
//! [`painter`] walks that list onto a canvas. The split is not about web
//! bindings (the crate has them, and [`driver`] uses them); it is what makes a
//! frame a value a host test can assert about instead of a sequence of side
//! effects on a context. The renderer runs only when [`crate::iso::Dirty`] says
//! a redraw is owed and [`crate::iso::Visibility`] says the surface is on
//! screen, and after the first frame it allocates nothing.
//!
//! [`driver`] owns the browser end: it is the composite's, not the route's, and
//! the scene-agnostic half of it is [`crate::surface`], shared with the plane.

pub mod altitude;
pub mod driver;
pub mod field;
pub mod paint;
pub mod painter;
pub mod reader;
pub mod relief;
pub mod structure;

pub use altitude::{Altitude, CEILING, GAUGE_MARKS};
pub use driver::{Driver, MountError};
pub use field::Field;
pub use paint::{Ink, Label, Op, PaintList};
pub use painter::Painter;
pub use reader::{ObservatoryChips, ObservatoryCounts, ObservatoryLegend, ObservatoryReader};
pub use relief::{Hit, Relief, Scratch, Shot, View};
pub use structure::{PLATE, Plot, Structure};

use std::rc::Rc;

use dioxus::prelude::*;
use ui_protocol::corpus::BodyKind;

/// Layout and panel styling for the composite. Colour and duration values are
/// `var(--token)` references only; the values live in `tokens.json`.
pub const OBSERVATORY_CSS: &str = include_str!("observatory.css");

/// The canvas element the driver attaches its painter to.
pub const CANVAS_ID: &str = "observatory-relief";
/// The stage the canvas fills. Pointer handlers are installed on it rather than
/// on the canvas, so the chips sitting over the plate still take their clicks.
pub const STAGE_ID: &str = "observatory-stage";

/// The stage: the canvas, the filter chips, and the camera hint.
#[component]
pub fn ObservatoryStage(relief: Signal<Relief>, filter: Signal<Option<BodyKind>>) -> Element {
    rsx! {
        div { class: "obs-stage", id: STAGE_ID,
            canvas { id: CANVAS_ID, aria_label: "Documented corpus, drawn in relief" }
            ObservatoryChips { relief, filter }
            span { class: "obs-camhint", "drag rotate · wheel or pinch zoom · double-click reset" }
            span { class: "obs-tag", "documented corpus · relief" }
        }
    }
}

/// The side column: what the plate is, what is selected, and the key.
#[component]
pub fn ObservatorySide(relief: Signal<Relief>, selected: Signal<Option<usize>>) -> Element {
    rsx! {
        div { class: "obs-side",
            div { class: "obs-panel",
                p { class: "obs-eyebrow", "Knowledge observatory · relief" }
                h1 { "Confidence has altitude." }
                p { class: "obs-defn",
                    "Every body stands on a light-stem whose height is its confidence. "
                    "Structure sets where a stem is planted; evidence sets how far it "
                    "rises. The fog holds what is located but not yet made out."
                }
                ObservatoryCounts { relief }
            }
            div { class: "obs-panel obs-reader-panel",
                ObservatoryReader { relief, selected }
            }
            div { class: "obs-panel",
                p { class: "obs-eyebrow", "Bodies" }
                ObservatoryLegend { relief }
            }
        }
    }
}

/// Does the viewer ask for less motion? Read once, at mount.
fn prefers_reduced_motion() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok())
        .flatten()
        .is_some_and(|m| m.matches())
}

/// The whole composite, canvas driver included.
#[component]
pub fn Observatory(
    relief: Signal<Relief>,
    selected: Signal<Option<usize>>,
    filter: Signal<Option<BodyKind>>,
) -> Element {
    let driver = use_signal(|| None::<Rc<Driver>>);

    // Mount the canvas driver once the stage is in the document. An effect runs
    // after the DOM is written, which `use_effect` guarantees and an `onmounted`
    // handler on the element does not. This one reads no signals, so it runs
    // exactly once per mount — and the driver it stores is owned by *this*
    // scope, so a route change drops it and its teardown runs.
    use_effect(move || {
        let scene = Rc::new(Relief::clone(&relief.peek()));
        // A canvas pick reaches the rest of the composite the same way the
        // reader's own links do. `Signal` is `Copy`, so the handler takes its
        // own copy rather than needing a mutable capture.
        let sink: Rc<dyn Fn(Option<usize>)> = Rc::new(move |hit| {
            let mut selected = selected;
            selected.set(hit);
        });
        match Driver::mount(scene, !prefers_reduced_motion(), sink) {
            Ok(mounted) => {
                let mut driver = driver;
                driver.set(Some(Rc::new(mounted)));
            }
            // A relief that cannot mount must say so, not render a black stage.
            Err(error) => {
                web_sys::console::error_1(&format!("observatory: mount failed: {error}").into());
            }
        }
    });

    // The chips and the reader steer the plate through the route's signals.
    // Mirroring them into the driver here — rather than having the frame loop
    // peek them — is what makes the driver safe to drop: a queued frame can no
    // longer read a signal whose scope has gone. Both signals are read before
    // the driver is consulted, so the effect stays subscribed to them even on
    // the first pass, when nothing is mounted yet.
    use_effect(move || {
        let (anchor, kind) = (*selected.read(), *filter.read());
        if let Some(mounted) = driver.read().as_ref() {
            mounted.select(anchor);
            mounted.filter(kind);
        }
    });

    rsx! {
        style { {OBSERVATORY_CSS} }
        div { class: "obs-wrap",
            ObservatoryStage { relief, filter }
            ObservatorySide { relief, selected }
        }
    }
}

#[cfg(test)]
mod adversary;
#[cfg(test)]
mod tests;
