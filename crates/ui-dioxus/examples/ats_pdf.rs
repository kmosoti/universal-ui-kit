//! Emit the shipped resume fixture's ATS PDF to stdout.
//!
//! The gate pipes this into a python offset walk, so the emitter is proven
//! by an outside parser on every run of `just check`, not only by the
//! Rust host tests that share the emitter's own arithmetic.

use std::io::Write;

fn main() {
    let fixture = include_str!("../../../examples/data/resume.json");
    let resume =
        ui_protocol::resume::Resume::from_json(fixture).expect("the shipped resume fixture loads");
    let bytes = ui_dioxus::pdf::ats_pdf(&resume);
    std::io::stdout()
        .write_all(&bytes)
        .expect("stdout accepts the document");
}
