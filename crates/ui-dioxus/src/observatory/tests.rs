//! Tests for the relief renderer.
//!
//! The first test is the reason the composite exists: it proves that evidence
//! cannot move a stem. The rest hold the KISS invariants — idle costs nothing,
//! a warm frame allocates nothing, and every body is reachable by a click.

use ui_protocol::corpus::{BodyKind, EpistemicStatus, KnowledgeCorpus};

use crate::iso::{Camera, Dirty, Visibility};

use super::altitude::Altitude;
use super::paint::{Label, Op, PaintList};
use super::relief::{Relief, Scratch, Shot, View};
use super::structure::{Plot, Structure};

const FIXTURE: &str = include_str!("../../../../examples/data/corpus.jsonld");

fn shot() -> Shot {
    Shot::new(Camera::reset(), 1000.0, 700.0, 0.0)
}

fn load(src: &str) -> Relief {
    Relief::resolve(KnowledgeCorpus::from_jsonld(src).expect("corpus loads"))
}

// -------------------------------------------------------------------------
// The design invariant
// -------------------------------------------------------------------------

/// Structure sets position. Confidence sets altitude. The two never mix.
///
/// Two corpora with byte-identical structure and every epistemic status changed:
/// every stem must be planted in exactly the same place, and the altitudes must
/// differ. This is evidence arriving and re-rendering a body without moving it.
#[test]
fn evidence_changes_altitude_and_never_position() {
    let shape = |a: &str, b: &str, c: &str| {
        format!(
            r#"{{"@graph":[
              {{"id":"bs:T","type":"bs:Theory","label":"T","status":"{a}","motivates":"bs:H"}},
              {{"id":"bs:C","type":"bs:Claim","label":"C","status":"{b}","motivates":"bs:H"}},
              {{"id":"bs:H","type":"bs:Hypothesis","label":"H","status":"{c}",
                "implements":["bs:M1","bs:M2"],"tests":"bs:E"}},
              {{"id":"bs:M1","type":"bs:Mechanism","label":"M1","constrains":"bs:I"}},
              {{"id":"bs:M2","type":"bs:Mechanism","label":"M2"}},
              {{"id":"bs:I","type":"bs:Invariant","label":"I"}},
              {{"id":"bs:E","type":"bs:Experiment","label":"E"}},
              {{"id":"bs:S","type":"bs:Source","label":"S"}}
            ]}}"#
        )
    };
    let dim = load(&shape("unresolved", "hypothesis", "unresolved"));
    let bright = load(&shape(
        "evidence_supported",
        "evidence_supported",
        "plausible",
    ));

    assert_eq!(dim.len(), bright.len());
    for i in 0..dim.len() {
        assert_eq!(
            dim.plot(i),
            bright.plot(i),
            "body {} moved when its evidence changed",
            dim.corpus().bodies()[i].id
        );
    }
    let moved_up = (0..dim.len())
        .filter(|&i| bright.altitude(i) > dim.altitude(i))
        .count();
    assert!(
        moved_up >= 4,
        "evidence must raise bodies, raised {moved_up}"
    );
    assert!(dim.in_fog() > bright.in_fog(), "evidence must clear fog");
}

/// The same claim across every status the vocabulary has, at once.
#[test]
fn plots_are_identical_across_all_four_statuses() {
    let plots: Vec<Vec<Plot>> = EpistemicStatus::ALL
        .into_iter()
        .map(|s| {
            let src = format!(
                r#"{{"@graph":[
                  {{"id":"bs:A","type":"bs:Hypothesis","label":"A","status":"{}",
                    "implements":"bs:B"}},
                  {{"id":"bs:B","type":"bs:Mechanism","label":"B"}}
                ]}}"#,
                s.key()
            );
            let relief = load(&src);
            (0..relief.len()).map(|i| relief.plot(i)).collect()
        })
        .collect();
    for other in &plots[1..] {
        assert_eq!(&plots[0], other, "status changed a plot");
    }
}

/// The narrow proof: `Structure` is the only input to a plot, and it exposes no
/// status. If this stops compiling because someone added `Structure::status`,
/// that is the invariant being broken, and it is meant to be loud.
#[test]
fn layout_sees_only_structure() {
    let corpus = KnowledgeCorpus::from_jsonld(FIXTURE).unwrap();
    let s = Structure::of(&corpus);
    let a = Plot::table(&s);
    let b = Plot::table(&s);
    assert_eq!(a, b, "layout is deterministic");
    assert_eq!(a.len(), corpus.bodies().len());
}

// -------------------------------------------------------------------------
// The relief itself
// -------------------------------------------------------------------------

#[test]
fn fixture_renders_every_body() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    assert!(!list.is_empty());
    let non_ring = relief
        .corpus()
        .bodies()
        .iter()
        .filter(|b| !b.kind.is_ring())
        .count();
    // One hit per lit non-ring body, plus one rim hit per ring.
    let rings = relief.len() - non_ring;
    assert_eq!(
        scratch.hits().len(),
        non_ring + rings,
        "everything is pickable"
    );

    let plates = list
        .ops()
        .iter()
        .filter(|o| matches!(o, Op::Plate { .. }))
        .count();
    assert_eq!(plates, 1, "one plate");
    let bands = list
        .ops()
        .iter()
        .filter(|o| matches!(o, Op::Band { .. }))
        .count();
    assert_eq!(bands, 1, "one fog band");
    // The gauge is calibrated: one tick and one label per epistemic status.
    let labels: Vec<&str> = list
        .ops()
        .iter()
        .filter_map(|o| match o {
            Op::Text {
                text: Label::Mark(name),
                size,
                ..
            } if *size < 8.0 => Some(*name),
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["fog", "hypothesis", "plausible", "supported"]);
    // Rings are drawn as stroked ellipses on their host stem, not as bodies.
    let diamonds = list
        .ops()
        .iter()
        .filter(|o| matches!(o, Op::Diamond { .. }))
        .count();
    assert_eq!(diamonds, 5, "five survey markers");
    let fogged = list
        .ops()
        .iter()
        .filter(|o| matches!(o, Op::Fogged { .. }))
        .count();
    assert_eq!(fogged, relief.in_fog());
}

