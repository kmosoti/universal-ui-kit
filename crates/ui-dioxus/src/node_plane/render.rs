//! Canvas renderer for the node plane.
//!
//! Four rules, carried over from the design prototype and kept literally:
//!
//! 1. **Sprite-cached halos.** One offscreen radial gradient per status colour,
//!    rasterised at construction by [`crate::surface::halo_sprite`] — the one
//!    rasteriser both composites share — and blitted with `drawImage`. The
//!    frame loop calls `createRadialGradient` zero times.
//! 2. **Dirty-flag redraw.** [`iso::Dirty`] gates the frame; a still scene with
//!    animation off issues no draw calls at all.
//! 3. **Precomputed deck buckets.** Membership is computed at load
//!    ([`Scene::deck_nodes`]); depth order is re-sorted in place only when the
//!    azimuth actually moved.
//! 4. **Batched label passes.** One font switch per weight class per frame
//!    instead of one per node.
//! 5. **Pick what is drawn.** Each deck plate's four projected corners are
//!    written into a fixed `plates` vec as the plate is drawn, and
//!    [`NodePlane::pick_deck`] tests the pointer against those same corners.
//!
//! Nothing in [`NodePlane::draw`] allocates: colour strings are rewritten into
//! a reusable [`ColorBuf`], the label list is cleared and refilled, and dash
//! patterns are stepped by hand rather than through a JS array.

use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::iso::{Camera, Dirty, Visibility};

use crate::surface;

use super::Focus;
use super::palette::{ColorBuf, Palette, Rates, Rgb};
use super::scene::{RunStatus, Scene};

/// Scene geometry. Shape constants, not colours and not durations — the two
/// things the contract keeps in tokens.
mod geom {
    /// Half-width of a deck plate in world units.
    pub const DECK_EXTENT: f32 = 300.0;
    /// How far a node floats above its plate.
    pub const NODE_LIFT: f32 = 4.0;
    /// How far a focused deck's plate rises out of the stack. Small enough
    /// that the plate stays under the nodes standing on it (`NODE_LIFT`
    /// plus the bob), large enough to read as lifted.
    pub const DECK_FOCUS_LIFT: f32 = 3.0;
    pub const BOB_AMPLITUDE: f32 = 1.6;
    pub const HALO_SCALE: f32 = 4.2;
    pub const SHADOW_WIDE: f32 = 1.7;
    pub const SHADOW_FLAT: f32 = 0.75;
    pub const RING_WIDE: f32 = 2.2;
    pub const RING_FLAT: f32 = 0.95;
    pub const SELECT_SCALE: f32 = 2.7;
    pub const PULSE_SCALE: f32 = 1.9;
    pub const PULSE_SWING: f32 = 0.4;
    pub const BLOCK_CROSS: f32 = 1.5;
    /// Minimum pick radius in screen pixels, so a small node is still clickable.
    pub const PICK_FLOOR: f32 = 9.0;
    /// Padding added around a node's drawn radius when picking. The kit's
    /// hit-target floor is 44px; nodes draw at ~4-10px, so the pick disc is
    /// widened to meet a 22px radius (44px diameter) at minimum. A browser
    /// grid-scan of the shipped bundle found exactly 1 of 196 sample points
    /// opened an overlay at the old 8px slop — targets were unhittable.
    pub const PICK_SLOP: f32 = 16.0;
    /// Minimum effective pick radius (half the 44px hit-target floor).
    pub const PICK_MIN_RADIUS: f32 = 22.0;
    pub const HALO_SPRITE_PX: u32 = 128;
    pub const DASH_ON: f32 = 3.0;
    pub const DASH_OFF: f32 = 4.0;
}

/// Opacity levels. Alpha is contrast, not colour; the hues all come from tokens.
mod alpha {
    pub const DECK_FILL: f32 = 0.045;
    pub const DECK_EDGE: f32 = 0.30;
    /// The focused deck's plate. Alpha is contrast, not colour, so these are
    /// constants here and not tokens — the hue is still the deck's token.
    pub const DECK_FILL_FOCUS: f32 = 0.12;
    pub const DECK_EDGE_FOCUS: f32 = 0.70;
    pub const DECK_NAME: f32 = 0.80;
    pub const DECK_SUB: f32 = 0.45;
    pub const THREAD_ACTIVE: f32 = 0.34;
    pub const THREAD_IDLE: f32 = 0.13;
    pub const THREAD_MUTED: f32 = 0.05;
    pub const NODE_ON: f32 = 0.92;
    pub const NODE_QUEUED: f32 = 0.50;
    pub const NODE_OFF: f32 = 0.09;
    pub const SHADOW_ON: f32 = 0.45;
    pub const SHADOW_OFF: f32 = 0.12;
    pub const RING_ON: f32 = 0.55;
    pub const RING_OFF: f32 = 0.10;
    pub const CROSS_ON: f32 = 0.85;
    pub const CROSS_OFF: f32 = 0.15;
    pub const LABEL_ON: f32 = 0.82;
    pub const LABEL_OFF: f32 = 0.10;
    pub const PULSE: f32 = 0.40;
    pub const SELECT: f32 = 0.55;
    pub const FLOW: f32 = 0.85;
    pub const FLOW_RETURN: f32 = 0.70;
    pub const BOUNDARY_NOTE: f32 = 0.55;
    pub const HALO_CORE: f32 = 0.34;
    pub const HALO_MID: f32 = 0.10;
}

