//! Every colour and every rate the plane draws with, resolved from design
//! tokens. Nothing in this module invents a value: the only constants here are
//! token *names*, and a missing token is an error at load, never a fallback.

/// The resolved colour and the buffer canvas strings are written into both
/// live in [`crate::surface`]: the observatory paints through the same two, and
/// a second copy of either is a second colour pipeline. Re-exported here so a
/// palette still reads as one thing.
pub use crate::surface::{ColorBuf, Rgb};

/// A token the plane asked for and the theme did not supply, or supplied in a
/// form that is not a colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenError {
    Missing { name: &'static str },
    NotAColour { name: &'static str },
    NotADuration { name: &'static str },
}

impl core::fmt::Display for TokenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            TokenError::Missing { name } => write!(f, "token `{name}` is not defined"),
            TokenError::NotAColour { name } => {
                write!(f, "token `{name}` is not a parseable colour")
            }
            TokenError::NotADuration { name } => {
                write!(f, "token `{name}` is not a millisecond duration")
            }
        }
    }
}

impl std::error::Error for TokenError {}

/// Parse a colour token value, naming the token if it will not parse.
///
/// The parse itself is [`Rgb::from_token_value`], shared with the observatory;
/// this adds the plane's error vocabulary and nothing else.
///
/// # Errors
/// [`TokenError::NotAColour`] if the value is not a parseable colour.
pub fn parse_token(name: &'static str, value: &str) -> Result<Rgb, TokenError> {
    Rgb::from_token_value(value).ok_or(TokenError::NotAColour { name })
}

/// The theme's token table as the plane consumes it: flat `(name, value)`
/// pairs supplied by the caller. Colour values are `#rrggbb`; motion values
/// are integer milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Tokens<'a> {
    pub colors: &'a [(&'a str, &'a str)],
    pub motion_ms: &'a [(&'a str, u32)],
}

impl Tokens<'_> {
    /// # Errors
    /// [`TokenError::Missing`] or [`TokenError::NotAColour`].
    pub fn color(&self, name: &'static str) -> Result<Rgb, TokenError> {
        let value = self.raw(name).ok_or(TokenError::Missing { name })?;
        parse_token(name, value)
    }

    /// Look a colour token up by a name the fixture supplied. Returns `None`
    /// for an unknown or malformed token so the caller can name the offending
    /// fixture field in its own error.
    #[must_use]
    pub fn try_color(&self, name: &str) -> Option<Rgb> {
        parse_token("fixture", self.raw(name)?).ok()
    }

    fn raw(&self, name: &str) -> Option<&str> {
        self.colors
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v)
    }

    /// # Errors
    /// [`TokenError::Missing`] if the motion token is absent, or
    /// [`TokenError::NotADuration`] if it is zero (a rate cannot be zero).
    pub fn period_ms(&self, name: &'static str) -> Result<f32, TokenError> {
        let (_, ms) = self
            .motion_ms
            .iter()
            .find(|(k, _)| *k == name)
            .ok_or(TokenError::Missing { name })?;
        if *ms == 0 {
            return Err(TokenError::NotADuration { name });
        }
        Ok(*ms as f32 / 1000.0)
    }
}

/// The theme tokens this composite reads, by their names in `tokens.json`.
///
/// Named here so the mapping from a scene role to a design token is written
/// down once and a missing entry fails loudly instead of drawing grey.
pub mod names {
    /// `accent` — the primary accent, and liveness on the plane.
    pub const STATUS_RUNNING: &str = "accent";
    /// `positive` — success and satisfied constraints.
    pub const STATUS_DONE: &str = "positive";
    /// `muted` — supporting type, and anything not yet started.
    pub const STATUS_QUEUED: &str = "muted";
    /// `claim` — the warning register; here, halted at the gate.
    pub const STATUS_BLOCKED: &str = "claim";
    /// `text` — the bright pole of the scene.
    pub const NODE_POLE: &str = "text";
    pub const TEXT_PRIMARY: &str = "text";
    /// `invariant` — rules that must not be violated. The permission ring.
    pub const BOUNDARY_PERMISSION: &str = "invariant";
    /// `surface-0` — the page floor, which is what a contact shadow is.
    pub const SCENE_SHADOW: &str = "surface-0";

    /// `relief-float` — a body breathing in place.
    pub const NODE_BOB: &str = "relief-float";
    /// `node-pulse` — liveness on a graph node.
    pub const NODE_PULSE: &str = "node-pulse";
    /// `command-packet` — a dot travelling an edge the way data moves.
    pub const THREAD_FLOW: &str = "command-packet";
    /// `rising-pulse` — a glint climbing a thread, deck to deck.
    pub const THREAD_RETURN: &str = "rising-pulse";
    /// `fog-drift` — the slowest ambient slide in the kit.
    pub const DECK_SHIMMER: &str = "fog-drift";
    /// `edge-flow` — an edge brightening to show a relation is active.
    pub const SELECT_PULSE: &str = "edge-flow";

