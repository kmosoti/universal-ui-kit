//! Shared semantic design tokens for every surface in the kit.
//!
//! `assets/tokens.json` is the single source of truth. Nothing in the
//! workspace may carry a hex literal or a magic duration of its own; it reads
//! one from here instead. The JSON is embedded at compile time and parsed
//! exactly once, so consumers hold `&'static` data and render loops allocate
//! nothing.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ui_protocol::json::{self, Json};

pub const BASE_CSS: &str = include_str!("../assets/base.css");

/// The raw token document, verbatim. Exposed so a build step or a test can
/// diff the shipped bytes without going through the parser.
pub const TOKENS_JSON: &str = include_str!("../assets/tokens.json");

/// One colour token with the semantics that justify it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorToken {
    /// CSS value exactly as authored: `#rrggbb` or `rgba(r,g,b,a)`.
    pub value: String,
    /// Which family the colour belongs to (Ground, Ink, Signal, ...).
    pub family: String,
    /// What the colour means. One sentence, no hedging.
    pub role: String,
    /// Where it belongs.
    pub use_for: Vec<String>,
    /// Where it does not.
    pub avoid: Vec<String>,
}

/// One motion token with the semantics that justify it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotionToken {
    pub duration_ms: u32,
    pub easing: String,
    /// `"1"`, `"3"`, `"ambient"`, `"idle only"`, `"per event"`. A count is
    /// not always a number, so this stays text and is never arithmetic.
    pub iterations: String,
    /// What the motion means.
    pub means: String,
    pub use_for: Vec<String>,
    pub avoid: Vec<String>,
}

/// The whole token document.
#[derive(Clone, Debug)]
pub struct Tokens {
    pub color: BTreeMap<String, ColorToken>,
    pub motion: BTreeMap<String, MotionToken>,
    pub space: BTreeMap<String, String>,
    pub radius: BTreeMap<String, String>,
}

impl Tokens {
    /// Look up a colour, or `None` if the name is not in the library.
    #[must_use]
    pub fn color(&self, name: &str) -> Option<&ColorToken> {
        self.color.get(name)
    }

    /// Look up a motion, or `None` if the name is not in the library.
    #[must_use]
    pub fn motion(&self, name: &str) -> Option<&MotionToken> {
        self.motion.get(name)
    }

    /// Colours of one family, in library order.
    pub fn family<'a>(
        &'a self,
        family: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a ColorToken)> {
        self.color
            .iter()
            .filter(move |(_, c)| c.family == family)
            .map(|(n, c)| (n.as_str(), c))
    }
}

/// Why the token document did not read. Reached only through the panic in
/// [`tokens`]: the document is compiled in, so a failure here is a broken
/// build, not a runtime condition a caller can handle.
enum DocError {
    Syntax(json::Syntax),
    Shape(json::Shape),
    /// `duration_ms` was a number, but not a whole count of milliseconds.
    Duration(f64),
}

impl From<json::Syntax> for DocError {
    fn from(why: json::Syntax) -> Self {
        DocError::Syntax(why)
    }
}

impl From<json::Shape> for DocError {
    fn from(why: json::Shape) -> Self {
        DocError::Shape(why)
    }
}

impl core::fmt::Display for DocError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DocError::Syntax(why) => write!(f, "{} at byte {}", why.what, why.at),
            DocError::Shape(json::Shape::NotAnObject { object }) => {
                write!(f, "`{object}` is not an object")
            }
            DocError::Shape(json::Shape::Missing { object, field }) => {
                write!(f, "`{object}` has no `{field}`")
            }
            DocError::Shape(json::Shape::WrongType {
                object,
                field,
                want,
            }) => write!(f, "`{object}`.`{field}` is not {want}"),
            DocError::Shape(json::Shape::Unknown { object, field }) => {
                write!(f, "`{object}` has no field called `{field}`")
            }
            DocError::Duration(ms) => {
                write!(f, "duration_ms is {ms}, not a whole millisecond count")
            }
        }
    }
}

const COLOR_FIELDS: [&str; 5] = ["value", "family", "role", "use", "avoid"];
const MOTION_FIELDS: [&str; 6] = [
    "duration_ms",
    "easing",
    "iterations",
    "means",
    "use",
    "avoid",
];

