//! The plate, read as a field.
//!
//! Before this module the plate was furniture: a quad, five grid lines each
//! way, and a grey band, all identical at every `t`. The bodies breathed and
//! the surface they stood on did not, so nothing said where a body came from.
//!
//! [`Field`] gives that surface three things. A standing swell displaces the
//! grid vertically, small and slow, so the plate reads as a medium under
//! tension. A condensation term thickens and thins the fog band on the same
//! clock, so the fog is the layer where the field gathers rather than a slab
//! pinned across the view. And a rise curve lifts a body out of the surface
//! along its stem when it first appears, so an arriving body condenses out of
//! the plate instead of popping into place at full height.
//!
//! What the field may not do is move data. Altitude is confidence and position
//! is structure; the swell displaces the plate's own grid and the *starting*
//! height of a rise, and a settled body sits at exactly the altitude its
//! confidence buys. [`Field::rise`] returning 1.0 removes the field from the
//! body entirely, which is the state the scene is in within a few seconds of
//! any reveal.
//!
//! Every period here is a `tokens.json` motion duration, read once when the
//! relief is resolved. Nothing in this module allocates, and every term is a
//! pure function of `(position, t)`, so a frame is still reproducible.

use core::f32::consts::TAU;

/// Vertical reach of the swell, in world units, peak to zero. The gauge ceiling
/// is 150, so the surface moves through under two percent of the height range a
/// body can occupy: enough to read as tension, too small to be mistaken for a
/// change in altitude.
const SWELL: f32 = 2.6;
/// Wavelength of the swell along a plate axis, in world units. The plate is 620
/// across, so a little under two full waves cross it.
const WAVELENGTH: f32 = 340.0;
/// The second wave runs at this fraction of the first one's spatial frequency.
/// Not a whole ratio, so the two never lock into a repeating checkerboard.
const CROSS_WAVE: f32 = 0.82;
/// The second wave also travels at this fraction of the first one's rate, and
/// against it, which is what stops the pattern from reading as a scroll.
const CROSS_RATE: f32 = -0.6;
/// The motion tokens the field is timed by. A name here that the theme does not
/// define is caught by a test in this module, not by a still plate in the
/// browser.
pub const MOTION_NAMES: [&str; 4] = ["plate-swell", "fog-drift", "rising-pulse", "rise-stagger"];

/// A motion token the field needs and the theme does not define.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingMotion(pub &'static str);

impl core::fmt::Display for MissingMotion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "the theme has no motion token `{}`", self.0)
    }
}

impl std::error::Error for MissingMotion {}

/// The plate's field, timed from the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// Angular rate of the swell, radians per second.
    swell: f32,
    /// Angular rate of the fog's condensation, radians per second.
    fog: f32,
    /// How long one body takes to rise out of the surface, in seconds.
    rise: f32,
    /// How much later each successive body leaves the surface, in seconds.
    /// Across a corpus of thirty-odd bodies the whole reveal still finishes
    /// inside two seconds of the last body's own rise.
    stagger: f32,
}

impl Field {
    /// A field that does not move. Every term is the value the renderer used
    /// before the field existed, so a theme with no motion library draws the
    /// plate exactly as it drew before rather than drawing it wrong.
    pub const STILL: Field = Field {
        swell: 0.0,
        fog: 0.0,
        rise: 0.0,
        stagger: 0.0,
    };

