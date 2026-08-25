//! The canvas surface both scene composites are driven on.
//!
//! [`crate::iso`] is the frozen contract for *what a camera is*. This module is
//! its sibling for *what a canvas is*: the mechanics every scene driver needs
//! and neither scene owns.
//!
//! It exists because there are two callers, not in case there is a third. Every
//! item here was written twice — once in `node_plane::driver` and once in the
//! observatory's route module — and the two copies had drifted: one removed its
//! listeners on drop and the other leaked them, one cancelled its animation
//! frame and the other could not. One implementation survives per concern, and
//! it is the one that was proven in a browser.
//!
//! What lives here is scene-agnostic: it names no body, no deck, no colour and
//! no rate. Anything that knows what is being drawn stays with the composite
//! that draws it.

use core::fmt::Write as _;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{
    AddEventListenerOptions, CanvasRenderingContext2d, Element, EventTarget, HtmlCanvasElement,
    PointerEvent,
};

use crate::iso::Visibility;

// ---------------------------------------------------------------------------
// Colour strings
// ---------------------------------------------------------------------------

/// A resolved 24-bit colour. Built by parsing a token value, never written as
/// a literal in Rust.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Resolve a token's value into 8-bit channels through the kit's one
    /// colour parser, [`ui_theme::parse_color`].
    ///
    /// The token's own alpha is dropped. Both composites compose every alpha
    /// themselves — the observatory per ink, the plane per frame from motion
    /// state — so a token's alpha would be an input nothing reads.
    ///
    /// This used to live twice, once beside each composite's token table, on
    /// the reasoning that "the parse lives with whichever composite owns the
    /// table". Both parses were the same five lines against the same parser
    /// producing this same type; only the error they returned differed, and a
    /// caller can map an `Option`. `parse_color` is still the one parser —
    /// this is the one *adapter* onto it.
    #[must_use]
    pub fn from_token_value(value: &str) -> Option<Self> {
        let (c, _alpha) = ui_theme::parse_color(value.trim()).ok()?;
        Some(Self {
            r: c.r as u8,
            g: c.g as u8,
            b: c.b as u8,
        })
    }
}

/// A reusable stack buffer for `rgba(...)` strings.
///
/// Canvas takes colours as strings. Formatting one per draw call would be a
/// heap allocation per draw call; this buffer is built once and rewritten in
/// place, so the frame loop allocates nothing. Both composites paint through
/// it: the observatory previously rewrote a `String` per colour instead, which
/// is the same work with a heap behind it.
#[derive(Debug)]
pub struct ColorBuf {
    buf: [u8; 32],
    len: usize,
}

impl Default for ColorBuf {
    fn default() -> Self {
        Self::new()
    }
}

