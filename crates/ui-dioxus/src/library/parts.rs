//! The DOM primitives the gallery is actually built out of, each as a live
//! specimen beside its [`Spec`].
//!
//! # Why this is an enum and not a table of markup strings
//!
//! A specimen that copies a class's markup into a string is a second copy of
//! the composite's DOM, and a second copy drifts. Every specimen here renders
//! the real class (`.panel`, `.tab`, `.f`, `.entry`) with the real
//! attributes the composites set on it, so the shell's stylesheet is the only
//! stylesheet involved. Restyle `.tab` in `SHELL_CSS` and this page restyles
//! with it; delete `.tab` and this page goes bare, loudly.
//!
//! The list is a `#[non_exhaustive]`-free enum rather than a `&[Spec]` because
//! the mapping from an entry to its markup is then a `match` the compiler
//! checks: adding a variant without drawing it does not build.
//!
//! # Cost
//!
//! Nothing here animates and nothing here allocates per render beyond what
//! Dioxus needs for the tree. Every [`Spec`] is `'static`, so the inventory
//! itself is a compile-time table.

use dioxus::prelude::*;

use super::spec::Spec;

/// One DOM primitive in the inventory.
///
/// Fifteen, matching the classes the shell and the library pages define. The
/// order is the order they appear on the page: page furniture first, then
/// controls, then quantities and badges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Panel,
    Eyebrow,
    Lede,
    Stat,
    Chip,
    Filter,
    Tag,
    Entry,
    Card,
    Bar,
    KindDot,
    Count,
    Tab,
    NavMenu,
    MetricChip,
}

impl Part {
    /// Every primitive, in page order.
    pub const ALL: [Part; 15] = [
        Part::Panel,
        Part::Eyebrow,
        Part::Lede,
        Part::Stat,
        Part::Chip,
        Part::Filter,
        Part::Tag,
        Part::Entry,
        Part::Card,
        Part::Bar,
        Part::KindDot,
        Part::Count,
        Part::Tab,
        Part::NavMenu,
        Part::MetricChip,
    ];

