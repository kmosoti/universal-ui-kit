//! Browser wiring for the relief: canvas sizing, the animation frame, pointer
//! camera control, and picking.
//!
//! The mechanics — the listener registry, the frame chain, the visibility
//! probe, the backing store, the drag/click arbiter — are [`crate::surface`],
//! shared with the plane's driver. What is left here is the part that knows it
//! is drawing a relief.
//!
//! This lived in the gallery route until the crate's `web-sys` dependency made
//! that unnecessary, and the split cost the composite its teardown: the route's
//! driver leaked its scene, its listeners and its frame chain on every unmount,
//! because a `PaintList` borrowing label text out of the scene cannot be owned
//! beside it. [`super::paint::Label`] removed the borrow; everything this driver
//! installs is now removed when it is dropped.

use std::cell::RefCell;
use std::rc::Rc;

use ui_protocol::corpus::BodyKind;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{HtmlCanvasElement, HtmlElement, PointerEvent, WheelEvent};

use crate::iso::{Camera, Dirty};
use crate::surface::{self, Frames, Gesture, Listeners};

use super::paint::PaintList;
use super::painter::{Painter, PainterError};
use super::relief::{Relief, Scratch, Shot, View};
use super::{CANVAS_ID, STAGE_ID};

/// Why a relief could not be attached to the document.
///
/// Every one of these was a silent `return` in the route's mount, which is a
/// black stage with nothing logged. A mount that cannot happen has to say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountError {
    NoWindow,
    NoStage,
    NoCanvas,
    NoContext,
    /// The painter could not be built: a token the composite paints with is
    /// missing from the theme, or its halo sprite could not be rasterised.
    Painter(PainterError),
}

impl core::fmt::Display for MountError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            MountError::NoWindow => write!(f, "no window to mount in"),
            MountError::NoStage => {
                write!(f, "the stage element `{STAGE_ID}` is not in the document")
            }
            MountError::NoCanvas => write!(f, "the canvas `{CANVAS_ID}` is not in the document"),
            MountError::NoContext => write!(f, "the canvas has no 2d context"),
            MountError::Painter(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for MountError {}

struct State {
    /// Owned, not leaked: the driver drops it with everything else.
    relief: Rc<Relief>,
    cam: Camera,
    dirty: Dirty,
    view: View,
    scratch: Scratch,
    list: PaintList,
    painter: Painter,
    /// Drag-versus-click arbitration for the pointer.
    gesture: Gesture,
    started: f64,
    /// The scene clock the last drawn frame ran on, in seconds. A reveal has to
    /// start from a time the renderer will recognise, and only the frame loop
    /// knows what that time is.
    clock: f32,
    on_select: Rc<dyn Fn(Option<usize>)>,
}

/// A mounted relief. Dropping it removes every listener and stops the frame loop.
pub struct Driver {
    state: Rc<RefCell<State>>,
    /// Declared before the listeners so the queued frame is cancelled first.
    _frames: Frames,
    _listeners: Listeners,
}

impl Driver {
    /// Attach to the composite's stage and start the frame loop.
    ///
    /// # Errors
    /// [`MountError`] if the stage is not in the document, the canvas has no 2d
    /// context, or the theme is missing a token the painter needs.
    pub fn mount(
        relief: Rc<Relief>,
        animate: bool,
        on_select: Rc<dyn Fn(Option<usize>)>,
    ) -> Result<Self, MountError> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or(MountError::NoWindow)?;
        let stage: HtmlElement = document
            .get_element_by_id(STAGE_ID)
            .and_then(|e| e.dyn_into().ok())
            .ok_or(MountError::NoStage)?;
        let canvas: HtmlCanvasElement = document
            .get_element_by_id(CANVAS_ID)
            .and_then(|e| e.dyn_into().ok())
            .ok_or(MountError::NoCanvas)?;
        let ctx = surface::context_2d(&canvas).ok_or(MountError::NoContext)?;
        let painter = Painter::new(ctx, &stage).map_err(MountError::Painter)?;

        let state = Rc::new(RefCell::new(State {
            relief,
            cam: Camera::reset(),
            dirty: Dirty::new(),
            view: View {
                animate,
                ..View::default()
            },
            scratch: Scratch::new(),
            list: PaintList::new(),
            painter,
            gesture: Gesture::new(),
            started: 0.0,
            clock: 0.0,
            on_select,
        }));

        resize(&canvas, &stage, &state);
        let listeners = install_listeners(&canvas, &stage, &state);
        let frames = start_frames(&canvas, &stage, &state);
        Ok(Self {
            state,
            _frames: frames,
            _listeners: listeners,
        })
    }

    /// Set the anchored body from outside (the reader, or a relation link).
    pub fn select(&self, body: Option<usize>) {
        let mut state = self.state.borrow_mut();
        if state.view.selected != body {
            state.view.selected = body;
            state.dirty.mark();
        }
    }

    /// Set the kind filter from the chips.
    ///
    /// A filter change is a reveal: the kinds that survive it condense out of
    /// the plate again rather than being left standing. The reveal is timed
    /// from the clock the last frame ran on, which is the only time value the
    /// renderer shares with this side of the driver.
    pub fn filter(&self, kind: Option<BodyKind>) {
        let mut state = self.state.borrow_mut();
        if state.view.filter != kind {
            state.view.filter = kind;
            state.view.reveal_at = state.clock;
            state.dirty.mark();
        }
    }

    /// Turn ambient motion on or off. With it off the loop draws only on change.
    pub fn set_animate(&self, animate: bool) {
        let mut state = self.state.borrow_mut();
        state.view.animate = animate;
        state.dirty.mark();
    }
}

