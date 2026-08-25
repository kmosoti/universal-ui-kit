//! The scene vocabulary, drawn by the real painter through the real ops.
//!
//! # The point of this module
//!
//! A library page that redraws the composites' marks in its own code is a
//! second implementation, and a second implementation drifts: the halo gets
//! rebuilt in the observatory and the library keeps showing last month's wash.
//! So nothing here draws. Each specimen builds a two-or-three-op
//! [`PaintList`], the same buffer type a frame is, and hands it to
//! [`crate::observatory::Painter`], the same painter the observatory mounts.
//! If an [`Op`] changes shape, this module changes with it, because there is
//! nothing here to change independently.
//!
//! [`CanvasPart::specimen_of`] closes the other half of that loop: it is an
//! exhaustive `match` over `Op`, so a paint op added without a specimen does
//! not compile. That is stronger than a runtime assertion and it is why the
//! test in this module is three lines long.
//!
//! # Cost
//!
//! These are static. There is no animation frame and no [`crate::iso::Dirty`]
//! gate, because nothing changes: a specimen is painted once when it first
//! becomes visible and again if the box it lives in is resized.
//! [`crate::surface::visibility`] gates both, so a specimen below the fold has
//! not resolved a token, rasterised a sprite or touched a context. The
//! [`Painter`](crate::observatory::Painter) is built lazily for the same
//! reason. Fifteen eager painters would rasterise a hundred and eighty halo
//! sprites for marks nobody has scrolled to.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;
use wasm_bindgen::JsCast as _;
use web_sys::{HtmlCanvasElement, HtmlElement};

use crate::iso::Visibility;
use crate::observatory::paint::{Ink, Label, Op, PaintList};
use crate::observatory::painter::{Painter, PainterError};
use crate::observatory::relief::Relief;
use crate::surface::{self, Listeners};

use super::parts::SpecLines;
use super::spec::Spec;

/// The height a host test builds a specimen at. The browser never uses this.
/// it measures the element, because the stylesheet sizes the canvas in `rem`
/// and a number written down twice is a number that disagrees with itself.
#[cfg(test)]
const TEST_H: f32 = 128.0;

/// One mark in the scene vocabulary.
///
/// The first ten are [`Op`] variants one for one. The last five are the
/// node-plane's compound marks: each is drawn from the same ops, which is the
/// claim the page is making. The plane and the observatory share a vocabulary
/// rather than each having their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasPart {
    Plate,
    Line,
    Curve,
    Ellipse,
    Disc,
    Glow,
    Diamond,
    Fogged,
    Band,
    Text,
    DeckPlate,
    Thread,
    StatusPill,
    PermissionRing,
    TrajectoryEdge,
}

/// Gauge-mark text for the specimens that carry a label. `'static`, like every
/// label the composites paint. No string is built to draw one.
const LABEL_TEXT: &str = "evidence";
const LABEL_PILL: &str = "running";

impl CanvasPart {
    /// The ten [`Op`] variants, in the order `Op` declares them.
    pub const OPS: [CanvasPart; 10] = [
        CanvasPart::Plate,
        CanvasPart::Line,
        CanvasPart::Curve,
        CanvasPart::Ellipse,
        CanvasPart::Disc,
        CanvasPart::Glow,
        CanvasPart::Diamond,
        CanvasPart::Fogged,
        CanvasPart::Band,
        CanvasPart::Text,
    ];

    /// The five compound marks the node-plane adds.
    pub const COMPOUND: [CanvasPart; 5] = [
        CanvasPart::DeckPlate,
        CanvasPart::Thread,
        CanvasPart::StatusPill,
        CanvasPart::PermissionRing,
        CanvasPart::TrajectoryEdge,
    ];

    /// Every specimen, ops first.
    #[must_use]
    pub fn all() -> [CanvasPart; 15] {
        let mut out = [CanvasPart::Plate; 15];
        out[..10].copy_from_slice(&Self::OPS);
        out[10..].copy_from_slice(&Self::COMPOUND);
        out
    }

    /// Which specimen draws `op`.
    ///
    /// **This match is the anti-drift gate.** It is exhaustive over [`Op`], so
    /// a paint op added to the observatory without a specimen here fails to
    /// compile. Nothing calls it in the browser; it exists so the compiler,
    /// not a reviewer, keeps the inventory complete.
    #[must_use]
    pub const fn specimen_of(op: &Op) -> CanvasPart {
        match op {
            Op::Plate { .. } => CanvasPart::Plate,
            Op::Line { .. } => CanvasPart::Line,
            Op::Curve { .. } => CanvasPart::Curve,
            Op::Ellipse { .. } => CanvasPart::Ellipse,
            Op::Disc { .. } => CanvasPart::Disc,
            Op::Glow { .. } => CanvasPart::Glow,
            Op::Diamond { .. } => CanvasPart::Diamond,
            Op::Fogged { .. } => CanvasPart::Fogged,
            Op::Band { .. } => CanvasPart::Band,
            Op::Text { .. } => CanvasPart::Text,
        }
    }