    /// Read the field's periods out of `tokens.json`.
    ///
    /// # Errors
    /// [`MissingMotion`] naming the first token the theme does not carry.
    pub fn from_theme() -> Result<Field, MissingMotion> {
        let rate = |name: &'static str| -> Result<f32, MissingMotion> {
            let ms = ui_theme::tokens()
                .motion(name)
                .ok_or(MissingMotion(name))?
                .duration_ms;
            Ok(TAU / (ms as f32 / 1000.0))
        };
        let seconds = |name: &'static str| -> Result<f32, MissingMotion> {
            let ms = ui_theme::tokens()
                .motion(name)
                .ok_or(MissingMotion(name))?
                .duration_ms;
            Ok(ms as f32 / 1000.0)
        };
        Ok(Field {
            swell: rate(MOTION_NAMES[0])?,
            fog: rate(MOTION_NAMES[1])?,
            rise: seconds(MOTION_NAMES[2])?,
            stagger: seconds(MOTION_NAMES[3])?,
        })
    }

    /// Vertical displacement of the plate surface at world `(x, y)`, in world
    /// units. Two crossing waves, so the surface has a shape rather than a
    /// direction.
    #[must_use]
    pub fn swell(self, x: f32, y: f32, t: f32) -> f32 {
        if self.swell <= 0.0 {
            // A field with no period is a flat plate, at every point and every
            // t. Without this the still field would still have a shape.
            return 0.0;
        }
        let k = TAU / WAVELENGTH;
        let phase = self.swell * t;
        SWELL * 0.5 * ((x * k + phase).sin() + (y * k * CROSS_WAVE + phase * CROSS_RATE).sin())
    }

    /// How much has condensed at the fog line right now, in `[-1, 1]`. The fog
    /// band's line does not move; this is how thick and how dark it reads.
    #[must_use]
    pub fn condensation(self, t: f32) -> f32 {
        (self.fog * t).sin()
    }

    /// How far the `ordinal`-th body has risen out of the surface, `seconds`
    /// after the reveal that started it. Eased out, so a body leaves the plate
    /// quickly and settles into its altitude.
    #[must_use]
    pub fn rise(self, seconds: f32, ordinal: usize) -> f32 {
        if self.rise <= 0.0 {
            return 1.0;
        }
        let u = ((seconds - ordinal as f32 * self.stagger) / self.rise).clamp(0.0, 1.0);
        let left = 1.0 - u;
        1.0 - left * left * left
    }
}

impl Default for Field {
    fn default() -> Self {
        Field::from_theme().unwrap_or(Field::STILL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_times_every_term_of_the_field() {
        let field = Field::from_theme().expect("the shipped theme times the field");
        assert!(field.swell > 0.0 && field.fog > 0.0 && field.rise > 0.0 && field.stagger > 0.0);
        for name in MOTION_NAMES {
            assert!(
                ui_theme::TOKENS_JSON.contains(&format!("\"{name}\"")),
                "{name} is not written down in tokens.json"
            );
        }
    }

    /// The swell stays inside its declared reach at any position and any time.
    /// A field that could exceed it would be competing with the gauge.
    #[test]
    fn the_swell_never_leaves_its_amplitude() {
        let field = Field::from_theme().unwrap();
        let mut peak: f32 = 0.0;
        for step in 0..4_000 {
            let t = step as f32 * 0.037;
            for x in [-310.0_f32, -155.0, 0.0, 155.0, 310.0] {
                for y in [-310.0_f32, -155.0, 0.0, 155.0, 310.0] {
                    peak = peak.max(field.swell(x, y, t).abs());
                }
            }
        }
        assert!(peak <= SWELL + 1e-4, "the swell reached {peak}");
        assert!(peak > SWELL * 0.5, "the swell never gets anywhere: {peak}");
    }

    #[test]
    fn a_still_field_is_the_scene_as_it_was() {
        let still = Field::STILL;
        assert_eq!(still.swell(120.0, -80.0, 9.5), 0.0);
        assert_eq!(still.condensation(9.5), 0.0);
        assert_eq!(still.rise(0.0, 17), 1.0, "a still field hides nothing");
    }

    #[test]
    fn a_rise_starts_on_the_surface_and_finishes_at_altitude() {
        let field = Field::from_theme().unwrap();
        assert_eq!(field.rise(0.0, 0), 0.0);
        assert!(field.rise(0.3, 0) > 0.0);
        assert_eq!(field.rise(60.0, 0), 1.0);
        // The stagger delays a later body and never overtakes an earlier one.
        assert!(field.rise(0.5, 0) > field.rise(0.5, 8));
        assert_eq!(field.rise(0.0, 8), 0.0);
    }
}