impl core::fmt::Write for ColorBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        if self.len + bytes.len() > self.buf.len() {
            return Err(core::fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

impl ColorBuf {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0; 32],
            len: 0,
        }
    }

    /// Rewrite the buffer as `rgba(r,g,b,a)` and borrow it.
    ///
    /// A NaN alpha is written as opaque. `f32::clamp` passes NaN straight
    /// through (the infinities it clamps correctly), and `rgba(r,g,b,NaN)` is
    /// not a CSS colour: canvas rejects the assignment silently and keeps
    /// whatever style was set last, so one bad number would paint a shape in
    /// some other node's colour with nothing logged. Opaque is the loud
    /// choice — a wrong alpha you can see beats a wrong colour you cannot.
    pub fn rgba(&mut self, c: Rgb, a: f32) -> &str {
        self.len = 0;
        let a = if a.is_nan() { 1.0 } else { a.clamp(0.0, 1.0) };
        // The buffer is wide enough for the longest form; a write cannot fail.
        let _ = write!(self, "rgba({},{},{},{a:.3})", c.r, c.g, c.b);
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

// ---------------------------------------------------------------------------
// Listener lifecycle
// ---------------------------------------------------------------------------

/// A DOM listener a driver installed, kept so it can be removed on drop.
///
/// The target is recorded alongside the closure. A window-level listener taken
/// off the canvas is not removed at all, and that is exactly the leak the
/// observatory shipped: its `resize` handler was registered on `window` and
/// forgotten, so it kept firing against a detached canvas after every route
/// change.
type Entry = (EventTarget, &'static str, Closure<dyn FnMut(JsValue)>);

/// Every listener one driver installed. Dropping it removes all of them.
#[derive(Default)]
pub struct Listeners {
    entries: Vec<Entry>,
}

impl Listeners {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Install a raw event listener on `target`.
    pub fn on<F>(&mut self, target: &EventTarget, name: &'static str, handler: F)
    where
        F: FnMut(JsValue) + 'static,
    {
        let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(JsValue)>);
        let _ = target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
        self.entries.push((target.clone(), name, closure));
    }

    /// Install a listener with explicit options.
    ///
    /// The observatory's wheel handler needs `passive: false` — without it the
    /// browser refuses `preventDefault` and a wheel over the plate scrolls the
    /// page instead of zooming. Removal does not depend on the options (only
    /// `capture` participates in matching, and nothing here captures), so the
    /// drop path is the same.
    pub fn on_with_options<F>(
        &mut self,
        target: &EventTarget,
        name: &'static str,
        options: &AddEventListenerOptions,
        handler: F,
    ) where
        F: FnMut(JsValue) + 'static,
    {
        let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(JsValue)>);
        let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
            name,
            closure.as_ref().unchecked_ref(),
            options,
        );
        self.entries.push((target.clone(), name, closure));
    }

    /// Install a pointer listener. A value that is not a `PointerEvent` is
    /// ignored rather than unwrapped: an event type is the browser's to choose.
    pub fn on_pointer<F>(&mut self, target: &EventTarget, name: &'static str, mut handler: F)
    where
        F: FnMut(PointerEvent) + 'static,
    {
        self.on(target, name, move |value: JsValue| {
            if let Ok(ev) = value.dyn_into::<PointerEvent>() {
                handler(ev);
            }
        });
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Drop for Listeners {
    fn drop(&mut self) {
        for (target, name, closure) in &self.entries {
            let _ =
                target.remove_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
        }
        self.entries.clear();
    }
}

// ---------------------------------------------------------------------------
// Animation frame lifecycle
// ---------------------------------------------------------------------------

/// The animation-frame callback, re-armed each frame from inside itself.
type FrameSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

/// A running animation-frame chain. Dropping it cancels the queued frame and
/// breaks the closure's reference cycle.
///
/// Cancelling matters: a frame the browser has already queued invokes the
/// closure *after* the driver is dropped, and on `wasm32` — where the gallery
/// is compiled `panic = "abort"` — that is a page-wide crash rather than an
/// error. Guarding on `element.isConnected` only stops the chain rescheduling;
/// the frame already in flight still runs and the whole cycle stays alive.
pub struct Frames {
    running: Rc<Cell<bool>>,
    slot: FrameSlot,
    id: Rc<Cell<Option<i32>>>,
}

impl Frames {
    /// Start a chain that calls `tick(timestamp_ms)` once per frame.
    pub fn start<F>(mut tick: F) -> Self
    where
        F: FnMut(f64) + 'static,
    {
        let running = Rc::new(Cell::new(true));
        let slot: FrameSlot = Rc::new(RefCell::new(None));
        let id = Rc::new(Cell::new(None));

        let closure = {
            let running = Rc::clone(&running);
            let slot = Rc::clone(&slot);
            let id = Rc::clone(&id);
            Closure::wrap(Box::new(move |ms: f64| {
                if !running.get() {
                    return;
                }
                tick(ms);
                // Re-arm only if the driver is still alive: `tick` cannot drop
                // it, but a handler it called might have.
                if running.get() {
                    request(&slot, &id);
                }
            }) as Box<dyn FnMut(f64)>)
        };

        *slot.borrow_mut() = Some(closure);
        request(&slot, &id);
        Frames { running, slot, id }
    }
}

fn request(slot: &FrameSlot, id: &Rc<Cell<Option<i32>>>) {
    if let (Some(window), Some(cb)) = (web_sys::window(), slot.borrow().as_ref())
        && let Ok(handle) = window.request_animation_frame(cb.as_ref().unchecked_ref())
    {
        id.set(Some(handle));
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        self.running.set(false);
        if let (Some(window), Some(handle)) = (web_sys::window(), self.id.take()) {
            let _ = window.cancel_animation_frame(handle);
        }
        // The closure holds the slot that holds the closure. Emptying the slot
        // is what actually frees it.
        self.slot.borrow_mut().take();
    }
}

/// The canvas's 2D context, or `None`.
///
/// Every canvas in the kit starts here. This was written out five separate
/// times — once per driver, once in the parts library, once inside
/// `halo_sprite` — in five different spellings of the same two fallible
/// steps, each mapping onto a different error. `None` is the only thing they
/// ever agreed on, so `None` is what this returns and each caller maps it onto
/// its own mount error. There is nothing to decide here and so nothing to get
/// differently right in five places.
#[must_use]
pub fn context_2d(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into().ok())
}

// ---------------------------------------------------------------------------
// Sizing
// ---------------------------------------------------------------------------

/// Cap the backing store so a high-DPI screen does not quadruple the fill cost.
pub const MAX_DPR: f64 = 2.0;
/// Never size a stage smaller than this: a zero-width canvas draws nothing and
/// looks like a broken scene rather than a small one.
pub const MIN_SIDE: f64 = 320.0;

/// The device-pixel geometry one resize settled on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backing {
    pub dpr: f32,
    /// CSS pixels. Every scene computes in these; the transform does the rest.
    pub w: f32,
    pub h: f32,
    /// The backing store's size in device pixels — what `canvas.width` and
    /// `canvas.height` take. Carried so a caller can compare the size it
    /// *would* write against the one it already wrote, without writing it.
    pub px_w: u32,
    pub px_h: u32,
}

/// What backing store a CSS box maps to, **without touching the canvas**.
///
/// Sizing a canvas is two decisions, and they are separate because the second
/// is destructive: `set_width` reallocates the backing store and blanks the
/// canvas along with all context state. A caller that is asked to repaint on
/// every scroll event must be able to ask "has anything changed?" without
/// paying for the answer. That is why this returns a geometry rather than
/// applying one.
///
/// `min_side` is the caller's floor. A scene stage passes [`MIN_SIDE`], so it
/// never draws into a sliver and look like a broken scene rather than a small
/// one; the parts library passes `0.0`, because a 128-px specimen is
/// deliberately smaller than that floor and would otherwise be squashed. The
/// floor is the only thing the three callers disagree about — the DPR cap and
/// the rounding are policy, and policy lives in one place.
#[must_use]
pub fn backing_for(css_w: f64, css_h: f64, min_side: f64) -> Backing {
    let dpr = web_sys::window()
        .map_or(1.0, |w| w.device_pixel_ratio())
        .clamp(1.0, MAX_DPR);
    let w = css_w.max(min_side);
    let h = css_h.max(min_side);
    Backing {
        dpr: dpr as f32,
        w: w as f32,
        h: h as f32,
        px_w: (w * dpr).round() as u32,
        px_h: (h * dpr).round() as u32,
    }
}

/// Write a backing geometry onto a canvas.
///
/// **Destructive.** This resets the context: transform, alpha, stroke and fill
/// styles all go back to their defaults, and the canvas is blanked. Applying
/// the transform afterwards is the caller's, because the caller owns the
/// context.
pub fn apply_backing(canvas: &HtmlCanvasElement, backing: Backing) {
    canvas.set_width(backing.px_w);
    canvas.set_height(backing.px_h);
}

/// Re-size a scene stage's backing store for a CSS box: [`backing_for`] at the
/// [`MIN_SIDE`] floor, then [`apply_backing`].
///
/// The caller supplies the box because the two scenes measure different
/// elements — the plane measures its own canvas, the observatory measures the
/// stage the canvas stretches to fill — and measuring the wrong one is a
/// silently mis-scaled scene.
pub fn fit_canvas(canvas: &HtmlCanvasElement, css_w: f64, css_h: f64) -> Backing {
    let backing = backing_for(css_w, css_h, MIN_SIDE);
    apply_backing(canvas, backing);
    backing
}

/// Has the element's CSS box drifted from the size the last refit settled on?
///
/// `fitted_w`/`fitted_h` are the CSS sizes the last [`fit_canvas`] returned;
/// `client_w`/`client_h` are the element's current client box. Differences
/// under one CSS pixel are ignored: `client_width` is an integer and the
/// fitted size is not, so a rounding of 0.4px would otherwise refit on every
/// frame. The [`MIN_SIDE`] floor is applied for the same reason. `fit_canvas`
/// never fits a stage below the floor, so on a smaller box the fitted size is
/// larger than the client box by design and stays that way. Comparing the two
/// raw values reports drift on every frame at that size, and every refit
/// reallocates the backing store and blanks the canvas.
///
/// Both scene drivers call this from their frame loops. It was written twice
/// during run refine-v040, once with the floor and once without, and the copy
/// without it reallocated a roughly 1 MB backing store 60 times a second on
/// any stage under 320 CSS px.
#[must_use]
pub fn drifted(fitted_w: f32, fitted_h: f32, client_w: i32, client_h: i32) -> bool {
    let want_w = f64::from(client_w).max(MIN_SIDE);
    let want_h = f64::from(client_h).max(MIN_SIDE);
    (f64::from(fitted_w) - want_w).abs() >= 1.0 || (f64::from(fitted_h) - want_h).abs() >= 1.0
}

// ---------------------------------------------------------------------------
// Visibility
// ---------------------------------------------------------------------------

/// Is this surface worth drawing?
///
/// Dormant when the tab is hidden **or** the element is scrolled clear of the
/// viewport. The scrolled-out case is the one that pays for itself: a stage
/// below the fold costs nothing at all, which the cheaper `clientWidth > 0`
/// probe cannot tell you.
///
/// This reads layout, so a caller that is neither animating nor owed a frame
/// should skip it — see the idle peek in [`crate::iso::Dirty::is_marked`].
#[must_use]
pub fn visibility(el: &Element) -> Visibility {
    let Some(window) = web_sys::window() else {
        return Visibility::Dormant;
    };
    if window.document().is_some_and(|d| d.hidden()) {
        return Visibility::Dormant;
    }
    let rect = el.get_bounding_client_rect();
    let height = window
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    if rect.bottom() <= 0.0 || rect.top() >= height {
        return Visibility::Dormant;
    }
    Visibility::Visible
}

// ---------------------------------------------------------------------------
// Pointer gesture arbitration
// ---------------------------------------------------------------------------

/// Pointer travel, in CSS pixels, above which a gesture is a drag and not a
/// click. Both scenes had this constant, with the same value, twice.
pub const CLICK_SLOP: f32 = 6.0;

/// Drag-versus-click arbitration for one pointer.
///
/// A press starts a gesture; each move contributes travel and yields a camera
/// delta; the release is a click only if it was preceded by a press and the
/// pointer stayed within [`CLICK_SLOP`]. Requiring the press is what stops a
/// stray `pointerup` — one that began outside the surface — from selecting.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    anchor: Option<(f32, f32)>,
    travel: f32,
}

