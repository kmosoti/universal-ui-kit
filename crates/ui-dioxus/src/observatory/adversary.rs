//! Adversarial probes. Written by the verifier, not the executor.

use ui_protocol::corpus::{BodyKind, CorpusError, EpistemicStatus, KnowledgeCorpus};

use super::paint::PaintList;
use super::relief::{Relief, Scratch, Shot, View};
use super::structure::{Plot, Structure};
use crate::iso::Camera;

const FIXTURE: &str = include_str!("../../../../examples/data/corpus.jsonld");

fn shot() -> Shot {
    Shot::new(Camera::reset(), 1000.0, 700.0, 0.0)
}

/// Rewrite every `"status": "..."` value in a JSON-LD document to `to`.
/// `None` deletes the status field entirely.
fn restatus(src: &str, to: Option<&str>) -> String {
    let mut out = String::with_capacity(src.len() + 64);
    let mut rest = src;
    // Only rewrite inside @graph: the @context maps "status" to an IRI.
    let split = rest.find("\"@graph\"").unwrap_or(0);
    out.push_str(&rest[..split]);
    rest = &rest[split..];
    loop {
        let Some(k) = rest.find("\"status\"") else {
            out.push_str(rest);
            break;
        };
        let after = &rest[k + "\"status\"".len()..];
        // skip ws + ':' + ws + '"' ... '"'
        let colon = after.find(':').expect("status has a value");
        let vstart = after[colon + 1..].find('"').expect("string value") + colon + 2;
        let vend = after[vstart..].find('"').expect("closing quote") + vstart;
        match to {
            Some(t) => {
                out.push_str(&rest[..k + "\"status\"".len() + vstart]);
                out.push_str(t);
                rest = &after[vend..];
            }
            None => {
                // drop `"status": "x",` (fixture always has a following field)
                out.push_str(&rest[..k]);
                let tail = &after[vend + 1..];
                let comma = tail.find(',').expect("status is never the last field");
                rest = &tail[comma + 1..];
            }
        }
    }
    out
}

fn plots_of(src: &str) -> Vec<Plot> {
    let corpus = KnowledgeCorpus::from_jsonld(src).expect("loads");
    Plot::table(&Structure::of(&corpus))
}

// ------------------------------------------------------------------
// ATTACK 1 — confidence must never reach a plot, over the REAL fixture
// ------------------------------------------------------------------

#[test]
fn adversary_every_status_rewrite_of_the_real_fixture_leaves_every_plot_fixed() {
    let base = plots_of(FIXTURE);
    assert_eq!(base.len(), 33, "fixture body count");
    let mut variants: Vec<(String, String)> = Vec::new();
    for s in EpistemicStatus::ALL {
        variants.push((s.key().to_owned(), restatus(FIXTURE, Some(s.key()))));
    }
    variants.push(("<deleted>".to_owned(), restatus(FIXTURE, None)));

    for (name, src) in &variants {
        let got = plots_of(src);
        assert_eq!(got.len(), base.len(), "{name}: body count changed");
        for i in 0..base.len() {
            assert_eq!(
                base[i], got[i],
                "{name}: body {i} MOVED when evidence changed"
            );
        }
    }
    // And prove the rewrite actually did something: altitudes must differ.
    let dim = Relief::resolve(KnowledgeCorpus::from_jsonld(&variants[3].1).unwrap());
    let hot = Relief::resolve(KnowledgeCorpus::from_jsonld(&variants[0].1).unwrap());
    let moved: usize = (0..dim.len())
        .filter(|&i| hot.altitude(i) > dim.altitude(i))
        .count();
    assert!(
        moved > 20,
        "the rewrite must actually change altitudes, moved {moved}"
    );
}

