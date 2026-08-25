//! Browser wiring for the plane: canvas sizing, the animation frame, pointer
//! camera control, and picking.
//!
//! The mechanics — the listener registry, the frame chain, the visibility
//! probe, the backing store, the drag/click arbiter — are [`crate::surface`],
//! shared with the observatory's driver. What is left here is the part that
//! knows it is drawing a plane: which handler moves which camera, and what a
//! click on a node means.
//!
//! Everything this driver installs is removed when it is dropped, so a route
//! change leaves nothing running.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{HtmlCanvasElement, PointerEvent, WheelEvent};

use crate::iso::Camera;
use crate::surface::{self, Frames, Gesture, Listeners};

use super::Focus;
use super::palette::{Palette, Rates};
use super::render::{NodePlane, RenderError, ViewState};
use super::scene::Scene;

struct State {
    plane: NodePlane,
    scene: Rc<Scene>,
    camera: Camera,
    view: ViewState,
    /// Drag-versus-click arbitration for the pointer.
    gesture: Gesture,
    /// Timestamp of the first frame, so `t` starts at zero.
    origin_ms: f64,
    animate: bool,
    css_w: f32,
    css_h: f32,
    on_select: Rc<dyn Fn(Focus)>,
}

/// A mounted plane. Dropping it removes every listener and stops the frame loop.
pub struct Driver {
    state: Rc<RefCell<State>>,
    /// Declared before the listeners so the queued frame is cancelled first.
    _frames: Frames,
    _listeners: Listeners,
}

impl Driver {
    /// Attach to a canvas and start the frame loop.
    ///
    /// # Errors
    /// If the canvas has no 2d context or the halo sprites cannot be built.
    pub fn mount(
        canvas: HtmlCanvasElement,
        scene: Rc<Scene>,
        palette: Palette,
        rates: Rates,
        animate: bool,
        on_select: Rc<dyn Fn(Focus)>,
    ) -> Result<Self, RenderError> {
        let plane = NodePlane::new(&canvas, &scene, palette, rates)?;
        let state = Rc::new(RefCell::new(State {
            plane,
            scene,
            camera: Camera::reset(),
            view: ViewState::default(),
            gesture: Gesture::new(),
            origin_ms: 0.0,
            animate,
            css_w: 0.0,
            css_h: 0.0,
            on_select,
        }));

        resize(&canvas, &state);
        let listeners = install_listeners(&canvas, &state);
        let frames = start_frames(&canvas, &state);
        Ok(Self {
            state,
            _frames: frames,
            _listeners: listeners,
        })
    }

    /// Set focus from outside — the fleet roster, the deck roster, or Escape.
    pub fn focus(&self, focus: Focus) {
        let mut state = self.state.borrow_mut();
        state.view.focus = focus;
        state.plane.mark();
    }

    /// Set the status filter from the HUD.
    pub fn filter(&self, status: Option<super::scene::RunStatus>) {
        let mut state = self.state.borrow_mut();
        state.view.filter = status;
        state.plane.mark();
    }

    /// Turn ambient motion on or off. With it off the loop draws only on change.
    pub fn set_animate(&self, animate: bool) {
        let mut state = self.state.borrow_mut();
        state.animate = animate;
        state.plane.mark();
    }
}

/// Re-read the element size and rebuild the backing store.
///
/// A free function rather than a method because the window `resize` listener
/// has to call it too, and it holds only the canvas and the state.
fn resize(canvas: &HtmlCanvasElement, state: &Rc<RefCell<State>>) {
    let rect = canvas.get_bounding_client_rect();
    let backing = surface::fit_canvas(canvas, rect.width(), rect.height());
    let mut state = state.borrow_mut();
    state.css_w = backing.w;
    state.css_h = backing.h;
    state.plane.mark();
    drop(state);
    // Sizing the backing store resets the context, so the device-pixel
    // transform is re-applied here — on resize, and never per frame.
    if let Some(ctx) = surface::context_2d(canvas) {
        let _ = ctx.set_transform(
            f64::from(backing.dpr),
            0.0,
            0.0,
            f64::from(backing.dpr),
            0.0,
            0.0,
        );
    }
}

