//! Where a stem is planted.
//!
//! Everything in this file may see structure — kind, relations, host, load —
//! and nothing in it can see an epistemic status or a confidence. That is not a
//! convention. [`Structure`] is a view over the corpus that has no accessor for
//! either, and the corpus reference it wraps is sealed inside the private
//! `view` module below, so the plotting code in this file cannot reach past the
//! accessors to find one. A layout routine that reached for a status would not
//! compile.
//!
//! The rule this enforces:
//!
//! > Structure sets position. Confidence sets altitude. The two never mix.
//!
//! Evidence arriving re-renders a body. It cannot move where the stem is planted,
//! because the value that moved is not reachable from here.

use ui_protocol::corpus::BodyKind;

pub use view::Structure;

/// The seal.
///
/// [`Structure`] holds the whole corpus, statuses included — it has to, because
/// `host_of` and `structural_load` are corpus queries. A private field is not
/// enough to keep evidence away from layout: Rust privacy is module-scoped, so
/// anything written in the *same file* as `Structure` could reach through it and
/// read a status without widening one public signature.
///
/// So the field is sealed in a module of its own, and [`Plot::table`] is written
/// outside it. Layout sees the eight structural accessors below and nothing
/// else. Reaching for evidence from a plotting routine is now a compile error,
/// not a code-review question.
mod view {
    use ui_protocol::corpus::{BodyKind, KnowledgeCorpus, Link};

    /// A structure-only view of a corpus.
    ///
    /// Deliberately missing: `status`, `confidence`, `altitude`, and any way to
    /// reach the corpus that would carry them. Adding one is a contract change,
    /// and it can only be made here.
    #[derive(Clone, Copy)]
    pub struct Structure<'a> {
        corpus: &'a KnowledgeCorpus,
    }

    impl<'a> Structure<'a> {
        #[must_use]
        pub fn of(corpus: &'a KnowledgeCorpus) -> Self {
            Structure { corpus }
        }

        #[must_use]
        pub fn len(&self) -> usize {
            self.corpus.bodies().len()
        }

        #[must_use]
        pub fn is_empty(&self) -> bool {
            self.corpus.bodies().is_empty()
        }

        #[must_use]
        pub fn kind(&self, i: usize) -> BodyKind {
            self.corpus.bodies()[i].kind
        }

        #[must_use]
        pub fn id(&self, i: usize) -> &'a str {
            self.corpus.bodies()[i].id.as_str()
        }

        #[must_use]
        pub fn links(&self, i: usize) -> &'a [Link] {
            self.corpus.links(i)
        }

        #[must_use]
        pub fn host_of(&self, i: usize) -> Option<usize> {
            self.corpus.host_of(i)
        }

        #[must_use]
        pub fn structural_load(&self, i: usize) -> usize {
            self.corpus.structural_load(i)
        }
    }
}

/// Where a body's stem meets the plate, in world units on the plate.
///
/// Fields are private and there is exactly one constructor, [`Plot::table`],
/// which takes a [`Structure`]. A `Plot` cannot be built from anything else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    x: f32,
    y: f32,
    /// Body radius on screen, in world units. Size is structural: it says how
    /// large a thing is in the survey, not how sure we are of it.
    r: f32,
}

/// Half-extent of the plate, in world units. The gauge and the grid share it.
pub const PLATE: f32 = 310.0;

/// Ring radii by structural tier, outward from the beacon.
const TIER_CLAIM: f32 = 140.0;
const TIER_HYPOTHESIS: f32 = 232.0;
const TIER_UNBOUND: f32 = 272.0;
const TIER_SOURCE: f32 = 430.0;
/// How far a mechanism is pushed past the hypothesis that implements it.
const MECHANISM_PUSH: f32 = 46.0;
/// How far a survey marker is set beside the hypothesis it tests.
const SURVEY_OFFSET: f32 = 62.0;
/// Angular spread applied to siblings sharing one host, in radians.
const SIBLING_SPREAD: f32 = 0.30;

const TAU: f32 = core::f32::consts::TAU;

impl Plot {
    #[must_use]
    pub fn x(self) -> f32 {
        self.x
    }

    #[must_use]
    pub fn y(self) -> f32 {
        self.y
    }

    #[must_use]
    pub fn r(self) -> f32 {
        self.r
    }

