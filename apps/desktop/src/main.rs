#![cfg_attr(
    all(feature = "bundle", target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() {
    dioxus::launch(ui_dioxus::App);
}
