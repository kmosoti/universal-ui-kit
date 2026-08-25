//! Walks a [`PaintList`] onto a 2D canvas context.
//!
//! This is the composite's rendering back half. [`super::relief`] decides what a
//! frame *contains* and this decides what the context is told; splitting them is
//! why the renderer is testable as values on the host. It lived in the gallery
//! route on the grounds that "`crates/ui-dioxus` carries no web bindings", which
//! stopped being true the moment the crate took a `web-sys` dependency — and a
//! composite's painter in an app route is a composite you cannot move.
//!
//! ## Allocation discipline
//!
//! The token table is resolved once, at construction, from
//! [`ui_theme::color_pairs`] — the same values the stylesheet is generated from,
//! but readable without a browser, so the table is testable on the host and a
//! missing token is a loud failure at mount rather than a shape that silently
//! never paints. Colours are written into a fixed [`ColorBuf`] that never
//! touches the heap; the font string is rebuilt only when the font actually
//! changes. A painted frame does no heap work.

use core::fmt::Write as _;

use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::surface::{self, ColorBuf, Rgb};

use super::paint::{Ink, Label, Op, PaintList};
use super::relief::Relief;

/// Length of one dash segment, in screen pixels. Dashes are drawn as segments
/// rather than set on the context, so no JS array is built per frame.
const DASH: f32 = 2.0;
const GAP: f32 = 4.0;
/// Edge length of one halo sprite, in device-independent pixels. The sprite is
/// rasterised once per token at construction and blitted, scaled, every frame:
/// a true radial falloff with no gradient object built inside a frame.
const HALO_SPRITE_PX: u32 = 64;
/// The halo's falloff: full ink at the centre, linear to nothing at the rim.
/// This is the canvas design's `0.32·α → 0` gradient with the `0.32·α` factored
/// out into the ink the renderer already emits, so the sprite is alpha-neutral
/// and one sprite per token serves every alpha a body can take.
pub(super) const HALO_STOPS: [(f32, f32); 2] = [(0.0, 1.0), (1.0, 0.0)];
/// A quadratic run is flattened to this many chords when dashed.
const CURVE_STEPS: usize = 24;
/// The fog band is three stacked slabs rather than a linear gradient.
const BAND_SLABS: usize = 3;

/// Every token the painter may be asked for — the colour block of
/// `tokens.json`, verbatim. Resolved once at construction; a name the theme does
/// not define is a mount failure, so a missing token can never become a missing
/// mark that nobody notices.
pub const TOKEN_NAMES: [&str; 12] = [
    "surface-0",
    "surface-1",
    "surface-2",
    "line",
    "text",
    "muted",
    "accent",
    "accent-2",
    "positive",
    "claim",
    "invariant",
    "experiment",
];

/// A token the painter needs and the theme does not supply in a form it can
/// parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingToken(pub &'static str);

impl core::fmt::Display for MissingToken {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "theme token `{}` is missing or is not a colour", self.0)
    }
}

impl std::error::Error for MissingToken {}

/// Why a painter could not be built.
///
/// Both arms name the token that failed. Neither has a fallback path: a body
/// painted without its halo, or with a guessed colour, is a picture that lies
/// about the data — so a painter that cannot be built completely is a mount
/// failure, and the route says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PainterError {
    /// The theme does not define this token, or defines it as something
    /// [`ui_theme::parse_color`] cannot read.
    MissingToken(&'static str),
    /// The halo sprite for this token could not be rasterised — no document, or
    /// the offscreen canvas has no 2d context.
    SpriteFailed(&'static str),
}

impl From<MissingToken> for PainterError {
    fn from(t: MissingToken) -> Self {
        PainterError::MissingToken(t.0)
    }
}

impl core::fmt::Display for PainterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PainterError::MissingToken(name) => {
                write!(f, "theme token `{name}` is missing or is not a colour")
            }
            PainterError::SpriteFailed(name) => {
                write!(f, "the halo sprite for `{name}` could not be rasterised")
            }
        }
    }
}

