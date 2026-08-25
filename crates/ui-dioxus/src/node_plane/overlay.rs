//! Geometry and arithmetic for the trajectory overlay.
//!
//! The overlay draws the *whole* agent state machine and lights only the walk
//! that actually happened: taken edges solid, untaken edges dashed. Both the
//! drawn graph and the validator read [`AgentState::EDGES`], so the picture and
//! the rule can never disagree.
//!
//! This module is pure arithmetic — no DOM, no canvas — so the layout is
//! testable without a browser.

use ui_protocol::trajectory::{AgentState, AgentTrajectory};

/// The overlay's SVG coordinate space.
pub const VIEWBOX: &str = "0 0 1080 210";

/// Node box geometry, in viewBox units.
pub const BOX_W: f32 = 92.0;
pub const BOX_H: f32 = 30.0;
pub const BOX_R: f32 = 8.0;
const HALF_W: f32 = BOX_W / 2.0;

/// Centre-x / top-y of each state's box. The happy path runs along the top
/// row; the three off-path states and the terminal `returned` drop to the
/// lower row, so a glance separates "went well" from "did not".
#[must_use]
pub fn position(state: AgentState) -> (f32, f32) {
    match state {
        AgentState::Queued => (74.0, 52.0),
        AgentState::Dispatched => (218.0, 52.0),
        AgentState::Context => (362.0, 52.0),
        AgentState::ToolRequest => (506.0, 52.0),
        AgentState::Permission => (650.0, 52.0),
        AgentState::Executing => (794.0, 52.0),
        AgentState::Synthesizing => (938.0, 52.0),
        AgentState::Returned => (1010.0, 150.0),
        AgentState::Blocked => (650.0, 150.0),
        AgentState::Errored => (794.0, 150.0),
        AgentState::Retrying => (900.0, 150.0),
    }
}

/// Left edge of a state's box.
#[must_use]
pub fn box_x(state: AgentState) -> f32 {
    position(state).0 - HALF_W
}

/// Top edge of a state's box.
#[must_use]
pub fn box_y(state: AgentState) -> f32 {
    position(state).1
}

/// Baseline for the state label inside its box.
#[must_use]
pub fn label_y(state: AgentState) -> f32 {
    position(state).1 + 19.0
}

/// Baseline for the `t+…s` stamp under a visited box.
#[must_use]
pub fn stamp_y(state: AgentState) -> f32 {
    position(state).1 + 43.0
}

/// SVG path for the machine edge `from -> to`.
///
/// Same-row edges are straight; a drop to the lower row curves down and a
/// climb back up curves over, so the retry loop reads as a loop.
#[must_use]
pub fn edge_path(from: AgentState, to: AgentState) -> String {
    let (ax, ay) = position(from);
    let (bx, by) = position(to);
    let x1 = ax + HALF_W;
    let y1 = ay + BOX_H / 2.0;
    let x2 = bx - HALF_W;
    let y2 = by + BOX_H / 2.0;
    if (ay - by).abs() < f32::EPSILON {
        format!("M {x1} {y1} L {x2} {y2}")
    } else if by > ay {
        let start_y = ay + BOX_H;
        let ctrl_y = ay + 70.0;
        let ctrl_x = bx - 40.0;
        format!("M {ax} {start_y} C {ax} {ctrl_y}, {ctrl_x} {y2}, {x2} {y2}")
    } else {
        let ctrl_ay = ay - 46.0;
        let ctrl_by = by + 70.0;
        let end_y = by + BOX_H;
        format!("M {ax} {ay} C {ax} {ctrl_ay}, {bx} {ctrl_by}, {bx} {end_y}")
    }
}

/// How a walk ended, in the viewer's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Blocked,
    Returned,
    /// The last thing that happened was a failure. `errored` is not terminal —
    /// the agent may still retry — but it is not "in flight" either, and
    /// saying so would be the overlay's only untrue sentence.
    Errored,
    InFlight,
}

impl Outcome {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Outcome::Blocked => "halted at the permission gate",
            Outcome::Returned => "returned to orchestrator",
            Outcome::Errored => "failed mid-execution",
            Outcome::InFlight => "still in flight",
        }
    }

    /// Whether this outcome should read as a warning.
    #[must_use]
    pub const fn is_adverse(self) -> bool {
        matches!(self, Outcome::Blocked | Outcome::Errored)
    }

    #[must_use]
    pub fn of(walk: &AgentTrajectory) -> Self {
        match walk.last_state() {
            Some(AgentState::Blocked) => Outcome::Blocked,
            Some(AgentState::Returned) => Outcome::Returned,
            Some(AgentState::Errored) => Outcome::Errored,
            _ => Outcome::InFlight,
        }
    }
}