mod font {
    pub const DECK_NAME: &str = "600 8px \"JetBrains Mono\", monospace";
    pub const DECK_SUB: &str = "7px \"JetBrains Mono\", monospace";
    pub const LABEL: &str = "8px \"JetBrains Mono\", monospace";
    pub const LABEL_POLE: &str = "600 9px \"JetBrains Mono\", monospace";
    pub const NOTE: &str = "7.5px \"JetBrains Mono\", monospace";
}

const TAU: f64 = core::f64::consts::TAU;

/// Where a node landed on screen last frame. Picking reads this; nothing else does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Screen {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// The node was painted this frame, so it has a screen position to pick.
    pub drawn: bool,
    /// The node is in the lit neighbourhood: standing on the focused deck, or
    /// linked to the anchor, and not filtered out. A pick on a node that is
    /// drawn but not lit resolves to that node's deck, not to the node.
    pub lit: bool,
}

/// What the viewer has focused, hovered, and filtered to.
///
/// Focus is one value, not two signals: "deck 2 focused" and "node 7 focused"
/// cannot both be true, and a single [`Focus`] makes that unrepresentable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewState {
    pub focus: Focus,
    pub hovered: Option<usize>,
    pub filter: Option<RunStatus>,
}

impl ViewState {
    /// The focused node, if a node is what is focused.
    #[must_use]
    pub const fn node(&self) -> Option<usize> {
        match self.focus {
            Focus::Node(i) => Some(i),
            Focus::None | Focus::Deck(_) => None,
        }
    }

    /// The focused deck, if a deck is what is focused.
    #[must_use]
    pub const fn deck(&self) -> Option<usize> {
        match self.focus {
            Focus::Deck(d) => Some(d),
            Focus::None | Focus::Node(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LabelSlot {
    node: usize,
    x: f32,
    y: f32,
    alpha: f32,
    pole: bool,
}

/// One cached halo: a colour and the offscreen canvas holding its gradient.
struct Halo {
    color: Rgb,
    sprite: HtmlCanvasElement,
}

/// Why the renderer could not attach to a canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    NoContext,
    /// A halo sprite could not be rasterised. `surface::halo_sprite` folds
    /// "there is no document" into this: a missing sprite is a mount failure
    /// whatever caused it, and neither caller may substitute a fallback,
    /// because a fallback is a silently different picture. There used to be a
    /// separate `NoDocument` here, from when this module looked the document
    /// up itself; nothing has constructed it since that lookup moved.
    SpriteFailed,
}

impl core::fmt::Display for RenderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RenderError::NoContext => write!(f, "canvas has no 2d context"),
            RenderError::SpriteFailed => write!(f, "halo sprite could not be rasterised"),
        }
    }
}

impl std::error::Error for RenderError {}

pub struct NodePlane {
    ctx: CanvasRenderingContext2d,
    palette: Palette,
    rates: Rates,
    /// One sprite per status colour. Built once, blitted every frame.
    halos: Vec<Halo>,
    /// Per-deck depth order. Allocated once, sorted in place.
    order: Vec<Vec<usize>>,
    /// Refilled each frame with `clear()`, which keeps the capacity.
    labels: Vec<LabelSlot>,
    hits: Vec<Screen>,
    /// Four projected corners per deck, written during `draw_deck`, read by
    /// [`NodePlane::pick_deck`]. Sized once at attach; never reallocated.
    plates: Vec<[(f32, f32); 4]>,
    buf: ColorBuf,
    last_az: f32,
    dirty: Dirty,
}

impl NodePlane {
    /// Attach to a canvas and pre-rasterise the halo sprites.
    ///
    /// # Errors
    /// If the canvas has no 2d context or a sprite cannot be built.
    pub fn new(
        canvas: &HtmlCanvasElement,
        scene: &Scene,
        palette: Palette,
        rates: Rates,
    ) -> Result<Self, RenderError> {
        let ctx = surface::context_2d(canvas).ok_or(RenderError::NoContext)?;

        let mut halos = Vec::with_capacity(RunStatus::ALL.len());
        for status in RunStatus::ALL {
            let color = status_color(&palette, status);
            halos.push(Halo {
                color,
                sprite: surface::halo_sprite(color, geom::HALO_SPRITE_PX, HALO_STOPS)
                    .ok_or(RenderError::SpriteFailed)?,
            });
        }

        Ok(Self {
            ctx,
            palette,
            rates,
            halos,
            order: scene.deck_nodes.clone(),
            labels: Vec::with_capacity(scene.nodes.len()),
            hits: vec![Screen::default(); scene.nodes.len()],
            plates: vec![[(0.0, 0.0); 4]; scene.decks.len()],
            buf: ColorBuf::new(),
            last_az: f32::NAN,
            dirty: Dirty::new(),
        })
    }

    /// Ask for a redraw on the next frame.
    pub fn mark(&mut self) {
        self.dirty.mark();
    }

    /// Whether the next frame would draw anything if `animate` is off.
    ///
    /// A non-destructive peek at the redraw gate, so the driver can skip its
    /// visibility probe — a forced layout read — on frames that would be
    /// rejected anyway. Idle must cost nothing.
    #[must_use]
    pub fn owes_frame(&self) -> bool {
        self.dirty.is_marked()
    }