impl std::error::Error for PainterError {}

/// Resolve the painter's whole token table from the theme.
///
/// # Errors
/// [`MissingToken`] naming the first token the theme does not define.
pub fn resolve_tokens() -> Result<Vec<(&'static str, Rgb)>, MissingToken> {
    let pairs = ui_theme::color_pairs();
    let mut table = Vec::with_capacity(TOKEN_NAMES.len());
    for name in TOKEN_NAMES {
        let value = pairs
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v)
            .ok_or(MissingToken(name))?;
        table.push((
            name,
            Rgb::from_token_value(value).ok_or(MissingToken(name))?,
        ));
    }
    Ok(table)
}

/// Walks a [`PaintList`] onto a 2D context.
pub struct Painter {
    ctx: CanvasRenderingContext2d,
    /// `(token, colour, halo sprite)`, resolved at construction. Short and
    /// linear-scanned: a dozen entries beats a hash map and allocates once. The
    /// sprite is the token's halo rasterised at full ink; every alpha a body can
    /// take is reached by modulating `globalAlpha` at blit time.
    tokens: Vec<(&'static str, Rgb, HtmlCanvasElement)>,
    /// Reused for every colour. Fixed size, never on the heap.
    buf: ColorBuf,
    /// The current font shorthand, and the `(size, emphatic)` it was built for.
    /// A `PaintList` is in depth order and its text ops are scattered through
    /// it, so the order cannot be changed to batch them — but nearly every one
    /// asks for the font already set, and a redundant `set_font` is a context
    /// state change for nothing.
    font: String,
    font_key: Option<(u32, bool)>,
    /// The `--mono` stack, read from the theme's stylesheet at construction.
    /// Canvas does not resolve CSS custom properties, so a font shorthand has
    /// to carry the resolved stack.
    mono: String,
    w: f32,
    h: f32,
}

impl Painter {
    /// Build a painter over `ctx`, resolving the token table from the theme.
    ///
    /// `styled` is any element in the document, used only to read the `--mono`
    /// font stack; every colour comes from `tokens.json` through
    /// [`ui_theme::color_pairs`].
    ///
    /// # Errors
    /// [`PainterError::MissingToken`] if the theme does not define a token the
    /// painter needs; [`PainterError::SpriteFailed`] if that token's halo cannot
    /// be rasterised. There is no fallback for either.
    pub fn new(
        ctx: CanvasRenderingContext2d,
        styled: &web_sys::HtmlElement,
    ) -> Result<Self, PainterError> {
        let resolved = resolve_tokens()?;
        let mut tokens = Vec::with_capacity(resolved.len());
        for (name, rgb) in resolved {
            // Full ink at the core, linear to nothing at the rim — the falloff
            // the design was drawn with. The three flat discs this replaces put
            // the centre alpha across the whole face of a disc nine times the
            // body's diameter, which is what read as haze.
            let sprite = surface::halo_sprite(rgb, HALO_SPRITE_PX, &HALO_STOPS)
                .ok_or(PainterError::SpriteFailed(name))?;
            tokens.push((name, rgb, sprite));
        }
        let mut mono = String::from("ui-monospace, monospace");
        if let Some(window) = web_sys::window()
            && let Ok(Some(style)) = window.get_computed_style(styled)
            && let Ok(value) = style.get_property_value("--mono")
            && !value.trim().is_empty()
        {
            mono = value.trim().to_owned();
        }
        Ok(Painter {
            ctx,
            tokens,
            buf: ColorBuf::new(),
            font: String::with_capacity(64),
            font_key: None,
            mono,
            w: 0.0,
            h: 0.0,
        })
    }

    /// Adopt a new device-pixel scale and CSS viewport.
    pub fn set_scale(&mut self, dpr: f32, w: f32, h: f32) {
        self.w = w;
        self.h = h;
        // Sizing a canvas's backing store resets every piece of context state,
        // the font included — so the memo has to be dropped with it.
        self.font_key = None;
        let _ = self
            .ctx
            .set_transform(f64::from(dpr), 0.0, 0.0, f64::from(dpr), 0.0, 0.0);
    }