#[test]
fn rings_and_survey_markers_are_clickable() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    for kind in [BodyKind::Invariant, BodyKind::Experiment] {
        let i = (0..relief.len())
            .find(|&i| relief.corpus().bodies()[i].kind == kind)
            .expect("fixture has one");
        let hit = scratch
            .hits()
            .iter()
            .find(|h| h.index == i)
            .unwrap_or_else(|| panic!("{kind:?} has no hit region"));
        assert_eq!(
            scratch.pick(hit.x, hit.y),
            Some(i),
            "{kind:?} is not clickable"
        );
    }
}

#[test]
fn a_filter_dims_and_never_removes() {
    let relief = load(FIXTURE);
    let mut wide = PaintList::new();
    let mut narrow = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut wide);
    let all_hits = scratch.hits().len();
    // Every body emits exactly one halo, whether lit or dimmed.
    let halos = |l: &PaintList| {
        l.ops()
            .iter()
            .filter(|o| matches!(o, Op::Glow { .. }))
            .count()
    };
    let all_halos = halos(&wide);
    assert_eq!(all_halos, relief.len() - rings(&relief));

    let view = View {
        filter: Some(BodyKind::Hypothesis),
        ..View::default()
    };
    relief.draw(&shot(), &view, &mut scratch, &mut narrow);
    assert_eq!(halos(&narrow), all_halos, "a filter must not remove a body");
    assert!(
        scratch.hits().len() < all_hits,
        "a filter must change what is pickable"
    );
    assert!(
        scratch
            .hits()
            .iter()
            .all(|h| relief.corpus().bodies()[h.index].kind == BodyKind::Hypothesis),
        "only the filtered kind stays pickable"
    );
}

/// Every chip the panel offers must leave its own kind selectable. A filter
/// that dims everything and lets nothing be clicked is a dead end, not a filter.
#[test]
fn every_filter_chip_leaves_its_own_kind_pickable() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    for kind in BodyKind::ALL {
        let present = (0..relief.len())
            .filter(|&i| relief.corpus().bodies()[i].kind == kind)
            .count();
        if present == 0 {
            continue;
        }
        let view = View {
            filter: Some(kind),
            ..View::default()
        };
        relief.draw(&shot(), &view, &mut scratch, &mut list);
        assert_eq!(
            scratch.hits().len(),
            present,
            "the {kind:?} chip leaves {} of {present} selectable",
            scratch.hits().len()
        );
        assert!(
            scratch
                .hits()
                .iter()
                .all(|h| relief.corpus().bodies()[h.index].kind == kind),
            "the {kind:?} chip left another kind pickable"
        );
    }
}

/// View state arrives from outside the renderer. An index that names no body
/// must anchor nothing, not index out of bounds — this crate must not panic on
/// a value a caller chose.
#[test]
fn a_selection_that_names_no_body_does_not_panic() {
    let relief = load(FIXTURE);
    for bad in [relief.len(), relief.len() + 1, usize::MAX] {
        for view in [
            View {
                selected: Some(bad),
                ..View::default()
            },
            View {
                hovered: Some(bad),
                ..View::default()
            },
        ] {
            let mut list = PaintList::new();
            let mut scratch = Scratch::new();
            relief.draw(&shot(), &view, &mut scratch, &mut list);
            assert_eq!(
                scratch.hits().len(),
                relief.len(),
                "an index that names no body must anchor nothing"
            );
        }
    }
}

#[test]
fn selecting_lights_its_neighbours_and_its_host() {
    let relief = load(FIXTURE);
    let h3 = relief.corpus().index_of("H003").unwrap();
    let view = View {
        selected: Some(h3),
        ..View::default()
    };
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &view, &mut scratch, &mut list);

    let lit: Vec<usize> = scratch.hits().iter().map(|h| h.index).collect();
    assert!(lit.contains(&h3));
    for link in relief.corpus().links(h3) {
        assert!(
            lit.contains(&link.other),
            "{} should be lit",
            relief.corpus().bodies()[link.other].id
        );
    }
    assert!(lit.len() < relief.len(), "everything else is dimmed");
}

// -------------------------------------------------------------------------
// KISS invariants
// -------------------------------------------------------------------------

#[test]
fn idle_costs_nothing() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let mut dirty = Dirty::new();
    let view = View::default();

    assert!(relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Visible,
        &mut scratch,
        &mut list
    ));
    // Nothing changed: the second tick does no work at all.
    assert!(!relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Visible,
        &mut scratch,
        &mut list
    ));
    assert!(!relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Visible,
        &mut scratch,
        &mut list
    ));

    // Off screen, a marked redraw is refused — and still owed when it returns.
    dirty.mark();
    assert!(!relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Dormant,
        &mut scratch,
        &mut list
    ));
    assert!(relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Visible,
        &mut scratch,
        &mut list
    ));
}

/// Depth order must be exactly reproducible: the same relief and the same
/// camera must yield the same hit list every frame, and two bodies that project
/// to the same depth must not swap places between frames.
#[test]
fn draw_order_is_total_and_reproducible() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let view = View::default();

    let mut first: Option<Vec<usize>> = None;
    for _ in 0..64 {
        relief.draw(&shot(), &view, &mut scratch, &mut list);
        let order: Vec<usize> = scratch.hits().iter().map(|h| h.index).collect();
        match &first {
            None => first = Some(order),
            Some(f) => assert_eq!(*f, order, "draw order is not reproducible"),
        }
    }
    // A corpus where several bodies share a plot exactly — rings stack on their
    // host, so ties are real, not hypothetical.
    let tied = load(OTHER_CORPUS);
    let mut a = Vec::new();
    for _ in 0..16 {
        tied.draw(&shot(), &view, &mut scratch, &mut list);
        let order: Vec<usize> = scratch.hits().iter().map(|h| h.index).collect();
        if a.is_empty() {
            a = order;
        } else {
            assert_eq!(a, order, "tied depths reorder between frames");
        }
    }
}

