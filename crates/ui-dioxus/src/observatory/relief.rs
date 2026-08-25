//! The relief renderer.
//!
//! Composes a frame from two inputs that never meet: a [`Plot`] table computed
//! from structure alone, and an [`Altitude`] table computed from confidence
//! alone. They are combined here, at the last possible moment, by handing both
//! to [`Camera::project`] — which is the only place in the composite where a
//! position and a height are in scope at once.
//!
//! Nothing here allocates once warmed: [`Scratch`] and [`PaintList`] are owned
//! by the caller and cleared, not rebuilt, and the renderer runs only when
//! [`Dirty::take`] says a redraw is owed and [`Visibility`] says the surface is
//! on screen.

use ui_protocol::corpus::{BodyKind, Confidence, Direction, KnowledgeCorpus, Relation};

use crate::iso::{Camera, Dirty, Visibility};

use super::altitude::{Altitude, CEILING, GAUGE_MARKS};
use super::field::Field;
use super::paint::{Ink, Label, Op, PaintList};
use super::structure::{PLATE, Plot, Structure, ring_slot};

// Stage furniture, named against `tokens.json`. No value is written here.
/// "The lifted panel" — the plate is a surface the bodies stand on.
const PLATE_FILL: &str = "surface-1";
/// "The only border colour" — the plate's edge and its grid are both borders.
const PLATE_EDGE: &str = "line";
const GRID: &str = "line";
/// The gauge and the fog are supporting information, not bodies.
const GAUGE: &str = "muted";
const FOG: &str = "muted";
/// "Body copy, headings, metric values" — a label on the plate is type.
const LABEL: &str = "text";
/// A beacon is self-lit: its core is the near-white primary type colour.
const BEACON_CORE: &str = "text";
/// "The page floor. Everything composites over it" — a shadow is the floor
/// showing through.
const SHADOW: &str = "surface-0";

/// Opacity of anything the current selection does not touch. Dim, not gone:
/// the plate keeps its shape so a filter never looks like data loss.
const DIMMED: f32 = 0.08;
/// Grid lines are drawn at these world coordinates on both axes.
const GRID_LINES: [f32; 5] = [-200.0, -100.0, 0.0, 100.0, 200.0];
/// Chords per grid line. A grid line is a polyline so the field can displace
/// it; ten chords across 620 world units is one vertex every 62 units, which is
/// short enough that a wavelength of 340 draws as a curve and not a zigzag.
const GRID_CHORDS: usize = 10;
/// Screen width of one grid chord. The renderer tags its grid with this so a
/// test can find the grid among every other straight run in the frame.
const GRID_WIDTH: f32 = 0.7;
/// Height of the fog band in screen pixels at rest, and how far its centre sits
/// below the hypothesis line it reads.
const FOG_HEIGHT: f32 = 60.0;
const FOG_DROP: f32 = 4.0;
/// The fog band's ink at rest, and the fraction of itself the condensation term
/// adds to its height and its ink.
const FOG_ALPHA: f32 = 0.09;
const FOG_BREATH: f32 = 0.22;
/// How far below the body it bounds the first ring sits, and the gap between
/// stacked rings, both in world units.
const RING_DROP: f32 = 10.0;
const RING_GAP: f32 = 9.0;
/// A ring is never drawn below this height, so a ring on a body in the fog is
/// still a band around a stem and not a mark on the plate.
const RING_FLOOR: f32 = 6.0;
/// Screen width of a ring, as a multiple of its host's drawn radius. The height
/// is not a constant: it is projected, so the ring lies in the plate.
const RING_SPAN: f32 = 2.5;
/// How far the gauge stands off the corner of the plate.
const GAUGE_STANDOFF: f32 = 30.0;
/// Padding around a body's drawn radius when picking. A ring is picked at its
/// rim, so the reach cannot be widened to the plane's 22px floor without a rim
/// swallowing the body top it is stacked on — this stays a per-scene constant
/// over the shared scan.
const PICK_SLOP: f32 = 8.0;