    #[must_use]
    pub fn width(&self) -> f32 {
        self.w
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        self.h
    }

    /// Paint one frame. `relief` resolves the labels the list names.
    pub fn paint(&mut self, relief: &Relief, list: &PaintList) {
        self.ctx
            .clear_rect(0.0, 0.0, f64::from(self.w), f64::from(self.h));
        for op in list.ops() {
            self.op(relief, op);
        }
    }

    /// The halo sprite for a token, or `None` if the token is not one the
    /// painter resolved — same rule as [`Painter::color`]: an unknown colour
    /// draws nothing rather than something guessed.
    fn sprite_for(&self, token: &str) -> Option<&HtmlCanvasElement> {
        self.tokens
            .iter()
            .find(|(name, ..)| *name == token)
            .map(|(_, _, sprite)| sprite)
    }

    fn color(&self, ink: Ink) -> Option<Rgb> {
        self.tokens
            .iter()
            .find(|(token, ..)| *token == ink.token)
            .map(|(_, c, _)| *c)
    }

    /// Returns false when the token is not in the theme, and the caller then
    /// draws nothing — an unknown colour must not become a guessed one.
    fn stroke_with(&mut self, ink: Ink, width: f32) -> bool {
        let Some(c) = self.color(ink) else {
            return false;
        };
        self.ctx.set_stroke_style_str(self.buf.rgba(c, ink.alpha));
        self.ctx.set_line_width(f64::from(width.max(0.5)));
        true
    }

    fn fill_with(&mut self, ink: Ink) -> bool {
        let Some(c) = self.color(ink) else {
            return false;
        };
        self.ctx.set_fill_style_str(self.buf.rgba(c, ink.alpha));
        true
    }

    fn set_font(&mut self, size: f32, emphatic: bool) {
        let key = (size.to_bits(), emphatic);
        if self.font_key == Some(key) {
            return;
        }
        self.font.clear();
        let weight = if emphatic { "600 " } else { "" };
        let _ = write!(self.font, "{weight}{size}px {}", self.mono);
        self.ctx.set_font(&self.font);
        self.font_key = Some(key);
    }

    fn arc(&self, c: (f32, f32), r: f32) {
        self.ctx.begin_path();
        let _ = self.ctx.arc(
            f64::from(c.0),
            f64::from(c.1),
            f64::from(r.max(0.1)),
            0.0,
            std::f64::consts::TAU,
        );
    }