impl Gesture {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn press(&mut self, x: f32, y: f32) {
        self.anchor = Some((x, y));
        self.travel = 0.0;
    }

    /// Advance a drag. Returns the movement since the last sample, or `None`
    /// when no button is down — that is a hover, not a drag.
    pub fn drag(&mut self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (px, py) = self.anchor?;
        let (dx, dy) = (x - px, y - py);
        self.travel += dx.abs() + dy.abs();
        self.anchor = Some((x, y));
        Some((dx, dy))
    }

    /// End the gesture. `true` when it resolved as a click.
    pub fn release(&mut self) -> bool {
        let pressed = self.anchor.take().is_some();
        pressed && self.travel < CLICK_SLOP
    }

    /// Abandon the gesture without resolving it — the pointer left the surface.
    pub fn abandon(&mut self) {
        self.anchor = None;
    }

    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.anchor.is_some()
    }
}

/// Where a client-space event landed, in an element's own pixels.
///
/// Both scenes need this and each scene measures a different element — the
/// plane its canvas, the observatory the stage its canvas fills — so the
/// element is the caller's choice and only the conversion is shared.
#[must_use]
pub fn local_point(el: &Element, client_x: f32, client_y: f32) -> (f32, f32) {
    let rect = el.get_bounding_client_rect();
    (client_x - rect.left() as f32, client_y - rect.top() as f32)
}