    /// The written record for this primitive.
    ///
    /// Exhaustive by construction: a new variant with no entry does not
    /// compile, which is the same guarantee the canvas inventory gets from
    /// [`super::parts_canvas::CanvasPart::specimen_of`].
    #[must_use]
    pub const fn spec(self) -> Spec {
        match self {
            Part::Panel => Spec {
                name: "panel",
                role: "The lifted surface a grouped thing sits on.",
                uses: &[
                    "wrapping one coherent group: a document column, a stage, a side rail",
                    "giving a route its outermost box, so the page has one edge and not five",
                ],
                avoid: &[
                    "nesting panels three deep. The lift stops reading and the page goes muddy",
                    "using it as a card in a grid; `.card` is the interactive one",
                ],
                built_from: &["surface-1", "line"],
                seen_in: &["/", "/resume", "/portfolio", "/guide", "/composites"],
            },
            Part::Eyebrow => Spec {
                name: "eyebrow",
                role: "The small caps line above a heading that says what kind of page this is.",
                uses: &[
                    "naming the section a heading belongs to, in one short phrase",
                    "carrying provenance: “sample data”, “step-0 stub”, “route declared”",
                ],
                avoid: &[
                    "sentences. It is uppercase and letter-spaced, and long text stops being legible",
                    "using it where a heading is wanted; it is not in the heading outline",
                ],
                built_from: &["accent"],
                seen_in: &["/", "/assets", "/animations", "/guide", "/composites"],
            },
            Part::Lede => Spec {
                name: "lede",
                role: "The one paragraph under a heading that states the page's claim.",
                uses: &[
                    "the first paragraph of a route, capped at about 62 characters a line",
                    "saying what the reader is looking at before any control appears",
                ],
                avoid: &[
                    "two ledes on one page. The second is body text and should look like it",
                    "hanging a list off it; a lede is prose",
                ],
                built_from: &["muted"],
                seen_in: &["/", "/assets", "/animations", "/composites"],
            },
            Part::Stat => Spec {
                name: "stat",
                role: "One number with its label, in a strip of peers.",
                uses: &[
                    "a headline count that is read at a glance and not compared precisely",
                    "figures that are derived live, so the tile cannot go stale",
                ],
                avoid: &[
                    "numbers that need a unit longer than the number. The tile crops",
                    "more than about six in a strip; past that it is a table",
                ],
                built_from: &["surface-2", "line", "muted"],
                seen_in: &["/", "/resume"],
            },
            Part::Chip => Spec {
                name: "chip",
                role: "A colour swatch that is also the control selecting it.",
                uses: &[
                    "an inventory where the value itself is the affordance",
                    "anything where the fill must be the token's real resolved colour",
                ],
                avoid: &[
                    "labels longer than the caption row. The name and value both ellipsis",
                    "using it for a filter; `.f` is the filter chip and reads as one",
                ],
                built_from: &["surface-2", "line", "accent", "muted", "hover-lift"],
                seen_in: &["/assets"],
            },
            Part::Filter => Spec {
                name: "f",
                role: "A toggle in a filter row: pressed means the set is narrowed.",
                uses: &[
                    "narrowing a grid of cards by one typed dimension",
                    "any toggle whose state must survive a screen reader. It carries aria-pressed",
                ],
                avoid: &[
                    "navigation; a filter that changes the route is a tab wearing a disguise",
                    "more than one pressed chip unless the filter really is multi-select",
                ],
                built_from: &["surface-2", "line", "accent", "muted", "hover-lift"],
                seen_in: &["/portfolio", "/observatory"],
            },
            Part::Tag => Spec {
                name: "tag",
                role: "An inert label that classifies the thing it sits under.",
                uses: &[
                    "technology, discipline or status words hanging off an entry",
                    "anything the reader should be able to scan but never click",
                ],
                avoid: &[
                    "making it a button. An inert-looking control is a control nobody finds",
                    "a row of more than about eight; the eye stops reading them",
                ],
                built_from: &["line"],
                seen_in: &["/resume"],
            },
            Part::Entry => Spec {
                name: "entry",
                role: "A disclosure: a summary row that opens onto its detail.",
                uses: &[
                    "a list where every item has depth but only one is read at a time",
                    "keeping a long document scannable without losing the detail",
                ],
                avoid: &[
                    "hiding something the reader must not miss. Closed is unread",
                    "nesting disclosures; the second level is never found",
                ],
                built_from: &["surface-2", "surface-1", "line", "accent", "view-in"],
                seen_in: &["/resume"],
            },
            Part::Card => Spec {
                name: "card",
                role: "A tile in a grid that lifts on hover and opens on click.",
                uses: &[
                    "a set of peers the reader browses rather than reads in order",
                    "anything with a bounded detail panel that belongs inside the tile",
                ],
                avoid: &[
                    "a single card. One tile in a grid is a panel with extra steps",
                    "putting a second control inside it; the card is already the button",
                ],
                built_from: &[
                    "surface-1",
                    "surface-0",
                    "line",
                    "accent",
                    "muted",
                    "hover-lift",
                ],
                seen_in: &["/portfolio", "/composites"],
            },
            Part::Bar => Spec {
                name: "bar",
                role: "A quantity as a filled length, animated in once on view.",
                uses: &[
                    "a proportion the reader compares against its neighbours",
                    "anything where the exact number matters less than the ranking",
                ],
                avoid: &[
                    "values without a stated scale. A bar with no ceiling means nothing",
                    "re-running the fill on every state change; it reads as a loading spinner",
                ],
                built_from: &["surface-2", "accent", "accent-2", "quantity-fill"],
                seen_in: &["/resume"],
            },
            Part::KindDot => Spec {
                name: "kdot",
                role: "The legend dot that ties a card to its typed colour.",
                uses: &[
                    "binding a category name to the colour used for it elsewhere on the page",
                    "any legend where the colour is the primary key",
                ],
                avoid: &[
                    "colour with no name beside it. A dot alone is not a legend",
                    "more categories than the palette has typed colours",
                ],
                built_from: &["accent", "positive", "claim", "invariant", "experiment"],
                seen_in: &["/portfolio"],
            },
            Part::Count => Spec {
                name: "count",
                role: "The live tally at the end of a filter row.",
                uses: &[
                    "telling the reader how much a filter just removed",
                    "any number derived from the state right beside it",
                ],
                avoid: &[
                    "a hand-written total. The point is that it is computed",
                    "putting it anywhere but the end of the row it counts",
                ],
                built_from: &["muted"],
                seen_in: &["/portfolio"],
            },
            Part::Tab => Spec {
                name: "tab",
                role: "A route link in the nav bar, current or not, built or not.",
                uses: &[
                    "top-level navigation, one per route the nav exposes directly",
                    "declared routes whose composite is not in the build. It says “pending”",
                ],
                avoid: &[
                    "actions; a tab that does not change the url lies about what it is",
                    "hiding an unbuilt route. A missing tab is a link that 404s later",
                ],
                built_from: &["surface-2", "line", "muted", "accent", "surface-0"],
                seen_in: &["/", "/observatory", "/node-plane", "/resume", "/portfolio"],
            },
            Part::NavMenu => Spec {
                name: "navmenu",
                role: "The panel a nav disclosure opens onto, holding one `.navitem` per route it groups.",
                uses: &[
                    "grouping routes that are one surface rather than four peers",
                    "an item per route, each marking itself current and each saying when it is not built",
                ],
                avoid: &[
                    "a menu of one. A disclosure that opens onto a single tab is friction",
                    "two levels of grouping; the second level is never opened",
                ],
                built_from: &[
                    "surface-1",
                    "line",
                    "muted",
                    "accent",
                    "surface-2",
                    "view-in",
                ],
                seen_in: &["/assets", "/animations", "/guide", "/composites"],
            },
            Part::MetricChip => Spec {
                name: "metric-chip",
                role: "A computed measurement badged pass or fail against its threshold.",
                uses: &[
                    "contrast ratios, budgets, counts. Anything with a rule it either meets or does not",
                    "stating the threshold in the same breath as the value",
                ],
                avoid: &[
                    "a value with no threshold; then it is a `.tag`, not a metric",
                    "colouring pass and fail the same. The colour is the whole message",
                ],
                built_from: &["line", "muted", "positive", "claim"],
                seen_in: &["/assets", "/animations"],
            },
        }
    }
}