/// What the viewer is currently pointing at and filtering by. Pure view state:
/// it changes what is lit, never where anything stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub selected: Option<usize>,
    pub hovered: Option<usize>,
    pub filter: Option<BodyKind>,
    /// Draw the breathing shimmer, the field, and the travelling relation
    /// sparks. Off, the scene is exactly still.
    pub animate: bool,
    /// The value of `Shot::t` at which the current reveal began. Bodies that
    /// pass the filter rise out of the plate from here. Zero is mount, which is
    /// why a fresh scene condenses rather than appearing.
    pub reveal_at: f32,
    /// Label everything, or only the bodies that carry the plate.
    pub label_all: bool,
}

/// Camera, viewport, and clock for one frame. Grouped because every drawing
/// pass needs all four and none of them mean anything apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub cam: Camera,
    pub w: f32,
    pub h: f32,
    /// Seconds since the scene was mounted. The renderer holds no clock of its
    /// own, so it has no duration to hardcode.
    pub t: f32,
}

impl Shot {
    #[must_use]
    pub fn new(cam: Camera, w: f32, h: f32, t: f32) -> Self {
        Shot { cam, w, h, t }
    }
}

/// One pickable body top, in screen space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

/// Per-frame working memory, owned by the caller so it is allocated once.
#[derive(Debug, Default)]
pub struct Scratch {
    order: Vec<usize>,
    hits: Vec<Hit>,
}

impl Scratch {
    #[must_use]
    pub fn new() -> Self {
        Scratch {
            order: Vec::new(),
            hits: Vec::new(),
        }
    }

    /// The body under `(x, y)`, if any. Nearest wins; only lit bodies are
    /// pickable, so a filtered-out body cannot be selected by accident.
    #[must_use]
    pub fn pick(&self, x: f32, y: f32) -> Option<usize> {
        crate::surface::nearest(
            self.hits
                .iter()
                .map(|h| (h.index, h.x, h.y, h.r + PICK_SLOP)),
            x,
            y,
            0.0,
        )
    }

    #[must_use]
    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.order.capacity() + self.hits.capacity()
    }
}

/// A corpus resolved into a relief: plotted, raised, and ready to draw.
///
/// Built once. A camera move, a selection, a filter — none of them rebuild it,
/// because none of them change structure or evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct Relief {
    corpus: KnowledgeCorpus,
    plots: Vec<Plot>,
    altitudes: Vec<Altitude>,
    confidences: Vec<Confidence>,
    ring_slots: Vec<u8>,
    hosts: Vec<Option<usize>>,
    loads: Vec<usize>,
    /// The plate's field, timed from `tokens.json` once, here, so no drawing
    /// pass reads the theme and no frame carries a duration of its own.
    field: Field,
}

impl Relief {
    /// Resolve a corpus into a relief.
    ///
    /// The two tables are computed in separate statements from separate inputs.
    /// `Plot::table` is handed a [`Structure`], which has no status accessor;
    /// `Altitude::of` is handed a [`Confidence`], which has no coordinates. The
    /// separation is enforced by the types, not by this comment.
    #[must_use]
    pub fn resolve(corpus: KnowledgeCorpus) -> Self {
        let structure = Structure::of(&corpus);
        let plots = Plot::table(&structure);

        let confidences = corpus.confidences();
        let altitudes = confidences.iter().copied().map(Altitude::of).collect();

        let n = corpus.bodies().len();
        let ring_slots = (0..n).map(|i| ring_slot(&structure, i)).collect();
        let hosts = (0..n).map(|i| structure.host_of(i)).collect();
        let loads = (0..n).map(|i| structure.structural_load(i)).collect();

        Relief {
            corpus,
            plots,
            altitudes,
            confidences,
            ring_slots,
            hosts,
            loads,
            field: Field::default(),
        }
    }

    /// The plate's field. Exposed so a test can time against the same tokens
    /// the renderer does rather than restating them.
    #[must_use]
    pub fn field(&self) -> Field {
        self.field
    }

    #[must_use]
    pub fn corpus(&self) -> &KnowledgeCorpus {
        &self.corpus
    }

    #[must_use]
    pub fn plot(&self, i: usize) -> Plot {
        self.plots[i]
    }