    /// Plant every stem. Deterministic: the same structure always yields the
    /// same table, so a redraw never shuffles the plate.
    ///
    /// A different corpus re-plots with no code change — the tiers are keyed on
    /// kind and on position within kind, never on any particular id.
    #[must_use]
    pub fn table(s: &Structure<'_>) -> Vec<Plot> {
        let n = s.len();
        let mut out = vec![
            Plot {
                x: 0.0,
                y: 0.0,
                r: 4.0
            };
            n
        ];

        // Ordinal of each body within its own kind, and the population of that
        // kind. Both are pure structure, and both are what a ring is spread on.
        let mut ordinal = vec![0usize; n];
        let mut population = [0usize; BodyKind::ALL.len()];
        for (i, ord) in ordinal.iter_mut().enumerate() {
            let slot = kind_slot(s.kind(i));
            *ord = population[slot];
            population[slot] += 1;
        }

        // Tier 1 — bodies that stand on their own ring.
        for i in 0..n {
            let kind = s.kind(i);
            let count = population[kind_slot(kind)].max(1);
            let phase = ring_phase(kind);
            let angle = phase + TAU * (ordinal[i] as f32) / (count as f32);
            let radius = match kind {
                BodyKind::Theory => {
                    if count == 1 {
                        0.0
                    } else {
                        52.0
                    }
                }
                BodyKind::Claim => TIER_CLAIM,
                BodyKind::Hypothesis => TIER_HYPOTHESIS,
                BodyKind::Source => TIER_SOURCE,
                // Placed against their host in the passes below.
                BodyKind::Mechanism | BodyKind::Experiment | BodyKind::Invariant => TIER_UNBOUND,
            };
            out[i] = Plot {
                x: radius * angle.cos(),
                y: radius * angle.sin(),
                r: radius_of(kind),
            };
        }

        // Tier 2 — mechanisms are pushed outward past the hypothesis that
        // implements them; siblings fan apart so two never share a stem.
        for i in 0..n {
            if s.kind(i) != BodyKind::Mechanism {
                continue;
            }
            let Some(host) = s.host_of(i) else { continue };
            let h = out[host];
            let base = h.y.atan2(h.x);
            let angle = base + SIBLING_SPREAD * sibling_index(s, i, host);
            let reach = (h.x * h.x + h.y * h.y).sqrt() + MECHANISM_PUSH;
            out[i].x = reach * angle.cos();
            out[i].y = reach * angle.sin();
        }

        // Tier 3 — survey markers sit beside what they test, and rings stack on
        // the very stem they bound, so they share its plot exactly.
        for i in 0..n {
            match s.kind(i) {
                BodyKind::Experiment => {
                    let Some(host) = s.host_of(i) else { continue };
                    let h = out[host];
                    let base = h.y.atan2(h.x);
                    let side = if sibling_index(s, i, host) >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
                    let angle = base + side * 0.62;
                    out[i].x = h.x + SURVEY_OFFSET * angle.cos();
                    out[i].y = h.y + SURVEY_OFFSET * angle.sin();
                }
                BodyKind::Invariant => {
                    let Some(host) = s.host_of(i) else { continue };
                    out[i].x = out[host].x;
                    out[i].y = out[host].y;
                    out[i].r = out[host].r;
                }
                _ => {}
            }
        }
        out
    }
}

/// How many rings are already stacked on this host below `i`. Structure only.
#[must_use]
pub fn ring_slot(s: &Structure<'_>, i: usize) -> u8 {
    let Some(host) = s.host_of(i) else { return 0 };
    let mut slot = 0u8;
    for j in 0..i {
        if s.kind(j) == BodyKind::Invariant && s.host_of(j) == Some(host) {
            slot = slot.saturating_add(1);
        }
    }
    slot
}

/// Signed fan position of `i` among the bodies of its kind sharing `host`:
/// 0, +1, -1, +2, -2, … so a host with many children stays symmetric.
fn sibling_index(s: &Structure<'_>, i: usize, host: usize) -> f32 {
    let kind = s.kind(i);
    let mut nth = 0usize;
    for j in 0..s.len() {
        if j == i {
            break;
        }
        if s.kind(j) == kind && s.host_of(j) == Some(host) {
            nth += 1;
        }
    }
    let step = nth.div_ceil(2) as f32;
    if nth.is_multiple_of(2) { step } else { -step }
}

fn kind_slot(kind: BodyKind) -> usize {
    match kind {
        BodyKind::Theory => 0,
        BodyKind::Claim => 1,
        BodyKind::Hypothesis => 2,
        BodyKind::Mechanism => 3,
        BodyKind::Invariant => 4,
        BodyKind::Experiment => 5,
        BodyKind::Source => 6,
    }
}

/// Each tier starts at its own angle so rings do not line up into spokes.
fn ring_phase(kind: BodyKind) -> f32 {
    match kind {
        BodyKind::Theory => 0.0,
        BodyKind::Claim => 0.30,
        BodyKind::Hypothesis => 0.95,
        BodyKind::Mechanism => 1.40,
        BodyKind::Invariant => 1.40,
        BodyKind::Experiment => 2.10,
        BodyKind::Source => 3.60,
    }
}

/// Body size, in world units. Structural: a theory is a large thing whether or
/// not it is well evidenced.
fn radius_of(kind: BodyKind) -> f32 {
    match kind {
        BodyKind::Theory => 6.0,
        BodyKind::Claim => 4.0,
        BodyKind::Hypothesis => 5.0,
        BodyKind::Mechanism => 3.2,
        BodyKind::Invariant => 3.2,
        BodyKind::Experiment => 2.6,
        BodyKind::Source => 3.0,
    }
}
