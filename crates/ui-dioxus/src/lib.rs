#![allow(non_snake_case)]

/// Frozen camera contract shared by every scene composite.
pub mod iso;
/// Colour and motion inventory pages, rendered from `tokens.json`.
pub mod library;
/// The Node-Plane orchestration composite (silo 1).
pub mod node_plane;
/// The knowledge-observatory composite (silo 2).
pub mod observatory;
pub mod pdf;
/// Canvas plumbing shared by both scene drivers, beside the frozen camera.
pub mod surface;

use dioxus::prelude::*;
use ui_kernel::Kernel;
use ui_protocol::Command;
use ui_theme::BASE_CSS;

#[component]
pub fn App() -> Element {
    let mut kernel = use_signal(Kernel::default);
    let snapshot = kernel.read().snapshot().clone();
    let motion_class = if snapshot.reduced_motion {
        "motion-reduced"
    } else {
        "motion-full"
    };
    let motion_label = if snapshot.reduced_motion {
        "Enable motion"
    } else {
        "Reduce motion"
    };

    rsx! {
        style { {BASE_CSS} }

        div { class: "app-shell {motion_class}",
            div { class: "ambient-field", aria_hidden: "true" }

            header { class: "app-header",
                div { class: "brand",
                    span { class: "brand-mark", aria_hidden: "true" }
                    span { "Universal UI Kit" }
                }
                button {
                    class: "control",
                    onclick: move |_| {
                        kernel.write().dispatch(Command::ToggleMotion);
                    },
                    "{motion_label}"
                }
            }

            main { class: "workspace",
                section { class: "panel hero",
                    p { class: "eyebrow", "Rust kernel · semantic shell · GPU boundary" }
                    h1 { "One core. Specialized surfaces." }
                    p { class: "lede",
                        "The DOM handles meaning. The GPU handles density. Python sends commands. "
                        "No renderer gets to annex the architecture."
                    }

                    div { class: "controls",
                        button {
                            class: "control primary",
                            onclick: move |_| {
                                kernel.write().dispatch(Command::Increment { amount: 1 });
                            },
                            "Advance state"
                        }
                        button {
                            class: "control",
                            onclick: move |_| {
                                kernel.write().dispatch(Command::Reset);
                            },
                            "Reset"
                        }
                    }

                    div { class: "telemetry-grid",
                        div { class: "metric",
                            span { class: "metric-label", "Counter" }
                            strong { class: "metric-value", "{snapshot.counter}" }
                        }
                        div { class: "metric",
                            span { class: "metric-label", "Revision" }
                            strong { class: "metric-value", "{snapshot.revision}" }
                        }
                        div { class: "metric",
                            span { class: "metric-label", "Selected" }
                            strong { class: "metric-value",
                                {snapshot.selected_id.map_or("none".to_owned(), |id| id.to_string())}
                            }
                        }
                    }
                }

                aside { class: "panel side-panel",
                    div {
                        p { class: "eyebrow", "Adapter preview" }
                        h2 { "Living graph shell" }
                        p { class: "note",
                            "These few semantic controls can remain DOM elements. A real dense graph "
                            "would replace the interior with a packed wgpu surface."
                        }
                    }

                    div { class: "graph-stage",
                        span { class: "edge edge-a", aria_hidden: "true" }
                        span { class: "edge edge-b", aria_hidden: "true" }
                        span { class: "edge edge-c", aria_hidden: "true" }

                        button {
                            class: if snapshot.selected_id == Some(1) { "node node-a selected" } else { "node node-a" },
                            aria_label: "Select graph node 1",
                            onclick: move |_| {
                                kernel.write().dispatch(Command::Select { id: Some(1) });
                            }
                        }
                        button {
                            class: if snapshot.selected_id == Some(2) { "node node-b selected" } else { "node node-b" },
                            aria_label: "Select graph node 2",
                            onclick: move |_| {
                                kernel.write().dispatch(Command::Select { id: Some(2) });
                            }
                        }
                        button {
                            class: if snapshot.selected_id == Some(3) { "node node-c selected" } else { "node node-c" },
                            aria_label: "Select graph node 3",
                            onclick: move |_| {
                                kernel.write().dispatch(Command::Select { id: Some(3) });
                            }
                        }
                    }
                }
            }
        }
    }
}