    #[must_use]
    pub fn altitude(&self, i: usize) -> Altitude {
        self.altitudes[i]
    }

    #[must_use]
    pub fn confidence(&self, i: usize) -> Confidence {
        self.confidences[i]
    }

    #[must_use]
    pub fn structural_load(&self, i: usize) -> usize {
        self.loads[i]
    }

    /// The text a [`Label::Body`] names, or `None` for an index no body
    /// answers to. A stale index in a frame must not panic the painter.
    #[must_use]
    pub fn label(&self, i: usize) -> Option<&str> {
        self.corpus.bodies().get(i).map(|b| b.id.as_str())
    }

    #[must_use]
    pub fn host(&self, i: usize) -> Option<usize> {
        self.hosts[i]
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.corpus.bodies().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.corpus.bodies().is_empty()
    }

    /// How many bodies sit below the hypothesis line.
    #[must_use]
    pub fn in_fog(&self) -> usize {
        (0..self.len()).filter(|&i| self.is_fogged(i)).count()
    }

    fn is_fogged(&self, i: usize) -> bool {
        !self.corpus.bodies()[i].kind.is_ring() && self.confidences[i].in_fog()
    }

    /// Is `i` lit by the current anchor? A body is lit when nothing is
    /// anchored, when it *is* the anchor, when a typed relation joins it to the
    /// anchor, or when it is the stem the anchor is stacked on.
    fn is_lit(&self, i: usize, view: &View) -> bool {
        let Some(anchor) = view.selected.or(view.hovered) else {
            return true;
        };
        // A stale index — a selection carried over a corpus swap, say — names no
        // body, so it anchors nothing and everything stays lit. Indexing on it
        // would panic, and this crate has no business panicking on view state.
        if anchor >= self.len() {
            return true;
        }
        if i == anchor || self.hosts[anchor] == Some(i) || self.hosts[i] == Some(anchor) {
            return true;
        }
        self.corpus.links(anchor).iter().any(|l| l.other == i)
    }

    fn is_on(&self, i: usize, view: &View) -> bool {
        if let Some(k) = view.filter
            && self.corpus.bodies()[i].kind != k
        {
            return false;
        }
        self.is_lit(i, view)
    }

    /// Draw one frame, but only if one is owed and the surface is worth drawing.
    /// Returns whether anything was written to `out`.
    ///
    /// This is the whole of the idle contract: a still, visible observatory
    /// costs one boolean read per animation tick.
    pub fn frame(
        &self,
        shot: &Shot,
        view: &View,
        dirty: &mut Dirty,
        vis: Visibility,
        scratch: &mut Scratch,
        out: &mut PaintList,
    ) -> bool {
        if !vis.should_draw() {
            // Deliberately does not consume the flag: whatever changed while
            // the surface was dormant is still owed when it comes back.
            return false;
        }
        if !dirty.take() {
            return false;
        }
        self.draw(shot, view, scratch, out);
        true
    }

    /// Compose a frame unconditionally. Split out from [`Relief::frame`] so a
    /// test can render without staging a `Dirty`.
    pub fn draw(&self, shot: &Shot, view: &View, scratch: &mut Scratch, out: &mut PaintList) {
        out.begin();
        scratch.hits.clear();
        self.plate(shot, view, out);
        self.gauge(shot, out);
        self.relations(shot, view, out);
        self.bodies(shot, view, scratch, out);
        self.fog_band(shot, view, out);
    }