    /// Draw one frame, or nothing at all.
    ///
    /// Returns whether anything was drawn. When `animate` is false and no
    /// change is pending, or the surface is [`Visibility::Dormant`], this
    /// issues zero canvas calls and allocates nothing.
    // The frame signature is the frame's inputs; bundling them into a struct
    // would allocate or copy per frame for no gain.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        scene: &Scene,
        view: &ViewState,
        camera: &Camera,
        visibility: Visibility,
        w: f32,
        h: f32,
        t: f32,
        animate: bool,
    ) -> bool {
        if !visibility.should_draw() {
            return false;
        }
        let owed = self.dirty.take();
        if !animate && !owed {
            return false;
        }
        if !self.last_az.is_finite() || (camera.az - self.last_az).abs() > REORDER_EPSILON {
            self.reorder(scene, camera);
        }

        self.ctx.clear_rect(0.0, 0.0, f64::from(w), f64::from(h));
        self.labels.clear();
        let anchor = view.node().or(view.hovered);

        for deck_index in 0..scene.decks.len() {
            self.draw_deck(scene, view, camera, deck_index, anchor, w, h, t, animate);
        }

        self.flush_labels(scene, false, font::LABEL);
        self.flush_labels(scene, true, font::LABEL_POLE);
        self.draw_boundary_note(scene, camera, w, h);
        true
    }

    /// Which node, if any, sits under a screen point.
    ///
    /// The nearest-wins scan is [`crate::surface::nearest`]; what belongs to
    /// the plane is the reach policy, a node's drawn radius plus slop, floored
    /// at half the kit's 44px hit target.
    ///
    /// Every painted node answers, dim or lit. A dimmed node used to answer
    /// `None` and the click fell through to whatever plate quad happened to be
    /// under the pointer, which for a node floating near a plate's far edge was
    /// often the wrong deck or no deck at all. [`Self::lit_hit`] is how the
    /// caller turns a hit into a focus.
    #[must_use]
    pub fn pick(&self, x: f32, y: f32) -> Option<usize> {
        surface::nearest(
            self.hits
                .iter()
                .enumerate()
                .filter(|(_, hit)| hit.drawn)
                .map(|(i, hit)| (i, hit.x, hit.y, hit.radius + geom::PICK_SLOP)),
            x,
            y,
            geom::PICK_MIN_RADIUS,
        )
    }

    /// Nearest lit node under a screen point, or `None`.
    ///
    /// Hover uses this, not [`pick`](Self::pick): hover lights a
    /// neighbourhood, so only a lit node may win it. Filtering `pick`'s
    /// result is not the same thing. `nearest` takes the argmin over its
    /// candidates, so a dimmed node closer to the pointer than a lit one
    /// would swallow the hover instead of yielding it.
    pub fn pick_lit(&self, x: f32, y: f32) -> Option<usize> {
        pick_lit_in(&self.hits, x, y)
    }

    /// Whether the node at `index` was lit in the last drawn frame.
    ///
    /// False for a node the current focus or filter dims, and for a node that
    /// has not been painted yet.
    #[must_use]
    pub fn lit_hit(&self, index: usize) -> bool {
        self.hits.get(index).is_some_and(|hit| hit.drawn && hit.lit)
    }

    /// The topmost deck plate under a screen point, or `None`.
    ///
    /// Walks the decks far-to-near — fixture order, which is also paint order
    /// — and returns the *last* hit, so an overlap picks the nearer plate.
    #[must_use]
    pub fn pick_deck(&self, x: f32, y: f32) -> Option<usize> {
        pick_quad(&self.plates, x, y)
    }

    // ---- internals -----------------------------------------------------

    /// Re-sort each deck back-to-front. In place: `sort_unstable_by` does not
    /// allocate, and the buckets themselves were built at load.
    fn reorder(&mut self, scene: &Scene, camera: &Camera) {
        let depth = |n: &super::scene::Node| camera.depth(n.x, n.y);
        for bucket in &mut self.order {
            bucket.sort_unstable_by(|&a, &b| {
                depth(&scene.nodes[a])
                    .partial_cmp(&depth(&scene.nodes[b]))
                    .unwrap_or(core::cmp::Ordering::Equal)
            });
        }
        self.last_az = camera.az;
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_deck(
        &mut self,
        scene: &Scene,
        view: &ViewState,
        camera: &Camera,
        deck_index: usize,
        anchor: Option<usize>,
        w: f32,
        h: f32,
        t: f32,
        animate: bool,
    ) {
        let deck = &scene.decks[deck_index];
        let shimmer = if animate {
            SHIMMER_DEPTH * ((t / self.rates.shimmer + deck_index as f32 * PHASE_STEP).sin())
        } else {
            0.0
        };
        let e = geom::DECK_EXTENT;
        // A focused deck lifts out of the stack; its peers stay put.
        let focused = view.deck() == Some(deck_index);
        let z = if focused {
            deck.z + geom::DECK_FOCUS_LIFT
        } else {
            deck.z
        };
        let c1 = camera.project(-e, -e, z, w, h);
        let c2 = camera.project(e, -e, z, w, h);
        let c3 = camera.project(e, e, z, w, h);
        let c4 = camera.project(-e, e, z, w, h);
        // Pick what is drawn: the cached quad is the quad on screen.
        self.plates[deck_index] = [c1, c2, c3, c4];

        self.ctx.begin_path();
        self.ctx.move_to(f64::from(c1.0), f64::from(c1.1));
        self.ctx.line_to(f64::from(c2.0), f64::from(c2.1));
        self.ctx.line_to(f64::from(c3.0), f64::from(c3.1));
        self.ctx.line_to(f64::from(c4.0), f64::from(c4.1));
        self.ctx.close_path();
        let (fill_a, edge_a) = if focused {
            (alpha::DECK_FILL_FOCUS, alpha::DECK_EDGE_FOCUS)
        } else {
            (alpha::DECK_FILL, alpha::DECK_EDGE)
        };
        self.ctx
            .set_fill_style_str(self.buf.rgba(deck.color, fill_a + shimmer * 0.4));
        self.ctx.fill();
        self.ctx
            .set_stroke_style_str(self.buf.rgba(deck.color, edge_a + shimmer));
        self.ctx.set_line_width(1.0);
        self.ctx.stroke();

        let (lx, ly) = camera.project(-e, e, z, w, h);
        self.ctx.set_font(font::DECK_NAME);
        self.ctx
            .set_fill_style_str(self.buf.rgba(deck.color, alpha::DECK_NAME));
        let _ = self
            .ctx
            .fill_text(&deck.name, f64::from(lx - 4.0), f64::from(ly + 14.0));
        self.ctx.set_font(font::DECK_SUB);
        self.ctx
            .set_fill_style_str(self.buf.rgba(deck.color, alpha::DECK_SUB));
        let _ = self
            .ctx
            .fill_text(&deck.sub, f64::from(lx - 4.0), f64::from(ly + 24.0));

        self.draw_threads(scene, view, camera, deck_index, anchor, w, h, t, animate);
        self.draw_nodes(scene, view, camera, deck_index, anchor, w, h, t, animate);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_threads(
        &mut self,
        scene: &Scene,
        view: &ViewState,
        camera: &Camera,
        deck_index: usize,
        anchor: Option<usize>,
        w: f32,
        h: f32,
        t: f32,
        animate: bool,
    ) {
        for slot in 0..scene.deck_threads[deck_index].len() {
            let ti = scene.deck_threads[deck_index][slot];
            let thread = scene.threads[ti];
            let a = &scene.nodes[thread.from];
            let b = &scene.nodes[thread.to];
            let pa = camera.project(a.x, a.y, a.z, w, h);
            let pb = camera.project(b.x, b.y, b.z, w, h);
            let on = lit(scene, view, anchor, thread.from) && lit(scene, view, anchor, thread.to);
            let active = matches!(b.status, RunStatus::Running | RunStatus::Done);
            let a_lvl = if on {
                if active {
                    alpha::THREAD_ACTIVE
                } else {
                    alpha::THREAD_IDLE
                }
            } else {
                alpha::THREAD_MUTED
            };
            self.ctx
                .set_stroke_style_str(self.buf.rgba(thread.color, a_lvl));
            self.ctx
                .set_line_width(if on && anchor.is_some() { 1.6 } else { 1.0 });

            if a.status == RunStatus::Blocked || b.status == RunStatus::Blocked {
                self.stroke_dashed(pa.0, pa.1, pb.0, pb.1);
            } else {
                self.ctx.begin_path();
                self.ctx.move_to(f64::from(pa.0), f64::from(pa.1));
                self.ctx.line_to(f64::from(pb.0), f64::from(pb.1));
                self.ctx.stroke();
            }

            if animate && on && active {
                let phase = slot as f32 * PHASE_STEP_FLOW;
                let u = frac(t / self.rates.flow + phase);
                let glow = (u * core::f32::consts::PI).sin();
                self.dot(
                    pa.0 + (pb.0 - pa.0) * u,
                    pa.1 + (pb.1 - pa.1) * u,
                    2.0 * glow + 0.4,
                    thread.color,
                    alpha::FLOW * glow,
                );
                let u = frac(t / self.rates.flow_return + phase + 0.5);
                let glow = (u * core::f32::consts::PI).sin();
                self.dot(
                    pb.0 + (pa.0 - pb.0) * u,
                    pb.1 + (pa.1 - pb.1) * u,
                    1.7 * glow + 0.3,
                    self.palette.done,
                    alpha::FLOW_RETURN * glow,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_nodes(
        &mut self,
        scene: &Scene,
        view: &ViewState,
        camera: &Camera,
        deck_index: usize,
        anchor: Option<usize>,
        w: f32,
        h: f32,
        t: f32,
        animate: bool,
    ) {
        for slot in 0..self.order[deck_index].len() {
            let ni = self.order[deck_index][slot];
            let node = &scene.nodes[ni];
            let dimmed = view.filter.is_some_and(|f| f != node.status);
            let on = lit(scene, view, anchor, ni) && !dimmed;
            let phase = slot as f32 * PHASE_STEP_NODE;
            let bob = if animate {
                (t / self.rates.bob + phase).sin() * geom::BOB_AMPLITUDE
            } else {
                0.0
            };
            let (bx, by) = camera.project(node.x, node.y, node.z, w, h);
            let (qx, qy) = camera.project(node.x, node.y, node.z + geom::NODE_LIFT + bob, w, h);
            let zoom = camera.zoom;
            let color = status_color(&self.palette, node.status);
            let level = if on {
                if node.status == RunStatus::Queued {
                    alpha::NODE_QUEUED
                } else {
                    alpha::NODE_ON
                }
            } else {
                alpha::NODE_OFF
            };

            // contact shadow on the plate
            self.ctx.begin_path();
            let _ = self.ctx.ellipse(
                f64::from(bx),
                f64::from(by),
                f64::from(node.radius * geom::SHADOW_WIDE * zoom),
                f64::from(node.radius * geom::SHADOW_FLAT * zoom),
                0.0,
                0.0,
                TAU,
            );
            let shadow_a = if on {
                alpha::SHADOW_ON
            } else {
                alpha::SHADOW_OFF
            };
            self.ctx
                .set_fill_style_str(self.buf.rgba(self.palette.shadow, shadow_a));
            self.ctx.fill();

            // cached halo sprite — no gradient is built here
            let hr = node.radius * geom::HALO_SCALE * zoom;
            if let Some(sprite) = self.sprite_for(color) {
                self.ctx.set_global_alpha(f64::from(level));
                let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    f64::from(qx - hr),
                    f64::from(qy - hr),
                    f64::from(hr * 2.0),
                    f64::from(hr * 2.0),
                );
                self.ctx.set_global_alpha(1.0);
            }

            if node.status == RunStatus::Queued {
                self.ctx
                    .set_stroke_style_str(self.buf.rgba(color, level * 0.9));
                self.ctx.set_line_width(1.2);
                self.dashed_circle(qx, qy, node.radius * zoom);
            } else {
                self.ctx.begin_path();
                let _ = self.ctx.arc(
                    f64::from(qx),
                    f64::from(qy),
                    f64::from(node.radius * zoom),
                    0.0,
                    TAU,
                );
                let core = if node.pole { self.palette.pole } else { color };
                self.ctx.set_fill_style_str(self.buf.rgba(core, level));
                self.ctx.fill();
            }

            if node.status == RunStatus::Running && animate && on {
                let r = node.radius
                    * zoom
                    * (geom::PULSE_SCALE
                        + geom::PULSE_SWING * (t / self.rates.pulse + phase).sin());
                self.ctx.begin_path();
                let _ = self
                    .ctx
                    .arc(f64::from(qx), f64::from(qy), f64::from(r), 0.0, TAU);
                self.ctx
                    .set_stroke_style_str(self.buf.rgba(color, alpha::PULSE));
                self.ctx.set_line_width(1.0);
                self.ctx.stroke();
            }

            if node.status == RunStatus::Blocked {
                let s = node.radius * geom::BLOCK_CROSS * zoom;
                let a = if on {
                    alpha::CROSS_ON
                } else {
                    alpha::CROSS_OFF
                };
                self.ctx
                    .set_stroke_style_str(self.buf.rgba(self.palette.blocked, a));
                self.ctx.set_line_width(1.4);
                self.ctx.begin_path();
                self.ctx.move_to(f64::from(qx - s), f64::from(qy - s));
                self.ctx.line_to(f64::from(qx + s), f64::from(qy + s));
                self.ctx.move_to(f64::from(qx + s), f64::from(qy - s));
                self.ctx.line_to(f64::from(qx - s), f64::from(qy + s));
                self.ctx.stroke();
            }

            if node.ring {
                let ring = if node.ring_blocked {
                    self.palette.blocked
                } else {
                    self.palette.boundary
                };
                let a = if on { alpha::RING_ON } else { alpha::RING_OFF };
                self.ctx.begin_path();
                let _ = self.ctx.ellipse(
                    f64::from(qx),
                    f64::from(qy),
                    f64::from(node.radius * geom::RING_WIDE * zoom),
                    f64::from(node.radius * geom::RING_FLAT * zoom),
                    0.0,
                    0.0,
                    TAU,
                );
                self.ctx.set_stroke_style_str(self.buf.rgba(ring, a));
                self.ctx.set_line_width(0.9);
                self.ctx.stroke();
            }

            if view.focus == Focus::Node(ni) {
                let swing = if animate {
                    (t / self.rates.select).sin() * 2.0
                } else {
                    0.0
                };
                let r = node.radius * geom::SELECT_SCALE * zoom + swing;
                self.ctx.begin_path();
                let _ = self
                    .ctx
                    .arc(f64::from(qx), f64::from(qy), f64::from(r), 0.0, TAU);
                self.ctx
                    .set_stroke_style_str(self.buf.rgba(color, alpha::SELECT));
                self.ctx.set_line_width(1.2);
                self.ctx.stroke();
            }

            self.labels.push(LabelSlot {
                node: ni,
                x: qx + node.radius * zoom + 5.0,
                y: qy - 3.0,
                alpha: if on {
                    if node.status == RunStatus::Queued {
                        alpha::NODE_QUEUED
                    } else {
                        alpha::LABEL_ON
                    }
                } else {
                    alpha::LABEL_OFF
                },
                pole: node.pole,
            });
            self.hits[ni] = Screen {
                x: qx,
                y: qy,
                radius: (node.radius * 2.0 * zoom).max(geom::PICK_FLOOR),
                // Every node in this loop was painted, dim or lit. Picking
                // reaches all of them; `lit` is what decides whether a hit
                // means the node or the deck it stands on.
                drawn: true,
                lit: on,
            };
        }
    }

    /// One font switch per weight class, not one per node.
    fn flush_labels(&mut self, scene: &Scene, pole: bool, font: &str) {
        self.ctx.set_font(font);
        for i in 0..self.labels.len() {
            let slot = self.labels[i];
            if slot.pole != pole {
                continue;
            }
            self.ctx
                .set_fill_style_str(self.buf.rgba(self.palette.text, slot.alpha));
            let _ = self.ctx.fill_text(
                &scene.nodes[slot.node].label,
                f64::from(slot.x),
                f64::from(slot.y),
            );
        }
    }

    fn draw_boundary_note(&mut self, scene: &Scene, camera: &Camera, w: f32, h: f32) {
        let Some(deck) = scene.decks.first() else {
            return;
        };
        let (x, y) = camera.project(geom::DECK_EXTENT, -120.0, deck.z, w, h);
        self.ctx.set_font(font::NOTE);
        self.ctx
            .set_fill_style_str(self.buf.rgba(self.palette.boundary, alpha::BOUNDARY_NOTE));
        let _ = self.ctx.fill_text(
            &scene.run.boundary_note,
            f64::from(x - 30.0),
            f64::from(y + 26.0),
        );
    }

    fn sprite_for(&self, color: Rgb) -> Option<&HtmlCanvasElement> {
        self.halos
            .iter()
            .find(|h| h.color == color)
            .map(|h| &h.sprite)
    }

    fn dot(&mut self, x: f32, y: f32, r: f32, color: Rgb, a: f32) {
        self.ctx.begin_path();
        let _ = self
            .ctx
            .arc(f64::from(x), f64::from(y), f64::from(r.max(0.0)), 0.0, TAU);
        self.ctx.set_fill_style_str(self.buf.rgba(color, a));
        self.ctx.fill();
    }

    /// Dashes stepped by hand. `setLineDash` takes a JS array, which would be a
    /// heap allocation inside the frame loop. The stepper is
    /// [`crate::surface::dash_path`]; the plane keeps its own on/off lengths.
    fn stroke_dashed(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.ctx.begin_path();
        surface::dash_path(
            &self.ctx,
            (x1, y1),
            (x2, y2),
            geom::DASH_ON,
            geom::DASH_OFF,
            0.0,
        );
        self.ctx.stroke();
    }

    fn dashed_circle(&mut self, cx: f32, cy: f32, r: f32) {
        if r <= f32::EPSILON {
            return;
        }
        let segments = DASH_CIRCLE_SEGMENTS;
        let span = core::f32::consts::TAU / segments as f32;
        self.ctx.begin_path();
        for i in 0..segments {
            let a0 = span * i as f32;
            let a1 = a0 + span * 0.55;
            self.ctx
                .move_to(f64::from(cx + r * a0.cos()), f64::from(cy + r * a0.sin()));
            self.ctx
                .line_to(f64::from(cx + r * a1.cos()), f64::from(cy + r * a1.sin()));
        }
        self.ctx.stroke();
    }
}

/// The node-plane's halo falloff: a shouldered ramp, not a linear one. Held
/// as a const so the sprite's shape is named once and the frame loop never
/// builds an array. Passed to [`crate::surface::halo_sprite`] at attach.
const HALO_STOPS: &[(f32, f32)] = &[(0.0, alpha::HALO_CORE), (0.55, alpha::HALO_MID), (1.0, 0.0)];

/// Azimuth change that is worth a re-sort.
const REORDER_EPSILON: f32 = 0.008;
/// Per-deck and per-node phase offsets, so nothing beats in unison.
const PHASE_STEP: f32 = 1.4;
const PHASE_STEP_FLOW: f32 = 0.29;
const PHASE_STEP_NODE: f32 = 2.1;
const SHIMMER_DEPTH: f32 = 0.03;
const DASH_CIRCLE_SEGMENTS: u32 = 14;

/// The last quad in `plates` that contains `(x, y)`, by index.
///
/// A projected plate is convex, so four cross products decide containment:
/// the point is inside when it lies on the same side of every edge. No
/// allocation, no trig. Split out from [`NodePlane::pick_deck`] because the
/// method needs a live canvas and this needs only four corners, which is what
/// the host tests can hand it.
#[must_use]
/// The lit-only hit scan behind [`NodePlane::pick_lit`]. Free of the struct so
/// the host can test it: `NodePlane` needs a live canvas context, a slice of
/// [`Screen`] needs four numbers.
pub(crate) fn pick_lit_in(hits: &[Screen], x: f32, y: f32) -> Option<usize> {
    surface::nearest(
        hits.iter()
            .enumerate()
            .filter(|(_, hit)| hit.drawn && hit.lit)
            .map(|(i, hit)| (i, hit.x, hit.y, hit.radius + geom::PICK_SLOP)),
        x,
        y,
        geom::PICK_MIN_RADIUS,
    )
}

pub fn pick_quad(plates: &[[(f32, f32); 4]], x: f32, y: f32) -> Option<usize> {
    let mut found = None;
    for (index, quad) in plates.iter().enumerate() {
        if point_in_quad(quad, x, y) {
            found = Some(index);
        }
    }
    found
}

/// Sign-consistent cross products against all four edges of a convex quad.
fn point_in_quad(quad: &[(f32, f32); 4], x: f32, y: f32) -> bool {
    let mut positive = false;
    let mut negative = false;
    for i in 0..4 {
        let (ax, ay) = quad[i];
        let (bx, by) = quad[(i + 1) % 4];
        let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
        if cross > 0.0 {
            positive = true;
        } else if cross < 0.0 {
            negative = true;
        }
        if positive && negative {
            return false;
        }
    }
    // A zero-area quad contains nothing. `plates` is all zeros until the first
    // frame writes it, and every cross product of a collapsed quad is zero —
    // "no edge disagreed" would otherwise read as "inside", so an undrawn
    // plate would swallow the whole canvas.
    positive || negative
}

fn frac(v: f32) -> f32 {
    v - v.floor()
}

#[must_use]
pub fn status_color(palette: &Palette, status: RunStatus) -> Rgb {
    match status {
        RunStatus::Running => palette.running,
        RunStatus::Done => palette.done,
        RunStatus::Queued => palette.queued,
        RunStatus::Blocked => palette.blocked,
    }
}

/// Whether a node is part of the highlighted neighbourhood.
///
/// No set is built: the anchor's link list is short and lives in the scene, so
/// this is a scan over a handful of `usize`, not a per-frame allocation.
fn lit(scene: &Scene, view: &ViewState, anchor: Option<usize>, node: usize) -> bool {
    // A focused deck owns the frame: everything that is not standing on it
    // drops to the dimmed level, threads included.
    if let Some(deck) = view.deck() {
        return scene.nodes[node].deck == deck;
    }
    match anchor {
        None => true,
        Some(a) => a == node || scene.links[a].iter().any(|l| l.node == node),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_plane::palette::Tokens;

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

    /// An axis-aligned square, corners in the same winding order `draw_deck`
    /// writes: the point-in-quad test only needs a convex quad.
    fn square(cx: f32, cy: f32, half: f32) -> [(f32, f32); 4] {
        [
            (cx - half, cy - half),
            (cx + half, cy - half),
            (cx + half, cy + half),
            (cx - half, cy + half),
        ]
    }

    /// The four plates as `draw_deck` projects them, through the real camera.
    fn projected_plates(scene: &Scene) -> Vec<[(f32, f32); 4]> {
        let camera = Camera::reset();
        let e = geom::DECK_EXTENT;
        let (w, h) = (900.0, 600.0);
        scene
            .decks
            .iter()
            .map(|d| {
                [
                    camera.project(-e, -e, d.z, w, h),
                    camera.project(e, -e, d.z, w, h),
                    camera.project(e, e, d.z, w, h),
                    camera.project(-e, e, d.z, w, h),
                ]
            })
            .collect()
    }

    #[test]
    fn plate_centre_picks_its_deck() {
        let plates = [square(100.0, 100.0, 40.0), square(400.0, 100.0, 40.0)];
        assert_eq!(pick_quad(&plates, 100.0, 100.0), Some(0));
        assert_eq!(pick_quad(&plates, 400.0, 100.0), Some(1));

        // The same, through the real projection: every fixture deck's
        // projected centre lands inside that deck's projected plate.
        let scene = scene();
        let plates = projected_plates(&scene);
        let camera = Camera::reset();
        for (index, deck) in scene.decks.iter().enumerate() {
            let (cx, cy) = camera.project(0.0, 0.0, deck.z, 900.0, 600.0);
            assert!(
                point_in_quad(&plates[index], cx, cy),
                "deck {index} does not contain its own centre"
            );
        }
        // The nearest deck is the last drawn, so its centre picks itself.
        let top = scene.decks.len() - 1;
        let (cx, cy) = camera.project(0.0, 0.0, scene.decks[top].z, 900.0, 600.0);
        assert_eq!(pick_quad(&plates, cx, cy), Some(top));
    }

    #[test]
    fn a_point_outside_every_plate_picks_nothing() {
        let plates = [square(100.0, 100.0, 40.0), square(400.0, 100.0, 40.0)];
        assert_eq!(pick_quad(&plates, 250.0, 100.0), None, "in the gap");
        assert_eq!(pick_quad(&plates, 100.0, 900.0), None, "far below");
        assert_eq!(pick_quad(&[], 0.0, 0.0), None, "no plates at all");

        let scene = scene();
        let plates = projected_plates(&scene);
        assert_eq!(pick_quad(&plates, -500.0, -500.0), None);
    }

    #[test]
    fn overlapping_plates_pick_the_nearer_one() {
        // Fixture order is far-to-near, which is also paint order, so the last
        // hit is the plate the viewer sees on top.
        let plates = [square(100.0, 100.0, 60.0), square(140.0, 100.0, 60.0)];
        assert_eq!(
            pick_quad(&plates, 120.0, 100.0),
            Some(1),
            "overlap → nearer"
        );
        assert_eq!(pick_quad(&plates, 50.0, 100.0), Some(0), "far plate only");
        assert_eq!(pick_quad(&plates, 190.0, 100.0), Some(1), "near plate only");
    }

    /// `plates` is all zeros until the first frame writes it. A pointer-up in
    /// that window must pick nothing — not the last deck in the fixture.
    #[test]
    fn an_undrawn_plate_contains_nothing() {
        let undrawn = [[(0.0f32, 0.0f32); 4]];
        assert_eq!(pick_quad(&undrawn, 500.0, 300.0), None);
        assert_eq!(pick_quad(&undrawn, 0.0, 0.0), None);
        // A real plate beside an undrawn one still answers for its own points.
        let mixed = [[(0.0f32, 0.0f32); 4], square(100.0, 100.0, 40.0)];
        assert_eq!(pick_quad(&mixed, 900.0, 700.0), None, "far outside");
        assert_eq!(
            pick_quad(&mixed, 100.0, 100.0),
            Some(1),
            "inside the real one"
        );
        // A point exactly on a real edge is still inside: only zero *area*
        // disqualifies a quad, not a zero cross product on one edge.
        assert_eq!(pick_quad(&mixed, 140.0, 100.0), Some(1), "on the edge");
    }

    /// The other half of the pick rule, and the half no behaviour test in this
    /// crate can reach: the frame has to record every node it painted as
    /// pickable, or `Focus::from_pick` never sees a dimmed hit to rule on.
    ///
    /// The shipped bug was one word. `drawn` was set to `on`, so `pick` skipped
    /// dimmed nodes and a click on one fell through to whatever plate quad sat
    /// under the pointer. Putting that word back leaves every test in the crate
    /// green, because `NodePlane` needs a live canvas to exist and the host
    /// cannot call `draw`.
    ///
    /// A source guard, not a behaviour test, in the idiom `driver.rs` uses for
    /// the refit. The browser probe in the silo report is what measures the
    /// click on the running page.
    #[test]
    fn every_painted_node_is_recorded_as_pickable() {
        const SOURCE: &str = include_str!("render.rs");
        let start = SOURCE
            .find("    fn draw_nodes(")
            .expect("draw_nodes still paints the nodes");
        let body = &SOURCE[start..];
        let end = body
            .find("\n    }\n")
            .expect("draw_nodes has a body that ends at four spaces");
        let body = &body[..end];
        assert!(
            body.contains("drawn: true,"),
            "draw_nodes no longer marks every painted node pickable; a dimmed \
             node stops answering and its click falls through to a plate"
        );
        assert!(
            body.contains("lit: on,"),
            "draw_nodes no longer records whether the node was lit; the pick \
             rule cannot tell a node click from a deck walk without it"
        );
    }

    /// §4.2.3: a node sits on its plate, so a node always wins over the plate
    /// under it. The driver's pointer-up arbiter is this function. What a
    /// dimmed node resolves to is pinned in `mod.rs`.
    #[test]
    fn a_node_wins_over_the_plate_under_it() {
        assert_eq!(
            Focus::from_pick(Some((7, 4, true)), Some(2)),
            Focus::Node(7)
        );
        assert_eq!(Focus::from_pick(Some((7, 4, true)), None), Focus::Node(7));
        assert_eq!(Focus::from_pick(None, Some(2)), Focus::Deck(2));
        assert_eq!(Focus::from_pick(None, None), Focus::None);
    }

    /// Hover scans the lit set. A dimmed node nearer to the pointer than a
    /// lit one must yield the hover, not swallow it: `nearest` takes an
    /// argmin, so filtering after the scan returned `None` here.
    #[test]
    fn a_nearer_dimmed_node_yields_the_hover_to_a_lit_one() {
        let dimmed = Screen {
            x: 100.0,
            y: 0.0,
            radius: 9.0,
            drawn: true,
            lit: false,
        };
        let lit = Screen {
            x: 130.0,
            y: 0.0,
            radius: 9.0,
            drawn: true,
            lit: true,
        };
        let hits = [dimmed, lit];
        assert_eq!(pick_lit_in(&hits, 110.0, 0.0), Some(1));
        // Far from everything, the hover is nothing.
        assert_eq!(pick_lit_in(&hits, 400.0, 0.0), None);
    }

    #[test]
    fn a_deck_focus_dims_every_other_deck() {
        let scene = scene();
        let view = ViewState {
            focus: Focus::Deck(1),
            ..ViewState::default()
        };
        for (index, node) in scene.nodes.iter().enumerate() {
            assert_eq!(
                lit(&scene, &view, None, index),
                node.deck == 1,
                "{} lit wrongly under a deck focus",
                node.label
            );
        }
        // A hover must not re-light a peer. `draw` derives its anchor from
        // `view.node().or(view.hovered)`, so under a deck focus the anchor is
        // whatever the pointer is over — and the deck has to win over it, or
        // moving the mouse across the stage undoes the dimming.
        let off_deck = scene
            .nodes
            .iter()
            .position(|n| n.deck != 1)
            .expect("the fixture has more than one deck");
        for (index, node) in scene.nodes.iter().enumerate() {
            assert_eq!(
                lit(&scene, &view, Some(off_deck), index),
                node.deck == 1,
                "{} lit wrongly while a peer node was hovered",
                node.label
            );
        }
    }

    #[test]
    fn the_halo_stops_are_the_shouldered_ramp() {
        // §4.4: the sprite moved to `surface::halo_sprite`; the picture must
        // not. The expected values are written out as literals on purpose —
        // naming the constants on both sides would make this assertion true
        // for any value they were edited to, which is no guard at all. These
        // are the design prototype's numbers (a 128px sprite, stops
        // 0/0.34 → 0.55/0.10 → 1/0) and they are what the node-plane shipped.
        assert_eq!(HALO_STOPS, &[(0.0, 0.34), (0.55, 0.10), (1.0, 0.0)]);
        assert_eq!(geom::HALO_SPRITE_PX, 128);
        // The halo's on-screen radius is the other half of the picture.
        assert!((geom::HALO_SCALE - 4.2).abs() < f32::EPSILON);
    }
}