/// The drift threshold now lives in `surface`, where the observatory driver
/// is its second caller. The tests below stay here: they pinned the two
/// defects (sub-pixel refits, the fit-floor mismatch) that shaped it.
pub use crate::surface::drifted;

fn install_listeners(canvas: &HtmlCanvasElement, state: &Rc<RefCell<State>>) -> Listeners {
    let mut listeners = Listeners::new();

    listeners.on_pointer(canvas, "pointerdown", {
        let state = Rc::clone(state);
        move |ev: PointerEvent| {
            state
                .borrow_mut()
                .gesture
                .press(ev.client_x() as f32, ev.client_y() as f32);
        }
    });

    listeners.on_pointer(canvas, "pointermove", {
        let state = Rc::clone(state);
        let canvas = canvas.clone();
        move |ev: PointerEvent| {
            let mut s = state.borrow_mut();
            let (cx, cy) = (ev.client_x() as f32, ev.client_y() as f32);
            if let Some((dx, dy)) = s.gesture.drag(cx, cy) {
                s.camera.rotate(dx, dy);
                s.plane.mark();
            } else {
                let (lx, ly) = surface::local_point(&canvas, cx, cy);
                // Hover lights a neighbourhood, so only a lit node can be
                // hovered. A dimmed node is still pickable (a click on one
                // walks to its deck) but hovering it must not relight the
                // frame the viewer just dimmed. The scan runs over the lit
                // set, not over everything with a lit filter after: nearest
                // takes an argmin, and a dimmed node closer to the pointer
                // than a lit one would swallow the hover instead of yielding.
                let hovered = s.plane.pick_lit(lx, ly);
                if hovered != s.view.hovered {
                    s.view.hovered = hovered;
                    s.plane.mark();
                }
            }
        }
    });

    let end = {
        let state = Rc::clone(state);
        let canvas = canvas.clone();
        move |ev: PointerEvent| {
            let mut s = state.borrow_mut();
            if !s.gesture.release() {
                return;
            }
            let (lx, ly) =
                surface::local_point(&canvas, ev.client_x() as f32, ev.client_y() as f32);
            // A node sits on its plate, so a node always wins over the plate
            // under it; a plate hit with no node is the deck itself. A hit on
            // a node the frame dimmed is a request for that node's deck, which
            // is why the deck index and the lit flag travel with the hit. The
            // rule itself is `Focus::from_pick`, which a host test can reach.
            let node = s
                .plane
                .pick(lx, ly)
                .map(|i| (i, s.scene.nodes[i].deck, s.plane.lit_hit(i)));
            let hit = Focus::from_pick(node, s.plane.pick_deck(lx, ly));
            s.view.focus = hit;
            s.plane.mark();
            let notify = Rc::clone(&s.on_select);
            drop(s);
            notify(hit);
        }
    };
    listeners.on_pointer(canvas, "pointerup", end.clone());
    listeners.on_pointer(canvas, "pointercancel", end);

    // The plane clears its hover when the pointer leaves. The observatory
    // instead captures the pointer so a drag survives leaving the stage; the
    // two are per-scene choices over the same shared arbiter, not duplicates.
    listeners.on_pointer(canvas, "pointerleave", {
        let state = Rc::clone(state);
        move |_ev: PointerEvent| {
            let mut s = state.borrow_mut();
            s.gesture.abandon();
            if s.view.hovered.is_some() {
                s.view.hovered = None;
                s.plane.mark();
            }
        }
    });

    listeners.on(canvas, "wheel", {
        let state = Rc::clone(state);
        move |value: JsValue| {
            let Ok(ev) = value.dyn_into::<WheelEvent>() else {
                return;
            };
            ev.prevent_default();
            let mut s = state.borrow_mut();
            s.camera.scale(surface::wheel_zoom(ev.delta_y()));
            s.plane.mark();
        }
    });

    listeners.on(canvas, "dblclick", {
        let state = Rc::clone(state);
        move |_value: JsValue| {
            let mut s = state.borrow_mut();
            s.camera = Camera::reset();
            s.plane.mark();
        }
    });

    // Live resize. Registered on `window`, and removed from `window` on drop —
    // a window listener taken off the canvas is never removed at all.
    if let Some(window) = web_sys::window() {
        listeners.on(&window, "resize", {
            let canvas = canvas.clone();
            let state = Rc::clone(state);
            move |_value: JsValue| resize(&canvas, &state)
        });
    }

    listeners
}