    fn plate(&self, shot: &Shot, view: &View, out: &mut PaintList) {
        let (cam, w, h) = (&shot.cam, shot.w, shot.h);
        let corners = [
            cam.project(-PLATE, -PLATE, 0.0, w, h),
            cam.project(PLATE, -PLATE, 0.0, w, h),
            cam.project(PLATE, PLATE, 0.0, w, h),
            cam.project(-PLATE, PLATE, 0.0, w, h),
        ];
        out.push(Op::Plate {
            corners,
            fill: Ink::new(PLATE_FILL, 0.60),
            edge: Ink::new(PLATE_EDGE, 0.25),
        });
        // The grid is where the plate stops being a backdrop. Each line is a
        // polyline of `GRID_CHORDS` chords, displaced vertically by the field,
        // so the surface bends under the bodies instead of sitting flat behind
        // them.
        //
        // A still plate draws one chord a line. With `animate` off every vertex
        // takes the same zero, projection is linear in the world coordinates,
        // and all eleven vertices land on one straight screen segment, so the
        // ten chords are the flat grid drawn ten times over. That cost 90 ops a
        // frame on the one path where the reader has asked for less: reduced
        // motion, where a hover or a selection still owes a redraw.
        let ink = Ink::new(GRID, 0.07);
        let lift = |x: f32, y: f32| {
            if view.animate {
                self.field.swell(x, y, shot.t)
            } else {
                0.0
            }
        };
        let chords = if view.animate { GRID_CHORDS } else { 1 };
        let span = 2.0 * PLATE / chords as f32;
        for v in GRID_LINES {
            let mut along_y = cam.project(v, -PLATE, lift(v, -PLATE), w, h);
            let mut along_x = cam.project(-PLATE, v, lift(-PLATE, v), w, h);
            for step in 1..=chords {
                let u = -PLATE + span * step as f32;
                let next_y = cam.project(v, u, lift(v, u), w, h);
                out.push(Op::Line {
                    a: along_y,
                    b: next_y,
                    ink,
                    width: GRID_WIDTH,
                    dashed: false,
                });
                along_y = next_y;
                let next_x = cam.project(u, v, lift(u, v), w, h);
                out.push(Op::Line {
                    a: along_x,
                    b: next_x,
                    ink,
                    width: GRID_WIDTH,
                    dashed: false,
                });
                along_x = next_x;
            }
        }
    }

    /// The calibrated altitude gauge. It is calibrated because its ticks are
    /// the epistemic statuses themselves, at the exact heights the bodies use —
    /// not decorative gradations.
    fn gauge(&self, shot: &Shot, out: &mut PaintList) {
        let (cam, w, h) = (&shot.cam, shot.w, shot.h);
        let gx = -PLATE - GAUGE_STANDOFF;
        let gy = PLATE + 20.0;
        let ink = Ink::new(GAUGE, 0.40);
        out.push(Op::Line {
            a: cam.project(gx, gy, 0.0, w, h),
            b: cam.project(gx, gy, CEILING, w, h),
            ink,
            width: 1.0,
            dashed: false,
        });
        for (name, fraction) in GAUGE_MARKS {
            let (x, y) = cam.project(gx, gy, fraction * CEILING, w, h);
            out.push(Op::Line {
                a: (x - 3.0, y),
                b: (x + 3.0, y),
                ink,
                width: 1.0,
                dashed: false,
            });
            out.push(Op::Text {
                at: (x + 7.0, y + 3.0),
                text: Label::Mark(name),
                ink: Ink::new(GAUGE, 0.70),
                size: 7.5,
                emphatic: false,
            });
        }
    }

    fn relations(&self, shot: &Shot, view: &View, out: &mut PaintList) {
        let t = shot.t;
        for (ei, edge) in self.corpus.edges().iter().enumerate() {
            let (a, b) = (edge.from, edge.to);
            // A ring is drawn on its host's stem, so a relation into a ring has
            // no run to draw — the stacking already says it.
            if self.corpus.bodies()[a].kind.is_ring() || self.corpus.bodies()[b].kind.is_ring() {
                continue;
            }
            let pa = self.top(&shot.cam, a, shot.w, shot.h, t, view);
            let pb = self.top(&shot.cam, b, shot.w, shot.h, t, view);
            let on = self.is_lit(a, view) && self.is_lit(b, view);
            let ink = Ink::new(
                edge.rel.color_token(),
                if on { 0.35 } else { DIMMED * 0.75 },
            );
            let ctrl = ((pa.0 + pb.0) * 0.5, pa.1.max(pb.1) + 10.0);
            out.push(Op::Curve {
                a: pa,
                ctrl,
                b: pb,
                ink,
                width: if on { 1.5 } else { 1.0 },
                dashed: edge.rel.is_dashed(),
            });
            if view.animate && on {
                // A spark travelling the curve, so a live relation reads as a
                // direction rather than a wire.
                let u = (t * 0.14 + ei as f32 * 0.13).fract();
                let iu = 1.0 - u;
                let qx = iu * iu * pa.0 + 2.0 * iu * u * ctrl.0 + u * u * pb.0;
                let qy = iu * iu * pa.1 + 2.0 * iu * u * ctrl.1 + u * u * pb.1;
                let glow = (u * core::f32::consts::PI).sin();
                out.push(Op::Disc {
                    c: (qx, qy),
                    r: 1.9 * glow + 0.3,
                    ink: Ink::new(edge.rel.color_token(), 0.8 * glow),
                });
            }
        }
    }