/// Re-read the stage size and rebuild the canvas backing store.
///
/// The stage is measured, not the canvas: the canvas stretches to fill it, so
/// its own box is whatever it was last set to.
fn resize(canvas: &HtmlCanvasElement, stage: &HtmlElement, state: &Rc<RefCell<State>>) {
    let backing = surface::fit_canvas(
        canvas,
        f64::from(stage.client_width()),
        f64::from(stage.client_height()),
    );
    let mut state = state.borrow_mut();
    state.painter.set_scale(backing.dpr, backing.w, backing.h);
    state.dirty.mark();
}

fn install_listeners(
    canvas: &HtmlCanvasElement,
    stage: &HtmlElement,
    state: &Rc<RefCell<State>>,
) -> Listeners {
    let mut listeners = Listeners::new();

    listeners.on_pointer(stage, "pointerdown", {
        let state = Rc::clone(state);
        let stage = stage.clone();
        move |ev: PointerEvent| {
            state
                .borrow_mut()
                .gesture
                .press(ev.client_x() as f32, ev.client_y() as f32);
            // Capturing keeps a rotate alive when the pointer leaves the stage.
            // The plane instead clears its hover on `pointerleave`; the two are
            // per-scene choices over the same shared arbiter.
            let _ = stage.set_pointer_capture(ev.pointer_id());
        }
    });

    listeners.on_pointer(stage, "pointermove", {
        let state = Rc::clone(state);
        let stage = stage.clone();
        move |ev: PointerEvent| {
            let mut s = state.borrow_mut();
            let (cx, cy) = (ev.client_x() as f32, ev.client_y() as f32);
            if let Some((dx, dy)) = s.gesture.drag(cx, cy) {
                s.cam.rotate(dx, dy);
                s.dirty.mark();
                return;
            }
            let (x, y) = surface::local_point(&stage, cx, cy);
            let hit = s.scratch.pick(x, y);
            if hit != s.view.hovered {
                s.view.hovered = hit;
                s.dirty.mark();
                let _ = stage
                    .dataset()
                    .set("picking", if hit.is_some() { "true" } else { "false" });
            }
        }
    });

    let end = {
        let state = Rc::clone(state);
        let stage = stage.clone();
        move |ev: PointerEvent| {
            let mut s = state.borrow_mut();
            if !s.gesture.release() {
                return;
            }
            let (x, y) = surface::local_point(&stage, ev.client_x() as f32, ev.client_y() as f32);
            let hit = s.scratch.pick(x, y);
            s.view.selected = hit;
            s.dirty.mark();
            let notify = Rc::clone(&s.on_select);
            drop(s);
            notify(hit);
        }
    };
    listeners.on_pointer(stage, "pointerup", end.clone());
    listeners.on_pointer(stage, "pointercancel", end);

    // `passive: false` or the browser refuses `preventDefault` and a wheel over
    // the plate scrolls the page instead of zooming it.
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    listeners.on_with_options(stage, "wheel", &options, {
        let state = Rc::clone(state);
        move |value: JsValue| {
            let Ok(ev) = value.dyn_into::<WheelEvent>() else {
                return;
            };
            ev.prevent_default();
            let mut s = state.borrow_mut();
            s.cam.scale(surface::wheel_zoom(ev.delta_y()));
            s.dirty.mark();
        }
    });

    listeners.on(stage, "dblclick", {
        let state = Rc::clone(state);
        move |_value: JsValue| {
            let mut s = state.borrow_mut();
            s.cam = Camera::reset();
            s.dirty.mark();
        }
    });

    // Live resize. Registered on `window`, and removed from `window` on drop —
    // a window listener taken off the stage is never removed at all, which is
    // exactly how this one used to outlive the scene it was resizing.
    if let Some(window) = web_sys::window() {
        listeners.on(&window, "resize", {
            let canvas = canvas.clone();
            let stage = stage.clone();
            let state = Rc::clone(state);
            move |_value: JsValue| resize(&canvas, &stage, &state)
        });
    }

    listeners
}