/// The fields of one section, or a shape error if the section is not an
/// object. Every section of `tokens.json` is a name-to-token map.
fn section<'a>(doc: &'a Json, name: &'static str) -> Result<&'a [(String, Json)], DocError> {
    let node = json::field(doc, "tokens.json", name)?;
    node.entries()
        .ok_or(DocError::Shape(json::Shape::NotAnObject { object: name }))
}

/// A section of plain strings: `space` and `radius`.
fn scale(doc: &Json, name: &'static str) -> Result<BTreeMap<String, String>, DocError> {
    let mut out = BTreeMap::new();
    for (key, node) in section(doc, name)? {
        match node {
            Json::Str(value) => out.insert(key.clone(), value.clone()),
            _ => {
                return Err(DocError::Shape(json::Shape::WrongType {
                    object: name,
                    field: "a step",
                    want: "a string",
                }));
            }
        };
    }
    Ok(out)
}

/// Read `tokens.json` with the workspace's one JSON reader.
///
/// Stricter than the `serde_json` call this replaced: that one ignored a key
/// it did not know, so a token field typed `"avoidd"` loaded as an empty
/// list. Here an unknown key stops the load, which is the same rule every
/// fixture loader in `ui_protocol` follows.
fn read_tokens(src: &str) -> Result<Tokens, DocError> {
    let doc = Json::parse(src)?;
    json::only(
        &doc,
        "tokens.json",
        &["$comment", "color", "motion", "space", "radius"],
    )?;

    let mut color = BTreeMap::new();
    for (name, node) in section(&doc, "color")? {
        json::only(node, "colour token", &COLOR_FIELDS)?;
        color.insert(
            name.clone(),
            ColorToken {
                value: json::text(node, "colour token", "value")?,
                family: json::text(node, "colour token", "family")?,
                role: json::text(node, "colour token", "role")?,
                use_for: json::strings(node, "colour token", "use")?,
                avoid: json::strings(node, "colour token", "avoid")?,
            },
        );
    }

    let mut motion = BTreeMap::new();
    for (name, node) in section(&doc, "motion")? {
        json::only(node, "motion token", &MOTION_FIELDS)?;
        let ms = json::num(node, "motion token", "duration_ms")?;
        if ms.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&ms) {
            return Err(DocError::Duration(ms));
        }
        motion.insert(
            name.clone(),
            MotionToken {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                duration_ms: ms as u32,
                easing: json::text(node, "motion token", "easing")?,
                iterations: json::text(node, "motion token", "iterations")?,
                means: json::text(node, "motion token", "means")?,
                use_for: json::strings(node, "motion token", "use")?,
                avoid: json::strings(node, "motion token", "avoid")?,
            },
        );
    }

    Ok(Tokens {
        color,
        motion,
        space: scale(&doc, "space")?,
        radius: scale(&doc, "radius")?,
    })
}

static PARSED: OnceLock<Tokens> = OnceLock::new();

/// The parsed token document. Parsed once per process; every later call is a
/// pointer read, so this is safe to call from inside a render.
///
/// # Panics
/// Only if `tokens.json` is malformed, which a `ui-theme` test forbids.
#[must_use]
pub fn tokens() -> &'static Tokens {
    PARSED.get_or_init(|| match read_tokens(TOKENS_JSON) {
        Ok(doc) => doc,
        Err(why) => panic!("crates/theme/assets/tokens.json is malformed: {why}"),
    })
}

/// Every colour as `(name, css value)`, in library order.
///
/// The scene composites want a flat table they can look a token up in without
/// pulling in a map type. This is that table, borrowed from the parsed
/// document, so it costs one `OnceLock` read and allocates nothing per frame.
#[must_use]
pub fn color_pairs() -> &'static [(&'static str, &'static str)] {
    static PAIRS: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        tokens()
            .color
            .iter()
            .map(|(name, token)| (name.as_str(), token.value.as_str()))
            .collect()
    })
}

/// Every motion as `(name, duration in milliseconds)`, in library order.
#[must_use]
pub fn motion_pairs() -> &'static [(&'static str, u32)] {
    static PAIRS: OnceLock<Vec<(&'static str, u32)>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        tokens()
            .motion
            .iter()
            .map(|(name, token)| (name.as_str(), token.duration_ms))
            .collect()
    })
}

/// A colour resolved to opaque 8-bit sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

/// Why a colour value could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorParseError {
    /// Not `#rrggbb` and not `rgba(...)`.
    UnknownSyntax,
    /// The right shape but a component would not parse.
    BadComponent,
}