/// The DOM half of the parts inventory.
#[component]
pub fn DomParts() -> Element {
    rsx! {
        section { class: "lib-head", id: "dom-parts",
            p { class: "eyebrow", "Asset library · DOM parts" }
            h2 { style: "font-size: clamp(1.3rem, 3vw, 1.9rem); margin: 0;",
                "{Part::ALL.len()} primitives, each rendered by the real class."
            }
            p { class: "lede",
                "These are the classes the composites are assembled from, in "
                code { style: "font-family: var(--mono); font-size: 0.85em;", "SHELL_CSS" }
                " and "
                code { style: "font-family: var(--mono); font-size: 0.85em;", "LIBRARY_CSS" }
                ". Each specimen below is the class itself, not a picture of it, so the page cannot drift from the stylesheet: restyle a class and this page restyles with it."
            }
        }
        div { class: "parts",
            for part in Part::ALL {
                PartCard { key: "{part.spec().name}", part }
            }
        }
    }
}

#[component]
fn PartCard(part: Part) -> Element {
    let spec = part.spec();
    rsx! {
        article { class: "part",
            div { class: "pstage", Specimen { part } }
            div { class: "phead",
                span { class: "pname", ".{spec.name}" }
            }
            p { class: "prole", "{spec.role}" }
            SpecLines { spec }
        }
    }
}

