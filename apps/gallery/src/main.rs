//! The shippable gallery: one Dioxus web app over the six declared routes.

mod routes;
mod shell;

use dioxus::prelude::*;

#[component]
fn Gallery() -> Element {
    // Even the browser chrome colour comes from the token document; there is
    // no hex literal anywhere in this crate.
    let theme_color = &ui_theme::tokens()
        .color("surface-0")
        .expect("surface-0 is in the token library")
        .value;
    rsx! {
        document::Link { rel: "manifest", href: "./manifest.webmanifest" }
        document::Link { rel: "icon", href: "./icons/icon.svg" }
        document::Meta { name: "theme-color", content: "{theme_color}" }
        shell::Shell {}
    }
}

fn main() {
    console_error_panic_hook::set_once();
    dioxus::launch(Gallery);
}
