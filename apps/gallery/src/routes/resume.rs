//! Gallery route: the résumé.
//!
//! The seam, and nothing else. It loads `examples/data/resume.json`, validates
//! it through `ui_protocol::resume`, and hands the result to the document
//! component; a fixture that does not load is refused here with the reason on
//! screen, never half-rendered.
//!
//! No canvas, no camera, no per-frame work. This is a document, and the DOM is
//! the right renderer for a document. The content is not Rust: using this
//! template means editing JSON, and the loader decides whether the JSON is
//! legal before a single element is built.
//!
//! Bracketed fields are preserved exactly as authored. They are the parts the
//! reader is expected to fill in, and softening them into plausible-looking
//! filler would hide the fact that they are unfilled, so the fixture flags
//! each one `placeholder: true` and `ui_protocol::resume` has a test that the
//! flags and the brackets agree.
//!
//! Two documents come out of one fixture. The page is the designed reading:
//! two columns, expandable entries, proportional skill bars. The PDF is what
//! an applicant tracking system reads: one column, one core font, headings it
//! already knows. `ui_dioxus::pdf` builds it from the same [`Resume`] value,
//! so the two cannot describe different careers.

use dioxus::prelude::*;
use ui_dioxus::pdf;
use ui_protocol::resume::Resume;

pub const TITLE: &str = "Résumé";
pub const PATH: &str = "/resume";

/// The bundled fixture. Swapping this file for another legal résumé re-renders
/// the whole page with no code change, which is the point of the slice.
const RESUME_JSON: &str = include_str!("../../../../examples/data/resume.json");

/// Ids the PDF window's focus trap moves between. Two controls, so Tab cycles
/// rather than parking, and Escape leaves.
const PDF_CLOSE_ID: &str = "rs-pdf-close";
const PDF_SAVE_ID: &str = "rs-pdf-save";
/// The control that opens the window. Closing hands focus back to it, which is
/// what `node_plane::Handles::close` does with its opener: a keyboard reader
/// who presses Escape lands where they started, not on the document body.
const PDF_OPEN_ID: &str = "rs-pdf-open";

/// Styles owned by this route.
///
/// The shell's stylesheet already dresses the document. What is here is the
/// part the shell has no business knowing about: the reveal on entries, the
/// scroll-driven skill bars, the sections this template gained, and the PDF
/// window. Every duration is a motion token; a literal here would fork the
/// motion system and the gate would say so.
///
/// Reduced motion is answered by the media query and by nothing else. The
/// route also carried two `.motion-reduced` rules, on the reasoning that
/// `apps/web` sets that class from the kernel's toggle. `apps/web` renders
/// `ui_dioxus::App` and no route of this gallery, so those two rules could
/// never match anything, and a test asserted their presence, which is a test
/// passing on CSS that cannot run. The blanket in `base.css` does not stand
/// in for the media query here: it overrides durations, and this route's two
/// motion sources are a delay and a scroll timeline, which a duration
/// override does not touch.
const RESUME_CSS: &str = r#"
.rs-reveal { animation: view-in var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1) both; animation-delay: calc(var(--motion-fast) * var(--rs-index, 0) / 2); }
.doc .bar i { animation-timeline: view(); animation-range: entry 0% cover 40%; }
@media (prefers-reduced-motion: reduce) { .rs-reveal { animation-delay: initial; } .doc .bar i { animation-timeline: auto; } }
.rs-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; margin-top: var(--space-3); }
.rs-summary { margin: 0; color: var(--muted); font-size: 0.84rem; line-height: 1.6; }
.rs-links { display: flex; flex-wrap: wrap; gap: var(--space-1); }
.rs-link { font-family: var(--mono); font-size: 0.62rem; color: var(--accent); text-decoration: none; border-bottom: 1px solid var(--line); }
.rs-link:hover { border-bottom-color: var(--accent); }
.rs-outcomes { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.rs-outcome { display: grid; gap: 2px; min-width: 132px; flex: 1 1 132px; padding: var(--space-2); border: 1px solid var(--line); border-radius: var(--radius-control); }
.rs-outcome b { font-family: var(--mono); font-size: 1.02rem; color: var(--accent); }
.rs-outcome span { color: var(--muted); font-size: 0.72rem; line-height: 1.45; }
.rs-rows { display: grid; gap: var(--space-2); }
.rs-row { display: grid; gap: 2px; }
.rs-row strong { font-size: 0.82rem; }
.rs-row span { color: var(--muted); font-family: var(--mono); font-size: 0.64rem; }
.rs-window { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; }
.rs-scrim { position: absolute; inset: 0; background: var(--surface-0); opacity: 0.82; }
.rs-card { position: relative; display: grid; grid-template-rows: auto 1fr; gap: var(--space-2); width: min(92vw, 880px); height: min(88vh, 1000px); padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-panel); background: var(--surface-1); box-shadow: var(--shadow); animation: view-in var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1) both; }
.rs-head { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; justify-content: space-between; }
.rs-head p { margin: 0; color: var(--muted); font-size: 0.72rem; }
.rs-frame { width: 100%; height: 100%; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); }
"#;

