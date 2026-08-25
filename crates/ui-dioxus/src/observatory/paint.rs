//! The frame buffer the relief renderer fills and a canvas driver walks.
//!
//! `crates/ui-dioxus` has no web bindings — the crate does not depend on
//! `web-sys`, and its manifest belongs to another silo — so the relief renderer
//! computes a frame as data and the route module paints it. That split is also
//! why the renderer is testable on the host: a frame is a value you can assert
//! about, not a sequence of side effects on a context you have to mock.
//!
//! Allocation discipline: [`PaintList::begin`] clears without releasing, so
//! after the first frame the ops vector never grows again and a frame costs no
//! heap traffic. `Op` is `Copy` and *names* its label text rather than owning
//! it, so no string is built per frame either.

/// A colour, named. Never a literal — the value lives in `tokens.json`, and the
/// painter resolves the name against the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub token: &'static str,
    pub alpha: f32,
}

impl Ink {
    #[must_use]
    pub const fn new(token: &'static str, alpha: f32) -> Self {
        Ink { token, alpha }
    }

    #[must_use]
    pub fn faded(self, factor: f32) -> Self {
        Ink {
            token: self.token,
            alpha: self.alpha * factor,
        }
    }
}

/// The text of a label, named rather than borrowed.
///
/// This used to be a `&'a str` taken straight out of the corpus, which tied the
/// whole frame buffer to the scene's lifetime. A driver cannot own both a scene
/// and a buffer borrowing from it, so the observatory's driver leaked a full
/// clone of the scene per mount to make the borrow `'static` — and a leaked
/// scene is a driver that can never be dropped, which is why its listeners and
/// its frame loop could not be torn down either. Naming the text costs one
/// match at paint time and buys back the whole teardown path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// Stage furniture — a gauge mark. Named by the composite's own table, so
    /// it is already `'static`.
    Mark(&'static str),
    /// A body's id, resolved against the relief when the frame is painted.
    Body(usize),
}

/// One drawing instruction, in screen space. Projection has already happened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// The plate itself: four projected corners.
    Plate {
        corners: [(f32, f32); 4],
        fill: Ink,
        edge: Ink,
    },
    /// A straight run — a grid line, a stem, a gauge axis, a tick.
    Line {
        a: (f32, f32),
        b: (f32, f32),
        ink: Ink,
        width: f32,
        dashed: bool,
    },
    /// A typed relation, bowed downward so two relations between the same pair
    /// stay distinguishable.
    Curve {
        a: (f32, f32),
        ctrl: (f32, f32),
        b: (f32, f32),
        ink: Ink,
        width: f32,
        dashed: bool,
    },
    /// A stroked ellipse: an invariant ring, or a stem's shadow when filled.
    Ellipse {
        c: (f32, f32),
        rx: f32,
        ry: f32,
        ink: Ink,
        width: f32,
        filled: bool,
    },
    /// A filled body top.
    Disc { c: (f32, f32), r: f32, ink: Ink },
    /// A soft halo. The painter caches its gradient; the renderer never builds one.
    Glow { c: (f32, f32), r: f32, ink: Ink },
    /// A survey marker.
    Diamond { c: (f32, f32), half: f32, ink: Ink },
    /// A body in the fog: located, typed, not made out.
    Fogged { c: (f32, f32), half: f32, ink: Ink },
    /// The fog band across the plate at the hypothesis line.
    Band { y: f32, height: f32, ink: Ink },
    /// A label, named against the corpus. Never allocated per frame.
    Text {
        at: (f32, f32),
        text: Label,
        ink: Ink,
        size: f32,
        emphatic: bool,
    },
}

/// One frame's worth of drawing, in back-to-front order.
#[derive(Debug, Default)]
pub struct PaintList {
    ops: Vec<Op>,
    /// Highest op count any frame has needed, so growth is observable in a test.
    high_water: usize,
}

impl PaintList {
    #[must_use]
    pub fn new() -> Self {
        PaintList {
            ops: Vec::new(),
            high_water: 0,
        }
    }

    /// Start a frame. Keeps the buffer's capacity, so a steady scene allocates
    /// nothing after the first frame.
    pub fn begin(&mut self) {
        self.ops.clear();
    }

    pub fn push(&mut self, op: Op) {
        self.ops.push(op);
        if self.ops.len() > self.high_water {
            self.high_water = self.ops.len();
        }
    }

    #[must_use]
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.ops.capacity()
    }

    #[must_use]
    pub fn high_water(&self) -> usize {
        self.high_water
    }
}