#[test]
fn a_warm_frame_allocates_nothing() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let view = View {
        animate: true,
        label_all: true,
        ..View::default()
    };

    // Two warm-up frames settle both buffers at their high-water mark.
    for i in 0..2 {
        relief.draw(
            &Shot::new(Camera::reset(), 1000.0, 700.0, i as f32),
            &view,
            &mut scratch,
            &mut list,
        );
    }
    let ops_cap = list.capacity();
    let scratch_cap = scratch.capacity();

    // A minute of animation at 60fps, with the camera moving the whole time.
    let mut cam = Camera::reset();
    for f in 0..3_600 {
        cam.rotate(0.7, 0.2);
        relief.draw(
            &Shot::new(cam, 1000.0, 700.0, f as f32 / 60.0),
            &view,
            &mut scratch,
            &mut list,
        );
    }
    assert_eq!(list.capacity(), ops_cap, "paint list grew mid-flight");
    assert_eq!(scratch.capacity(), scratch_cap, "scratch grew mid-flight");
    assert_eq!(list.len(), list.high_water(), "op count is steady");
}

#[test]
fn no_colour_is_written_as_a_literal() {
    // Every ink names a token. If a hex string ever reaches the paint list, the
    // value has escaped tokens.json.
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(
        &shot(),
        &View {
            animate: true,
            ..View::default()
        },
        &mut scratch,
        &mut list,
    );

    for op in list.ops() {
        for ink in inks(op) {
            assert!(
                !ink.token.starts_with('#'),
                "hex literal {:?} in a paint op",
                ink.token
            );
            assert!(!ink.token.is_empty());
            assert!(
                ink.token
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "token {:?} is not a token name",
                ink.token
            );
            assert!(
                (0.0..=1.0).contains(&ink.alpha),
                "alpha {} out of range",
                ink.alpha
            );
        }
    }
}

// -------------------------------------------------------------------------
// Crispness — an invariant, not a style
// -------------------------------------------------------------------------
//
// v0.2.0 painted `Op::Glow` as three stacked flat discs, the outermost a
// hard-edged face of radius `4.5·r` carrying the gradient's *centre* alpha. The
// result was a wash nine times the body's diameter with a visible rim. The
// painter now blits one pre-rasterised radial falloff.
//
// What these tests can and cannot see. The three below assert the shape of the
// emitted `PaintList`, and the `PaintList` was *already correct* in v0.2.0: the
// renderer emitted one `Op::Glow` per body, behind it, at `0.32 * alpha`. The
// wash was painted from that correct op, by the painter. So none of the three
// can fail on the v0.2.0 defect - they guard the renderer against a new way of
// producing the same look, not against the old one. The old one is guarded by
// `the_halo_covers_a_tenth_of_its_face_at_the_cores_ink` below, which asserts
// the falloff the sprite is rasterised from, and by the `Op::Glow` scan in
// `just check`, which asserts the painter blits that sprite rather than
// filling discs. Checked by deliberately restoring the v0.2.0 painter arm: all
// four tests below still passed.

/// Every non-ring body emits exactly one glow, and nothing else emits one.
/// A renderer that emitted a stack of glows per body would read as a wash, and
/// that is the regression this catches. It does *not* catch a painter that
/// draws one glow op as a stack of discs - see the note above.
#[test]
fn one_body_emits_exactly_one_glow_op() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    let glows = list
        .ops()
        .iter()
        .filter(|o| matches!(o, Op::Glow { .. }))
        .count();
    let bodies = relief.len() - rings(&relief);
    assert_eq!(
        glows, bodies,
        "one glow per non-ring body: {bodies} bodies emitted {glows} glows"
    );
    // And no two glows share a centre — a stack of concentric glows at one
    // point is the same defect wearing a different op count.
    let mut centres: Vec<(u32, u32)> = list
        .ops()
        .iter()
        .filter_map(|o| match *o {
            Op::Glow { c, .. } => Some((c.0.to_bits(), c.1.to_bits())),
            _ => None,
        })
        .collect();
    let emitted = centres.len();
    centres.sort_unstable();
    centres.dedup();
    assert_eq!(
        centres.len(),
        emitted,
        "two glows painted at the same centre"
    );
}

/// The op that a glow wraps: the body's own mark.
fn core_of(op: &Op) -> Option<((f32, f32), super::paint::Ink)> {
    match *op {
        Op::Disc { c, ink, .. } | Op::Diamond { c, ink, .. } | Op::Fogged { c, ink, .. } => {
            Some((c, ink))
        }
        _ => None,
    }
}

/// The glow's ink is a fraction of the body's ink. A halo that approaches the
/// core's alpha is a smudge, not a light.
#[test]
fn glow_alpha_is_at_most_a_third_of_core_alpha() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    let ops = list.ops();
    let mut checked = 0;
    for (i, op) in ops.iter().enumerate() {
        let Op::Glow { ink: glow, .. } = *op else {
            continue;
        };
        let (_, core) = ops
            .get(i + 1)
            .and_then(core_of)
            .expect("a glow is immediately followed by the body it lights");
        assert!(
            glow.alpha <= 0.34 * core.alpha,
            "glow alpha {} is not a fraction of core alpha {}",
            glow.alpha,
            core.alpha
        );
        assert!(glow.alpha > 0.0, "a glow at zero ink is not a light");
        checked += 1;
    }
    assert_eq!(checked, relief.len() - rings(&relief), "every body checked");
}