/// How far one wheel notch moves the zoom.
///
/// The camera is the frozen shared contract, so the rate a wheel drives it at
/// is a kit-level interaction constant rather than per-scene art direction —
/// two plates that zoom at different speeds off the same gesture is a bug, and
/// both scenes were carrying their own copy of the same two numbers.
pub const ZOOM_IN: f32 = 1.08;
pub const ZOOM_OUT: f32 = 0.925;

/// The scale factor for one wheel event. Feed it to [`crate::iso::Camera::scale`].
#[must_use]
pub fn wheel_zoom(delta_y: f64) -> f32 {
    if delta_y < 0.0 { ZOOM_IN } else { ZOOM_OUT }
}

// ---------------------------------------------------------------------------
// Hit testing
// ---------------------------------------------------------------------------

/// Nearest-wins hit scan over pickable discs.
///
/// Each candidate is `(index, x, y, reach)` in screen space; `floor` raises
/// every reach to at least that radius. The floor is policy, not geometry: the
/// kit's hit-target floor is 44 px, and a browser grid-scan of the shipped
/// plane found that at a 16 px effective reach only 1 sample point in 196 could
/// open anything. Each scene supplies its own reach and its own floor; the scan
/// itself was written twice, identically, and is written once here.
pub fn nearest<I>(candidates: I, x: f32, y: f32, floor: f32) -> Option<usize>
where
    I: IntoIterator<Item = (usize, f32, f32, f32)>,
{
    let mut best = None;
    let mut best_d = f32::INFINITY;
    for (index, cx, cy, reach) in candidates {
        let d = (cx - x).hypot(cy - y);
        if d < reach.max(floor) && d < best_d {
            best_d = d;
            best = Some(index);
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Dashes
// ---------------------------------------------------------------------------

/// Step a dash pattern along a straight run, handing each drawn piece to `seg`.
///
/// `phase` is how far into the on/off cycle the run starts, and the return is
/// the phase to continue with — so a polyline dashes as one continuous pattern
/// instead of restarting at every vertex.
///
/// Kept free of the canvas so it is testable on the host; [`dash_path`] is the
/// one-line adapter that puts it on a context.
pub fn dash_segments<F>(
    a: (f32, f32),
    b: (f32, f32),
    on: f32,
    off: f32,
    phase: f32,
    mut seg: F,
) -> f32
where
    F: FnMut((f32, f32), (f32, f32)),
{
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let cycle = on + off;
    if !len.is_finite() || len <= f32::EPSILON || on <= 0.0 || cycle <= 0.0 {
        return phase;
    }
    let (ux, uy) = (dx / len, dy / len);
    let mut at = 0.0_f32;
    let mut p = phase.rem_euclid(cycle);
    while at < len {
        if p < on {
            let step = (on - p).min(len - at);
            seg(
                (a.0 + ux * at, a.1 + uy * at),
                (a.0 + ux * (at + step), a.1 + uy * (at + step)),
            );
            at += step;
            p += step;
        } else {
            let step = (cycle - p).min(len - at);
            at += step;
            p += step;
        }
        if p >= cycle {
            p -= cycle;
        }
    }
    (phase + len).rem_euclid(cycle)
}

/// Append one dashed run to the context's current path.
///
/// Deliberately issues no `beginPath` and no `stroke`: the caller batches a
/// whole run — or a whole flattened curve — into one path and strokes it once.
/// Stroking per dash segment is the same picture for an order of magnitude more
/// canvas calls.
pub fn dash_path(
    ctx: &CanvasRenderingContext2d,
    a: (f32, f32),
    b: (f32, f32),
    on: f32,
    off: f32,
    phase: f32,
) -> f32 {
    dash_segments(a, b, on, off, phase, |p, q| {
        ctx.move_to(f64::from(p.0), f64::from(p.1));
        ctx.line_to(f64::from(q.0), f64::from(q.1));
    })
}

// ---------------------------------------------------------------------------
// Focus
// ---------------------------------------------------------------------------

/// Move focus to an element by id.
///
/// Used by the trajectory overlay, which takes focus on open and hands it back
/// to whatever opened it on close. Nothing about it is scene-specific, and it
/// lived in one composite's driver where the other would have had to import a
/// sibling composite to use it.
pub fn focus_by_id(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = el.focus();
    }
}

// ---------------------------------------------------------------------------
// Halo sprites
// ---------------------------------------------------------------------------

/// Rasterise one halo into an offscreen canvas: a radial gradient built
/// **once**, blitted every frame.
///
/// `stops` are `(offset, alpha)` pairs in ascending offset order, offset
/// running 0.0 at the centre to 1.0 at the rim. The two composites want
/// different falloffs — the node-plane a shouldered halo, the observatory the
/// linear `1.0 → 0.0` ramp its design was drawn with — so the shape is the
/// caller's to name, and only the rasterising is shared.
///
/// A caller that needs a *range* of intensities builds the sprite at full ink
/// and modulates with `set_global_alpha` at blit time; one sprite then serves
/// every alpha a mark can take, which is why this takes no alpha of its own.
///
/// Returns `None` when there is no document, the canvas has no 2d context, or
/// a stop is refused. No caller may substitute a fallback: a missing sprite is
/// a mount failure, never a silently different picture.
#[must_use]
pub fn halo_sprite(color: Rgb, size: u32, stops: &[(f32, f32)]) -> Option<HtmlCanvasElement> {
    let document = web_sys::window()?.document()?;
    let canvas = document
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    canvas.set_width(size);
    canvas.set_height(size);
    let ctx = context_2d(&canvas)?;
    let mid = f64::from(size) / 2.0;
    let gradient = ctx
        .create_radial_gradient(mid, mid, 0.0, mid, mid, mid)
        .ok()?;
    let mut buf = ColorBuf::new();
    for &(offset, alpha) in stops {
        gradient
            .add_color_stop(offset, buf.rgba(color, alpha))
            .ok()?;
    }
    ctx.set_fill_style_canvas_gradient(&gradient);
    ctx.fill_rect(0.0, 0.0, f64::from(size), f64::from(size));
    Some(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_string_is_written_without_a_heap() {
        let mut buf = ColorBuf::new();
        let c = Rgb {
            r: 255,
            g: 184,
            b: 108,
        };
        assert_eq!(buf.rgba(c, 0.5), "rgba(255,184,108,0.500)");
        assert_eq!(buf.rgba(c, 2.0), "rgba(255,184,108,1.000)");
        assert_eq!(buf.rgba(Rgb::default(), -1.0), "rgba(0,0,0,0.000)");
        assert_eq!(buf.rgba(c, f32::NAN), "rgba(255,184,108,1.000)");
    }

    /// Canvas takes the colour as a string, so an unparseable one is not an
    /// error — it is silently ignored and the previous style stays. The buffer
    /// must therefore never be able to emit one.
    #[test]
    fn a_non_finite_alpha_never_reaches_the_canvas_as_nan() {
        let mut buf = ColorBuf::new();
        let c = Rgb::default();
        for a in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let written = buf.rgba(c, a);
            assert!(
                !written.contains("NaN") && !written.contains("inf"),
                "alpha {a} was written as `{written}`"
            );
        }
        // and the longest form still fits the fixed buffer
        let white = Rgb {
            r: u8::MAX,
            g: u8::MAX,
            b: u8::MAX,
        };
        assert_eq!(buf.rgba(white, 1.0).len(), 23);
    }

    #[test]
    fn nearest_wins_and_the_floor_widens_a_small_target() {
        // Two targets, both in range: the nearer one wins.
        let candidates = [(0_usize, 0.0_f32, 0.0_f32, 30.0_f32), (1, 10.0, 0.0, 30.0)];
        assert_eq!(nearest(candidates, 9.0, 0.0, 0.0), Some(1));
        assert_eq!(nearest(candidates, 1.0, 0.0, 0.0), Some(0));
        // A target smaller than the floor is still hittable out to the floor.
        let tiny = [(7_usize, 0.0_f32, 0.0_f32, 4.0_f32)];
        assert_eq!(nearest(tiny, 12.0, 0.0, 0.0), None);
        assert_eq!(nearest(tiny, 12.0, 0.0, 22.0), Some(7));
        // Nothing in reach picks nothing. A miss must not become a guess.
        assert_eq!(nearest(tiny, 400.0, 0.0, 22.0), None);
    }

    #[test]
    fn a_dash_pattern_is_continuous_across_a_polyline() {
        // One run of 30 at 2-on/4-off draws 5 pieces: 0-2, 6-8, 12-14, 18-20, 24-26.
        let mut pieces = Vec::new();
        let phase = dash_segments((0.0, 0.0), (30.0, 0.0), 2.0, 4.0, 0.0, |p, q| {
            pieces.push((p.0, q.0));
        });
        assert_eq!(
            pieces,
            vec![
                (0.0, 2.0),
                (6.0, 8.0),
                (12.0, 14.0),
                (18.0, 20.0),
                (24.0, 26.0)
            ]
        );
        assert!((phase - 0.0).abs() < 1e-4, "30 is five whole cycles");

        // Splitting the same run at a vertex must ink exactly the same span of
        // the line — a dash straddling the vertex is drawn as two touching
        // pieces, not restarted. This is what a flattened curve relies on.
        let mut split: Vec<(f32, f32)> = Vec::new();
        let mid = dash_segments((0.0, 0.0), (13.0, 0.0), 2.0, 4.0, 0.0, |p, q| {
            split.push((p.0, q.0));
        });
        dash_segments((13.0, 0.0), (30.0, 0.0), 2.0, 4.0, mid, |p, q| {
            split.push((p.0, q.0));
        });
        let mut merged: Vec<(f32, f32)> = Vec::new();
        for (s, e) in split {
            match merged.last_mut() {
                Some(last) if (last.1 - s).abs() < 1e-3 => last.1 = e,
                _ => merged.push((s, e)),
            }
        }
        assert_eq!(
            merged.len(),
            pieces.len(),
            "a vertex must not restart the pattern"
        );
        for (got, want) in merged.iter().zip(&pieces) {
            assert!(
                (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
                "{got:?} != {want:?}"
            );
        }
    }

    #[test]
    fn a_degenerate_run_draws_nothing_and_terminates() {
        let mut hit = 0;
        for (a, b) in [
            ((0.0_f32, 0.0_f32), (0.0_f32, 0.0_f32)),
            ((0.0, 0.0), (f32::NAN, 0.0)),
            ((0.0, 0.0), (f32::INFINITY, 0.0)),
        ] {
            dash_segments(a, b, 2.0, 4.0, 0.0, |_, _| hit += 1);
        }
        assert_eq!(hit, 0);
        // A pattern with no "on" length cannot draw, and must not spin.
        dash_segments((0.0, 0.0), (50.0, 0.0), 0.0, 4.0, 0.0, |_, _| hit += 1);
        assert_eq!(hit, 0);
    }

    #[test]
    fn a_wheel_notch_zooms_the_same_way_on_every_scene() {
        // Up is in, down is out, and a flat wheel is not a zoom in reverse.
        assert!(wheel_zoom(-120.0) > 1.0);
        assert!(wheel_zoom(120.0) < 1.0);
        assert_eq!(wheel_zoom(0.0), ZOOM_OUT);
        // A notch in and a notch out must not drift the zoom.
        let round_trip = wheel_zoom(-1.0) * wheel_zoom(1.0);
        assert!((round_trip - 1.0).abs() < 0.01, "{round_trip}");
    }

    #[test]
    fn a_gesture_is_a_click_only_after_a_press_that_did_not_travel() {
        let mut g = Gesture::new();
        // A release with no press is not a click.
        assert!(!g.release());
        // A press and a still release is.
        g.press(10.0, 10.0);
        assert!(g.is_dragging());
        assert!(g.release());
        assert!(!g.is_dragging());
        // A press that travelled past the slop is a drag.
        g.press(10.0, 10.0);
        assert_eq!(g.drag(14.0, 14.0), Some((4.0, 4.0)));
        assert!(!g.release(), "8px of travel is a drag, not a click");
        // Movement with no button down is a hover.
        assert_eq!(g.drag(20.0, 20.0), None);
        // An abandoned gesture never resolves as a click.
        g.press(10.0, 10.0);
        g.abandon();
        assert!(!g.release());
    }
}
