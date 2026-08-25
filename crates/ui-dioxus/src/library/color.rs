//! The colour inventory, rendered from `tokens.json` with live contrast.
//!
//! Contrast is never stored in the token document, because a stored ratio can
//! go stale. It is computed here, on the resolved colour, every time a chip is
//! selected.

use dioxus::prelude::*;
use ui_theme::{ColorToken, GROUND, INK, contrast, resolved_on_ground, tokens};

/// Families in the order the locked library presents them. Order is
/// structure, not data, so it lives in code; membership lives in the tokens.
const FAMILY_ORDER: [(&str, &str); 4] = [
    ("Ground", "surfaces the interface sits on"),
    ("Ink", "type and structural line"),
    ("Signal", "accent and state"),
    ("Semantic extension", "typed meaning in the knowledge graph"),
];

pub const TITLE: &str = "Assets";
pub const PATH: &str = "/assets";

/// The default selection: the primary accent, the identity of the kit.
const DEFAULT_SELECTED: &str = "accent";

#[component]
pub fn ColorLibrary() -> Element {
    let selected = use_signal(|| DEFAULT_SELECTED.to_owned());
    rsx! {
        ColorPage { selected }
    }
}

/// The page body. It does not read the selection, so a chip click re-renders
/// the chips and the detail panel and leaves the rest of the route alone. The
/// keys here are token names and never change, so nothing is torn down and no
/// CSS animation on the page restarts.
#[component]
fn ColorPage(selected: Signal<String>) -> Element {
    let t = tokens();

    rsx! {
        section { class: "lib",
            header { class: "lib-head",
                p { class: "eyebrow", "Asset library · colour" }
                h1 { style: "font-size: clamp(1.6rem, 4vw, 2.4rem); max-width: 22ch;",
                    "{t.color.len()} colours, each with a job."
                }
                p { class: "lede",
                    "Every swatch, value and ratio on this page is read out of "
                    code { style: "font-family: var(--mono); font-size: 0.85em;",
                        "crates/theme/assets/tokens.json"
                    }
                    " at render time. Contrast is computed live against the page ground and never stored, so it cannot go stale. Select a chip to read what the colour means and where it belongs."
                }
            }

            div { class: "lib-split",
                div { class: "lib-families",
                    for (family , role) in FAMILY_ORDER {
                        div { class: "family", key: "{family}",
                            div { class: "fhead",
                                span { class: "fname", "{family}" }
                                span { class: "frole", "{role}" }
                            }
                            div { class: "chips",
                                for (token_name , token) in t.family(family) {
                                    Chip {
                                        key: "{token_name}",
                                        token_name: token_name.to_owned(),
                                        token: token.clone(),
                                        selected,
                                    }
                                }
                            }
                        }
                    }
                }

                Detail { selected }
            }
        }
    }
}

/// One colour chip. It reads the selection itself so the page body does not
/// have to, which is what keeps a click off the rest of the route.
#[component]
fn Chip(token_name: String, token: ColorToken, mut selected: Signal<String>) -> Element {
    let fill = swatch_css(&token.value);
    let pressed = *selected.read() == token_name;
    let pick = token_name.clone();
    rsx! {
        button {
            class: "chip",
            r#type: "button",
            aria_pressed: "{pressed}",
            onclick: move |_| selected.set(pick.clone()),
            span { class: "fill", style: "background: {fill};", aria_hidden: "true" }
            span { class: "cap",
                span { class: "cn", "--{token_name}" }
                span { class: "cv", "{token.value}" }
            }
        }
    }
}

/// The detail panel. It resolves the selected token itself, so the lookup and
/// the read live together.
#[component]
fn Detail(selected: Signal<String>) -> Element {
    let token_name = selected.read().clone();
    // Unreachable while the signal only ever holds a token name, but a missing
    // token is stated, never guessed.
    let Some(token) = tokens().color(&token_name).cloned() else {
        return rsx! {
            aside { class: "detail",
                p { class: "stext", "No token named “{token_name}” is in the library." }
            }
        };
    };
    let Ok(resolved) = resolved_on_ground(&token.value) else {
        // A token that will not parse is a defect in tokens.json, and the
        // page says so instead of drawing a plausible black square.
        return rsx! {
            aside { class: "detail",
                p { class: "stext",
                    "--{token_name} carries the value “{token.value}”, which is not a colour this "
                    "kit can resolve. Fix it in tokens.json."
                }
            }
        };
    };
    let on_ground = contrast(resolved, GROUND);
    let on_ink = contrast(resolved, INK);
    let ground_class = if on_ground >= 4.5 {
        "metric-chip pass"
    } else {
        "metric-chip fail"
    };
    let fill = swatch_css(&token.value);

    rsx! {
        aside { class: "detail",
            div { class: "preview",
                span { class: "swatch", style: "background: {fill};", aria_hidden: "true" }
                span { class: "onlight", "{on_ink:.1}:1 on ink" }
                span { class: "ondark", "{on_ground:.1}:1 on ground" }
            }
            div {
                p { class: "dtitle", "--{token_name}" }
                p { class: "dval", "{token.value}" }
            }
            div { class: "sect",
                span { class: "slabel", "Semantic definition" }
                p { class: "stext", "{token.role}" }
            }
            div { class: "sect",
                span { class: "slabel", "Use it for" }
                ul { class: "uses",
                    for line in token.use_for.iter() {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Do not use it for" }
                ul { class: "uses avoid",
                    for line in token.avoid.iter() {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Measured live" }
                div { class: "metrics",
                    span { class: "{ground_class}", "on ground {on_ground:.2}:1" }
                    span { class: "metric-chip", "on ink {on_ink:.2}:1" }
                    if (3.0..4.5).contains(&on_ground) {
                        span { class: "metric-chip fail", "large text only" }
                    }
                    span { class: "metric-chip", "family {token.family}" }
                }
            }
        }
    }
}

/// A CSS background for a token value. Translucent tokens are shown
/// composited over the ground, because that is what a viewer actually sees.
fn swatch_css(value: &str) -> String {
    match resolved_on_ground(value) {
        Ok(c) => format!(
            "rgb({} {} {})",
            c.r.round() as u16,
            c.g.round() as u16,
            c.b.round() as u16
        ),
        Err(_) => "var(--surface-2)".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every family named in the page layout must exist in the tokens, and
    /// every token must belong to a family the page renders, or a colour
    /// would silently vanish from the inventory.
    #[test]
    fn family_order_covers_every_token() {
        let t = tokens();
        let mut shown = 0;
        for (family, _) in FAMILY_ORDER {
            let n = t.family(family).count();
            assert!(n > 0, "family {family} renders no tokens");
            shown += n;
        }
        assert_eq!(
            shown,
            t.color.len(),
            "a colour token is not on any page row"
        );
    }

    #[test]
    fn default_selection_exists() {
        assert!(tokens().color(DEFAULT_SELECTED).is_some());
    }

    #[test]
    fn every_token_resolves_to_a_swatch() {
        for (name, token) in &tokens().color {
            assert!(
                !swatch_css(&token.value).starts_with("var("),
                "{name} fell back to a placeholder swatch"
            );
        }
    }
}