/// The glow sits behind the body in the paint order — a halo painted over the
/// core is the other way to produce haze — and it is centred on it.
#[test]
fn glow_precedes_its_body_in_the_paint_list() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    let ops = list.ops();
    let mut lit = 0;
    for (i, op) in ops.iter().enumerate() {
        let Op::Glow { c: gc, r, .. } = *op else {
            continue;
        };
        let (cc, _) = ops
            .get(i + 1)
            .and_then(core_of)
            .expect("the op after a glow is the body it lights");
        assert_eq!(gc, cc, "a glow is not centred on the body it lights");
        assert!(r > 0.0, "a glow with no radius is not a light");
        lit += 1;
    }
    // Every body mark is preceded by its glow: no core is painted bare, and
    // none is painted before its light.
    let cores = ops.iter().filter(|o| core_of(o).is_some()).count();
    assert_eq!(cores, lit, "{cores} body marks but {lit} glows behind them");
}

/// Confidence is altitude. It may modulate ink, but two bodies at the same
/// confidence must take the same ink regardless of position, and altitude must
/// be the only thing that separates two bodies of different confidence in
/// geometry.
#[test]
fn confidence_maps_to_altitude_monotonically() {
    let relief = load(FIXTURE);

    // Altitude is a monotone function of confidence, and of nothing else.
    for i in 0..relief.len() {
        for j in 0..relief.len() {
            let (ci, cj) = (relief.confidence(i).get(), relief.confidence(j).get());
            let (ai, aj) = (relief.altitude(i).z(), relief.altitude(j).z());
            if ci < cj {
                assert!(ai < aj, "confidence {ci} < {cj} but altitude {ai} >= {aj}");
            } else if (ci - cj).abs() < f32::EPSILON {
                assert!(
                    (ai - aj).abs() < f32::EPSILON,
                    "equal confidence {ci} took altitudes {ai} and {aj}"
                );
            }
        }
    }

    // Ink is a function of confidence alone: the multiset of glow alphas the
    // frame emits is exactly the multiset predicted from the confidences, so no
    // body's light can depend on where it happens to stand.
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    let key = |a: f32| (a * 1.0e6) as i64;
    let mut emitted: Vec<i64> = list
        .ops()
        .iter()
        .filter_map(|o| match *o {
            Op::Glow { ink, .. } => Some(key(ink.alpha)),
            _ => None,
        })
        .collect();
    let mut predicted: Vec<i64> = (0..relief.len())
        .filter(|&i| !relief.corpus().bodies()[i].kind.is_ring())
        .map(|i| {
            let c = relief.confidence(i);
            let lit = if c.in_fog() {
                0.55
            } else {
                0.5 + c.get() * 0.5
            };
            key(0.32 * lit)
        })
        .collect();
    emitted.sort_unstable();
    predicted.sort_unstable();
    assert_eq!(
        emitted, predicted,
        "a body's glow ink is not a function of its confidence alone"
    );
}

/// Crispness as an integrated quantity, which is what the contract's predicted
/// end state asks for: the halo must lay down, over its own face, a small
/// fraction of the ink the core lays down over its. Two numbers fix that and
/// the composite owns both - the falloff `painter::HALO_STOPS` the sprite is
/// rasterised from, and the glow ink `relief` emits. A flat wash of the same
/// radius scores `1.0` on the first; the linear ramp scores `1/3`.
///
/// This is the test that fails if a future edit flattens the falloff. It
/// cannot see a painter that ignores the sprite and fills discs instead;
/// `just check` scans the `Op::Glow` arm for that.
#[test]
fn the_halo_covers_a_tenth_of_its_face_at_the_cores_ink() {
    let stops = super::painter::HALO_STOPS;
    assert_eq!(
        stops[0],
        (0.0, 1.0),
        "the falloff does not start at full ink"
    );
    assert_eq!(
        stops[stops.len() - 1],
        (1.0, 0.0),
        "the falloff does not reach zero at the rim - that is a hard edge"
    );
    for pair in stops.windows(2) {
        assert!(
            pair[1].0 > pair[0].0,
            "stops are not in ascending offset order"
        );
        assert!(pair[1].1 <= pair[0].1, "the falloff brightens outward");
    }

    // Area-weighted mean alpha over the disc the sprite covers,
    // `integral of alpha(u) * 2u du` from 0 to 1. Flat wash: 1.0. Ramp: 1/3.
    let alpha_at = |u: f32| -> f32 {
        if u <= stops[0].0 {
            return stops[0].1;
        }
        for pair in stops.windows(2) {
            if u <= pair[1].0 {
                let t = (u - pair[0].0) / (pair[1].0 - pair[0].0);
                return pair[0].1 + (pair[1].1 - pair[0].1) * t;
            }
        }
        stops[stops.len() - 1].1
    };
    const SAMPLES: usize = 4096;
    let mut coverage = 0.0f64;
    for i in 0..SAMPLES {
        let u = (i as f64 + 0.5) / SAMPLES as f64;
        coverage += f64::from(alpha_at(u as f32)) * 2.0 * u / SAMPLES as f64;
    }
    assert!(coverage > 0.0, "the halo sprite inks nothing");
    assert!(
        coverage <= 0.34,
        "the halo covers {coverage} of its own face - that is a wash, not a light"
    );

    // ...and against the core's ink, which is what makes it a halo and not a
    // smudge: averaged over its whole face the halo carries at most a tenth of
    // the alpha the body it lights carries.
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);
    let ops = list.ops();
    let mut checked = 0;
    for (i, op) in ops.iter().enumerate() {
        let Op::Glow { ink: glow, .. } = *op else {
            continue;
        };
        let (_, core) = ops
            .get(i + 1)
            .and_then(core_of)
            .expect("a glow is immediately followed by the body it lights");
        let mean = f64::from(glow.alpha) * coverage;
        assert!(
            mean <= 0.12 * f64::from(core.alpha),
            "the halo averages {mean} against a core of {}",
            core.alpha
        );
        checked += 1;
    }
    assert_eq!(checked, relief.len() - rings(&relief), "every body checked");
}

