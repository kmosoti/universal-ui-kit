//! Route: the Node-Plane orchestration composite.
//!
//! The route is the seam. It loads the fixture, resolves design tokens, and
//! hands the composite a validated scene — the composite itself never fetches
//! and never invents a colour.

use std::rc::Rc;

use dioxus::prelude::*;
use ui_dioxus::node_plane::palette::{Palette, Rates, Tokens};
use ui_dioxus::node_plane::scene::Scene;
use ui_dioxus::node_plane::{NodePlane, NodePlaneProps};

pub const TITLE: &str = "Node-Plane";
pub const PATH: &str = "/node-plane";

/// Sample orchestration run. Labelled as sample inside the file; swapping this
/// path for a live feed of the same shape re-plots with no code change.
const FIXTURE: &str = include_str!("../../../../examples/data/orchestration.json");

pub fn route() -> Element {
    // Colours and motion resolve from tokens.json via the theme crate. A
    // missing token is an error here, never a fallback in the renderer.
    let tokens = Tokens {
        colors: ui_theme::color_pairs(),
        motion_ms: ui_theme::motion_pairs(),
    };

    let loaded = Scene::load(FIXTURE, &tokens)
        .map_err(|e| e.to_string())
        .and_then(|scene| {
            let palette = Palette::resolve(&tokens).map_err(|e| e.to_string())?;
            let rates = Rates::resolve(&tokens).map_err(|e| e.to_string())?;
            Ok((Rc::new(scene), palette, rates))
        });

    match loaded {
        Ok((scene, palette, rates)) => rsx! {
            NodePlane {
                ..NodePlaneProps { scene, palette, rates, animate: true }
            }
        },
        Err(message) => rsx! {
            super::FixturePanel {
                composite: "Node-Plane",
                headline: "The fixture did not validate.",
                reason: message,
            }
        },
    }
}
