use dioxus::prelude::*;

#[component]
fn WebApp() -> Element {
    // The browser chrome colour comes from the token document, exactly as the
    // gallery does it — no hex literal in this crate.
    let theme_color = &ui_theme::tokens()
        .color("surface-0")
        .expect("surface-0 is in the token library")
        .value;
    rsx! {
        document::Link { rel: "manifest", href: "./manifest.webmanifest" }
        document::Link { rel: "icon", href: "./icons/icon.svg" }
        document::Meta { name: "theme-color", content: "{theme_color}" }
        ui_dioxus::App {}
    }
}

fn main() {
    console_error_panic_hook::set_once();
    dioxus::launch(WebApp);
}
