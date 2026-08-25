//! Agent trajectory: the state machine an orchestrated agent actually walked.
//!
//! The legal walk is
//! `queued → dispatched → context → tool_request → permission → executing →
//!  synthesizing → returned`, with two branches: `permission → blocked`
//! (terminal) and `executing → errored → retrying → executing`.
//!
//! An illegal transition is a validation **error**, never a drawing. Renderers
//! call [`AgentTrajectory::validate`] before they plot anything, so a malformed
//! feed fails loudly at load instead of producing a picture that lies.

use serde::{Deserialize, Serialize};

/// One state in the agent lifecycle.
///
/// The variant order is the canonical left-to-right reading order of the
/// happy path followed by the three off-path states, so `all()` doubles as the
/// layout order for the overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// Created, waiting for a slot.
    Queued,
    /// The orchestrator handed it the task.
    Dispatched,
    /// Prompt and working set assembled.
    Context,
    /// Asked for an integration.
    ToolRequest,
    /// The gate — granted or refused.
    Permission,
    /// Running against the integration.
    Executing,
    /// Composing its return value.
    Synthesizing,
    /// Result handed back up. Terminal.
    Returned,
    /// Permission refused. Terminal.
    Blocked,
    /// Failed mid-execution.
    Errored,
    /// Backing off for another attempt.
    Retrying,
}

impl AgentState {
    /// Every state, in overlay layout order.
    pub const ALL: [AgentState; 11] = [
        AgentState::Queued,
        AgentState::Dispatched,
        AgentState::Context,
        AgentState::ToolRequest,
        AgentState::Permission,
        AgentState::Executing,
        AgentState::Synthesizing,
        AgentState::Returned,
        AgentState::Blocked,
        AgentState::Errored,
        AgentState::Retrying,
    ];

    /// Every legal `(from, to)` edge of the machine. This is the whole graph;
    /// [`AgentState::may_follow`] and the overlay both read it, so the drawn
    /// machine and the validated machine can never drift apart.
    pub const EDGES: [(AgentState, AgentState); 11] = [
        (AgentState::Queued, AgentState::Dispatched),
        (AgentState::Dispatched, AgentState::Context),
        (AgentState::Context, AgentState::ToolRequest),
        (AgentState::ToolRequest, AgentState::Permission),
        (AgentState::Permission, AgentState::Executing),
        (AgentState::Executing, AgentState::Synthesizing),
        (AgentState::Synthesizing, AgentState::Returned),
        (AgentState::Permission, AgentState::Blocked),
        (AgentState::Executing, AgentState::Errored),
        (AgentState::Errored, AgentState::Retrying),
        (AgentState::Retrying, AgentState::Executing),
    ];

    /// The only state a walk may start in.
    pub const ENTRY: AgentState = AgentState::Queued;

    /// Stable machine-readable name. Matches the serde representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            AgentState::Queued => "queued",
            AgentState::Dispatched => "dispatched",
            AgentState::Context => "context",
            AgentState::ToolRequest => "tool_request",
            AgentState::Permission => "permission",
            AgentState::Executing => "executing",
            AgentState::Synthesizing => "synthesizing",
            AgentState::Returned => "returned",
            AgentState::Blocked => "blocked",
            AgentState::Errored => "errored",
            AgentState::Retrying => "retrying",
        }
    }

    /// Human label for the overlay node.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            AgentState::Queued => "queued",
            AgentState::Dispatched => "dispatched",
            AgentState::Context => "context load",
            AgentState::ToolRequest => "tool request",
            AgentState::Permission => "permission",
            AgentState::Executing => "executing",
            AgentState::Synthesizing => "synthesizing",
            AgentState::Returned => "returned",
            AgentState::Blocked => "blocked",
            AgentState::Errored => "errored",
            AgentState::Retrying => "retrying",
        }
    }

    /// One-line meaning, shown on the time-in-state strip.
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            AgentState::Queued => "created, waiting for a slot",
            AgentState::Dispatched => "orchestrator handed it the task",
            AgentState::Context => "prompt and working set assembled",
            AgentState::ToolRequest => "asked for an integration",
            AgentState::Permission => "the gate — granted or refused",
            AgentState::Executing => "running against the integration",
            AgentState::Synthesizing => "composing its return value",
            AgentState::Returned => "result handed back up",
            AgentState::Blocked => "terminal — permission refused",
            AgentState::Errored => "failed mid-execution",
            AgentState::Retrying => "backing off for another attempt",
        }
    }

    /// A terminal state has no outgoing edge; nothing may follow it.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, AgentState::Returned | AgentState::Blocked)
    }

    /// Whether `next` is a legal successor of `self`.
    #[must_use]
    pub fn may_follow(self, next: AgentState) -> bool {
        AgentState::EDGES
            .iter()
            .any(|&(from, to)| from == self && to == next)
    }
}