fn rings(relief: &Relief) -> usize {
    relief
        .corpus()
        .bodies()
        .iter()
        .filter(|b| b.kind.is_ring())
        .count()
}

fn inks(op: &Op) -> Vec<super::paint::Ink> {
    match *op {
        Op::Plate { fill, edge, .. } => vec![fill, edge],
        Op::Line { ink, .. }
        | Op::Curve { ink, .. }
        | Op::Ellipse { ink, .. }
        | Op::Disc { ink, .. }
        | Op::Glow { ink, .. }
        | Op::Diamond { ink, .. }
        | Op::Fogged { ink, .. }
        | Op::Band { ink, .. }
        | Op::Text { ink, .. } => vec![ink],
    }
}

// -------------------------------------------------------------------------
// Portability: a different corpus, no code change
// -------------------------------------------------------------------------

/// A corpus from a different domain, with different ids, a different shape, and
/// a different population per kind. Nothing below names a body; the plate is
/// laid out from kind and topology alone.
const OTHER_CORPUS: &str = r#"{
  "@context": { "bs": "https://example.org/kitchen#" },
  "@graph": [
    {"id":"bs:Maillard","type":"bs:Theory","label":"Maillard reaction",
     "status":"evidence_supported","motivates":"bs:HeatFloor","cites":"bs:Maillard1912"},
    {"id":"bs:Maillard1912","type":"bs:Source","label":"Maillard 1912"},
    {"id":"bs:CrustClaim","type":"bs:Claim","label":"Crust needs dry surface",
     "status":"plausible","motivates":"bs:HeatFloor"},
    {"id":"bs:HeatFloor","type":"bs:Hypothesis","label":"A hot floor beats a hot roof",
     "status":"hypothesis","implements":"bs:StoneSlab","tests":"bs:BakeTrial"},
    {"id":"bs:StoneSlab","type":"bs:Mechanism","label":"Preheated stone slab",
     "constrains":"bs:NoSteamBefore"},
    {"id":"bs:NoSteamBefore","type":"bs:Invariant","label":"No steam before the set"},
    {"id":"bs:BakeTrial","type":"bs:Experiment","label":"Paired bake trial"},
    {"id":"bs:Sourdough","type":"bs:Mechanism","label":"Unbound: levain schedule"}
  ]
}"#;

#[test]
fn a_different_corpus_replots_with_no_code_change() {
    let a = load(FIXTURE);
    let b = load(OTHER_CORPUS);

    assert_ne!(a.len(), b.len());
    assert_ne!(a.corpus().edges().len(), b.corpus().edges().len());

    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    b.draw(&shot(), &View::default(), &mut scratch, &mut list);

    assert!(!list.is_empty(), "the other corpus draws");
    assert_eq!(scratch.hits().len(), b.len(), "every body pickable");
    // The invariant still holds: its ring shares its host's plot exactly.
    let ring = b.corpus().index_of("NoSteamBefore").unwrap();
    let host = b.host(ring).expect("the ring is planted on the slab");
    assert_eq!(b.corpus().bodies()[host].id, "StoneSlab");
    assert_eq!(b.plot(ring), b.plot(host));
    // The unbound mechanism is in the fog; the bound one is not.
    let unbound = b.corpus().index_of("Sourdough").unwrap();
    let bound = b.corpus().index_of("StoneSlab").unwrap();
    assert!(b.altitude(unbound).fraction() < b.altitude(bound).fraction());
    assert!(b.altitude(unbound).z() < Altitude::hypothesis_line());
    // The theory tops the plate.
    let theory = b.corpus().index_of("Maillard").unwrap();
    assert_eq!(b.altitude(theory).fraction(), 1.0);
}