    fn op(&mut self, relief: &Relief, op: &Op) {
        match *op {
            Op::Plate {
                corners,
                fill,
                edge,
            } => {
                self.ctx.begin_path();
                self.ctx
                    .move_to(f64::from(corners[0].0), f64::from(corners[0].1));
                for c in &corners[1..] {
                    self.ctx.line_to(f64::from(c.0), f64::from(c.1));
                }
                self.ctx.close_path();
                if self.fill_with(fill) {
                    self.ctx.fill();
                }
                if self.stroke_with(edge, 1.2) {
                    self.ctx.stroke();
                }
            }
            Op::Line {
                a,
                b,
                ink,
                width,
                dashed,
            } => {
                if !self.stroke_with(ink, width) {
                    return;
                }
                self.ctx.begin_path();
                if dashed {
                    surface::dash_path(&self.ctx, a, b, DASH, GAP, 0.0);
                } else {
                    self.ctx.move_to(f64::from(a.0), f64::from(a.1));
                    self.ctx.line_to(f64::from(b.0), f64::from(b.1));
                }
                self.ctx.stroke();
            }
            Op::Curve {
                a,
                ctrl,
                b,
                ink,
                width,
                dashed,
            } => {
                if !self.stroke_with(ink, width) {
                    return;
                }
                self.ctx.begin_path();
                if dashed {
                    // Flattened to chords and dashed as one continuous run, so a
                    // dashed relation is one path and one stroke. It used to be
                    // a begin/stroke pair per chord — a dozen round trips into
                    // the context to draw one curve.
                    let mut prev = a;
                    let mut phase = 0.0;
                    for i in 1..=CURVE_STEPS {
                        let u = i as f32 / CURVE_STEPS as f32;
                        let iu = 1.0 - u;
                        let p = (
                            iu * iu * a.0 + 2.0 * iu * u * ctrl.0 + u * u * b.0,
                            iu * iu * a.1 + 2.0 * iu * u * ctrl.1 + u * u * b.1,
                        );
                        phase = surface::dash_path(&self.ctx, prev, p, DASH, GAP, phase);
                        prev = p;
                    }
                } else {
                    self.ctx.move_to(f64::from(a.0), f64::from(a.1));
                    self.ctx.quadratic_curve_to(
                        f64::from(ctrl.0),
                        f64::from(ctrl.1),
                        f64::from(b.0),
                        f64::from(b.1),
                    );
                }
                self.ctx.stroke();
            }
            Op::Ellipse {
                c,
                rx,
                ry,
                ink,
                width,
                filled,
            } => {
                self.ctx.begin_path();
                let _ = self.ctx.ellipse(
                    f64::from(c.0),
                    f64::from(c.1),
                    f64::from(rx.max(0.1)),
                    f64::from(ry.max(0.1)),
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                if filled {
                    if self.fill_with(ink) {
                        self.ctx.fill();
                    }
                } else if self.stroke_with(ink, width) {
                    self.ctx.stroke();
                }
            }
            Op::Disc { c, r, ink } => {
                if !self.fill_with(ink) {
                    return;
                }
                self.arc(c, r);
                self.ctx.fill();
            }
            Op::Glow { c, r, ink } => {
                // One blit of a pre-rasterised radial falloff. `set_global_alpha`
                // is a context state change, not an allocation, and restoring it
                // to 1.0 is mandatory: a leaked global alpha tints every op that
                // follows in the frame.
                let Some(sprite) = self.sprite_for(ink.token) else {
                    return;
                };
                self.ctx.set_global_alpha(f64::from(ink.alpha));
                let d = f64::from(r * 2.0);
                let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                    sprite,
                    f64::from(c.0 - r),
                    f64::from(c.1 - r),
                    d,
                    d,
                );
                self.ctx.set_global_alpha(1.0);
            }
            Op::Diamond { c, half, ink } => {
                if !self.fill_with(ink) {
                    return;
                }
                self.ctx.begin_path();
                self.ctx.move_to(f64::from(c.0), f64::from(c.1 - half));
                self.ctx.line_to(f64::from(c.0 + half), f64::from(c.1));
                self.ctx.line_to(f64::from(c.0), f64::from(c.1 + half));
                self.ctx.line_to(f64::from(c.0 - half), f64::from(c.1));
                self.ctx.close_path();
                self.ctx.fill();
            }
            Op::Fogged { c, half, ink } => {
                // A cross and a small core: located and typed, not made out.
                if self.stroke_with(ink, 0.8) {
                    self.ctx.begin_path();
                    self.ctx.move_to(f64::from(c.0 - half), f64::from(c.1));
                    self.ctx.line_to(f64::from(c.0 + half), f64::from(c.1));
                    self.ctx.move_to(f64::from(c.0), f64::from(c.1 - half));
                    self.ctx.line_to(f64::from(c.0), f64::from(c.1 + half));
                    self.ctx.stroke();
                }
                if self.fill_with(ink) {
                    self.arc(c, half * 0.25);
                    self.ctx.fill();
                }
            }
            Op::Band { y, height, ink } => {
                // Stacked slabs instead of a linear gradient: the same soft
                // edge, no gradient object built per frame.
                let slab = height / BAND_SLABS as f32;
                for step in 0..BAND_SLABS {
                    let k = if step == 1 { 1.0 } else { 0.45 };
                    if !self.fill_with(ink.faded(k)) {
                        return;
                    }
                    self.ctx.fill_rect(
                        0.0,
                        f64::from(y + slab * step as f32),
                        f64::from(self.w),
                        f64::from(slab),
                    );
                }
            }
            Op::Text {
                at,
                text,
                ink,
                size,
                emphatic,
            } => {
                let resolved = match text {
                    Label::Mark(name) => Some(name),
                    Label::Body(i) => relief.label(i),
                };
                // A frame naming a body the relief no longer has draws nothing.
                let Some(label) = resolved else {
                    return;
                };
                if !self.fill_with(ink) {
                    return;
                }
                self.set_font(size, emphatic);
                let _ = self.ctx.fill_text(label, f64::from(at.0), f64::from(at.1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_protocol::corpus::BodyKind;

    /// The whole token table resolves off-browser. This is the point of taking
    /// it from `ui_theme::color_pairs()` instead of a computed style: the table
    /// the painter will use in the browser is the table asserted here.
    #[test]
    fn every_painted_token_resolves_from_the_theme() {
        let table = resolve_tokens().expect("the theme defines every painted token");
        assert_eq!(table.len(), TOKEN_NAMES.len());
        for (name, _) in &table {
            assert!(TOKEN_NAMES.contains(name));
        }
    }

    #[test]
    fn theme_colours_are_parsed_not_guessed() {
        // Deliberately not a theme colour: these are parser inputs, not styling
        // values, and nothing in the kit should be able to mistake them for one.
        assert_eq!(
            Rgb::from_token_value("#1a2b3c"),
            Some(Rgb {
                r: 26,
                g: 43,
                b: 60
            })
        );
        assert_eq!(
            Rgb::from_token_value("#4d7"),
            Some(Rgb {
                r: 68,
                g: 221,
                b: 119
            })
        );
        assert_eq!(
            Rgb::from_token_value("rgb(12, 34, 56)"),
            Some(Rgb {
                r: 12,
                g: 34,
                b: 56
            })
        );
        assert_eq!(
            Rgb::from_token_value("rgba(12, 34, 56, 0.5)"),
            Some(Rgb {
                r: 12,
                g: 34,
                b: 56
            })
        );
        assert_eq!(Rgb::from_token_value("var(--nope)"), None);
        assert_eq!(Rgb::from_token_value(""), None);
    }

    /// A stylesheet value is whatever the stylesheet says. Parsing it must fail,
    /// never panic — the painter runs in `wasm32`, where a panic is an abort of
    /// the whole page.
    #[test]
    fn a_non_ascii_colour_is_refused_not_a_panic() {
        for value in [
            "#\u{20ac}",
            "#a\u{e9}\u{20ac}",
            "#\u{e9}\u{e9}\u{e9}",
            "#\u{1f7e6}",
            "#\u{20ac}\u{20ac}",
            "\u{20ac}",
        ] {
            assert_eq!(
                Rgb::from_token_value(value),
                None,
                "{value:?} was not refused"
            );
        }
    }

    /// The theme's own token file. If a token the composite paints with is ever
    /// removed from it, this fails at build time rather than at look time.
    #[test]
    fn every_painted_token_exists_in_the_theme() {
        for name in TOKEN_NAMES {
            let key = format!("\"{name}\":");
            assert!(
                ui_theme::TOKENS_JSON.contains(&key),
                "token {name} is painted but not declared in tokens.json"
            );
        }
    }

    #[test]
    fn every_token_the_renderer_emits_is_declared() {
        // If the renderer starts using a token the painter does not resolve,
        // that colour would silently stop painting. Catch it here instead.
        for kind in BodyKind::ALL {
            assert!(
                TOKEN_NAMES.contains(&kind.color_token()),
                "{kind:?} paints with an unresolved token"
            );
        }
        for rel in ui_protocol::corpus::Relation::ALL {
            assert!(
                TOKEN_NAMES.contains(&rel.color_token()),
                "{rel:?} paints with an unresolved token"
            );
        }
    }
}
