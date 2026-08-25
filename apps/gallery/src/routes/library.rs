//! The two library routes, mounted on the shared route contract.
//!
//! The pages themselves live in `ui_dioxus::library`; this file only mounts
//! them on the route contract.
//!
//! `/assets` is the parts inventory, and it is three inventories deep rather
//! than one: the colour tokens, the DOM primitives built out of them, and the
//! scene marks the composites are drawn with. That ordering is the page's
//! argument (token, then part, then composite) and it is why the three sit on one
//! route instead of three. `/animations` is the motion half of the token
//! inventory and stays as it was.
//!
//! Cost: the colour and DOM sections are DOM-only. The scene section mounts
//! fifteen small canvases through `surface::` plumbing, paints each once when
//! it first comes on screen, and repaints only on resize. There is no
//! animation frame on this route.

pub use ui_dioxus::library::{LIBRARY_CSS, color, motion, parts, parts_canvas};

use dioxus::prelude::*;

/// Route entry point for the asset inventory: colours, DOM parts, scene parts.
pub fn color_route() -> Element {
    rsx! { Assets {} }
}

#[component]
fn Assets() -> Element {
    rsx! {
        div { class: "lib",
            color::ColorLibrary {}
            hr { class: "lib-rule" }
            parts::DomParts {}
            hr { class: "lib-rule" }
            parts_canvas::SceneParts {}
        }
    }
}

/// Route entry point for the motion inventory.
pub fn motion_route() -> Element {
    rsx! {
        motion::MotionLibrary {}
    }
}

#[cfg(test)]
mod tests {
    use ui_dioxus::library::parts::Part;
    use ui_dioxus::library::parts_canvas::CanvasPart;
    use ui_dioxus::library::spec::Spec;

    use crate::routes::{ROUTES, lookup};

    /// Every `Spec` in the kit, DOM and canvas alike.
    fn all_specs() -> Vec<Spec> {
        Part::ALL
            .iter()
            .map(|p| p.spec())
            .chain(CanvasPart::all().iter().map(|p| p.spec()))
            .collect()
    }

    #[test]
    fn the_inventory_is_thirty_specimens() {
        assert_eq!(all_specs().len(), 30, "15 DOM parts and 15 scene marks");
    }

    /// §6.7: `built_from` ⊆ the colour and motion blocks of `tokens.json`.
    ///
    /// This is the check that makes `built_from` a reference rather than a
    /// caption: a part claiming a token nobody defines fails here by name.
    #[test]
    fn every_spec_names_a_real_token() {
        let colours = ui_theme::color_pairs();
        let motions = ui_theme::motion_pairs();
        for spec in all_specs() {
            for token in spec.built_from {
                let known = colours.iter().any(|(name, _)| name == token)
                    || motions.iter().any(|(name, _)| name == token);
                assert!(
                    known,
                    "{} claims token --{token}, which tokens.json does not define",
                    spec.name
                );
            }
        }
    }

    /// §6.7: `seen_in` ⊆ `ROUTES` paths.
    ///
    /// A part is only in the library because a composite uses it. If the route
    /// it names is gone, the claim is stale and this says so.
    #[test]
    fn every_spec_names_a_real_route() {
        for spec in all_specs() {
            for path in spec.seen_in {
                assert!(
                    lookup(path).is_some(),
                    "{} claims it is seen in {path}, which is not a route",
                    spec.name
                );
            }
        }
    }

    /// §6.7: no specimen hardcodes a colour: every entry names the tokens it
    /// is built from, and every other descriptive field is filled in too.
    #[test]
    fn no_specimen_hardcodes_a_colour() {
        for spec in all_specs() {
            assert!(
                !spec.built_from.is_empty(),
                "{} names no token, so its colour comes from somewhere else",
                spec.name
            );
            assert!(spec.is_complete(), "{} is listed, not described", spec.name);
        }
    }

    /// The inventory covers the whole kit: every route that is not the hero is
    /// named by at least one part, so no surface is undocumented.
    #[test]
    fn every_route_is_seen_in_at_least_one_spec() {
        let specs = all_specs();
        for route in ROUTES.iter().filter(|r| r.path != "/") {
            let named = specs.iter().any(|spec| spec.seen_in.contains(&route.path));
            assert!(named, "no part claims to be seen in {}", route.path);
        }
    }
}