/// Parse a colour value into a colour plus its alpha. Explicit `Result`: a
/// malformed value is an error the caller must see, never a silent black.
///
/// This is the one colour parser in the kit. It accepts every form a token,
/// a stylesheet, or a browser's computed style can hand back: `#rgb`,
/// `#rgba`, `#rrggbb`, `#rrggbbaa`, and `rgb()` / `rgba()` with comma,
/// space, or slash separators. Both scene composites resolve their palettes
/// through it rather than carrying parsers of their own.
///
/// # Errors
/// Returns [`ColorParseError`] when the value is not a supported syntax.
pub fn parse_color(value: &str) -> Result<(Rgb, f64), ColorParseError> {
    let v = value.trim();
    if let Some(hex) = v.strip_prefix('#') {
        // The arms below index by byte. `#\u{20ac}` is one char and three
        // bytes, so without this guard a non-hex value would panic on a char
        // boundary rather than simply failing to parse.
        if !hex.is_ascii() {
            return Err(ColorParseError::BadComponent);
        }
        let wide = |i: usize| -> Result<f64, ColorParseError> {
            u8::from_str_radix(&hex[i..i + 2], 16)
                .map(f64::from)
                .map_err(|_| ColorParseError::BadComponent)
        };
        let narrow = |i: usize| -> Result<f64, ColorParseError> {
            u8::from_str_radix(&hex[i..=i], 16)
                .map(|n| f64::from(n) * 17.0)
                .map_err(|_| ColorParseError::BadComponent)
        };
        let rgb3 = |a: f64| -> Result<(Rgb, f64), ColorParseError> {
            Ok((
                Rgb {
                    r: narrow(0)?,
                    g: narrow(1)?,
                    b: narrow(2)?,
                },
                a,
            ))
        };
        let rgb6 = |a: f64| -> Result<(Rgb, f64), ColorParseError> {
            Ok((
                Rgb {
                    r: wide(0)?,
                    g: wide(2)?,
                    b: wide(4)?,
                },
                a,
            ))
        };
        return match hex.len() {
            3 => rgb3(1.0),
            4 => rgb3(narrow(3)? / 255.0),
            6 => rgb6(1.0),
            8 => rgb6(wide(6)? / 255.0),
            _ => Err(ColorParseError::UnknownSyntax),
        };
    }
    let inner = v
        .strip_prefix("rgba(")
        .or_else(|| v.strip_prefix("rgb("))
        .and_then(|s| s.strip_suffix(')'))
        .ok_or(ColorParseError::UnknownSyntax)?;
    let mut parts = inner.split([',', ' ', '/']).filter(|p| !p.is_empty());
    let mut next = || -> Result<f64, ColorParseError> {
        parts
            .next()
            .ok_or(ColorParseError::BadComponent)?
            .trim()
            .parse::<f64>()
            .map_err(|_| ColorParseError::BadComponent)
    };
    let r = next()?;
    let g = next()?;
    let b = next()?;
    let a = next().unwrap_or(1.0);
    Ok((Rgb { r, g, b }, a))
}

/// Composite a translucent colour over an opaque backdrop.
#[must_use]
pub fn flatten(fg: Rgb, alpha: f64, bg: Rgb) -> Rgb {
    if alpha >= 1.0 {
        return fg;
    }
    Rgb {
        r: fg.r * alpha + bg.r * (1.0 - alpha),
        g: fg.g * alpha + bg.g * (1.0 - alpha),
        b: fg.b * alpha + bg.b * (1.0 - alpha),
    }
}

fn linearize(channel: f64) -> f64 {
    let s = channel / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance.
#[must_use]
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * linearize(c.r) + 0.7152 * linearize(c.g) + 0.0722 * linearize(c.b)
}

/// WCAG contrast ratio, always >= 1.0 and order-independent.
#[must_use]
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The two reference backdrops every token is measured against.
pub const GROUND: Rgb = Rgb {
    r: 7.0,
    g: 11.0,
    b: 20.0,
};
pub const INK: Rgb = Rgb {
    r: 237.0,
    g: 245.0,
    b: 255.0,
};