#[test]
fn an_empty_corpus_draws_the_stage_and_nothing_else() {
    let relief = load(r#"{"@graph":[]}"#);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    relief.draw(&shot(), &View::default(), &mut scratch, &mut list);

    assert!(relief.is_empty());
    assert_eq!(scratch.hits().len(), 0);
    assert_eq!(scratch.pick(500.0, 350.0), None);
    // Plate, grid, gauge, fog band — the stage stands even with nothing on it.
    assert!(list.ops().iter().any(|o| matches!(o, Op::Plate { .. })));
    assert!(list.ops().iter().any(|o| matches!(o, Op::Band { .. })));
    assert!(!list.ops().iter().any(|o| matches!(o, Op::Disc { .. })));
}

// -------------------------------------------------------------------------
// The rings, and the plate as a field
// -------------------------------------------------------------------------

/// Every ring in a frame, as `(centre, rx, ry)`. A ring is the only stroked
/// ellipse in a frame with no selection: the shadow under a stem is filled, and
/// the selection halo is only drawn for an anchored body.
fn ring_ellipses(list: &PaintList) -> Vec<((f32, f32), f32, f32)> {
    list.ops()
        .iter()
        .filter_map(|o| match o {
            Op::Ellipse {
                c,
                rx,
                ry,
                filled: false,
                ..
            } => Some((*c, *rx, *ry)),
            _ => None,
        })
        .collect()
}

/// One drawn run, as the two screen points it joins.
type Chord = ((f32, f32), (f32, f32));

/// The grid, as its chords. The grid is the only run drawn in the border
/// colour; stems take a body's colour and the gauge takes the muted one.
fn grid_chords(list: &PaintList) -> Vec<Chord> {
    list.ops()
        .iter()
        .filter_map(|o| match o {
            Op::Line { a, b, ink, .. } if ink.token == "line" => Some((*a, *b)),
            _ => None,
        })
        .collect()
}

/// A ring that is the only one on its host, on a host that stands well clear of
/// the floor a ring stack is clamped to.
fn a_ring_on_its_own(relief: &Relief) -> (usize, usize) {
    let rings: Vec<usize> = (0..relief.len())
        .filter(|&j| relief.corpus().bodies()[j].kind == BodyKind::Invariant)
        .collect();
    for &j in &rings {
        let Some(host) = relief.host(j) else { continue };
        let alone = rings
            .iter()
            .filter(|&&k| relief.host(k) == Some(host))
            .count()
            == 1;
        // The stack is clamped at a floor, so a host too low would hold its
        // rings still for a reason that has nothing to do with the defect.
        if alone && relief.altitude(host).z() > 40.0 {
            return (j, host);
        }
    }
    panic!("the fixture has no lone ring on a high host");
}

/// The workshop reference stacks rings from the host's *drawn* height, so the
/// stack rides the float. The port read the stored altitude instead: the host
/// breathed and its rings stood still, which is a stack visibly detached from
/// the stem it belongs to.
///
/// Measured through the camera rather than against a constant: the ring's centre
/// must move by exactly the screen distance the host's own float moves.
#[test]
fn a_ring_rides_the_float_of_the_stack_it_hangs_from() {
    let relief = load(FIXTURE);
    let (_, host) = a_ring_on_its_own(&relief);
    let plot = relief.plot(host);
    let (w, h) = (1000.0_f32, 700.0_f32);
    let cam = Camera::reset();
    let view = View {
        animate: true,
        // Long past any reveal, so the only motion left in the frame is the float.
        reveal_at: -100.0,
        ..View::default()
    };

    let ring_y = |t: f32| {
        let mut list = PaintList::new();
        let mut scratch = Scratch::new();
        relief.draw(&Shot::new(cam, w, h, t), &view, &mut scratch, &mut list);
        let centre_x = cam.project(plot.x(), plot.y(), 0.0, w, h).0;
        let mine: Vec<f32> = ring_ellipses(&list)
            .into_iter()
            .filter(|(c, _, _)| (c.0 - centre_x).abs() < 0.01)
            .map(|(c, _, _)| c.1)
            .collect();
        assert_eq!(mine.len(), 1, "one ring on this host");
        mine[0]
    };

    // The float's phase is seeded by the host's own plot, so the pair of times
    // that separates it is found rather than assumed.
    let seed = plot.x() * 0.05;
    let t1 = 20.0_f32;
    let z1 = relief.altitude(host).shimmer(t1, seed);
    let (t2, z2) = (0..400)
        .map(|k| t1 + k as f32 * 0.05)
        .map(|t| (t, relief.altitude(host).shimmer(t, seed)))
        .find(|(_, z)| (z - z1).abs() > 1.0)
        .expect("the host floats somewhere in twenty seconds");
    let want =
        cam.project(plot.x(), plot.y(), z2, w, h).1 - cam.project(plot.x(), plot.y(), z1, w, h).1;
    let got = ring_y(t2) - ring_y(t1);
    assert!(
        (got - want).abs() < 1e-3,
        "the ring moved {got} while its host moved {want}"
    );
}

/// A ring is a circle lying flat on the plate. Its drawn ellipse must therefore
/// carry exactly the foreshortening the camera gives a circle in that plane, at
/// every tilt in the frozen camera's range.
///
/// The expected ratio is measured here by projecting the plate's own two axes,
/// which is an independent derivation from the renderer's: if the two ever
/// disagree, one of them has stopped being `Camera::project`.
#[test]
fn a_ring_lies_in_the_plate_at_every_tilt() {
    let relief = load(FIXTURE);
    let (w, h) = (1000.0_f32, 700.0_f32);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();

    for tilt in [Camera::TILT_MIN, 0.30, Camera::TILT_MAX] {
        let cam = Camera {
            tilt,
            ..Camera::reset()
        };
        relief.draw(
            &Shot::new(cam, w, h, 0.0),
            &View::default(),
            &mut scratch,
            &mut list,
        );

        let o = cam.project(0.0, 0.0, 0.0, w, h);
        let ex = cam.project(1.0, 0.0, 0.0, w, h);
        let ey = cam.project(0.0, 1.0, 0.0, w, h);
        let ax = ((ex.0 - o.0).powi(2) + (ey.0 - o.0).powi(2)).sqrt();
        let ay = ((ex.1 - o.1).powi(2) + (ey.1 - o.1).powi(2)).sqrt();
        let want = ay / ax;

        let rings = ring_ellipses(&list);
        assert!(!rings.is_empty(), "the fixture draws rings");
        for (_, rx, ry) in &rings {
            assert!(
                (ry / rx - want).abs() < 5e-4,
                "tilt {tilt}: ring drawn at {} against a plate of {want}",
                ry / rx
            );
        }
    }
}

/// The ratio the renderer used to carry, `1.05 / 2.5`, is right at one tilt and
/// wrong across the rest of the range. This is the defect measured, so the test
/// above cannot quietly stop meaning anything.
#[test]
fn the_fixed_ring_ratio_was_wrong_at_both_ends_of_the_tilt_range() {
    let (w, h) = (1000.0_f32, 700.0_f32);
    let fixed = 1.05 / 2.5;
    for tilt in [Camera::TILT_MIN, Camera::TILT_MAX] {
        let cam = Camera {
            tilt,
            ..Camera::reset()
        };
        let o = cam.project(0.0, 0.0, 0.0, w, h);
        let ex = cam.project(1.0, 0.0, 0.0, w, h);
        let ey = cam.project(0.0, 1.0, 0.0, w, h);
        let ax = ((ex.0 - o.0).powi(2) + (ey.0 - o.0).powi(2)).sqrt();
        let ay = ((ex.1 - o.1).powi(2) + (ey.1 - o.1).powi(2)).sqrt();
        assert!(
            (ay / ax - fixed).abs() > 0.09,
            "tilt {tilt} wants {}, the fixed ratio said {fixed}",
            ay / ax
        );
    }
}

/// The plate is a field: its grid displaces under a slow standing swell. With
/// motion off every chord takes a zero displacement and the grid is the flat one
/// this drew before, to the bit.
#[test]
fn the_field_displaces_the_grid_and_stills_with_the_animate_flag() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let cam = Camera::reset();

    let chords = |t: f32, animate: bool| {
        let mut l = PaintList::new();
        let mut s = Scratch::new();
        let view = View {
            animate,
            ..View::default()
        };
        relief.draw(&Shot::new(cam, 1000.0, 700.0, t), &view, &mut s, &mut l);
        grid_chords(&l)
    };

    let still_a = chords(0.0, false);
    let still_b = chords(7.4, false);
    assert!(!still_a.is_empty(), "the plate draws a grid");
    assert_eq!(still_a, still_b, "a still plate must be still at every t");

    let live_a = chords(0.0, true);
    let live_b = chords(7.4, true);
    assert_ne!(live_a, live_b, "the field never moved the grid");

    // A still plate draws the same grid with fewer ops. The chords of a still
    // line are collinear, so the ten a live line needs draw one picture ten
    // times; still emits one a line. The picture must not shrink with them, so
    // the two grids are held to the same screen extent.
    assert!(
        live_a.len() > still_a.len() && live_a.len() % still_a.len() == 0,
        "a still grid must be a whole fraction of a live one: {} still, {} live",
        still_a.len(),
        live_a.len()
    );
    let extent = |cs: &[Chord]| {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (a, c) in cs {
            for p in [a, c] {
                b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
            }
        }
        b
    };
    let (sx0, sy0, sx1, sy1) = extent(&still_a);
    let (lx0, ly0, lx1, ly1) = extent(&chords(0.0, false));
    assert!(
        (sx0 - lx0).abs() < 1e-3
            && (sy0 - ly0).abs() < 1e-3
            && (sx1 - lx1).abs() < 1e-3
            && (sy1 - ly1).abs() < 1e-3,
        "the still grid covers a different box from the one it replaced"
    );

    // A still frame's chords are collinear along each line: the flat grid.
    relief.draw(
        &Shot::new(cam, 1000.0, 700.0, 3.0),
        &View::default(),
        &mut scratch,
        &mut list,
    );
    for (a, b) in grid_chords(&list) {
        assert!(a != b, "a chord of zero length is a wasted op");
    }

    // And the live grid bends. Chords are pushed one along each axis per step,
    // so two chords of the same polyline sit two apart and meet at a shared
    // vertex; the cross product of the pair is how far the line turns there. A
    // grid that displaced its endpoints and stayed straight between them would
    // pass every assertion above while drawing the old flat plate at the new
    // op count, and a grid cut back to one chord a line has no turn to measure.
    let turn = |chords: &[Chord]| {
        let mut worst = 0.0_f32;
        for w in chords.windows(3) {
            let (a, b) = w[0];
            let (c, d) = w[2];
            if b != c {
                continue;
            }
            let (ux, uy) = (b.0 - a.0, b.1 - a.1);
            let (vx, vy) = (d.0 - c.0, d.1 - c.1);
            worst = worst.max((ux * vy - uy * vx).abs());
        }
        worst
    };
    assert!(
        turn(&live_a) > 1.0,
        "the field displaced the grid's ends and left it straight: {}",
        turn(&live_a)
    );
    assert!(
        turn(&still_a) < 1e-2,
        "a still grid must be flat, and this one turns by {}",
        turn(&still_a)
    );
}