    /// Every token the plane reads, in one list.
    ///
    /// The composite library used to keep its own copy of this so it could
    /// print the plane's token list on a card. Two lists, and only one of them
    /// beside the constants — so a token added here simply would not appear on
    /// the page. The list belongs where the names are written down; the page
    /// reads it.
    pub const ALL: [&str; 14] = [
        STATUS_RUNNING,
        STATUS_DONE,
        STATUS_QUEUED,
        STATUS_BLOCKED,
        NODE_POLE,
        TEXT_PRIMARY,
        BOUNDARY_PERMISSION,
        SCENE_SHADOW,
        NODE_BOB,
        NODE_PULSE,
        THREAD_FLOW,
        THREAD_RETURN,
        DECK_SHIMMER,
        SELECT_PULSE,
    ];
}

/// Resolved scene colours.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub running: Rgb,
    pub done: Rgb,
    pub queued: Rgb,
    pub blocked: Rgb,
    pub pole: Rgb,
    pub text: Rgb,
    pub boundary: Rgb,
    pub shadow: Rgb,
}

impl Palette {
    /// # Errors
    /// The first token that is missing or malformed.
    pub fn resolve(tokens: &Tokens<'_>) -> Result<Self, TokenError> {
        Ok(Self {
            running: tokens.color(names::STATUS_RUNNING)?,
            done: tokens.color(names::STATUS_DONE)?,
            queued: tokens.color(names::STATUS_QUEUED)?,
            blocked: tokens.color(names::STATUS_BLOCKED)?,
            pole: tokens.color(names::NODE_POLE)?,
            text: tokens.color(names::TEXT_PRIMARY)?,
            boundary: tokens.color(names::BOUNDARY_PERMISSION)?,
            shadow: tokens.color(names::SCENE_SHADOW)?,
        })
    }
}

/// Resolved animation periods, in seconds. Every ambient motion on the plane
/// is one of these; there are no loose numbers in the frame loop.
#[derive(Clone, Copy, Debug)]
pub struct Rates {
    pub bob: f32,
    pub pulse: f32,
    pub flow: f32,
    pub flow_return: f32,
    pub shimmer: f32,
    pub select: f32,
}

impl Rates {
    /// # Errors
    /// The first motion token that is missing or zero.
    pub fn resolve(tokens: &Tokens<'_>) -> Result<Self, TokenError> {
        Ok(Self {
            bob: tokens.period_ms(names::NODE_BOB)?,
            pulse: tokens.period_ms(names::NODE_PULSE)?,
            flow: tokens.period_ms(names::THREAD_FLOW)?,
            flow_return: tokens.period_ms(names::THREAD_RETURN)?,
            shimmer: tokens.period_ms(names::DECK_SHIMMER)?,
            select: tokens.period_ms(names::SELECT_PULSE)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`names::ALL`] is hand-written, so it can fall behind the constants it
    /// is meant to enumerate — that is exactly how the composite library's
    /// copy of this list went stale. Counting the declarations in this file's
    /// own source is not elegant, but it is the only thing here that a new
    /// token cannot slip past: Rust has no reflection over a module's items.
    #[test]
    fn names_all_lists_every_token_the_module_declares() {
        const SRC: &str = include_str!("palette.rs");
        let module = SRC
            .split("pub mod names {")
            .nth(1)
            .expect("the names module must exist");
        let before_all = module
            .split("pub const ALL:")
            .next()
            .expect("ALL must be declared last in the module");
        let declared = before_all.matches("pub const ").count();
        assert_eq!(
            names::ALL.len(),
            declared,
            "names declares {declared} tokens but ALL lists {} — a token the \
             plane reads would not appear on the composite library card",
            names::ALL.len()
        );
    }

    /// A real token value from the theme. Colours are never written as
    /// literals here — not even in tests.
    fn sample_value() -> &'static str {
        ui_theme::color_pairs()
            .iter()
            .find(|(_, v)| v.starts_with('#'))
            .map(|(_, v)| *v)
            .expect("the theme defines at least one hex colour token")
    }

    #[test]
    fn colour_parses_from_a_token_value() {
        let value = sample_value();
        let c = parse_token("t", value).expect("theme tokens must parse");
        assert_eq!(
            format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
            value.to_lowercase()
        );
    }

    #[test]
    fn malformed_colour_tokens_are_errors_not_fallbacks() {
        let value = sample_value();
        let missing_hash = value.trim_start_matches('#').to_owned();
        let too_short = &value[..value.len() - 1];
        let not_hex = format!("#{}", "zzzzzz");
        for bad in [missing_hash.as_str(), too_short, not_hex.as_str()] {
            assert_eq!(
                parse_token("t", bad),
                Err(TokenError::NotAColour { name: "t" }),
                "`{bad}` must be rejected"
            );
        }
    }

    #[test]
    fn a_missing_token_is_an_error() {
        let tokens = Tokens {
            colors: &[],
            motion_ms: &[],
        };
        assert_eq!(
            tokens.color(names::STATUS_RUNNING),
            Err(TokenError::Missing {
                name: names::STATUS_RUNNING
            })
        );
        assert!(Palette::resolve(&tokens).is_err());
        assert!(Rates::resolve(&tokens).is_err());
    }

    #[test]
    fn a_zero_period_is_an_error() {
        let tokens = Tokens {
            colors: &[],
            motion_ms: &[(names::NODE_BOB, 0)],
        };
        assert_eq!(
            tokens.period_ms(names::NODE_BOB),
            Err(TokenError::NotADuration {
                name: names::NODE_BOB
            })
        );
    }
}
