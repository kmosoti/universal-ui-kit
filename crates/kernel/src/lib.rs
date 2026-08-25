//! Deterministic authoritative state transitions.

use ui_protocol::{Command, Event, PROTOCOL_VERSION, StateSnapshot};

#[derive(Clone, Debug, Default)]
pub struct Kernel {
    state: StateSnapshot,
}

impl Kernel {
    #[must_use]
    pub fn snapshot(&self) -> &StateSnapshot {
        &self.state
    }

    pub fn dispatch(&mut self, command: Command) -> Event {
        let next_revision = self.state.revision.saturating_add(1);

        match command {
            Command::Increment { amount } => {
                self.state.counter = self.state.counter.saturating_add(amount);
            }
            Command::Reset => {
                let reduced_motion = self.state.reduced_motion;
                self.state = StateSnapshot {
                    reduced_motion,
                    ..StateSnapshot::default()
                };
            }
            Command::Select { id } => {
                self.state.selected_id = id;
            }
            Command::ToggleMotion => {
                self.state.reduced_motion = !self.state.reduced_motion;
            }
        }

        self.state.revision = next_revision;
        Event::StateChanged {
            protocol_version: PROTOCOL_VERSION,
            snapshot: self.state.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_produce_monotonic_revisions() {
        let mut kernel = Kernel::default();

        kernel.dispatch(Command::Increment { amount: 2 });
        kernel.dispatch(Command::Select { id: Some(7) });

        assert_eq!(kernel.snapshot().counter, 2);
        assert_eq!(kernel.snapshot().selected_id, Some(7));
        assert_eq!(kernel.snapshot().revision, 2);
    }

    #[test]
    fn reset_preserves_the_accessibility_preference() {
        let mut kernel = Kernel::default();

        kernel.dispatch(Command::ToggleMotion);
        kernel.dispatch(Command::Increment { amount: 9 });
        kernel.dispatch(Command::Reset);

        assert!(kernel.snapshot().reduced_motion);
        assert_eq!(kernel.snapshot().counter, 0);
        assert_eq!(kernel.snapshot().revision, 3);
    }

    #[test]
    fn increment_saturates_instead_of_overflowing() {
        let mut kernel = Kernel::default();

        kernel.dispatch(Command::Increment { amount: i64::MAX });
        kernel.dispatch(Command::Increment { amount: 1 });

        assert_eq!(kernel.snapshot().counter, i64::MAX);
    }
}