fn start_frames(
    canvas: &HtmlCanvasElement,
    stage: &HtmlElement,
    state: &Rc<RefCell<State>>,
) -> Frames {
    let state = Rc::clone(state);
    let stage = stage.clone();
    let canvas = canvas.clone();
    Frames::start(move |ts: f64| {
        let mut d = state.borrow_mut();
        // Idle costs nothing: with animation off and no change owed, the frame
        // would be rejected inside `frame` anyway — skip it here, before the
        // visibility probe forces a layout read.
        if !d.view.animate && !d.dirty.is_marked() {
            return;
        }
        // A drawing frame first checks the box it is about to draw into. The
        // window `resize` listener cannot see a layout change (the reader
        // panel growing reflows the stage without any window event), and a
        // backing store fitted to the old box draws every frame stretched.
        // Only frames that were going to draw pay for this read. The shared
        // threshold applies the fit floor, so a stage under MIN_SIDE settles
        // instead of reallocating its backing store on every frame.
        if surface::drifted(
            d.painter.width(),
            d.painter.height(),
            stage.client_width(),
            stage.client_height(),
        ) {
            drop(d);
            resize(&canvas, &stage, &state);
            d = state.borrow_mut();
        }
        if d.started == 0.0 {
            d.started = ts;
        }
        let vis = surface::visibility(&stage);
        // Animation is itself a change, so a moving scene keeps its own flag lit.
        if d.view.animate && vis.should_draw() {
            d.dirty.mark();
        }
        let t = ((ts - d.started) / 1000.0) as f32;
        d.clock = t;
        let shot = Shot::new(d.cam, d.painter.width(), d.painter.height(), t);
        // View state reaches the driver by being pushed in, never by the frame
        // peeking a signal the route owns: a queued frame that outlives the
        // route's scope would be reading a dropped signal, and `wasm32` is
        // `panic = "abort"`.
        let State {
            relief,
            dirty,
            view,
            scratch,
            list,
            painter,
            ..
        } = &mut *d;
        if relief.frame(&shot, view, dirty, vis, scratch, list) {
            painter.paint(relief, list);
        }
    })
}