/// One entry of a walk: the state entered, and when it was entered.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrajectoryStep {
    pub state: AgentState,
    /// Seconds since the run started. Monotonic non-decreasing across a walk.
    pub t_seconds: f32,
}

impl TrajectoryStep {
    #[must_use]
    pub const fn new(state: AgentState, t_seconds: f32) -> Self {
        Self { state, t_seconds }
    }
}

/// Why a walk is not a walk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TrajectoryError {
    /// No steps at all. An agent that exists has at least been queued.
    Empty,
    /// A walk must start at [`AgentState::ENTRY`].
    BadEntry { found: AgentState },
    /// No such edge in the machine.
    IllegalTransition {
        from: AgentState,
        to: AgentState,
        index: usize,
    },
    /// Something followed a terminal state.
    PastTerminal { terminal: AgentState, index: usize },
    /// Timestamps ran backwards.
    TimeReversed {
        index: usize,
        previous: f32,
        found: f32,
    },
    /// A timestamp was NaN or infinite.
    TimeNotFinite { index: usize },
    /// A timestamp was before the run started. `t_seconds` is measured from
    /// t0, so a negative value is not a time — and the overlay stamps it
    /// verbatim as `t+-100.0s`, which is not a reading of anything.
    TimeBeforeStart { index: usize, found: f32 },
}

impl core::fmt::Display for TrajectoryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TrajectoryError::Empty => write!(f, "trajectory is empty"),
            TrajectoryError::BadEntry { found } => write!(
                f,
                "trajectory starts at `{}`; the only legal entry is `{}`",
                found.as_str(),
                AgentState::ENTRY.as_str()
            ),
            TrajectoryError::IllegalTransition { from, to, index } => write!(
                f,
                "step {index}: `{}` -> `{}` is not an edge of the agent state machine",
                from.as_str(),
                to.as_str()
            ),
            TrajectoryError::PastTerminal { terminal, index } => write!(
                f,
                "step {index}: `{}` is terminal; nothing may follow it",
                terminal.as_str()
            ),
            TrajectoryError::TimeReversed {
                index,
                previous,
                found,
            } => write!(
                f,
                "step {index}: time ran backwards, {previous}s -> {found}s"
            ),
            TrajectoryError::TimeNotFinite { index } => {
                write!(f, "step {index}: timestamp is not a finite number")
            }
            TrajectoryError::TimeBeforeStart { index, found } => write!(
                f,
                "step {index}: {found}s is before the run started; \
                 t_seconds is measured from t0 and cannot be negative"
            ),
        }
    }
}

impl std::error::Error for TrajectoryError {}

/// The ordered walk one agent took through the machine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentTrajectory {
    /// Id of the agent this walk belongs to.
    pub agent_id: String,
    pub steps: Vec<TrajectoryStep>,
}

impl AgentTrajectory {
    #[must_use]
    pub fn new(agent_id: impl Into<String>, steps: Vec<TrajectoryStep>) -> Self {
        Self {
            agent_id: agent_id.into(),
            steps,
        }
    }

