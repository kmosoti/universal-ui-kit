//! How high a body stands.
//!
//! The other half of the valve. [`Altitude`] can only be built from a
//! [`Confidence`], and a `Confidence` can only be built from an epistemic
//! status or inherited from another `Confidence`. Neither type carries a
//! coordinate, so nothing on this side of the wall can reach a position — just
//! as nothing in `structure.rs` can reach a status.

use ui_protocol::corpus::Confidence;

/// Height of a fully evidenced body above the plate, in world units. This is
/// the top of the calibrated gauge.
pub const CEILING: f32 = 150.0;

/// Height of a stem, in world units above the plate.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Altitude(f32);

impl Altitude {
    /// The one constructor. Its only argument is a confidence.
    #[must_use]
    pub fn of(confidence: Confidence) -> Self {
        Altitude(confidence.get() * CEILING)
    }

    #[must_use]
    pub fn z(self) -> f32 {
        self.0
    }

    /// Normalised height in `[0, 1]` — what the gauge reads.
    #[must_use]
    pub fn fraction(self) -> f32 {
        self.0 / CEILING
    }

    /// Bodies below this line are in the fog: located and typed, not made out.
    #[must_use]
    pub fn hypothesis_line() -> f32 {
        Confidence::FOG_CEILING * CEILING
    }

    /// A small vertical breath so the plate reads as alive without anything
    /// moving on it. Deterministic in `(t, seed)` and applied at draw time
    /// only — the stored altitude never changes, so a body cannot drift.
    #[must_use]
    pub fn shimmer(self, t: f32, seed: f32) -> f32 {
        self.0 + (t * 0.45 + seed).sin() * 3.5
    }
}

/// Ticks on the calibrated gauge: the four resolutions, by name and fraction.
pub const GAUGE_MARKS: [(&str, f32); 4] = [
    ("fog", 0.0),
    ("hypothesis", 0.40),
    ("plausible", 0.66),
    ("supported", 1.0),
];