    /// Does body `i` pass the current filter? This, not lighting, is what
    /// starts a rise: a chip narrows the plate to one kind, and the kind that
    /// survives condenses out of the field again. A selection only dims.
    fn revealed(&self, i: usize, view: &View) -> bool {
        view.filter
            .is_none_or(|k| self.corpus.bodies()[i].kind == k)
    }

    /// The height of body `i`'s stem this frame, in world units.
    ///
    /// This is the one function that holds a plot and an altitude at the same
    /// time. With animation off it is the stored altitude and nothing else.
    /// With it on the body breathes, and while a reveal is still running the
    /// height is interpolated from the field's own surface at that spot up to
    /// the altitude confidence buys, so a body arrives out of the plate rather
    /// than at full height. A settled rise returns 1.0 and the field drops out
    /// of the expression completely.
    fn stem_z(&self, i: usize, t: f32, view: &View) -> f32 {
        if !view.animate {
            return self.altitudes[i].z();
        }
        let p = self.plots[i];
        let settled = self.altitudes[i].shimmer(t, p.x() * 0.05);
        if !self.revealed(i, view) {
            return settled;
        }
        let risen = self.field.rise(t - view.reveal_at, i);
        if risen >= 1.0 {
            return settled;
        }
        let surface = self.field.swell(p.x(), p.y(), t);
        surface + (settled - surface) * risen
    }

    /// The projected top of body `i`: its plot and its stem height, handed to
    /// the frozen camera and nowhere else.
    fn top(&self, cam: &Camera, i: usize, w: f32, h: f32, t: f32, view: &View) -> (f32, f32) {
        let p = self.plots[i];
        cam.project(p.x(), p.y(), self.stem_z(i, t, view), w, h)
    }

    /// The screen semi-axes of a world circle of radius one lying flat in the
    /// plate plane, measured by projecting the plate's own two axes.
    ///
    /// A ring is a circle on the plate. Drawing it with a fixed height-to-width
    /// ratio makes it a circle on some *other* plane, which is right at exactly
    /// one camera tilt and wrong at the rest of the range, and the ring then
    /// reads as hovering at an angle the grid underneath it does not have.
    /// Measuring instead of assuming costs two extra projections per ring and
    /// no allocation, and it cannot drift from `Camera::project`, because it
    /// *is* `Camera::project`.
    ///
    /// `Camera::project` is affine in `(x, y, z)`, so this reading is the same
    /// at every point on the plate and it is taken once per frame.
    fn plate_circle(cam: &Camera, w: f32, h: f32) -> (f32, f32) {
        let o = cam.project(0.0, 0.0, 0.0, w, h);
        let ex = cam.project(1.0, 0.0, 0.0, w, h);
        let ey = cam.project(0.0, 1.0, 0.0, w, h);
        let (ax, ay) = (ex.0 - o.0, ex.1 - o.1);
        let (bx, by) = (ey.0 - o.0, ey.1 - o.1);
        // The two projected axes are the ellipse's own axes rotated by the
        // azimuth, and the ellipse stays screen-aligned under that rotation, so
        // each semi-axis is the length of the corresponding component pair.
        ((ax * ax + bx * bx).sqrt(), (ay * ay + by * by).sqrt())
    }