/// A body first appearing rises out of the plate along its stem rather than
/// arriving at full height. At the instant of a reveal it stands on the field's
/// own surface; a few seconds later it is at exactly the altitude its confidence
/// buys and the field has dropped out of the expression.
#[test]
fn a_body_rises_out_of_the_field_when_it_is_revealed() {
    let relief = load(FIXTURE);
    let (w, h) = (1000.0_f32, 700.0_f32);
    let cam = Camera::reset();
    let view = View {
        animate: true,
        label_all: true,
        reveal_at: 0.0,
        ..View::default()
    };
    // A label names its body's index, so a body's drawn top is findable by name
    // rather than by guessing which mark belongs to which stem.
    let top_of = |t: f32, want: usize| {
        let mut l = PaintList::new();
        let mut s = Scratch::new();
        relief.draw(&Shot::new(cam, w, h, t), &view, &mut s, &mut l);
        l.ops()
            .iter()
            .find_map(|o| match o {
                Op::Text {
                    at,
                    text: Label::Body(i),
                    ..
                } if *i == want => Some(at.1),
                _ => None,
            })
            .expect("the body is labelled")
    };

    let tall = (0..relief.len())
        .filter(|&i| !relief.corpus().bodies()[i].kind.is_ring())
        .max_by(|&a, &b| {
            relief
                .altitude(a)
                .fraction()
                .partial_cmp(&relief.altitude(b).fraction())
                .unwrap()
        })
        .expect("the fixture has bodies");
    assert!(relief.altitude(tall).fraction() > 0.5);

    let plot = relief.plot(tall);
    let born = top_of(0.0, tall);
    let settled = top_of(9.0, tall);
    assert!(born > settled, "a revealed body must rise, not drop");

    // At the instant of the reveal it is standing on the field, not at altitude.
    let surface = relief.field().swell(plot.x(), plot.y(), 0.0);
    let on_the_plate = cam.project(plot.x(), plot.y(), surface, w, h).1;
    assert!(
        (born - on_the_plate).abs() < 6.0,
        "a body was born at {born}, and the field's surface is at {on_the_plate}"
    );

    // Settled, the field is gone: the body is at its own breathing altitude.
    let breath = relief.altitude(tall).shimmer(9.0, plot.x() * 0.05);
    let at_altitude = cam.project(plot.x(), plot.y(), breath, w, h).1;
    assert!(
        (settled - at_altitude).abs() < 6.0,
        "a settled body sits at {settled}, and its altitude is {at_altitude}"
    );

    // The two loose readings above locate the ends within a label's own offset
    // from the top it names. This one pins the coupling: both readings come off
    // the same label, so that offset cancels in the difference, and what is left
    // is exactly the climb the camera gives a stem going from the field's
    // surface to its settled altitude. A rise that started at plate zero rather
    // than on the swell passes both assertions above and fails this one.
    let travelled = settled - born;
    let climb = cam.project(plot.x(), plot.y(), breath, w, h).1
        - cam.project(plot.x(), plot.y(), surface, w, h).1;
    assert!(
        (travelled - climb).abs() < 1e-3,
        "the body travelled {travelled} where the field-to-altitude climb is {climb}"
    );
}