/// Resolve a token value to the colour actually seen on the page ground.
///
/// # Errors
/// Propagates [`parse_color`].
pub fn resolved_on_ground(value: &str) -> Result<Rgb, ColorParseError> {
    let (rgb, a) = parse_color(value)?;
    Ok(flatten(rgb, a, GROUND))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `serde_json` call this replaced ignored a key it did not know, so
    /// a token field typed `"avoidd"` loaded as an empty list and the library
    /// page printed a token with nothing to avoid. The hand reader refuses it.
    #[test]
    fn a_mistyped_token_field_is_refused_rather_than_dropped() {
        let typo = TOKENS_JSON.replacen("\"avoid\":", "\"avoidd\":", 1);
        assert_ne!(typo, TOKENS_JSON, "the tamper must apply");
        let why = read_tokens(&typo).expect_err("an unknown key must stop the load");
        assert!(
            why.to_string().contains("avoidd"),
            "the error must name the key: {why}"
        );
        // ...and the document as shipped still reads.
        assert!(read_tokens(TOKENS_JSON).is_ok());
    }

    /// A duration that is not a whole millisecond count is refused by name.
    #[test]
    fn a_fractional_duration_is_refused() {
        let bad = TOKENS_JSON.replacen("\"duration_ms\": 18000", "\"duration_ms\": 180.5", 1);
        assert_ne!(bad, TOKENS_JSON, "the tamper must apply");
        let why = read_tokens(&bad).expect_err("180.5 ms is not a count of milliseconds");
        assert!(why.to_string().contains("180.5"), "{why}");
    }

    #[test]
    fn tokens_parse_and_are_complete() {
        let t = tokens();
        assert_eq!(t.color.len(), 12, "colour library size is locked");
        assert_eq!(t.motion.len(), 17, "motion library size is locked");
        assert!(!t.space.is_empty());
        assert!(!t.radius.is_empty());
    }

    #[test]
    fn every_colour_carries_its_semantics() {
        for (name, c) in &tokens().color {
            assert!(!c.role.trim().is_empty(), "{name} has no role");
            assert!(!c.family.trim().is_empty(), "{name} has no family");
            assert!(!c.use_for.is_empty(), "{name} says nothing to use it for");
            assert!(!c.avoid.is_empty(), "{name} says nothing to avoid");
            assert!(
                resolved_on_ground(&c.value).is_ok(),
                "{name} has an unparseable value {}",
                c.value
            );
        }
    }

    #[test]
    fn every_motion_carries_its_semantics() {
        for (name, m) in &tokens().motion {
            assert!(m.duration_ms > 0, "{name} has no duration");
            assert!(!m.easing.trim().is_empty(), "{name} has no easing");
            assert!(
                !m.iterations.trim().is_empty(),
                "{name} has no iteration count"
            );
            assert!(!m.means.trim().is_empty(), "{name} means nothing");
            assert!(!m.use_for.is_empty(), "{name} says nothing to use it for");
            assert!(!m.avoid.is_empty(), "{name} says nothing to avoid");
        }
    }

    /// Every token named in tokens.json must exist as a CSS variable, or the
    /// library page and the stylesheet can drift apart.
    #[test]
    fn base_css_declares_every_colour_token() {
        for name in tokens().color.keys() {
            let decl = format!("--{name}:");
            assert!(
                BASE_CSS.contains(&decl),
                "base.css is missing the variable {decl}"
            );
        }
        for name in tokens().space.keys() {
            assert!(BASE_CSS.contains(&format!("--space-{name}:")));
        }
        for name in tokens().radius.keys() {
            assert!(BASE_CSS.contains(&format!("--radius-{name}:")));
        }
    }

    /// A declared value is not enough: it must be the *same colour*. Before
    /// this test, `tokens.json` could say `accent: #ff00ff` while `base.css`
    /// still painted `#8be9fd`, and every gate stayed green — the inventory
    /// page would print one colour and the page around it would show another.
    #[test]
    fn base_css_colour_values_match_the_tokens() {
        for (name, token) in &tokens().color {
            let declared = css_var(&format!("--{name}"))
                .unwrap_or_else(|| panic!("base.css does not declare --{name}"));
            let want = parse_color(&token.value)
                .unwrap_or_else(|_| panic!("tokens.json {name} = {}", token.value));
            let got =
                parse_color(declared).unwrap_or_else(|_| panic!("base.css --{name} = {declared}"));
            assert_eq!(
                want, got,
                "--{name} has forked: tokens.json says {}, base.css says {declared}",
                token.value
            );
        }
    }

    /// Same for durations. A `--motion-<name>` variable must carry exactly the
    /// milliseconds the motion of that name is authored with.
    #[test]
    fn base_css_motion_variables_match_the_tokens() {
        // The two variables whose names are roles rather than token names.
        for (var, token_name) in [
            ("--motion-fast", "hover-lift"),
            ("--motion-normal", "view-in"),
        ] {
            let declared = css_var(var).unwrap_or_else(|| panic!("base.css lacks {var}"));
            let want = tokens().motion(token_name).expect(token_name).duration_ms;
            assert_eq!(
                parse_ms(declared),
                Some(want),
                "{var} is {declared}, but {token_name} is {want}ms"
            );
        }
        // Every other --motion-<name> must name a real motion and match it.
        let mut checked = 0;
        for line in BASE_CSS.lines() {
            let Some(rest) = line.trim().strip_prefix("--motion-") else {
                continue;
            };
            let Some((name, value)) = rest.split_once(':') else {
                continue;
            };
            if name == "fast" || name == "normal" {
                continue;
            }
            let token = tokens().motion(name).unwrap_or_else(|| {
                panic!("base.css declares --motion-{name}, which is not a token")
            });
            assert_eq!(
                parse_ms(value.trim().trim_end_matches(';')),
                Some(token.duration_ms),
                "--motion-{name} has forked from tokens.json"
            );
            checked += 1;
        }
        assert!(checked > 0, "no per-token motion variables were checked");
    }

    /// Every `--<name>-rgb` channel list must be the channels of the token of
    /// that name. The lists exist so a rule can spend a token at partial
    /// alpha; if one drifts, the tint is a different colour from the token it
    /// claims to be.
    #[test]
    fn base_css_channel_lists_match_the_tokens() {
        let mut checked = 0;
        for line in BASE_CSS.lines() {
            let line = line.trim();
            let Some((var, list)) = line.split_once(':') else {
                continue;
            };
            let Some(name) = var.strip_prefix("--").and_then(|v| v.strip_suffix("-rgb")) else {
                continue;
            };
            let token = tokens()
                .color(name)
                .unwrap_or_else(|| panic!("base.css declares --{name}-rgb, which is no token"));
            let (want, _) = parse_color(&token.value).expect(name);
            let got: Vec<f64> = list
                .trim()
                .trim_end_matches(';')
                .split_whitespace()
                .filter_map(|c| c.parse().ok())
                .collect();
            assert_eq!(
                got,
                vec![want.r, want.g, want.b],
                "--{name}-rgb has forked from tokens.json ({})",
                token.value
            );
            checked += 1;
        }
        assert!(checked > 0, "no channel lists were checked");
    }

    /// A token colour may appear in `base.css` exactly once: as its own
    /// declaration. Before this test, fifteen rules painted the accent as the
    /// decimal literal `rgba(139, 233, 253, a)` — the same colour as
    /// `--accent`, written out by hand. Moving `accent` in tokens.json
    /// recoloured the swatches and the eyebrows and left the brand mark, the
    /// control tints, the focus rings, the grid and the node halo cyan. Both
    /// halves were "green" because every gate only ever compared the
    /// `--accent:` declaration.
    #[test]
    fn base_css_never_repeats_a_token_colour_as_a_literal() {
        for (name, token) in &tokens().color {
            let (want, _) = parse_color(&token.value).expect(name);
            let own_declaration = format!("--{name}:");
            for (number, line) in BASE_CSS.lines().enumerate() {
                if line.trim().starts_with(&own_declaration) {
                    continue;
                }
                for literal in rgb_literals(line) {
                    assert!(
                        literal != (want.r, want.g, want.b),
                        "base.css:{} spells the {name} token out as a literal: {}\n         \
                         use rgb(var(--{name}-rgb) / <alpha>) so it follows the token",
                        number + 1,
                        line.trim()
                    );
                }
            }
        }
    }

    /// Every `rgb(...)`/`rgba(...)` literal on a line, as raw channels.
    /// `rgb(var(--accent-rgb) / 0.42)` yields nothing: it has no channels of
    /// its own, which is the entire point of it.
    fn rgb_literals(line: &str) -> Vec<(f64, f64, f64)> {
        let mut found = Vec::new();
        let mut rest = line;
        while let Some(at) = rest.find("rgb") {
            let after = &rest[at..];
            // `rgb(` opens at 3, `rgba(` at 4; anything else is a word that
            // merely contains "rgb", such as `--accent-rgb`.
            match after.find('(') {
                Some(open) if open <= 4 => {
                    let inner = &after[open + 1..];
                    let end = inner.find(')').unwrap_or(inner.len());
                    let channels: Vec<f64> = inner[..end]
                        .split([',', ' ', '/'])
                        .filter_map(|c| c.trim().parse().ok())
                        .collect();
                    if channels.len() >= 3 {
                        found.push((channels[0], channels[1], channels[2]));
                    }
                    rest = &after[open + 1..];
                }
                _ => rest = &after[3..],
            }
        }
        found
    }

    /// The reference backdrops are the ground and the ink of the library. If
    /// `surface-0` moves and `GROUND` does not, every contrast ratio the
    /// colour page prints is measured against a page that no longer exists.
    #[test]
    fn ground_and_ink_are_the_tokens_they_claim_to_be() {
        for (constant, token_name) in [(GROUND, "surface-0"), (INK, "text")] {
            let token = tokens().color(token_name).expect(token_name);
            let (rgb, alpha) = parse_color(&token.value).expect(token_name);
            assert!(
                (alpha - 1.0).abs() < f64::EPSILON,
                "{token_name} is a reference backdrop and must be opaque"
            );
            assert_eq!(
                constant, rgb,
                "the {token_name} reference no longer matches tokens.json"
            );
        }
    }

    /// Read one custom property out of `base.css`. Test-only: the shipped
    /// stylesheet is handed to the browser verbatim, never parsed at runtime.
    fn css_var(name: &str) -> Option<&'static str> {
        BASE_CSS.lines().find_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix(name)?.strip_prefix(':')?;
            Some(rest.trim().trim_end_matches(';').trim())
        })
    }

    /// `160ms` or `2.6s` to whole milliseconds.
    fn parse_ms(value: &str) -> Option<u32> {
        if let Some(n) = value.strip_suffix("ms") {
            return n.trim().parse().ok();
        }
        let n: f64 = value.strip_suffix('s')?.trim().parse().ok()?;
        Some((n * 1000.0).round() as u32)
    }

    #[test]
    fn hex_and_rgba_both_parse() {
        let (rgb, a) = parse_color("#8be9fd").expect("hex");
        assert_eq!((rgb.r, rgb.g, rgb.b, a), (139.0, 233.0, 253.0, 1.0));
        let (rgb, a) = parse_color("rgba(15,23,42,0.78)").expect("rgba");
        assert_eq!((rgb.r, rgb.g, rgb.b, a), (15.0, 23.0, 42.0, 0.78));
    }

    #[test]
    fn malformed_colour_is_an_error_not_a_default() {
        assert_eq!(parse_color("teal"), Err(ColorParseError::UnknownSyntax));
        assert_eq!(parse_color("#8be9f"), Err(ColorParseError::UnknownSyntax));
        assert_eq!(parse_color("#zzzzzz"), Err(ColorParseError::BadComponent));
        assert_eq!(parse_color("rgba(1,2)"), Err(ColorParseError::BadComponent));
    }

    #[test]
    fn contrast_matches_known_wcag_values() {
        // Pure white on pure black is the definitional 21:1.
        let white = Rgb {
            r: 255.0,
            g: 255.0,
            b: 255.0,
        };
        let black = Rgb {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        };
        assert!((contrast(white, black) - 21.0).abs() < 1e-9);
        assert!((contrast(white, white) - 1.0).abs() < 1e-9);
        // Order must not matter.
        assert!((contrast(white, black) - contrast(black, white)).abs() < 1e-12);
    }

    #[test]
    fn body_text_colours_clear_wcag_aa_on_ground() {
        for name in ["text", "muted"] {
            let c = resolved_on_ground(&tokens().color(name).expect(name).value).expect(name);
            let ratio = contrast(c, GROUND);
            assert!(
                ratio >= 4.5,
                "{name} is {ratio:.2}:1 on the ground, under AA"
            );
        }
    }

    #[test]
    fn flat_pair_tables_cover_the_whole_library() {
        let t = tokens();
        assert_eq!(color_pairs().len(), t.color.len());
        assert_eq!(motion_pairs().len(), t.motion.len());
        for (name, value) in color_pairs() {
            assert_eq!(&t.color(name).expect(name).value, value);
        }
        for (name, ms) in motion_pairs() {
            assert_eq!(t.motion(name).expect(name).duration_ms, *ms);
        }
    }

    #[test]
    fn family_iteration_finds_the_semantic_extension() {
        let names: Vec<&str> = tokens()
            .family("Semantic extension")
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names.len(), 3);
        assert!(names.contains(&"invariant"));
    }
}