    fn bodies(&self, shot: &Shot, view: &View, scratch: &mut Scratch, out: &mut PaintList) {
        let (cam, w, h, t) = (&shot.cam, shot.w, shot.h, shot.t);
        // Depth order: far bodies first, so near stems overlap them. Sorted by
        // the camera-rotated depth of the *plot* — position again, never height.
        scratch.order.clear();
        scratch
            .order
            .extend((0..self.len()).filter(|&i| !self.corpus.bodies()[i].kind.is_ring()));
        // How much a circle lying in the plate is squashed on screen. One
        // reading serves every ring in the frame.
        let (unit_x, unit_y) = Self::plate_circle(cam, w, h);
        let foreshortening = unit_y / unit_x;
        let depth = |p: Plot| cam.depth(p.x(), p.y());
        // `sort_unstable_by` is in-place at every size; the stable sort takes a
        // heap buffer once the slice outgrows its stack scratch, which would be
        // a per-frame allocation on a large corpus. The index tie-break makes
        // the comparator a total order, so an unstable sort is still exactly
        // reproducible frame to frame.
        scratch.order.sort_unstable_by(|&m, &n| {
            depth(self.plots[m])
                .partial_cmp(&depth(self.plots[n]))
                .unwrap_or(core::cmp::Ordering::Equal)
                .then(m.cmp(&n))
        });

        for oi in 0..scratch.order.len() {
            let i = scratch.order[oi];
            let body = &self.corpus.bodies()[i];
            let p = self.plots[i];
            let on = self.is_on(i, view);
            let conf = self.confidences[i].get();
            let fogged = self.is_fogged(i);
            let base = cam.project(p.x(), p.y(), 0.0, w, h);
            let stem = self.stem_z(i, t, view);
            let top = cam.project(p.x(), p.y(), stem, w, h);
            let token = body.kind.color_token();
            let alpha = if on {
                if fogged { 0.55 } else { 0.5 + conf * 0.5 }
            } else {
                DIMMED
            };

            // A far light is outside the survey: no stem is planted for it.
            if body.kind != BodyKind::Source {
                out.push(Op::Ellipse {
                    c: base,
                    rx: p.r() * 1.8 * cam.zoom,
                    ry: p.r() * 0.8 * cam.zoom,
                    ink: Ink::new(SHADOW, if on { 0.42 } else { 0.10 }),
                    width: 0.0,
                    filled: true,
                });
                // The light-stem. Its length *is* the confidence; there is no
                // other quantity in this call.
                out.push(Op::Line {
                    a: base,
                    b: top,
                    ink: Ink::new(token, if on { 0.16 + conf * 0.25 } else { 0.04 }),
                    width: 1.4,
                    dashed: false,
                });
            }

            // Invariant rings, stacked down the stem below the body they bound.
            for j in 0..self.len() {
                if self.corpus.bodies()[j].kind != BodyKind::Invariant || self.hosts[j] != Some(i) {
                    continue;
                }
                // The stack hangs off the host's *drawn* height, not its stored
                // altitude. Reading the stored one left the host floating on
                // its shimmer while its rings stood still, and a stack that
                // detaches from the stem it belongs to is the whole reason the
                // rings read as broken.
                let stack = stem - RING_DROP - f32::from(self.ring_slots[j]) * RING_GAP;
                let z = stack.max(RING_FLOOR);
                let rq = cam.project(p.x(), p.y(), z, w, h);
                let picked = view.selected == Some(j) || view.hovered == Some(j);
                // A ring is judged on its own terms. Tying it to `on` — its
                // host's state — meant that filtering to rings dimmed every host
                // and so made every ring unpickable: the chip became a dead end.
                let ring_on = self.is_on(j, view);
                // A band around the stem, lying in the plate. Its width is the
                // design's; its height is measured off the camera, so the ring
                // foreshortens with the grid at every tilt instead of at one.
                let rx = p.r() * RING_SPAN * cam.zoom;
                let ry = rx * foreshortening;
                out.push(Op::Ellipse {
                    c: rq,
                    rx,
                    ry,
                    ink: Ink::new(
                        BodyKind::Invariant.color_token(),
                        if ring_on {
                            if picked { 0.95 } else { 0.55 }
                        } else {
                            DIMMED
                        },
                    ),
                    width: if picked { 1.8 } else { 1.0 },
                    filled: false,
                });
                // A ring is picked at its rim, where it is actually visible.
                if ring_on {
                    scratch.hits.push(Hit {
                        index: j,
                        x: rq.0 + rx,
                        y: rq.1,
                        r: 7.0,
                    });
                }
            }

            out.push(Op::Glow {
                c: top,
                r: p.r() * 4.5 * cam.zoom,
                ink: Ink::new(token, 0.32 * alpha),
            });

            if fogged {
                out.push(Op::Fogged {
                    c: top,
                    half: p.r() * 2.0 * cam.zoom,
                    ink: Ink::new(token, alpha),
                });
            } else if body.kind == BodyKind::Experiment {
                out.push(Op::Diamond {
                    c: top,
                    half: p.r() * 1.5 * cam.zoom,
                    ink: Ink::new(token, alpha),
                });
            } else {
                out.push(Op::Disc {
                    c: top,
                    r: p.r() * cam.zoom,
                    ink: Ink::new(
                        if body.kind == BodyKind::Theory {
                            BEACON_CORE
                        } else {
                            token
                        },
                        alpha,
                    ),
                });
            }

            if view.selected == Some(i) {
                let pulse = if view.animate {
                    (t * 2.4).sin() * 2.0
                } else {
                    0.0
                };
                out.push(Op::Ellipse {
                    c: top,
                    rx: p.r() * 2.6 * cam.zoom + pulse,
                    ry: p.r() * 2.6 * cam.zoom + pulse,
                    ink: Ink::new(token, 0.5),
                    width: 1.2,
                    filled: false,
                });
            }

            let carries_the_plate = matches!(body.kind, BodyKind::Theory | BodyKind::Hypothesis)
                || conf >= Confidence::of(ui_protocol::corpus::EpistemicStatus::Plausible).get();
            let labelled = on
                && (view.label_all
                    || view.selected == Some(i)
                    || view.hovered == Some(i)
                    || carries_the_plate);
            if labelled {
                out.push(Op::Text {
                    at: (top.0 + p.r() * cam.zoom + 5.0, top.1 - 4.0),
                    text: Label::Body(i),
                    ink: Ink::new(LABEL, 0.45 + conf * 0.4),
                    size: 8.0,
                    emphatic: body.kind == BodyKind::Theory,
                });
            }

            if on {
                scratch.hits.push(Hit {
                    index: i,
                    x: top.0,
                    y: top.1,
                    r: (p.r() * 2.0 * cam.zoom).max(8.0),
                });
            }
        }
    }