/// Route entry point, per the contract shell.
///
/// This is deliberately hook-free. The shell calls `routes::render(path)`
/// inline in its own render, so anything `route()` did with `use_signal` would
/// land in the *shell's* hook list and be re-indexed against whatever the next
/// route calls, which is a hook-order panic, and `wasm32` is `panic = "abort"`.
/// Mounting the body as a component gives it a scope of its own.
pub fn route() -> Element {
    rsx! { ResumeRoute {} }
}

#[component]
fn ResumeRoute() -> Element {
    match Resume::from_json(RESUME_JSON) {
        Err(error) => rsx! {
            super::FixturePanel {
                composite: "Résumé",
                headline: "The résumé fixture did not load.",
                reason: error.to_string(),
            }
        },
        Ok(resume) => rsx! {
            style { {RESUME_CSS} }
            ResumeDoc { resume }
        },
    }
}

/// The document itself. Content arrives as a prop, so any other caller can
/// supply its own résumé without touching this file.
#[component]
fn ResumeDoc(resume: Resume) -> Element {
    // One open-entry index. `None` means every entry is collapsed.
    let mut open = use_signal(|| resume.entries.iter().position(|e| e.open));
    // The object url of the built PDF, while the window is open. `None` means
    // no blob is alive: the url is revoked on the way out, because an object
    // url pins its bytes until the document unloads.
    let mut pdf_url = use_signal(|| None::<String>);
    // Which of the window's two controls Tab should move to next.
    let mut trap_on_save = use_signal(|| false);
    let id = &resume.identity;
    let file_name = format!("{}-resume.pdf", id.name.to_lowercase().replace(' ', "-"));

    let build = {
        let resume = resume.clone();
        move |_| {
            if pdf_url.read().is_some() {
                return;
            }
            let bytes = pdf::ats_pdf(&resume);
            pdf_url.set(pdf::blob_url(&bytes));
            trap_on_save.set(false);
        }
    };
    // Closing drops the window, and the window revokes its own url as it goes
    // (see `PdfWindow`). Doing it here instead would revoke on this path only,
    // and leaving the route with the window open unmounts without passing
    // through here. Focus goes back to the control that opened it.
    let mut close = move |()| {
        pdf_url.set(None);
        ui_dioxus::surface::focus_by_id(PDF_OPEN_ID);
    };

    rsx! {
        section { class: "doc",
            div { class: "panel doc-hero",
                div {
                    p { class: "eyebrow", "{id.eyebrow}" }
                    h1 { class: "doc-name", "{id.name}" }
                    p { class: "lede", "{id.lede}" }
                    p { class: "rs-summary", "{id.summary}" }
                    div { class: "statestrip",
                        for stat in id.stats.iter() {
                            div { class: "stat", key: "{stat.label}",
                                span { class: "l", "{stat.label}" }
                                span { class: "v", "{stat.value}" }
                            }
                        }
                    }
                    div { class: "rs-actions",
                        button {
                            id: PDF_OPEN_ID,
                            class: "control",
                            r#type: "button",
                            onclick: build,
                            "ATS PDF"
                        }
                        span { class: "note", "One column, Helvetica, the headings a tracking system looks for." }
                    }
                }
                div { class: "contact",
                    span { class: "ph", "{id.location}" }
                    for line in id.contact.iter() {
                        span { class: "ph", key: "{line.text}", "{line.text}" }
                    }
                    div { class: "rs-links",
                        for link in id.links.iter() {
                            a {
                                class: "rs-link",
                                key: "{link.label}",
                                href: "{link.url}",
                                rel: "noreferrer",
                                "{link.label}"
                            }
                        }
                    }
                    p { class: "note", "{id.contact_note}" }
                }
            }

            div { class: "doc-cols",
                div {
                    div { class: "khead",
                        h2 { "Selected work" }
                        span { class: "c", "click to expand" }
                    }
                    div { class: "stack",
                        for (i , entry) in resume.entries.iter().enumerate() {
                            article {
                                class: "entry rs-reveal",
                                key: "{entry.role}",
                                style: "--rs-index: {i};",
                                "data-open": if open() == Some(i) { "true" } else { "false" },
                                // Stated in the DOM, not styled: the brackets
                                // are the visible mark, and restyling a real
                                // entry that merely has one unfilled date
                                // would misreport it as a stub.
                                "data-placeholder": "{entry.placeholder}",
                                button {
                                    class: "ehead",
                                    r#type: "button",
                                    aria_expanded: if open() == Some(i) { "true" } else { "false" },
                                    onclick: move |_| {
                                        let next = if open() == Some(i) { None } else { Some(i) };
                                        open.set(next);
                                    },
                                    span { class: "etitle",
                                        strong { "{entry.role}" }
                                        span { class: "eorg", "{entry.org}" }
                                    }
                                    span { class: "ewhen", "{entry.when}" }
                                }
                                if open() == Some(i) {
                                    div { class: "edetail",
                                        ul {
                                            for point in entry.bullets.iter() {
                                                li { key: "{point}", "{point}" }
                                            }
                                        }
                                        if !entry.outcomes.is_empty() {
                                            div { class: "rs-outcomes",
                                                for outcome in entry.outcomes.iter() {
                                                    div { class: "rs-outcome", key: "{outcome.note}",
                                                        b { "{outcome.value}" }
                                                        span { "{outcome.note}" }
                                                    }
                                                }
                                            }
                                        }
                                        div { class: "tags",
                                            for tag in entry.tags.iter() {
                                                span {
                                                    class: "tag",
                                                    key: "{tag.label}",
                                                    style: "color: var(--{tag.token}); border-color: var(--{tag.token});",
                                                    "{tag.label}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "khead", style: "margin-top: var(--space-4);",
                        h2 { "Open questions" }
                        span { class: "c", "stated, not hidden" }
                    }
                    div { class: "panel", style: "padding: var(--space-3);",
                        ul { class: "qlist",
                            for q in resume.open_questions.iter() {
                                li { key: "{q}", "{q}" }
                            }
                        }
                    }
                }

                aside { class: "panel doc-side",
                    div {
                        p { class: "eyebrow", "Instrumentation" }
                        div { class: "skills",
                            for skill in resume.skills.iter() {
                                div { class: "skill", key: "{skill.label}",
                                    span { class: "skilltop",
                                        span { "{skill.label}" }
                                        span { "{skill.level}" }
                                    }
                                    span { class: "bar",
                                        i { style: "width: {skill.share}%;" }
                                    }
                                }
                            }
                        }
                        p { class: "note", "{resume.skills_note}" }
                    }
                    if !resume.education.is_empty() {
                        div {
                            p { class: "eyebrow", "Education" }
                            div { class: "rs-rows",
                                for row in resume.education.iter() {
                                    div { class: "rs-row", key: "{row.institution}",
                                        strong { "{row.institution}" }
                                        span { "{row.credential} · {row.year}" }
                                    }
                                }
                            }
                        }
                    }
                    if !resume.certifications.is_empty() {
                        div {
                            p { class: "eyebrow", "Certifications" }
                            div { class: "rs-rows",
                                for cert in resume.certifications.iter() {
                                    div { class: "rs-row", key: "{cert.label}",
                                        strong { "{cert.label}" }
                                        span { "{cert.issuer} · {cert.year}" }
                                    }
                                }
                            }
                        }
                    }
                    div {
                        p { class: "eyebrow", "Invariants I design to" }
                        div { class: "invlist",
                            for inv in resume.invariants.iter() {
                                span { class: "inv", key: "{inv}", "{inv}" }
                            }
                        }
                    }
                }
            }
        }

        if let Some(url) = pdf_url() {
            PdfWindow {
                url,
                file_name,
                on_close: move |()| close(()),
                trap_on_save,
            }
        }
    }
}

/// The floating PDF window.
///
/// Modal, focus trapped, Escape closes. The pattern is the node-plane's
/// trajectory overlay: focus is moved by an effect rather than an `onmounted`
/// handler, because `onmounted` does not fire in the browser build. This card
/// has two controls instead of one, so Tab cycles between them; parking focus
/// on a single control would put the Download button out of keyboard reach.
///
/// The window owns the object url's lifetime. An object url pins its bytes
/// until the document unloads, and revoking it in the close handler alone
/// covers one of the two ways this component goes away: leaving the route with
/// the window open unmounts it without any handler running.
#[component]
fn PdfWindow(
    url: String,
    file_name: String,
    on_close: EventHandler<()>,
    trap_on_save: Signal<bool>,
) -> Element {
    let mut trap_on_save = trap_on_save;
    use_effect(move || ui_dioxus::surface::focus_by_id(PDF_CLOSE_ID));
    let owned = url.clone();
    use_drop(move || pdf::revoke_url(&owned));

    rsx! {
        div {
            class: "rs-window",
            role: "dialog",
            aria_modal: "true",
            aria_label: "ATS résumé, print preview",
            tabindex: "-1",
            onkeydown: move |event| {
                match event.key() {
                    Key::Escape => {
                        event.prevent_default();
                        event.stop_propagation();
                        on_close.call(());
                    }
                    // `aria-modal` claims the page behind the card is
                    // unreachable, so Tab must not walk out of it.
                    Key::Tab => {
                        event.prevent_default();
                        let next = !trap_on_save();
                        trap_on_save.set(next);
                        ui_dioxus::surface::focus_by_id(
                            if next { PDF_SAVE_ID } else { PDF_CLOSE_ID },
                        );
                    }
                    _ => {}
                }
            },
            div {
                class: "rs-scrim",
                aria_hidden: "true",
                onclick: move |_| on_close.call(()),
            }
            div { class: "rs-card",
                div { class: "rs-head",
                    p { "Print preview. The same fixture, set for a tracking system to read." }
                    span {
                        a {
                            id: PDF_SAVE_ID,
                            class: "control",
                            href: "{url}",
                            download: "{file_name}",
                            "Download"
                        }
                        button {
                            id: PDF_CLOSE_ID,
                            class: "control",
                            r#type: "button",
                            onclick: move |_| on_close.call(()),
                            "Close ✕"
                        }
                    }
                }
                iframe {
                    class: "rs-frame",
                    src: "{url}",
                    title: "ATS résumé preview",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Resume {
        Resume::from_json(RESUME_JSON).expect("the bundled résumé loads")
    }

    /// The route is a seam: if the fixture it ships cannot load, the page is a
    /// panel that says so, which is not a résumé.
    #[test]
    fn the_route_fixture_loads() {
        let r = fixture();
        assert!(!r.entries.is_empty());
        assert!(!r.identity.name.trim().is_empty());
        assert!(!r.identity.summary.trim().is_empty());
    }

    /// The bracketed fields are the point of the template. If a well-meaning
    /// edit fills them in with plausible filler, this test fails.
    #[test]
    fn bracketed_placeholders_are_preserved_verbatim() {
        let expected = [
            "[email address]",
            "[github handle]",
            "[phone number]",
            "[city, country]",
            "[Role title]",
            "[organisation]",
            "[dates]",
            "[level]",
            "[stack]",
            "[institution]",
            "[degree, field]",
            "[certification]",
            "[issuing body]",
        ];
        let r = fixture();
        let mut haystack = r.identity.location.clone();
        for c in &r.identity.contact {
            haystack.push_str(&c.text);
            haystack.push('\n');
        }
        for l in &r.identity.links {
            haystack.push_str(&l.url);
        }
        for e in &r.entries {
            haystack.push_str(&e.role);
            haystack.push_str(&e.org);
            haystack.push_str(&e.when);
            for p in &e.bullets {
                haystack.push_str(p);
            }
            for o in &e.outcomes {
                haystack.push_str(&o.value);
                haystack.push_str(&o.note);
            }
            for t in &e.tags {
                haystack.push_str(&t.label);
            }
        }
        for s in &r.skills {
            haystack.push_str(&s.level);
        }
        for e in &r.education {
            haystack.push_str(&e.institution);
            haystack.push_str(&e.credential);
        }
        for c in &r.certifications {
            haystack.push_str(&c.label);
            haystack.push_str(&c.issuer);
        }
        for want in expected {
            assert!(haystack.contains(want), "placeholder {want} was lost");
        }
    }

    /// Tag tints name tokens, never colours. The loader already refuses a hex
    /// literal; only the gallery can check that the token actually exists,
    /// because `ui-protocol` does not depend on `ui-theme`.
    #[test]
    fn tag_tints_are_token_names() {
        let t = ui_theme::tokens();
        for e in &fixture().entries {
            for tag in &e.tags {
                assert!(
                    !tag.token.starts_with('#'),
                    "{} carries a hex literal",
                    tag.label
                );
                assert!(
                    t.color(&tag.token).is_some(),
                    "{} names unknown token {}",
                    tag.label,
                    tag.token
                );
            }
        }
    }

    #[test]
    fn skill_shares_are_percentages() {
        for s in &fixture().skills {
            assert!(s.share <= 100, "{} exceeds 100%", s.label);
        }
    }

    #[test]
    fn exactly_one_entry_starts_open() {
        assert_eq!(fixture().entries.iter().filter(|e| e.open).count(), 1);
    }

    /// Sample data stays labelled: the contact block states where everything
    /// non-bracketed came from.
    #[test]
    fn provenance_is_stated_on_the_page() {
        let note = fixture().identity.contact_note;
        assert!(!note.trim().is_empty());
        assert!(note.to_lowercase().contains("bracketed"));
    }

    /// The page and the PDF are two readings of one fixture.
    ///
    /// The first half builds the PDF here, which proves the emitter reads this
    /// fixture and nothing about what the button hands it. Swapping the
    /// button's argument for a different résumé left this test green, so the
    /// second half scans the call site, the same idiom `check.sh` uses for
    /// properties no type carries.
    #[test]
    fn the_pdf_is_built_from_the_same_fixture() {
        let r = fixture();
        let bytes = pdf::ats_pdf(&r);
        assert!(bytes.starts_with(b"%PDF-1.4"));
        let text: String = pdf::layout(&r)
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.contains(&r.identity.name));
        assert!(text.contains(&r.entries[0].org));

        // Spelled in halves, like the frame-loop needle below. Written whole
        // it would be in the file this test reads, and the scan would pass on
        // its own assertion after the call site had been changed.
        let src = include_str!("resume.rs");
        let call = ["let bytes = pdf::ats_pdf(&res", "ume);"].concat();
        assert!(
            src.contains(&call),
            "the button must build its bytes from the résumé the page rendered"
        );
    }

    /// Motion in this route is CSS, driven by tokens. A literal duration here
    /// would fork the motion system, and a `requestAnimationFrame` loop would
    /// break the idle-costs-nothing invariant on a page that has no canvas.
    #[test]
    fn the_animations_are_tokens_and_nothing_else() {
        let src = include_str!("resume.rs");
        assert!(!RESUME_CSS.contains("ms "), "a literal duration in the CSS");
        assert!(RESUME_CSS.contains("var(--motion-normal)"));
        assert!(RESUME_CSS.contains("animation-timeline: view()"));
        // Spelled in halves on purpose. A needle written whole would be in
        // the file this test reads, and the assertion would fail on itself.
        let frame_loop = ["Fram", "es::"].concat();
        assert!(
            !src.contains(&frame_loop),
            "the résumé is a document; it starts no frame loop"
        );
    }
    /// The PDF window is DOM, and no host test can render it, so the parts of
    /// it that carry the contract are scanned in the source instead. Every one
    /// of these was removed by hand and the suite stayed green: the revoke,
    /// the Escape arm, the Tab trap, the download attribute, the iframe's
    /// source, the reveal class, and the two sections this run added. A slice
    /// whose whole behaviour can be deleted without a red test is a slice with
    /// no seam, and this is the seam the repository already uses for
    /// properties no type carries.
    ///
    /// Needles are spelled in halves. Written whole they would be in the file
    /// this test reads, and every assertion would pass on its own text.
    #[test]
    fn the_pdf_window_keeps_its_contract() {
        let src = include_str!("resume.rs");
        for (a, b, why) in [
            (
                "use_drop(move || pdf::rev",
                "oke_url(&owned));",
                "the window must revoke its object url as it is dropped, so \
                 leaving the route does not strand the blob",
            ),
            ("Key::Esc", "ape => {", "Escape must close the window"),
            (
                "Key::T",
                "ab => {",
                "Tab must stay inside the card; aria-modal claims the page \
                 behind it is unreachable",
            ),
            (
                "download: \"{file_",
                "name}\",",
                "the save control must download rather than navigate",
            ),
            (
                "src: \"{ur",
                "l}\",",
                "the iframe must show the blob this window was opened with",
            ),
            (
                "class: \"entry rs-rev",
                "eal\",",
                "entries carry the reveal; without the class the animation \
                 names nothing",
            ),
            (
                "focus_by_id(PDF_OPEN",
                "_ID);",
                "closing hands focus back to the control that opened",
            ),
            (
                "resume.education.is_emp",
                "ty()",
                "the education section renders",
            ),
            (
                "resume.certifications.is_emp",
                "ty()",
                "the certifications section renders",
            ),
        ] {
            let needle = [a, b].concat();
            assert!(src.contains(&needle), "{why}");
        }
    }

    /// Reduced motion has to reach a reader who set the preference in their
    /// operating system, not only one who pressed a control. The gallery shell
    /// renders `class: "app-shell"` with nothing appended, and no surface that
    /// sets the class mounts this route, so the media query is the only rule
    /// that can run and it carries the whole of the behaviour.
    #[test]
    fn reduced_motion_does_not_depend_on_a_class_the_gallery_never_sets() {
        let shell = include_str!("../shell.rs");
        let marker = ["motion-red", "uced"].concat();
        assert!(
            !shell.contains(&marker),
            "the gallery sets the class after all; then say so here"
        );
        assert!(
            !RESUME_CSS.contains(&marker),
            "a rule keyed on a class nothing sets cannot run; the media query \
             below is what the reader gets"
        );
        assert!(RESUME_CSS.contains("@media (prefers-reduced-motion: reduce)"));
        let query = RESUME_CSS
            .split("@media (prefers-reduced-motion: reduce)")
            .nth(1)
            .expect("the media block");
        let block = &query[..query
            .find('}')
            .map_or(query.len(), |_| query.rfind('}').unwrap_or(query.len()))];
        assert!(
            block.contains("animation-timeline: auto"),
            "the scroll timeline survives a duration override; the media \
             block is the only rule that stills it"
        );
        assert!(
            block.contains("animation-delay: initial"),
            "the stagger survives a duration override too"
        );
    }
}