/// Randomised: 400 independent status assignments over the fixture, one status
/// drawn per body. If any single body's plot moves, the valve leaks.
#[test]
fn adversary_randomised_status_assignments_never_move_a_stem() {
    let base = plots_of(FIXTURE);
    let mut seed: u64 = 0x2026_0823_0000_0001;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for trial in 0..400u32 {
        // Rewrite each status occurrence independently.
        let mut src = String::with_capacity(FIXTURE.len());
        let mut rest = FIXTURE;
        let split = rest.find("\"@graph\"").unwrap();
        src.push_str(&rest[..split]);
        rest = &rest[split..];
        while let Some(k) = rest.find("\"status\"") {
            let after = &rest[k + 8..];
            let colon = after.find(':').unwrap();
            let vstart = after[colon + 1..].find('"').unwrap() + colon + 2;
            let vend = after[vstart..].find('"').unwrap() + vstart;
            let pick = EpistemicStatus::ALL[(next() % 4) as usize];
            src.push_str(&rest[..k + 8 + vstart]);
            src.push_str(pick.key());
            rest = &after[vend..];
        }
        src.push_str(rest);
        let got = plots_of(&src);
        for i in 0..base.len() {
            assert_eq!(base[i], got[i], "trial {trial}: body {i} moved");
        }
    }
}

/// The renderer's own output, not just the table: with the camera frozen and
/// only the statuses changed, every body's *plate* coordinate must be identical.
/// Screen y legitimately changes (that is altitude); the plate footprint may not.
#[test]
fn adversary_plate_footprint_is_identical_across_statuses() {
    let cam = Camera::reset();
    let foot = |src: &str| -> Vec<(f32, f32)> {
        let r = Relief::resolve(KnowledgeCorpus::from_jsonld(src).unwrap());
        (0..r.len())
            .map(|i| {
                let p = r.plot(i);
                cam.project(p.x(), p.y(), 0.0, 1000.0, 700.0)
            })
            .collect()
    };
    let a = foot(&restatus(FIXTURE, Some("unresolved")));
    let b = foot(&restatus(FIXTURE, Some("evidence_supported")));
    assert_eq!(a, b, "a stem's footprint on the plate moved with evidence");
}

// ------------------------------------------------------------------
// ATTACK 2 — loader
// ------------------------------------------------------------------

#[test]
fn adversary_unknown_relation_status_kind_duplicate_and_dangling_all_err() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "unknown relation",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","refutes":"bs:A"}]}"#,
        ),
        (
            "unknown status",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","status":"probably"}]}"#,
        ),
        (
            "unknown kind",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Vibe"}]}"#,
        ),
        (
            "duplicate id",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim"},{"id":"other:A","type":"bs:Claim"}]}"#,
        ),
        (
            "dangling target",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","motivates":"bs:GHOST"}]}"#,
        ),
        (
            "status is not a string",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","status":7}]}"#,
        ),
        (
            "relation target is a number",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","motivates":7}]}"#,
        ),
        ("no @graph", r#"{"nodes":[]}"#),
        ("@graph not an array", r#"{"@graph":{}}"#),
        ("node not an object", r#"{"@graph":[3]}"#),
        ("missing id", r#"{"@graph":[{"type":"bs:Claim"}]}"#),
        ("missing type", r#"{"@graph":[{"id":"bs:A"}]}"#),
    ];
    for (name, src) in cases {
        let got = KnowledgeCorpus::from_jsonld(src);
        assert!(got.is_err(), "{name} loaded instead of erroring: {got:?}");
    }
}

#[test]
fn adversary_empty_and_relationless_corpora_load() {
    for src in [
        r#"{"@graph":[]}"#,
        r#"{"@graph":[{"id":"bs:Lone","type":"bs:Claim","status":"plausible"}]}"#,
    ] {
        let c = KnowledgeCorpus::from_jsonld(src).expect("must load");
        let r = Relief::resolve(c);
        let mut list = PaintList::new();
        let mut scratch = Scratch::new();
        r.draw(&shot(), &View::default(), &mut scratch, &mut list);
        assert!(!list.is_empty(), "the stage always draws");
    }
    let lone = KnowledgeCorpus::from_jsonld(
        r#"{"@graph":[{"id":"bs:Lone","type":"bs:Claim","status":"plausible"}]}"#,
    )
    .unwrap();
    assert_eq!(lone.orphans(), vec![0], "an unrelated body is reported");
    assert_eq!(lone.structural_load(0), 0);
}

/// Cycles of every shape the vocabulary allows. None may hang, none may panic.
#[test]
fn adversary_cycles_terminate_and_do_not_panic() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "two-body implements cycle",
            r#"{"@graph":[
                {"id":"bs:A","type":"bs:Mechanism","implements":"bs:B"},
                {"id":"bs:B","type":"bs:Mechanism","implements":"bs:A"}]}"#,
        ),
        (
            "self implements",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Mechanism","implements":"bs:A"}]}"#,
        ),
        (
            "self constrains ring",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Invariant","constrains":"bs:A"}]}"#,
        ),
        (
            "three-body ring cycle",
            r#"{"@graph":[
                {"id":"bs:A","type":"bs:Invariant","constrains":"bs:B"},
                {"id":"bs:B","type":"bs:Invariant","constrains":"bs:C"},
                {"id":"bs:C","type":"bs:Invariant","constrains":"bs:A"}]}"#,
        ),
        (
            "experiment tests itself",
            r#"{"@graph":[{"id":"bs:A","type":"bs:Experiment","tests":"bs:A"}]}"#,
        ),
        (
            "mutually motivating theories",
            r#"{"@graph":[
                {"id":"bs:A","type":"bs:Theory","status":"plausible","motivates":"bs:B"},
                {"id":"bs:B","type":"bs:Theory","status":"plausible","motivates":"bs:A"}]}"#,
        ),
    ];
    for (name, src) in cases {
        let c = KnowledgeCorpus::from_jsonld(src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let r = Relief::resolve(c);
        let mut list = PaintList::new();
        let mut scratch = Scratch::new();
        r.draw(&shot(), &View::default(), &mut scratch, &mut list);
        for i in 0..r.len() {
            let z = r.altitude(i).z();
            assert!(z.is_finite(), "{name}: body {i} has non-finite altitude");
            let p = r.plot(i);
            assert!(
                p.x().is_finite() && p.y().is_finite(),
                "{name}: body {i} plot is not finite"
            );
        }
    }
}

