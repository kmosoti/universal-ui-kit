// Gallery route: the knowledge observatory.
//
// The seam, and nothing else. It loads the corpus text, resolves the scene from
// it once, and mounts the composite; a corpus that does not load is refused
// here with the reason on screen.
//
// Per the run contract the composite never fetches: the corpus text is handed
// in at this boundary. Everything that draws — the canvas driver, the painter,
// the pointer handlers, the animation frame — lives in
// `crates/ui-dioxus/src/observatory/`, beside the renderer whose output it
// paints. The node-plane route is the same shape for the same reason: an app
// route is a mount point, and a composite that keeps its driver in an app is a
// composite that cannot move.

use dioxus::prelude::*;
use ui_dioxus::observatory::{Observatory, Relief};
use ui_protocol::corpus::{BodyKind, KnowledgeCorpus};

pub const TITLE: &str = "Observatory";
pub const PATH: &str = "/observatory";

/// The sample corpus. Labelled as sample data until a real feed replaces it —
/// swapping this path for another JSON-LD file re-plots the whole observatory
/// with no code change.
const CORPUS_JSONLD: &str = include_str!("../../../../examples/data/corpus.jsonld");

/// Route entry point, per the contract shell.
///
/// This is deliberately hook-free. The shell calls `routes::render(path)` inline
/// in its own render, so anything `route()` did with `use_signal` would land in
/// the *shell's* hook list and be re-indexed against whatever the next route
/// calls — which is a hook-order panic, and `wasm32` is `panic = "abort"`.
/// Mounting the body as a component gives it a scope of its own, so its hooks
/// belong to it and are dropped with it.
pub fn route() -> Element {
    rsx! { ObservatoryRoute {} }
}

#[component]
fn ObservatoryRoute() -> Element {
    let load = KnowledgeCorpus::from_jsonld(CORPUS_JSONLD);
    let selected = use_signal(|| None::<usize>);
    let filter = use_signal(|| None::<BodyKind>);

    match load {
        Err(error) => rsx! {
            super::FixturePanel {
                composite: "Observatory",
                headline: "The corpus did not load.",
                reason: error.to_string(),
            }
        },
        Ok(corpus) => {
            let relief = use_signal(|| Relief::resolve(corpus));
            rsx! {
                section { class: "panel obs-route",
                    Observatory { relief, selected, filter }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_corpus_loads() {
        let corpus = KnowledgeCorpus::from_jsonld(CORPUS_JSONLD).expect("bundled corpus loads");
        let relief = Relief::resolve(corpus);
        assert!(!relief.is_empty());
        assert!(
            relief.in_fog() > 0,
            "the sample corpus has material in the fog"
        );
    }
}