fn start_frames(canvas: &HtmlCanvasElement, state: &Rc<RefCell<State>>) -> Frames {
    let state = Rc::clone(state);
    let canvas = canvas.clone();
    Frames::start(move |ms: f64| {
        let mut s = state.borrow_mut();
        // Idle costs nothing: with animation off and no change owed, the frame
        // would be rejected inside `draw` anyway — skip it here, before the
        // visibility probe forces a layout read.
        if !s.animate && !s.plane.owes_frame() {
            return;
        }
        // A drawing frame first checks the box it is about to draw into. The
        // window `resize` listener cannot see a *layout* change — the roster
        // opening reflows the page without any window event — and a backing
        // store fitted to the old box draws every frame stretched. Only frames
        // that were going to draw pay for this read.
        if drifted(
            s.css_w,
            s.css_h,
            canvas.client_width(),
            canvas.client_height(),
        ) {
            drop(s);
            resize(&canvas, &state);
            s = state.borrow_mut();
        }
        if s.origin_ms == 0.0 {
            s.origin_ms = ms;
        }
        let t = ((ms - s.origin_ms) / 1000.0) as f32;
        let visibility = surface::visibility(&canvas);
        let (view, camera, w, h, animate) = (s.view, s.camera, s.css_w, s.css_h, s.animate);
        let scene = Rc::clone(&s.scene);
        s.plane
            .draw(&scene, &view, &camera, visibility, w, h, t, animate);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The driver's own source, so the guard below reads what ships.
    const SOURCE: &str = include_str!("driver.rs");

    #[test]
    fn drift_ignores_sub_pixel_and_catches_a_layout_change() {
        // Fitted exactly: no refit.
        assert!(!drifted(880.0, 560.0, 880, 560));
        // Rounding noise between a fractional fit and an integer client box.
        assert!(!drifted(880.4, 559.6, 880, 560));
        // A panel changed the layout by a pixel or more on either axis.
        assert!(drifted(880.0, 560.0, 880, 559));
        assert!(drifted(880.0, 560.0, 879, 560));
        assert!(drifted(880.0, 896.0, 880, 641));
        // A canvas that has never been fitted starts at zero and drifts.
        assert!(drifted(0.0, 0.0, 880, 560));
    }

    /// A phone-width stage fits to `surface::MIN_SIDE` and its client box stays
    /// under it, so the fitted size never equals the box. Without the floor in
    /// `drifted` the frame loop refits every frame at that width, and a refit
    /// reallocates the backing store and blanks the canvas mid-animation.
    #[test]
    fn a_box_under_the_fit_floor_settles_instead_of_refitting_every_frame() {
        let floor = surface::MIN_SIDE as f32;
        // 288 CSS px wide, which is a 320px phone once the shell has padding.
        assert!(!drifted(floor, 480.0, 288, 480));
        assert!(!drifted(floor, floor, 200, 120));
        // A real change at that size is still caught.
        assert!(drifted(floor, floor, 200, 500));
    }

    /// Continuity through a refit. `resize` rebuilds the backing store and
    /// marks a redraw; it must not touch the camera or the frame origin, or
    /// opening a panel would snap the scene back to its reset angle and
    /// restart every bob and swing from phase zero.
    ///
    /// A source guard rather than a behaviour test: `State` needs a live
    /// canvas to exist, so the host cannot call `resize`. The browser probe in
    /// the silo report measures the same thing on the running page.
    #[test]
    fn a_refit_does_not_touch_the_camera_or_the_frame_origin() {
        let start = SOURCE
            .find("fn resize(canvas: &HtmlCanvasElement")
            .expect("resize is still the refit path");
        let body = &SOURCE[start..];
        let end = body
            .find("\n}\n")
            .expect("resize has a body that ends at column zero");
        let body = &body[..end];
        for forbidden in ["camera", "origin_ms", "Camera::reset"] {
            assert!(
                !body.contains(forbidden),
                "resize touches `{forbidden}`; a refit would jump the scene"
            );
        }
        // The guard is worthless if it is reading the wrong function.
        assert!(body.contains("fit_canvas"), "resize no longer refits");
    }
}