/// One band of the proportional time-in-state strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub state: AgentState,
    /// Width as a percentage of the strip.
    pub percent: f32,
    /// Time actually spent in the state. `None` for the state the agent is
    /// still sitting in — that duration is not known yet and is not invented.
    pub seconds: Option<f32>,
    /// The still-open tail band, drawn dashed.
    pub pending: bool,
}

/// The whole strip.
const FULL_PERCENT: f32 = 100.0;
/// Smallest readable band, as a percentage. Honoured only while every band can
/// have it; a walk with more than `FULL_PERCENT / MIN_PERCENT` steps gets a
/// smaller floor rather than a strip that overflows.
const MIN_PERCENT: f32 = 6.0;
/// Floor for the strip's total span, so a walk with one step (or two steps in
/// the same instant) divides by something sane instead of by zero.
const MIN_TOTAL_SECONDS: f32 = 0.1;
/// Share of the strip given to the still-open tail band, which has no measured
/// duration. It is drawn dashed so it never reads as a measurement.
const PENDING_SHARE: f32 = 0.25;
/// Weight floors for the two bands that have no measured duration: the state an
/// agent is still sitting in, and a tail step with nothing after it. These are
/// strip weights, not motion timings — nothing animates to them.
const PENDING_WEIGHT_FLOOR: f32 = 0.6;
const TAIL_WEIGHT_FLOOR: f32 = 0.4;

/// Split a walk into proportional time-in-state bands.
///
/// The returned widths always sum to `FULL_PERCENT`. Flooring each band at a
/// readable minimum and then *not* renormalising would make a many-step walk
/// sum to well over 100% — 200% for a six-step walk in the shipped fixture —
/// so the strip would overflow whatever styles it and would stop being
/// proportional at all. Instead every band is given the floor, and only what is
/// left of the strip is divided in proportion to the time actually spent.
#[must_use]
pub fn strip(walk: &AgentTrajectory) -> Vec<Band> {
    let total = walk.span_seconds().max(MIN_TOTAL_SECONDS);
    let current = walk.current();
    let mut bands = Vec::with_capacity(walk.steps.len());
    // Pass one: `percent` holds the raw weight in seconds, summed as we go.
    let mut weight_total = 0.0_f32;
    for (i, step) in walk.steps.iter().enumerate() {
        let measured = walk.time_in_state(i);
        let pending = measured.is_none() && current == Some(step.state);
        let weight = match measured {
            Some(d) => d.max(0.0),
            None if pending => (total * PENDING_SHARE).max(PENDING_WEIGHT_FLOOR),
            None => TAIL_WEIGHT_FLOOR,
        };
        weight_total += weight;
        bands.push(Band {
            state: step.state,
            percent: weight,
            seconds: measured,
            pending,
        });
    }

    // Pass two: weights become widths that sum to exactly the strip.
    let count = bands.len();
    if count == 0 {
        return bands;
    }
    let share = FULL_PERCENT / count as f32;
    let floor = MIN_PERCENT.min(share);
    let spare = FULL_PERCENT - floor * count as f32;
    let usable = weight_total.is_finite() && weight_total > 0.0;
    for band in &mut bands {
        let mut fraction = if usable {
            band.percent / weight_total
        } else {
            1.0 / count as f32
        };
        if !fraction.is_finite() {
            fraction = 1.0 / count as f32;
        }
        band.percent = (floor + spare * fraction.clamp(0.0, 1.0)).clamp(0.0, FULL_PERCENT);
    }
    bands
}

/// Whether the walk used this edge — the test for "solid or dashed".
#[must_use]
pub fn edge_walked(walk: &AgentTrajectory, from: AgentState, to: AgentState) -> bool {
    walk.walked_edge(from, to)
}