    /// Reject anything that is not a legal walk of the machine.
    ///
    /// # Errors
    /// Returns the first violation found, in step order.
    pub fn validate(&self) -> Result<(), TrajectoryError> {
        let first = self.steps.first().ok_or(TrajectoryError::Empty)?;
        if first.state != AgentState::ENTRY {
            return Err(TrajectoryError::BadEntry { found: first.state });
        }
        if !first.t_seconds.is_finite() {
            return Err(TrajectoryError::TimeNotFinite { index: 0 });
        }
        if first.t_seconds < 0.0 {
            return Err(TrajectoryError::TimeBeforeStart {
                index: 0,
                found: first.t_seconds,
            });
        }

        for index in 1..self.steps.len() {
            let previous = self.steps[index - 1];
            let current = self.steps[index];
            if !current.t_seconds.is_finite() {
                return Err(TrajectoryError::TimeNotFinite { index });
            }
            if current.t_seconds < 0.0 {
                return Err(TrajectoryError::TimeBeforeStart {
                    index,
                    found: current.t_seconds,
                });
            }
            if previous.state.is_terminal() {
                return Err(TrajectoryError::PastTerminal {
                    terminal: previous.state,
                    index,
                });
            }
            if !previous.state.may_follow(current.state) {
                return Err(TrajectoryError::IllegalTransition {
                    from: previous.state,
                    to: current.state,
                    index,
                });
            }
            if current.t_seconds < previous.t_seconds {
                return Err(TrajectoryError::TimeReversed {
                    index,
                    previous: previous.t_seconds,
                    found: current.t_seconds,
                });
            }
        }
        Ok(())
    }

    /// The last state reached.
    #[must_use]
    pub fn last_state(&self) -> Option<AgentState> {
        self.steps.last().map(|s| s.state)
    }

    /// The state the agent is sitting in right now, or `None` if it finished.
    #[must_use]
    pub fn current(&self) -> Option<AgentState> {
        self.last_state().filter(|s| !s.is_terminal())
    }