    /// The DOM id of this specimen's canvas.
    #[must_use]
    pub const fn canvas_id(self) -> &'static str {
        match self {
            CanvasPart::Plate => "libpart-plate",
            CanvasPart::Line => "libpart-line",
            CanvasPart::Curve => "libpart-curve",
            CanvasPart::Ellipse => "libpart-ellipse",
            CanvasPart::Disc => "libpart-disc",
            CanvasPart::Glow => "libpart-glow",
            CanvasPart::Diamond => "libpart-diamond",
            CanvasPart::Fogged => "libpart-fogged",
            CanvasPart::Band => "libpart-band",
            CanvasPart::Text => "libpart-text",
            CanvasPart::DeckPlate => "libpart-deck-plate",
            CanvasPart::Thread => "libpart-thread",
            CanvasPart::StatusPill => "libpart-status-pill",
            CanvasPart::PermissionRing => "libpart-permission-ring",
            CanvasPart::TrajectoryEdge => "libpart-trajectory-edge",
        }
    }

    /// The written record for this mark.
    #[must_use]
    pub const fn spec(self) -> Spec {
        match self {
            CanvasPart::Plate => Spec {
                name: "Plate",
                role: "The ground a scene stands on: four projected corners, filled and edged.",
                uses: &[
                    "the floor of any isometric scene. One per plane",
                    "a deck: a sub-plate that groups the bodies standing on it",
                ],
                avoid: &[
                    "stacking translucent plates. The fills compound and the floor goes milky",
                    "using it as a card; a plate is scene furniture, not a control",
                ],
                built_from: &["surface-2", "line"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Line => Spec {
                name: "Line",
                role: "A straight run: a grid line, a stem, a gauge axis, a tick.",
                uses: &[
                    "structure the eye should follow but not read. Grid, axis, tick",
                    "a stem, where the length is the quantity",
                ],
                avoid: &[
                    "relations between two bodies; a straight line between peers reads as structure",
                    "dashes below about two pixels of run. They turn into a grey wash",
                ],
                built_from: &["line", "muted", "accent"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Curve => Spec {
                name: "Curve",
                role: "A typed relation, bowed so two relations between the same pair stay apart.",
                uses: &[
                    "any edge between two bodies. The bow is what makes a multigraph readable",
                    "dashed for a relation that is asserted, solid for one that is demonstrated",
                ],
                avoid: &[
                    "a straight control point. A flat curve is a Line and reads as structure",
                    "more than two relations per pair; the third bow overlaps the first",
                ],
                built_from: &["accent-2", "muted", "invariant"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Ellipse => Spec {
                name: "Ellipse",
                role: "A stroked ring, or a filled contact shadow when the fill flag is set.",
                uses: &[
                    "an invariant ring, stacked down the stem it bounds",
                    "the contact shadow that plants a stem on the plate",
                ],
                avoid: &[
                    "a circle in screen space. The camera's foreshortening is what sells the plane",
                    "rings thick enough to read as a disc",
                ],
                built_from: &["invariant", "surface-0"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Disc => Spec {
                name: "Disc",
                role: "A body top: a hard-edged filled circle, the mark itself.",
                uses: &[
                    "the body at the head of a stem. The thing the reader is looking for",
                    "a packet travelling a thread",
                ],
                avoid: &[
                    "softening the edge to suggest depth. That is the Glow's job, and a soft disc reads as out of focus",
                    "encoding two dimensions in one disc; radius is already load",
                ],
                built_from: &["text", "accent", "positive"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Glow => Spec {
                name: "Glow",
                role: "The halo under a body, drawn from a cached sprite rather than a gradient.",
                uses: &[
                    "lifting a body off the plate without moving it",
                    "carrying status colour at a radius the disc cannot spare",
                ],
                avoid: &[
                    "building a gradient per frame. The sprite exists because that allocated",
                    "a halo brighter than its core; the mark stops having an edge",
                ],
                built_from: &["accent", "claim", "positive"],
                seen_in: &["/observatory", "/node-plane"],
            },
            CanvasPart::Diamond => Spec {
                name: "Diamond",
                role: "A survey marker: an experiment set beside the hypothesis it tests.",
                uses: &[
                    "anything that is a test rather than a claim. The silhouette is the type",
                    "marks that must stay distinguishable from bodies at small size",
                ],
                avoid: &[
                    "using it for a body; the shape is what carries the meaning",
                    "rotating it. An unrotated square is a different mark again",
                ],
                built_from: &["experiment"],
                seen_in: &["/observatory"],
            },
            CanvasPart::Fogged => Spec {
                name: "Fogged",
                role: "A body located and typed but not made out: unresolved, and honest about it.",
                uses: &[
                    "anything below the hypothesis line. The reader must see that it is there",
                    "keeping the count of what is unknown visible instead of dropping it",
                ],
                avoid: &[
                    "drawing an unresolved body as a Disc. That claims knowledge the corpus lacks",
                    "hiding it entirely; a dropped body is a corpus that looks more settled than it is",
                ],
                built_from: &["muted", "claim"],
                seen_in: &["/observatory"],
            },
            CanvasPart::Band => Spec {
                name: "Band",
                role: "The fog across the plate at the hypothesis line, drawn as stacked slabs.",
                uses: &[
                    "marking the altitude below which nothing is settled",
                    "any horizontal threshold the whole scene is read against",
                ],
                avoid: &[
                    "a linear gradient. The slabs exist because a gradient is a per-frame allocation",
                    "more than one band; a second threshold has no vocabulary here",
                ],
                built_from: &["surface-0", "muted"],
                seen_in: &["/observatory"],
            },
            CanvasPart::Text => Spec {
                name: "Text",
                role: "A label, named against the corpus rather than owned, so no string is built per frame.",
                uses: &[
                    "gauge marks and body names. The only text the canvas carries",
                    "emphatic weight for the one label the reader is being pointed at",
                ],
                avoid: &[
                    "prose on the canvas. The DOM is the renderer for anything read in sentences",
                    "labelling every body at once; the plate becomes a word cloud",
                ],
                built_from: &["text", "muted"],
                seen_in: &["/observatory"],
            },
            CanvasPart::DeckPlate => Spec {
                name: "deck plate",
                role: "One deck of the node-plane: a plate with a contact shadow and a rim light.",
                uses: &[
                    "grouping the nodes of one orchestration stage onto their own floor",
                    "the click target that focuses a deck",
                ],
                avoid: &[
                    "a deck with one node. The plate then costs more than it groups",
                    "lifting a deck without dimming its peers; the focus stops reading",
                ],
                built_from: &["surface-2", "line", "surface-0"],
                seen_in: &["/node-plane"],
            },
            CanvasPart::Thread => Spec {
                name: "thread",
                role: "A bowed run between decks with a packet on it: work moving between stages.",
                uses: &[
                    "showing that one deck feeds another, and in which direction",
                    "carrying a travelling disc when the thread is live",
                ],
                avoid: &[
                    "a thread with no packet used to mean “idle”. An idle thread should be dimmed rather than empty",
                    "crossing threads without bowing them apart",
                ],
                built_from: &["accent-2", "accent"],
                seen_in: &["/node-plane"],
            },
            CanvasPart::StatusPill => Spec {
                name: "status pill",
                role: "A node's state as a filled ellipse with its word beside it.",
                uses: &[
                    "running, done, queued, blocked. The four states, each with its own token",
                    "a state that must be legible without the legend",
                ],
                avoid: &[
                    "colour alone; the word is what survives a colour-blind reader",
                    "inventing a fifth state without a token for it",
                ],
                built_from: &["accent", "positive", "muted", "claim", "text"],
                seen_in: &["/node-plane"],
            },
            CanvasPart::PermissionRing => Spec {
                name: "permission ring",
                role: "The boundary a node may not act outside of, drawn around the node it bounds.",
                uses: &[
                    "any capability limit the reader must see before the node acts",
                    "the invariant colour, always. A boundary is not a status",
                ],
                avoid: &[
                    "a ring that overlaps its neighbour's; two boundaries must not look like one",
                    "using the invariant token for anything that is merely important",
                ],
                built_from: &["invariant", "surface-0"],
                seen_in: &["/node-plane"],
            },
            CanvasPart::TrajectoryEdge => Spec {
                name: "trajectory edge",
                role: "One legal transition in an agent's walk through the state machine.",
                uses: &[
                    "a step the trajectory loader has already validated as legal",
                    "dashed while pending, solid once taken",
                ],
                avoid: &[
                    "drawing an unvalidated walk. The loader rejects illegal paths so this never has to",
                    "an edge without its endpoints drawn; a floating transition means nothing",
                ],
                built_from: &["experiment", "muted"],
                seen_in: &["/node-plane"],
            },
        }
    }

    /// Build this specimen's paint list into `out`, sized to a `w` × `h` box.
    ///
    /// Pure: no canvas, no context, no DOM. That is what makes the specimens
    /// assertable on the host. The test below checks every one produces ops
    /// without a browser anywhere near it.
    pub fn build(self, w: f32, h: f32, out: &mut PaintList) {
        out.begin();
        let cx = w * 0.5;
        let cy = h * 0.5;
        let ux = w * 0.28;
        let uy = h * 0.20;
        match self {
            CanvasPart::Plate => out.push(Op::Plate {
                corners: [(cx, cy - uy), (cx + ux, cy), (cx, cy + uy), (cx - ux, cy)],
                fill: Ink::new("surface-2", 0.85),
                edge: Ink::new("line", 1.0),
            }),
            CanvasPart::Line => {
                out.push(Op::Line {
                    a: (cx - ux, cy + uy),
                    b: (cx + ux, cy + uy),
                    ink: Ink::new("line", 0.9),
                    width: 1.0,
                    dashed: true,
                });
                out.push(Op::Line {
                    a: (cx, cy + uy),
                    b: (cx, cy - uy * 1.6),
                    ink: Ink::new("accent", 0.95),
                    width: 2.0,
                    dashed: false,
                });
                out.push(Op::Line {
                    a: (cx - 6.0, cy - uy * 1.6),
                    b: (cx + 6.0, cy - uy * 1.6),
                    ink: Ink::new("muted", 0.9),
                    width: 1.0,
                    dashed: false,
                });
            }
            CanvasPart::Curve => {
                out.push(Op::Curve {
                    a: (cx - ux, cy - uy * 0.4),
                    ctrl: (cx, cy + uy * 1.1),
                    b: (cx + ux, cy - uy * 0.4),
                    ink: Ink::new("accent-2", 0.95),
                    width: 2.0,
                    dashed: false,
                });
                out.push(Op::Curve {
                    a: (cx - ux, cy - uy * 0.4),
                    ctrl: (cx, cy + uy * 2.0),
                    b: (cx + ux, cy - uy * 0.4),
                    ink: Ink::new("invariant", 0.9),
                    width: 2.0,
                    dashed: true,
                });
            }
            CanvasPart::Ellipse => {
                out.push(Op::Ellipse {
                    c: (cx, cy + uy * 1.1),
                    rx: ux * 0.5,
                    ry: uy * 0.28,
                    ink: Ink::new("surface-0", 0.85),
                    width: 1.0,
                    filled: true,
                });
                out.push(Op::Ellipse {
                    c: (cx, cy - uy * 0.2),
                    rx: ux * 0.7,
                    ry: uy * 0.38,
                    ink: Ink::new("invariant", 0.95),
                    width: 1.5,
                    filled: false,
                });
            }
            CanvasPart::Disc => {
                out.push(Op::Disc {
                    c: (cx - ux * 0.6, cy),
                    r: uy * 0.34,
                    ink: Ink::new("muted", 0.9),
                });
                out.push(Op::Disc {
                    c: (cx, cy),
                    r: uy * 0.5,
                    ink: Ink::new("text", 1.0),
                });
                out.push(Op::Disc {
                    c: (cx + ux * 0.6, cy),
                    r: uy * 0.34,
                    ink: Ink::new("positive", 0.95),
                });
            }
            CanvasPart::Glow => {
                out.push(Op::Glow {
                    c: (cx, cy),
                    r: uy * 1.6,
                    ink: Ink::new("accent", 0.85),
                });
                out.push(Op::Disc {
                    c: (cx, cy),
                    r: uy * 0.42,
                    ink: Ink::new("text", 1.0),
                });
            }
            CanvasPart::Diamond => {
                out.push(Op::Diamond {
                    c: (cx - ux * 0.45, cy),
                    half: uy * 0.34,
                    ink: Ink::new("experiment", 0.75),
                });
                out.push(Op::Diamond {
                    c: (cx + ux * 0.45, cy),
                    half: uy * 0.5,
                    ink: Ink::new("experiment", 1.0),
                });
            }
            CanvasPart::Fogged => {
                out.push(Op::Band {
                    y: cy,
                    height: uy * 1.5,
                    ink: Ink::new("surface-0", 0.7),
                });
                out.push(Op::Fogged {
                    c: (cx - ux * 0.4, cy),
                    half: uy * 0.4,
                    ink: Ink::new("muted", 0.9),
                });
                out.push(Op::Fogged {
                    c: (cx + ux * 0.4, cy),
                    half: uy * 0.4,
                    ink: Ink::new("claim", 0.9),
                });
            }
            CanvasPart::Band => {
                out.push(Op::Line {
                    a: (0.0, cy - uy * 0.75),
                    b: (w, cy - uy * 0.75),
                    ink: Ink::new("muted", 0.7),
                    width: 1.0,
                    dashed: true,
                });
                out.push(Op::Band {
                    y: cy,
                    height: uy * 1.5,
                    ink: Ink::new("surface-0", 0.9),
                });
            }
            CanvasPart::Text => {
                out.push(Op::Line {
                    a: (cx - ux, cy + uy * 0.4),
                    b: (cx + ux, cy + uy * 0.4),
                    ink: Ink::new("line", 0.8),
                    width: 1.0,
                    dashed: false,
                });
                out.push(Op::Text {
                    at: (cx - ux, cy - uy * 0.2),
                    text: Label::Mark(LABEL_TEXT),
                    ink: Ink::new("text", 1.0),
                    size: 13.0,
                    emphatic: true,
                });
                out.push(Op::Text {
                    at: (cx - ux, cy + uy * 1.2),
                    text: Label::Mark(LABEL_PILL),
                    ink: Ink::new("muted", 0.9),
                    size: 11.0,
                    emphatic: false,
                });
            }
            CanvasPart::DeckPlate => {
                out.push(Op::Ellipse {
                    c: (cx, cy + uy * 1.2),
                    rx: ux * 0.9,
                    ry: uy * 0.3,
                    ink: Ink::new("surface-0", 0.8),
                    width: 1.0,
                    filled: true,
                });
                out.push(Op::Plate {
                    corners: [
                        (cx, cy - uy * 0.8),
                        (cx + ux, cy),
                        (cx, cy + uy * 0.8),
                        (cx - ux, cy),
                    ],
                    fill: Ink::new("surface-2", 0.95),
                    edge: Ink::new("line", 1.0),
                });
            }
            CanvasPart::Thread => {
                out.push(Op::Curve {
                    a: (cx - ux, cy + uy * 0.6),
                    ctrl: (cx, cy - uy * 1.4),
                    b: (cx + ux, cy + uy * 0.6),
                    ink: Ink::new("accent-2", 0.9),
                    width: 2.0,
                    dashed: false,
                });
                out.push(Op::Disc {
                    c: (cx, cy - uy * 0.4),
                    r: uy * 0.22,
                    ink: Ink::new("accent", 1.0),
                });
            }
            CanvasPart::StatusPill => {
                out.push(Op::Ellipse {
                    c: (cx - ux * 0.5, cy),
                    rx: uy * 0.3,
                    ry: uy * 0.3,
                    ink: Ink::new("accent", 1.0),
                    width: 1.0,
                    filled: true,
                });
                out.push(Op::Text {
                    at: (cx - ux * 0.1, cy + uy * 0.2),
                    text: Label::Mark(LABEL_PILL),
                    ink: Ink::new("text", 1.0),
                    size: 12.0,
                    emphatic: false,
                });
            }
            CanvasPart::PermissionRing => {
                out.push(Op::Ellipse {
                    c: (cx, cy),
                    rx: ux * 0.6,
                    ry: uy * 0.34,
                    ink: Ink::new("invariant", 1.0),
                    width: 1.5,
                    filled: false,
                });
                out.push(Op::Disc {
                    c: (cx, cy),
                    r: uy * 0.28,
                    ink: Ink::new("surface-0", 1.0),
                });
            }
            CanvasPart::TrajectoryEdge => {
                out.push(Op::Curve {
                    a: (cx - ux, cy + uy * 0.3),
                    ctrl: (cx, cy + uy * 1.5),
                    b: (cx + ux, cy + uy * 0.3),
                    ink: Ink::new("muted", 0.9),
                    width: 1.5,
                    dashed: true,
                });
                out.push(Op::Diamond {
                    c: (cx - ux, cy + uy * 0.3),
                    half: uy * 0.26,
                    ink: Ink::new("experiment", 1.0),
                });
                out.push(Op::Diamond {
                    c: (cx + ux, cy + uy * 0.3),
                    half: uy * 0.26,
                    ink: Ink::new("experiment", 0.6),
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The browser end
// ---------------------------------------------------------------------------

/// Why the canvas inventory could not attach.
///
/// A mount that cannot happen says so; it never leaves fifteen black boxes on
/// the page with nothing logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MountError {
    NoWindow,
    /// The id, when a specimen's canvas is not in the document.
    NoCanvas(&'static str),
    NoContext(&'static str),
    /// The painter refused to build.
    ///
    /// Carried as the painter's own error. It used to be a `String`, on the
    /// reasoning that the observatory's error type "belongs to the observatory
    /// and is free to change shape". This module already calls
    /// `observatory::Painter::new` directly, so the coupling the `String` was
    /// avoiding was there the whole time; all the `String` bought was a
    /// `to_string()` on the failure path.
    Painter(PainterError),
}

impl core::fmt::Display for MountError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            MountError::NoWindow => write!(f, "no window to mount in"),
            MountError::NoCanvas(id) => write!(f, "specimen canvas `{id}` is not in the document"),
            MountError::NoContext(id) => write!(f, "specimen canvas `{id}` has no 2d context"),
            MountError::Painter(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for MountError {}

/// One canvas that draws one mark from the scene vocabulary.
///
/// Two callers: the fifteen cards on `/assets`, and the one specimen panel on
/// `/portfolio`. Both had the whole of this written out for themselves: the
/// visibility gate, the backing-store sizing, the painted guard, the lazily
/// built painter. The copies had already diverged on the failure path, which
/// is how a second implementation announces itself. The painter stays `None`
/// until the canvas has been on screen once; see the module header for why
/// that matters.
pub struct PartCanvas {
    canvas: HtmlCanvasElement,
    painter: Option<Painter>,
    /// The backing size and mark this canvas currently holds, set only after a
    /// completed paint. Scroll fires at event rate, and without this guard
    /// every event reallocated the backing store and repainted. Invariant 3
    /// says scrolling past a painted, unchanged canvas costs a rect read and
    /// nothing else.
    painted: Option<(u32, u32, CanvasPart)>,
    /// `Painter::new` failed here. Construction is deterministic (a token or
    /// sprite failure does not heal on the next scroll event), so a dead
    /// canvas logs its error once and is skipped thereafter rather than
    /// re-sizing, re-constructing and re-allocating per event.
    dead: bool,
}

impl PartCanvas {
    /// Bind to a canvas element. Nothing is drawn and no painter is built
    /// until [`PartCanvas::draw`] finds the element on screen.
    #[must_use]
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        Self {
            canvas,
            painter: None,
            painted: None,
            dead: false,
        }
    }

    /// The element this canvas is bound to. The portfolio's one specimen
    /// re-renders its panel, so it checks that the element it holds is still
    /// the element in the document.
    #[must_use]
    pub fn element(&self) -> &HtmlCanvasElement {
        &self.canvas
    }

    /// Size and paint `part`, if the canvas is on screen and anything changed.
    ///
    /// Off screen, unchanged, or dead costs one rect read and no canvas call.
    /// `list` is cleared and refilled by [`CanvasPart::build`], so one buffer
    /// serves any number of canvases.
    pub fn draw(&mut self, part: CanvasPart, list: &mut PaintList, relief: &Relief) {
        if self.dead || surface::visibility(self.canvas.as_ref()) == Visibility::Dormant {
            return;
        }
        let rect = self.canvas.get_bounding_client_rect();
        let (css_w, css_h) = (rect.width(), rect.height());
        if css_w <= 0.0 || css_h <= 0.0 {
            return;
        }
        // `surface::backing_for` with no floor: the scene stages pass
        // `MIN_SIDE` so they never draw into a sliver, and a specimen is
        // deliberately below that. The DPR cap and the rounding are the same
        // policy the stages get, from the same place.
        let backing = surface::backing_for(css_w, css_h, 0.0);
        // Already painted at exactly this size with exactly this mark: do
        // nothing. The guard is checked *before* the backing store is touched,
        // because applying one reallocates the store and blanks the canvas.
        if self.painted == Some((backing.px_w, backing.px_h, part)) {
            return;
        }
        surface::apply_backing(&self.canvas, backing);

        if self.painter.is_none() {
            let Some(ctx) = surface::context_2d(&self.canvas) else {
                return;
            };
            let Ok(styled): Result<HtmlElement, _> = self.canvas.clone().dyn_into() else {
                return;
            };
            match Painter::new(ctx, &styled) {
                Ok(painter) => self.painter = Some(painter),
                Err(why) => {
                    self.dead = true;
                    web_sys::console::error_1(&format!("{}", MountError::Painter(why)).into());
                    return;
                }
            }
        }
        let Some(painter) = self.painter.as_mut() else {
            return;
        };
        painter.set_scale(backing.dpr, backing.w, backing.h);
        #[allow(clippy::cast_possible_truncation)]
        part.build(css_w as f32, css_h as f32, list);
        painter.paint(relief, list);
        // Only a completed paint records the guard; every early return above
        // leaves it unset so the next event tries again. The failure mode to
        // avoid is a guard recorded before pixels exist, which would leave a
        // canvas permanently blank.
        self.painted = Some((backing.px_w, backing.px_h, part));
    }
}

/// One specimen's browser state.
struct Cell {
    part: CanvasPart,
    canvas: PartCanvas,
}

struct State {
    cells: Vec<Cell>,
    /// One buffer, reused by all fifteen. A specimen's list is built into it,
    /// painted, and the next specimen clears it, so the whole inventory costs
    /// one allocation, once.
    list: PaintList,
    /// Labels are named, not owned, and a `Label::Mark` needs no corpus to
    /// resolve. An empty relief satisfies the painter's signature and resolves
    /// nothing, which is exactly right: no specimen names a body.
    relief: Relief,
}

/// A mounted canvas inventory. Dropping it removes the listeners it installed.
pub struct CanvasParts {
    _listeners: Listeners,
}

impl CanvasParts {
    /// Attach to every specimen canvas and paint the visible ones.
    ///
    /// # Errors
    /// [`MountError`] if there is no window, if a specimen's canvas is missing
    /// from the document, or if it has no 2d context.
    pub fn mount() -> Result<Self, MountError> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or(MountError::NoWindow)?;
        let mut cells = Vec::with_capacity(15);
        for part in CanvasPart::all() {
            let id = part.canvas_id();
            let canvas: HtmlCanvasElement = document
                .get_element_by_id(id)
                .and_then(|e| e.dyn_into().ok())
                .ok_or(MountError::NoCanvas(id))?;
            cells.push(Cell {
                part,
                canvas: PartCanvas::new(canvas),
            });
        }

        let state = Rc::new(RefCell::new(State {
            cells,
            list: PaintList::new(),
            relief: Relief::resolve(ui_protocol::corpus::KnowledgeCorpus::default()),
        }));
        repaint(&state);

        let mut listeners = Listeners::new();
        if let Some(window) = web_sys::window() {
            let target: web_sys::EventTarget = window.clone().into();
            let on_resize = state.clone();
            listeners.on(&target, "resize", move |_| repaint(&on_resize));
            // A specimen that was below the fold at mount has no painter yet.
            // Scroll is the only thing that changes that, and the probe it
            // triggers is one rect read per unpainted specimen.
            let on_scroll = state.clone();
            listeners.on(&target, "scroll", move |_| repaint(&on_scroll));
        }
        Ok(Self {
            _listeners: listeners,
        })
    }
}

/// Size and paint every specimen that is on screen. Off-screen specimens are
/// skipped before their painter is built, so they cost one rect read.
fn repaint(state: &Rc<RefCell<State>>) {
    let Ok(mut state) = state.try_borrow_mut() else {
        return;
    };
    let State {
        cells,
        list,
        relief,
    } = &mut *state;
    for cell in cells.iter_mut() {
        cell.canvas.draw(cell.part, list, relief);
    }
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

/// The canvas half of the parts inventory.
#[component]
pub fn SceneParts() -> Element {
    // Owned by *this* scope, exactly as the observatory owns its driver: a
    // route change drops the signal, which drops `CanvasParts`, which removes
    // both listeners. v0.2.0 shipped seven leaked closures by not doing this.
    let mounted = use_signal(|| None::<Rc<CanvasParts>>);
    use_effect(move || {
        // `onmounted` does not fire in the browser build (see AGENTS.md), so
        // the mount is an effect, which runs after the DOM is written. This
        // effect reads no signal, so it runs once per mount.
        match CanvasParts::mount() {
            Ok(parts) => {
                let mut mounted = mounted;
                mounted.set(Some(Rc::new(parts)));
            }
            Err(why) => {
                web_sys::console::error_1(&format!("library: scene parts: {why}").into());
            }
        }
    });

    rsx! {
        section { class: "lib-head", id: "canvas-parts",
            p { class: "eyebrow", "Asset library · scene parts" }
            h2 { style: "font-size: clamp(1.3rem, 3vw, 1.9rem); margin: 0;",
                "15 marks, drawn by the composites' own painter."
            }
            p { class: "lede",
                "Nothing on this page draws. Each specimen builds a short "
                code { style: "font-family: var(--mono); font-size: 0.85em;", "PaintList" }
                " (the same buffer a frame is) and hands it to the observatory's "
                code { style: "font-family: var(--mono); font-size: 0.85em;", "Painter" }
                ". There is no second implementation to drift, and a paint op added without a specimen here does not compile."
            }
        }
        div { class: "parts",
            for part in CanvasPart::all() {
                CanvasPartCard { key: "{part.canvas_id()}", part }
            }
        }
    }
}

#[component]
fn CanvasPartCard(part: CanvasPart) -> Element {
    let spec = part.spec();
    rsx! {
        article { class: "part",
            canvas {
                class: "pcanvas",
                id: "{part.canvas_id()}",
                role: "img",
                aria_label: "{spec.name}: {spec.role}",
            }
            div { class: "phead",
                span { class: "pname", "{spec.name}" }
            }
            p { class: "prole", "{spec.role}" }
            SpecLines { spec }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_fifteen_scene_parts() {
        assert_eq!(CanvasPart::all().len(), 15);
        assert_eq!(CanvasPart::OPS.len(), 10);
        assert_eq!(CanvasPart::COMPOUND.len(), 5);
    }

    /// The specimen a list's ops map to is the specimen that built it.
    ///
    /// The exhaustiveness half of this is enforced by the compiler in
    /// [`CanvasPart::specimen_of`]; what a test can add is that the ten
    /// op specimens actually lead with the op they are named for.
    #[test]
    fn every_paint_op_has_a_specimen() {
        let mut list = PaintList::new();
        for part in CanvasPart::OPS {
            part.build(240.0, TEST_H, &mut list);
            let leads = list
                .ops()
                .iter()
                .any(|op| CanvasPart::specimen_of(op) == part);
            assert!(leads, "{part:?} draws no op of its own kind");
        }
    }

    #[test]
    fn every_specimen_draws_something_and_ids_are_unique() {
        let mut list = PaintList::new();
        let mut ids: Vec<&str> = Vec::new();
        for part in CanvasPart::all() {
            part.build(240.0, TEST_H, &mut list);
            assert!(!list.is_empty(), "{part:?} draws nothing");
            assert!(list.len() <= 3, "{part:?} is a scene, not a specimen");
            let id = part.canvas_id();
            assert!(!ids.contains(&id), "two specimens claim {id}");
            ids.push(id);
        }
    }

    /// Building every specimen twice into one buffer allocates only once:
    /// `PaintList::begin` clears without releasing, exactly as a frame does.
    /// The inventory hands the painter an empty relief, because no specimen
    /// names a body. Every label is a `Label::Mark`, which resolves without a
    /// corpus. This proves the empty relief is a legal value rather than a
    /// thing that happens to work.
    #[test]
    fn an_empty_relief_resolves_and_no_specimen_names_a_body() {
        let relief = Relief::resolve(ui_protocol::corpus::KnowledgeCorpus::default());
        assert!(relief.is_empty());
        let mut list = PaintList::new();
        for part in CanvasPart::all() {
            part.build(240.0, TEST_H, &mut list);
            for op in list.ops() {
                if let Op::Text { text, .. } = op {
                    assert!(
                        matches!(text, Label::Mark(_)),
                        "{part:?} names a body the library has no corpus for"
                    );
                }
            }
        }
    }

    #[test]
    fn the_shared_buffer_stops_growing() {
        let mut list = PaintList::new();
        for part in CanvasPart::all() {
            part.build(240.0, TEST_H, &mut list);
        }
        let settled = list.capacity();
        for part in CanvasPart::all() {
            part.build(240.0, TEST_H, &mut list);
        }
        assert_eq!(list.capacity(), settled);
    }

    /// Every ink a specimen names is an ink the painter can resolve.
    ///
    /// [`Painter::color`](crate::observatory::painter::Painter) returns `None`
    /// for a token outside `TOKEN_NAMES` and the op then draws nothing.
    /// silently, with no error and no fallback. That is the correct rule for
    /// the composites, whose inks come from one palette module, but it means a
    /// specimen here can name `surface-42`, pass every other test in this
    /// module, and ship a blank canvas to the page whose whole job is to prove
    /// the marks still render. `Spec::built_from` does not close this: it is
    /// the written record, checked against `tokens.json`, and the ops are free
    /// to disagree with it. This checks the ops themselves, against the table
    /// the painter actually resolves.
    #[test]
    fn every_specimen_ink_is_a_token_the_painter_resolves() {
        use crate::observatory::painter::TOKEN_NAMES;

        let mut list = PaintList::new();
        for part in CanvasPart::all() {
            part.build(240.0, TEST_H, &mut list);
            for op in list.ops() {
                for ink in inks_of(op) {
                    assert!(
                        TOKEN_NAMES.contains(&ink.token),
                        "{part:?} names ink --{}, which the painter cannot resolve: \
                         the op would draw nothing and the specimen would be blank",
                        ink.token
                    );
                }
            }
        }
    }

    /// Every `Ink` one op carries. Exhaustive over [`Op`] for the same reason
    /// [`CanvasPart::specimen_of`] is: an op that gains an ink field and is not
    /// added here would go unchecked.
    fn inks_of(op: &Op) -> Vec<Ink> {
        match op {
            Op::Plate { fill, edge, .. } => vec![*fill, *edge],
            Op::Line { ink, .. }
            | Op::Curve { ink, .. }
            | Op::Ellipse { ink, .. }
            | Op::Disc { ink, .. }
            | Op::Glow { ink, .. }
            | Op::Diamond { ink, .. }
            | Op::Fogged { ink, .. }
            | Op::Band { ink, .. }
            | Op::Text { ink, .. } => vec![*ink],
        }
    }
}