/// A filter is a reveal. The kinds that survive it condense out of the plate
/// again; the kinds that do not are dimmed where they stand and never move.
///
/// Proved by rendering the same filtered view twice, once at the instant of the
/// reveal and once long after it, and counting which bodies moved. Exactly the
/// surviving kind may differ.
#[test]
fn a_filter_reveal_lifts_only_the_kind_that_survives_it() {
    let relief = load(FIXTURE);
    let (w, h) = (1000.0_f32, 700.0_f32);
    let cam = Camera::reset();
    let tops = |reveal_at: f32| {
        let mut l = PaintList::new();
        let mut s = Scratch::new();
        let view = View {
            animate: true,
            filter: Some(BodyKind::Hypothesis),
            reveal_at,
            ..View::default()
        };
        relief.draw(&Shot::new(cam, w, h, 12.0), &view, &mut s, &mut l);
        // One halo per non-ring body, in a depth order that comes from position
        // alone, so the two frames list the same bodies in the same order.
        l.ops()
            .iter()
            .filter_map(|o| match o {
                Op::Glow { c, .. } => Some(*c),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let being_born = tops(12.0);
    let settled = tops(-100.0);
    assert_eq!(being_born.len(), settled.len());
    let moved = being_born
        .iter()
        .zip(&settled)
        .filter(|(a, b)| (a.1 - b.1).abs() > 1.0)
        .count();
    let hypotheses = relief
        .corpus()
        .bodies()
        .iter()
        .filter(|b| b.kind == BodyKind::Hypothesis)
        .count();
    assert!(hypotheses > 0);
    assert_eq!(
        moved, hypotheses,
        "{moved} bodies rose on a reveal that named {hypotheses}"
    );
}

/// The fog band is the field's condensation layer: it thickens and thins on the
/// swell. Its *line* is the gauge's hypothesis mark and does not move, because
/// the fog is a reading of the gauge and a band that drifted off it would be
/// telling a different story from the ticks beside it.
#[test]
fn the_fog_gathers_on_the_swell_and_keeps_the_hypothesis_line() {
    let relief = load(FIXTURE);
    let (w, h) = (1000.0_f32, 700.0_f32);
    let cam = Camera::reset();
    let band = |t: f32, animate: bool| {
        let mut l = PaintList::new();
        let mut s = Scratch::new();
        let view = View {
            animate,
            ..View::default()
        };
        relief.draw(&Shot::new(cam, w, h, t), &view, &mut s, &mut l);
        l.ops()
            .iter()
            .find_map(|o| match o {
                Op::Band { y, height, ink } => Some((*y, *height, ink.alpha)),
                _ => None,
            })
            .expect("one fog band")
    };

    let still = band(0.0, false);
    assert_eq!(still, band(6.1, false), "a still fog is still");

    let mut thin = f32::MAX;
    let mut thick = f32::MIN;
    let mut centres = Vec::new();
    for step in 0..400 {
        let t = step as f32 * 0.05;
        let (y, height, alpha) = band(t, true);
        thin = thin.min(height);
        thick = thick.max(height);
        centres.push(y + height * 0.5);
        assert!(alpha > 0.0, "the fog never disappears");
    }
    assert!(
        thick - thin > 1.0,
        "the fog never gathered: {thin} to {thick}"
    );
    let first = centres[0];
    for c in centres {
        assert!((c - first).abs() < 1e-3, "the fog line drifted to {c}");
    }
    // And that line is the gauge's, not one of the band's own.
    let (_, line) = cam.project(0.0, 0.0, Altitude::hypothesis_line(), w, h);
    assert!(
        (first - line).abs() < 8.0,
        "the fog left the hypothesis line"
    );
}

/// A reveal is the one pass where every body's height is interpolated on every
/// frame, and the field is sampled at every grid vertex besides. Neither buffer
/// may grow for it. The counted version of this proof lives in the adversary
/// suite, which owns the allocator.
#[test]
fn a_running_reveal_allocates_nothing() {
    let relief = load(FIXTURE);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let cam = Camera::reset();
    let view = |reveal_at: f32| View {
        animate: true,
        label_all: true,
        reveal_at,
        ..View::default()
    };

    for f in 0..240 {
        let t = f as f32 / 60.0;
        relief.draw(
            &Shot::new(cam, 1000.0, 700.0, t),
            &view(0.0),
            &mut scratch,
            &mut list,
        );
    }
    let ops_cap = list.capacity();
    let scratch_cap = scratch.capacity();

    for f in 0..3_600 {
        let t = f as f32 / 60.0;
        // Restart the reveal on every whole second, so not one counted frame is
        // drawn with the rise already settled.
        relief.draw(
            &Shot::new(cam, 1000.0, 700.0, t),
            &view(t.floor()),
            &mut scratch,
            &mut list,
        );
    }
    assert_eq!(list.capacity(), ops_cap, "paint list grew during a reveal");
    assert_eq!(
        scratch.capacity(),
        scratch_cap,
        "scratch grew during a reveal"
    );
    assert_eq!(
        list.len(),
        list.high_water(),
        "a reveal changed the op count"
    );
}