    /// Whether the walk reached a terminal state.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.last_state().is_some_and(AgentState::is_terminal)
    }

    /// When the agent entered the machine.
    #[must_use]
    pub fn entered_at(&self) -> Option<f32> {
        self.steps.first().map(|s| s.t_seconds)
    }

    /// Wall time from entry to the last recorded step.
    #[must_use]
    pub fn span_seconds(&self) -> f32 {
        match (self.steps.first(), self.steps.last()) {
            (Some(a), Some(b)) => b.t_seconds - a.t_seconds,
            _ => 0.0,
        }
    }

    /// Time spent in the step at `index`. The still-running last state has no
    /// closing timestamp, so it reports `None` rather than inventing one.
    #[must_use]
    pub fn time_in_state(&self, index: usize) -> Option<f32> {
        let here = self.steps.get(index)?;
        let next = self.steps.get(index + 1)?;
        Some(next.t_seconds - here.t_seconds)
    }

    /// Whether `state` was visited, and when it was first entered.
    #[must_use]
    pub fn first_entry_of(&self, state: AgentState) -> Option<f32> {
        self.steps
            .iter()
            .find(|s| s.state == state)
            .map(|s| s.t_seconds)
    }

    /// Whether the walk actually used the edge `from -> to`.
    #[must_use]
    pub fn walked_edge(&self, from: AgentState, to: AgentState) -> bool {
        self.steps
            .windows(2)
            .any(|w| w[0].state == from && w[1].state == to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(pairs: &[(AgentState, f32)]) -> AgentTrajectory {
        AgentTrajectory::new(
            "probe",
            pairs
                .iter()
                .map(|&(state, t)| TrajectoryStep::new(state, t))
                .collect(),
        )
    }

    #[test]
    fn happy_path_validates() {
        let t = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.4),
            (AgentState::Context, 0.5),
            (AgentState::ToolRequest, 0.7),
            (AgentState::Permission, 0.8),
            (AgentState::Executing, 0.9),
            (AgentState::Synthesizing, 3.8),
            (AgentState::Returned, 4.6),
        ]);
        assert_eq!(t.validate(), Ok(()));
        assert!(t.is_settled());
        assert_eq!(t.current(), None);
        assert_eq!(t.last_state(), Some(AgentState::Returned));
    }

    #[test]
    fn permission_to_blocked_is_a_legal_terminal_branch() {
        let t = walk(&[
            (AgentState::Queued, 4.8),
            (AgentState::Dispatched, 4.9),
            (AgentState::Context, 5.0),
            (AgentState::ToolRequest, 5.05),
            (AgentState::Permission, 5.08),
            (AgentState::Blocked, 5.1),
        ]);
        assert_eq!(t.validate(), Ok(()));
        assert!(t.is_settled());
        assert!(t.walked_edge(AgentState::Permission, AgentState::Blocked));
        assert!(!t.walked_edge(AgentState::Permission, AgentState::Executing));
    }

    #[test]
    fn retry_loop_is_legal_and_may_repeat() {
        let t = walk(&[
            (AgentState::Queued, 18.4),
            (AgentState::Dispatched, 18.5),
            (AgentState::Context, 18.7),
            (AgentState::ToolRequest, 19.1),
            (AgentState::Permission, 19.2),
            (AgentState::Executing, 19.4),
            (AgentState::Errored, 26.1),
            (AgentState::Retrying, 26.4),
            (AgentState::Executing, 26.9),
            (AgentState::Errored, 27.5),
            (AgentState::Retrying, 27.8),
            (AgentState::Executing, 28.2),
            (AgentState::Synthesizing, 31.5),
            (AgentState::Returned, 32.9),
        ]);
        assert_eq!(t.validate(), Ok(()));
        assert!(t.walked_edge(AgentState::Executing, AgentState::Errored));
        assert!(t.walked_edge(AgentState::Retrying, AgentState::Executing));
    }

    #[test]
    fn in_flight_walk_reports_a_current_state() {
        let t = walk(&[
            (AgentState::Queued, 33.1),
            (AgentState::Dispatched, 33.2),
            (AgentState::Context, 33.4),
            (AgentState::ToolRequest, 33.9),
            (AgentState::Permission, 34.0),
            (AgentState::Executing, 34.2),
        ]);
        assert_eq!(t.validate(), Ok(()));
        assert!(!t.is_settled());
        assert_eq!(t.current(), Some(AgentState::Executing));
        assert_eq!(t.time_in_state(5), None);
        let queued_for = t.time_in_state(0).expect("queued has a closing step");
        assert!((queued_for - 0.1).abs() < 1e-4, "got {queued_for}");
    }

    #[test]
    fn queued_alone_is_a_legal_walk() {
        let t = walk(&[(AgentState::Queued, 42.6)]);
        assert_eq!(t.validate(), Ok(()));
        assert_eq!(t.current(), Some(AgentState::Queued));
        assert_eq!(t.span_seconds(), 0.0);
    }

    #[test]
    fn empty_walk_is_rejected() {
        assert_eq!(walk(&[]).validate(), Err(TrajectoryError::Empty));
    }

    #[test]
    fn walk_must_start_queued() {
        let t = walk(&[(AgentState::Dispatched, 0.0), (AgentState::Context, 0.1)]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::BadEntry {
                found: AgentState::Dispatched
            })
        );
    }

    #[test]
    fn skipping_a_state_is_rejected() {
        let t = walk(&[(AgentState::Queued, 0.0), (AgentState::Executing, 0.2)]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::IllegalTransition {
                from: AgentState::Queued,
                to: AgentState::Executing,
                index: 1,
            })
        );
    }

    #[test]
    fn permission_may_not_reach_synthesizing() {
        let t = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Synthesizing, 0.5),
        ]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::IllegalTransition {
                from: AgentState::Permission,
                to: AgentState::Synthesizing,
                index: 5,
            })
        );
    }

    #[test]
    fn nothing_may_follow_a_terminal_state() {
        let t = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Blocked, 0.5),
            (AgentState::Executing, 0.6),
        ]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::PastTerminal {
                terminal: AgentState::Blocked,
                index: 6,
            })
        );
    }

    #[test]
    fn returned_may_not_be_reopened() {
        let t = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Executing, 0.5),
            (AgentState::Synthesizing, 0.6),
            (AgentState::Returned, 0.7),
            (AgentState::Retrying, 0.8),
        ]);
        assert!(matches!(
            t.validate(),
            Err(TrajectoryError::PastTerminal { .. })
        ));
    }

    #[test]
    fn errored_may_not_jump_straight_back_to_executing() {
        let t = walk(&[
            (AgentState::Queued, 0.0),
            (AgentState::Dispatched, 0.1),
            (AgentState::Context, 0.2),
            (AgentState::ToolRequest, 0.3),
            (AgentState::Permission, 0.4),
            (AgentState::Executing, 0.5),
            (AgentState::Errored, 0.6),
            (AgentState::Executing, 0.7),
        ]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::IllegalTransition {
                from: AgentState::Errored,
                to: AgentState::Executing,
                index: 7,
            })
        );
    }

    #[test]
    fn time_may_not_run_backwards() {
        let t = walk(&[(AgentState::Queued, 5.0), (AgentState::Dispatched, 4.0)]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::TimeReversed {
                index: 1,
                previous: 5.0,
                found: 4.0,
            })
        );
    }

    #[test]
    fn non_finite_time_is_rejected() {
        let t = walk(&[(AgentState::Queued, f32::NAN)]);
        assert_eq!(
            t.validate(),
            Err(TrajectoryError::TimeNotFinite { index: 0 })
        );
    }

    /// `t_seconds` is measured from the start of the run. A negative value is
    /// not a late arrival, it is a broken feed — and the overlay would stamp
    /// the box `t+-100.0s`.
    #[test]
    fn time_before_the_start_of_the_run_is_rejected() {
        assert_eq!(
            walk(&[(AgentState::Queued, -100.0)]).validate(),
            Err(TrajectoryError::TimeBeforeStart {
                index: 0,
                found: -100.0,
            })
        );
        assert_eq!(
            walk(&[(AgentState::Queued, 0.0), (AgentState::Dispatched, -0.5)]).validate(),
            Err(TrajectoryError::TimeBeforeStart {
                index: 1,
                found: -0.5,
            }),
            "a negative stamp is named for what it is, not merely as a reversal"
        );
        // a reversal between two legal stamps is still a reversal
        assert_eq!(
            walk(&[(AgentState::Queued, 5.0), (AgentState::Dispatched, 4.0)]).validate(),
            Err(TrajectoryError::TimeReversed {
                index: 1,
                previous: 5.0,
                found: 4.0,
            })
        );
        assert_eq!(walk(&[(AgentState::Queued, 0.0)]).validate(), Ok(()));
    }

    #[test]
    fn every_edge_of_the_machine_is_reachable_from_the_entry() {
        // The drawn machine and the validated machine are the same graph.
        let mut seen = vec![AgentState::ENTRY];
        let mut frontier = vec![AgentState::ENTRY];
        while let Some(state) = frontier.pop() {
            for &(from, to) in AgentState::EDGES.iter() {
                if from == state && !seen.contains(&to) {
                    seen.push(to);
                    frontier.push(to);
                }
            }
        }
        for state in AgentState::ALL {
            assert!(seen.contains(&state), "{} unreachable", state.as_str());
        }
    }

    #[test]
    fn terminals_have_no_outgoing_edges() {
        for &(from, to) in AgentState::EDGES.iter() {
            assert!(
                !from.is_terminal(),
                "terminal {} has an edge to {}",
                from.as_str(),
                to.as_str()
            );
        }
    }
}