/// The written half of one entry: use, avoid, tokens, routes.
///
/// Shared with the canvas inventory. Two real callers, which is what
/// invariant 1 asks for before a thing is factored out.
#[component]
pub fn SpecLines(spec: Spec) -> Element {
    rsx! {
        div { class: "plines",
            div { class: "sect",
                span { class: "slabel", "Use" }
                ul { class: "uses",
                    for line in spec.uses {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Avoid" }
                ul { class: "uses avoid",
                    for line in spec.avoid {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Built from" }
                div { class: "metrics",
                    for token in spec.built_from {
                        span { key: "{token}", class: "metric-chip", "--{token}" }
                    }
                }
            }
            div { class: "sect",
                span { class: "slabel", "Seen in" }
                div { class: "metrics",
                    for path in spec.seen_in {
                        a { key: "{path}", class: "metric-chip pass", href: "#{path}", "{path}" }
                    }
                }
            }
        }
    }
}

/// The live specimen for one primitive: the real class, real attributes.
#[component]
fn Specimen(part: Part) -> Element {
    match part {
        Part::Panel => rsx! {
            div { class: "panel", style: "padding: var(--space-3); width: 100%;",
                span { class: "pname", "content sits here" }
            }
        },
        Part::Eyebrow => rsx! {
            p { class: "eyebrow", style: "margin: 0;", "Sample data · not a live feed" }
        },
        Part::Lede => rsx! {
            p { class: "lede", style: "font-size: 0.92rem;",
                "One paragraph that states the claim of the page before any control appears."
            }
        },
        Part::Stat => rsx! {
            div { class: "statestrip", style: "margin: 0; width: 100%;",
                div { class: "stat",
                    span { class: "l", "Bodies" }
                    span { class: "v", "33" }
                }
                div { class: "stat",
                    span { class: "l", "In fog" }
                    span { class: "v", "7" }
                }
            }
        },
        Part::Chip => rsx! {
            div { class: "chips", style: "width: 100%;",
                button { class: "chip", r#type: "button", aria_pressed: "true",
                    span { class: "fill", style: "background: var(--accent); height: 2.6rem;", aria_hidden: "true" }
                    span { class: "cap",
                        span { class: "cn", "--accent" }
                        span { class: "cv", "selected" }
                    }
                }
            }
        },
        Part::Filter => rsx! {
            div { class: "filters",
                button { class: "f", r#type: "button", aria_pressed: "true", "all" }
                button { class: "f", r#type: "button", aria_pressed: "false", "invariant" }
            }
        },
        Part::Tag => rsx! {
            div { class: "tags",
                span { class: "tag", "Rust" }
                span { class: "tag", "WASM" }
                span { class: "tag", "canvas" }
            }
        },
        Part::Entry => rsx! {
            div { class: "entry", "data-open": "true", style: "width: 100%;",
                div { class: "ehead",
                    span { class: "etitle",
                        span { "Summary row" }
                        span { class: "eorg", "opens onto its detail" }
                    }
                    span { class: "ewhen", "2026" }
                }
            }
        },
        Part::Card => rsx! {
            div { class: "card", style: "width: 100%;",
                span { class: "kind",
                    span { class: "kdot", style: "background: var(--experiment);", aria_hidden: "true" }
                    span { class: "kname", "experiment" }
                }
                h3 { "A tile in a grid" }
                p { "Lifts on hover, opens on click." }
            }
        },
        Part::Bar => rsx! {
            div { class: "skill", style: "width: 100%;",
                span { class: "skilltop",
                    span { "Quantity" }
                    span { "72%" }
                }
                span { class: "bar",
                    i { style: "transform: scaleX(0.72);" }
                }
            }
        },
        Part::KindDot => rsx! {
            div { class: "filters",
                span { class: "kind",
                    span { class: "kdot", style: "background: var(--positive);", aria_hidden: "true" }
                    span { class: "kname", "invariant" }
                }
                span { class: "kind",
                    span { class: "kdot", style: "background: var(--claim);", aria_hidden: "true" }
                    span { class: "kname", "claim" }
                }
            }
        },
        Part::Count => rsx! {
            div { class: "filters", style: "width: 100%;",
                button { class: "f", r#type: "button", aria_pressed: "false", "filtered" }
                span { class: "count", "6 of 10" }
            }
        },
        Part::Tab => rsx! {
            div { class: "filters",
                span { class: "tab", aria_current: "page", "Current" }
                span { class: "tab", "Other" }
                span { class: "tab", "data-built": "false", "Unbuilt" }
            }
        },
        // The panel is `position: absolute` in the shell, where it hangs off
        // its disclosure. A specimen has no disclosure to hang from, so the
        // one property that positions it is overridden here. Border, ground,
        // item styling and the entry animation all still come from the
        // shipped class.
        Part::NavMenu => rsx! {
            div { class: "navdisc", style: "width: 100%;",
                div { class: "navmenu", style: "position: static; min-width: 0;",
                    span { class: "navitem", aria_current: "page", "Assets" }
                    span { class: "navitem", "Animations" }
                    span { class: "navitem", "data-built": "false", "Guide Doc" }
                }
            }
        },
        Part::MetricChip => rsx! {
            div { class: "metrics",
                span { class: "metric-chip pass", "contrast 8.4 : 1 · AAA" }
                span { class: "metric-chip fail", "contrast 2.1 : 1 · fails AA" }
                span { class: "metric-chip", "no threshold" }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_fifteen_dom_parts() {
        assert_eq!(Part::ALL.len(), 15);
    }

    #[test]
    fn every_dom_part_is_described_once() {
        let mut seen: Vec<&str> = Vec::new();
        for part in Part::ALL {
            let spec = part.spec();
            assert!(spec.is_complete(), "{} is listed, not described", spec.name);
            assert!(
                !seen.contains(&spec.name),
                "two entries claim the class .{}",
                spec.name
            );
            seen.push(spec.name);
        }
    }
}