/// The state the agent sits in now, for the pulsing marker. `None` once it has
/// settled.
#[must_use]
pub fn current(walk: &AgentTrajectory) -> Option<AgentState> {
    walk.current()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_protocol::trajectory::TrajectoryStep;

    fn walk(pairs: &[(AgentState, f32)]) -> AgentTrajectory {
        AgentTrajectory::new(
            "a",
            pairs
                .iter()
                .map(|&(s, t)| TrajectoryStep::new(s, t))
                .collect(),
        )
    }

    #[test]
    fn every_state_has_a_distinct_box() {
        for (i, a) in AgentState::ALL.iter().enumerate() {
            for b in &AgentState::ALL[i + 1..] {
                assert_ne!(position(*a), position(*b), "{a:?} and {b:?} overlap");
            }
        }
    }

    #[test]
    fn every_machine_edge_has_a_path() {
        for (from, to) in AgentState::EDGES {
            let d = edge_path(from, to);
            assert!(d.starts_with("M "), "{from:?}->{to:?}: {d}");
            assert!(!d.contains("NaN"), "{from:?}->{to:?}: {d}");
        }
    }

    #[test]
    fn the_retry_edge_climbs_back_up() {
        let d = edge_path(AgentState::Retrying, AgentState::Executing);
        assert!(d.contains('C'), "retrying -> executing should curve: {d}");
    }

    #[test]
    fn taken_and_untaken_edges_are_distinguished() {
        let blocked = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Blocked, 0.5),
        ]);
        assert!(edge_walked(
            &blocked,
            AgentState::Permission,
            AgentState::Blocked
        ));
        assert!(!edge_walked(
            &blocked,
            AgentState::Permission,
            AgentState::Executing
        ));
        assert_eq!(Outcome::of(&blocked), Outcome::Blocked);
        assert!(Outcome::of(&blocked).is_adverse());
    }

    #[test]
    fn strip_is_proportional_and_labels_only_measured_time() {
        let w = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 2.0),
            (AgentState::Context, 10.0),
        ]);
        let bands = strip(&w);
        assert_eq!(bands.len(), 3);
        assert_eq!(bands[0].seconds, Some(2.0));
        assert_eq!(bands[1].seconds, Some(8.0));
        assert!(bands[1].percent > bands[0].percent);
        // the open tail is dashed and carries no invented duration
        assert!(bands[2].pending);
        assert_eq!(bands[2].seconds, None);
    }

    #[test]
    fn a_settled_walk_has_no_pending_band() {
        let w = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Executing, 0.5),
            (AgentState::Synthesizing, 0.6),
            (AgentState::Returned, 0.7),
        ]);
        assert!(strip(&w).iter().all(|b| !b.pending));
        assert_eq!(current(&w), None);
        assert_eq!(Outcome::of(&w), Outcome::Returned);
    }

    /// The strip is presented as proportional, so the widths must add up to the
    /// strip. Flooring each band without renormalising used to make a six-step
    /// walk sum to 200%.
    #[test]
    fn band_widths_always_sum_to_the_whole_strip() {
        let blocked = walk(&[
            (AgentState::Queued, 4.8),
            (AgentState::Dispatched, 4.9),
            (AgentState::Context, 5.0),
            (AgentState::ToolRequest, 5.05),
            (AgentState::Permission, 5.08),
            (AgentState::Blocked, 5.1),
        ]);
        // A long, legal retry loop: 24 steps, more than 100 / MIN_PERCENT.
        let mut long = vec![
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Executing, 0.5),
        ];
        let mut t = 0.5_f32;
        for _ in 0..6 {
            for state in [
                AgentState::Errored,
                AgentState::Retrying,
                AgentState::Executing,
            ] {
                t += 1.0;
                long.push((state, t));
            }
        }
        long.push((AgentState::Synthesizing, t + 1.0));
        long.push((AgentState::Returned, t + 2.0));

        for w in [
            blocked,
            walk(&long),
            walk(&[(AgentState::Queued, 42.6)]),
            walk(&[(AgentState::Queued, 0.0), (AgentState::Dispatched, 0.0)]),
        ] {
            assert_eq!(w.validate(), Ok(()), "the probe walk must itself be legal");
            let bands = strip(&w);
            let sum: f32 = bands.iter().map(|b| b.percent).sum();
            assert!(
                (sum - 100.0).abs() < 0.5,
                "{} bands sum to {sum}%",
                bands.len()
            );
            assert!(
                bands
                    .iter()
                    .all(|b| b.percent.is_finite() && b.percent > 0.0)
            );
        }
    }

    /// A walk that halts at `errored` is legal — nothing follows a failure
    /// until a retry is recorded. The overlay used to call that agent "still
    /// in flight" and not adverse, which is the one thing the plane must never
    /// do: describe a failure as progress.
    #[test]
    fn a_walk_that_halts_at_errored_reads_as_a_failure() {
        let failed = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Executing, 0.5),
            (AgentState::Errored, 0.6),
        ]);
        assert_eq!(failed.validate(), Ok(()), "the walk itself is legal");
        assert_eq!(Outcome::of(&failed), Outcome::Errored);
        assert!(Outcome::of(&failed).is_adverse());
        assert_ne!(Outcome::of(&failed).label(), Outcome::InFlight.label());

        // `retrying` really is in flight — it is backing off for another go.
        let mut retrying = failed.clone();
        retrying
            .steps
            .push(TrajectoryStep::new(AgentState::Retrying, 0.7));
        assert_eq!(retrying.validate(), Ok(()));
        assert_eq!(Outcome::of(&retrying), Outcome::InFlight);
        assert!(!Outcome::of(&retrying).is_adverse());
    }

    #[test]
    fn a_single_queued_step_still_yields_one_band() {
        let w = walk(&[(AgentState::Queued, 42.6)]);
        let bands = strip(&w);
        assert_eq!(bands.len(), 1);
        assert!(bands[0].pending);
        assert!(bands[0].percent >= MIN_PERCENT);
        assert!(bands[0].percent <= 100.0);
        assert!(bands[0].percent.is_finite());
    }
}
