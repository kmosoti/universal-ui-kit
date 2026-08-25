//! Versioned, renderer-independent commands, events, and snapshots.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Increment { amount: i64 },
    Reset,
    Select { id: Option<u64> },
    ToggleMotion,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub counter: i64,
    pub reduced_motion: bool,
    pub revision: u64,
    pub selected_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    StateChanged {
        protocol_version: u16,
        snapshot: StateSnapshot,
    },
}

/// The workspace's one JSON reader and its strict-field helpers. Public
/// because `ui-theme` and the node-plane scene loader read fixtures too, and
/// a second parser costs more than a public module: the gallery shipped
/// `serde_json` beside this reader until run refine-v040, at 57.4 KiB brotli.
/// Every caller maps [`json::Syntax`] and [`json::Shape`] onto its own error
/// enum, so a loader's errors still name that loader's vocabulary.
pub mod json;

/// Knowledge-corpus loader for the observatory composite (JSON-LD, typed
/// relations, epistemic statuses). Unknown vocabulary is a load error.
pub mod corpus;
/// Agent-trajectory state machine for the node-plane composite. An illegal
/// walk is a validation error, never a drawing.
pub mod trajectory;

/// Portfolio fixture loader for the portfolio template. Unknown vocabulary is
/// a load error, so a fixture can never half-render.
pub mod portfolio;
/// Résumé fixture loader for the résumé template. Unknown vocabulary is a load
/// error, so a fixture can never half-render.
pub mod resume;