    /// The band that holds what is located but not yet made out. It is drawn at
    /// the hypothesis line, so the fog is a *reading of the gauge* and not a
    /// separate decoration that could drift out of agreement with it.
    fn fog_band(&self, shot: &Shot, view: &View, out: &mut PaintList) {
        let (_, line) = shot
            .cam
            .project(0.0, 0.0, Altitude::hypothesis_line(), shot.w, shot.h);
        // The line stays exactly where the gauge puts it. What the field
        // changes is how much has gathered there: the layer thickens and darkens
        // on the swell and thins between, around a centre that does not move.
        let gathered = if view.animate {
            self.field.condensation(shot.t)
        } else {
            0.0
        };
        let height = FOG_HEIGHT * (1.0 + FOG_BREATH * gathered);
        out.push(Op::Band {
            y: line + FOG_DROP - height * 0.5,
            height,
            ink: Ink::new(FOG, FOG_ALPHA * (1.0 + FOG_BREATH * gathered)),
        });
    }

    /// Relations out of `i`, grouped for the reader panel. Allocates — the
    /// reader is a DOM panel that rebuilds on selection, not a frame path.
    #[must_use]
    pub fn walk(&self, i: usize) -> Vec<(Relation, Direction, usize)> {
        let mut out: Vec<(Relation, Direction, usize)> = self
            .corpus
            .links(i)
            .iter()
            .map(|l| (l.rel, l.dir, l.other))
            .collect();
        out.sort_by_key(|(rel, dir, other)| (*dir == Direction::In, *rel, *other));
        out
    }
}