/// Ten times the fixture's node count, built by suffixing every id.
#[test]
fn adversary_ten_times_the_node_count_loads_plots_and_draws() {
    let mut nodes = String::new();
    for copy in 0..10u32 {
        for k in 0..33u32 {
            let kind = BodyKind::ALL[(k % 7) as usize];
            let ty = match kind {
                BodyKind::Theory => "bs:Theory",
                BodyKind::Claim => "bs:Claim",
                BodyKind::Hypothesis => "bs:Hypothesis",
                BodyKind::Mechanism => "bs:Mechanism",
                BodyKind::Invariant => "bs:Invariant",
                BodyKind::Experiment => "bs:Experiment",
                BodyKind::Source => "bs:Source",
            };
            if !nodes.is_empty() {
                nodes.push(',');
            }
            let rel = match kind {
                BodyKind::Mechanism => {
                    format!(r#","implements":"bs:N{copy}_{}""#, k.saturating_sub(1))
                }
                BodyKind::Invariant => {
                    format!(r#","constrains":"bs:N{copy}_{}""#, k.saturating_sub(1))
                }
                BodyKind::Experiment => format!(r#","tests":"bs:N{copy}_{}""#, k.saturating_sub(1)),
                _ => format!(r#","motivates":"bs:N{copy}_{}""#, (k + 1) % 33),
            };
            nodes.push_str(&format!(
                r#"{{"id":"bs:N{copy}_{k}","type":"{ty}","label":"n","status":"plausible"{rel}}}"#
            ));
        }
    }
    let src = format!(r#"{{"@graph":[{nodes}]}}"#);
    let c = KnowledgeCorpus::from_jsonld(&src).expect("330-body corpus loads");
    assert_eq!(c.bodies().len(), 330);
    let r = Relief::resolve(c);
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    r.draw(&shot(), &View::default(), &mut scratch, &mut list);
    assert!(
        list.len() > 330,
        "a 330-body corpus draws, {} ops",
        list.len()
    );
    // and the invariant still holds at scale
    let base: Vec<Plot> = (0..r.len()).map(|i| r.plot(i)).collect();
    let src2 = src.replace("plausible", "unresolved");
    let r2 = Relief::resolve(KnowledgeCorpus::from_jsonld(&src2).unwrap());
    for (i, want) in base.iter().enumerate() {
        assert_eq!(*want, r2.plot(i), "body {i} moved at 10x scale");
    }
}

/// The error must name the offending body, or an author cannot find it.
#[test]
fn adversary_errors_name_the_body() {
    let e = KnowledgeCorpus::from_jsonld(
        r#"{"@graph":[{"id":"bs:GOOD","type":"bs:Claim"},{"id":"bs:BAD","type":"bs:Claim","refutes":"bs:GOOD"}]}"#,
    )
    .unwrap_err();
    let text = format!("{e}");
    assert!(text.contains("BAD"), "error does not name the body: {text}");
    assert!(
        text.contains("refutes"),
        "error does not name the key: {text}"
    );
    assert!(matches!(e, CorpusError::UnknownRelation { .. }));
}

// ------------------------------------------------------------------
// ATTACK 3 — zero per-frame heap allocation, counted, not inferred
// ------------------------------------------------------------------

/// A per-thread counting allocator. Capacity assertions can be fooled (two
/// buffers can trade capacity and leave the sum unchanged); a counter cannot.
/// The counter is thread-local so a test harness running other tests in
/// parallel cannot contaminate the reading.
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        pub static ALLOCS: Cell<u64> = const { Cell::new(0) };
        pub static ARMED: Cell<bool> = const { Cell::new(false) };
    }

    pub struct Counting;

    fn bump() {
        // `try_with` so a bump during TLS teardown cannot panic.
        let _ = ARMED.try_with(|a| {
            if a.get() {
                let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
            }
        });
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            bump();
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            bump();
            unsafe { System.realloc(p, l, n) }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            bump();
            unsafe { System.alloc_zeroed(l) }
        }
    }

    pub fn armed<R>(body: impl FnOnce() -> R) -> (R, u64) {
        ALLOCS.with(|n| n.set(0));
        ARMED.with(|a| a.set(true));
        let r = body();
        ARMED.with(|a| a.set(false));
        (r, ALLOCS.with(std::cell::Cell::get))
    }
}

#[global_allocator]
static COUNTER: counting::Counting = counting::Counting;

/// The counter must actually see an allocation, or a zero reading proves
/// nothing. This is the calibration.
#[test]
fn adversary_the_allocation_counter_is_not_blind() {
    let (v, n) = counting::armed(|| {
        let mut v: Vec<u64> = Vec::new();
        for i in 0..1000 {
            v.push(i);
        }
        v.len()
    });
    assert_eq!(v, 1000);
    assert!(n > 0, "the counter saw nothing while a Vec grew 1000 times");
}

#[test]
fn adversary_a_warm_frame_makes_zero_allocator_calls() {
    let relief = Relief::resolve(KnowledgeCorpus::from_jsonld(FIXTURE).unwrap());
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let mut cam = Camera::reset();

    // Every view state the driver can put the renderer in, warmed first.
    let views = [
        View {
            animate: true,
            label_all: true,
            ..View::default()
        },
        View {
            animate: false,
            label_all: false,
            ..View::default()
        },
        View {
            animate: true,
            selected: Some(0),
            ..View::default()
        },
        View {
            animate: true,
            hovered: Some(3),
            ..View::default()
        },
        View {
            animate: true,
            filter: Some(BodyKind::Hypothesis),
            ..View::default()
        },
        View {
            animate: true,
            filter: Some(BodyKind::Invariant),
            label_all: true,
            ..View::default()
        },
    ];
    for f in 0..600 {
        cam.rotate(0.9, 0.3);
        let v = views[f % views.len()];
        relief.draw(
            &Shot::new(cam, 1000.0, 700.0, f as f32 / 60.0),
            &v,
            &mut scratch,
            &mut list,
        );
    }

    let ((), n) = counting::armed(|| {
        for f in 0..3_600 {
            cam.rotate(0.9, 0.3);
            let v = views[f % views.len()];
            relief.draw(
                &Shot::new(cam, 1000.0, 700.0, f as f32 / 60.0),
                &v,
                &mut scratch,
                &mut list,
            );
        }
    });
    assert_eq!(n, 0, "3600 warm frames made {n} allocator calls");
}

/// The same, for `Relief::frame` — the path the driver actually calls, gate
/// included.
#[test]
fn adversary_the_gated_frame_path_also_allocates_nothing() {
    use crate::iso::{Dirty, Visibility};

    let relief = Relief::resolve(KnowledgeCorpus::from_jsonld(FIXTURE).unwrap());
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let mut dirty = Dirty::new();
    let view = View {
        animate: true,
        label_all: true,
        ..View::default()
    };
    let mut cam = Camera::reset();
    for f in 0..600 {
        dirty.mark();
        cam.rotate(0.9, 0.3);
        relief.frame(
            &Shot::new(cam, 1000.0, 700.0, f as f32 / 60.0),
            &view,
            &mut dirty,
            Visibility::Visible,
            &mut scratch,
            &mut list,
        );
    }
    let (drawn, n) = counting::armed(|| {
        let mut drawn = 0u32;
        for f in 0..2_000 {
            let vis = if f % 7 == 0 {
                Visibility::Dormant
            } else {
                Visibility::Visible
            };
            dirty.mark();
            cam.rotate(0.9, 0.3);
            if relief.frame(
                &Shot::new(cam, 1000.0, 700.0, f as f32 / 60.0),
                &view,
                &mut dirty,
                vis,
                &mut scratch,
                &mut list,
            ) {
                drawn += 1;
            }
        }
        drawn
    });
    assert!(drawn > 1_000, "the gate refused too much: {drawn}");
    assert_eq!(n, 0, "{drawn} gated frames made {n} allocator calls");
}

/// Idle must be free of allocation too: a tick that draws nothing must not
/// touch the heap at all.
#[test]
fn adversary_an_idle_tick_allocates_nothing() {
    use crate::iso::{Dirty, Visibility};

    let relief = Relief::resolve(KnowledgeCorpus::from_jsonld(FIXTURE).unwrap());
    let mut list = PaintList::new();
    let mut scratch = Scratch::new();
    let mut dirty = Dirty::new();
    let view = View::default();
    relief.frame(
        &shot(),
        &view,
        &mut dirty,
        Visibility::Visible,
        &mut scratch,
        &mut list,
    );

    let (drew, n) = counting::armed(|| {
        let mut drew = false;
        for _ in 0..10_000 {
            drew |= relief.frame(
                &shot(),
                &view,
                &mut dirty,
                Visibility::Visible,
                &mut scratch,
                &mut list,
            );
            drew |= relief.frame(
                &shot(),
                &view,
                &mut dirty,
                Visibility::Dormant,
                &mut scratch,
                &mut list,
            );
        }
        drew
    });
    assert!(!drew, "an idle scene drew");
    assert_eq!(n, 0, "20000 idle ticks made {n} allocator calls");
}

/// Not a pass/fail gate — a measurement, printed so the cost of the ring scan
/// at scale is on the record rather than assumed.
#[test]
fn adversary_measure_frame_cost_at_scale() {
    use std::time::Instant;
    for copies in [1usize, 10, 30] {
        let mut nodes = String::new();
        for c in 0..copies {
            for k in 0..33usize {
                if !nodes.is_empty() {
                    nodes.push(',');
                }
                let kind = if k % 3 == 0 {
                    "bs:Invariant"
                } else {
                    "bs:Mechanism"
                };
                let rel = if k % 3 == 0 {
                    "constrains"
                } else {
                    "implements"
                };
                let host = if k == 0 { 1 } else { k - 1 };
                nodes.push_str(&format!(
                    r#"{{"id":"bs:N{c}_{k}","type":"{kind}","label":"n","status":"plausible","{rel}":"bs:N{c}_{host}"}}"#));
            }
        }
        let src = format!(r#"{{"@graph":[{nodes}]}}"#);
        let r = Relief::resolve(KnowledgeCorpus::from_jsonld(&src).unwrap());
        let mut list = PaintList::new();
        let mut scratch = Scratch::new();
        let view = View {
            animate: true,
            label_all: true,
            ..View::default()
        };
        for _ in 0..20 {
            r.draw(&shot(), &view, &mut scratch, &mut list);
        }
        let t0 = Instant::now();
        for _ in 0..200 {
            r.draw(&shot(), &view, &mut scratch, &mut list);
        }
        let per = t0.elapsed().as_secs_f64() * 1000.0 / 200.0;
        println!(
            "bodies {:>4}  ops {:>6}  {:>8.3} ms/frame  ({:.0} fps ceiling)",
            r.len(),
            list.len(),
            per,
            1000.0 / per.max(1e-9)
        );
    }
}

// ------------------------------------------------------------------
// ATTACK 4 — the hand-rolled JSON reader, fuzzed
// ------------------------------------------------------------------

/// `corpus.rs` parses JSON itself rather than pulling `serde_json`, so the
/// reader is the composite's whole input surface. Twelve hand-picked malformed
/// inputs are not a proof that it is total. These are.
#[test]
fn adversary_every_truncation_of_the_fixture_is_refused_without_panicking() {
    let bytes = FIXTURE.as_bytes();
    let mut loaded = 0u32;
    for cut in 0..bytes.len() {
        let Ok(src) = core::str::from_utf8(&bytes[..cut]) else {
            continue;
        };
        if KnowledgeCorpus::from_jsonld(src).is_ok() {
            // Trailing whitespace is not truncation: the fixture ends in a
            // newline, so the prefix that only drops it is the same document.
            assert_eq!(
                src.trim_end(),
                FIXTURE.trim_end(),
                "a truncated document at byte {cut} loaded as valid"
            );
            loaded += 1;
        }
    }
    assert!(loaded <= 1, "{loaded} truncated documents loaded as valid");
    assert!(KnowledgeCorpus::from_jsonld(FIXTURE).is_ok());
}

/// Random single-byte substitutions across the fixture. Any outcome is fine
/// except a panic, an abort, or a hang.
#[test]
fn adversary_byte_mutations_of_the_fixture_never_panic() {
    let base = FIXTURE.as_bytes();
    let mut seed: u64 = 0x5eed_0823_2026_beef;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut buf = base.to_vec();
    let mut ok = 0u32;
    let mut err = 0u32;
    for _ in 0..4_000 {
        buf.copy_from_slice(base);
        for _ in 0..1 + (next() % 4) {
            let at = (next() as usize) % buf.len();
            buf[at] = (next() % 256) as u8;
        }
        let Ok(src) = core::str::from_utf8(&buf) else {
            continue;
        };
        match KnowledgeCorpus::from_jsonld(src) {
            Ok(c) => {
                ok += 1;
                // Anything that loads must also plot and draw without panicking.
                let r = Relief::resolve(c);
                let mut list = PaintList::new();
                let mut scratch = Scratch::new();
                r.draw(&shot(), &View::default(), &mut scratch, &mut list);
            }
            Err(e) => {
                err += 1;
                // The error must be printable — a Display impl that indexed a
                // string would be the panic the reader avoided.
                let _ = format!("{e}");
            }
        }
    }
    assert!(err > 0, "the fuzzer never produced an invalid document");
    println!("byte-mutation fuzz: {ok} loaded, {err} refused, 0 panics");
}

/// A body with a status but no relations, and a body with relations but no
/// status, both at once — the two shapes the loader treats specially.
#[test]
fn adversary_orphan_and_statusless_bodies_coexist() {
    let c = KnowledgeCorpus::from_jsonld(
        r#"{"@graph":[
            {"id":"bs:Orphan","type":"bs:Claim","status":"evidence_supported"},
            {"id":"bs:Statusless","type":"bs:Hypothesis","implements":"bs:M"},
            {"id":"bs:M","type":"bs:Mechanism"}
        ]}"#,
    )
    .expect("loads");
    assert_eq!(c.orphans(), vec![0]);
    let r = Relief::resolve(c);
    // The orphan is fully evidenced and stands at the ceiling; the statusless
    // hypothesis has nothing to inherit from and sits in the fog.
    assert_eq!(r.altitude(0).fraction(), 1.0);
    assert!(
        r.confidence(1).in_fog(),
        "unvouched material must be in the fog"
    );
    // And neither fact moved anybody.
    let alt = KnowledgeCorpus::from_jsonld(
        r#"{"@graph":[
            {"id":"bs:Orphan","type":"bs:Claim","status":"unresolved"},
            {"id":"bs:Statusless","type":"bs:Hypothesis","status":"plausible","implements":"bs:M"},
            {"id":"bs:M","type":"bs:Mechanism"}
        ]}"#,
    )
    .unwrap();
    let r2 = Relief::resolve(alt);
    for i in 0..r.len() {
        assert_eq!(r.plot(i), r2.plot(i), "body {i} moved");
    }
}
