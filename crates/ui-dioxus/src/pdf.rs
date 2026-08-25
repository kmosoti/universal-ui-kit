//! A hand-written PDF 1.4 emitter for the ATS résumé.
//!
//! An applicant tracking system reads a résumé by pulling the text out of the
//! file. It does not run scripts, it does not lay out CSS, and a two-column
//! design with the dates in a sidebar comes back to a recruiter as scrambled
//! prose. So the printed résumé is a different document from the page: one
//! column, one core font, headings an ATS already knows, and nothing on the
//! page that is not text.
//!
//! Nothing here is a dependency. The repository pins its crate set and forbids
//! adding to it, and a PDF that carries only text in a core font is a few
//! hundred lines of byte writing: a header, a handful of objects, a
//! cross-reference table of their offsets, and a trailer. Helvetica is one of
//! the fourteen fonts every reader is required to have, so no font file is
//! embedded and no glyph is drawn.
//!
//! [`ats_pdf`] is pure. It takes a validated [`Resume`] and returns bytes.
//! There is no DOM in the layout path, so the whole emitter is tested on the
//! host, down to walking the cross-reference offsets and reading the objects
//! they point at.
//!
//! The browser side is two functions, [`blob_url`] and [`revoke_url`], which
//! are the only lines in this file that need a window.

use ui_protocol::resume::Resume;

// ---------------------------------------------------------------------------
// Page geometry, in PostScript points (72 to the inch)
// ---------------------------------------------------------------------------

/// US Letter, 8.5 by 11 inches. Fixed: an ATS résumé is a US-form document,
/// and A4 would reflow every line count in the tests below.
const PAGE_W: f32 = 612.0;
const PAGE_H: f32 = 792.0;
/// Three quarters of an inch of white on every side.
const MARGIN: f32 = 54.0;
/// Where a line of text may run to before it wraps.
const TEXT_W: f32 = PAGE_W - 2.0 * MARGIN;
/// A bullet's text hangs off its marker by this much.
const HANG: f32 = 12.0;

const NAME_SIZE: f32 = 18.0;
const HEAD_SIZE: f32 = 10.5;
const BODY_SIZE: f32 = 9.5;

/// Baseline-to-baseline distance as a multiple of the type size.
const LEADING: f32 = 1.28;
/// Blank space above a section heading.
const SECTION_GAP: f32 = 13.0;
/// Blank space between two entries.
const ENTRY_GAP: f32 = 7.0;

// ---------------------------------------------------------------------------
// Laid-out text
// ---------------------------------------------------------------------------

/// Which of the two core faces a line is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Regular,
    Bold,
}

impl Face {
    const fn resource(self) -> &'static str {
        match self {
            Face::Regular => "/F1",
            Face::Bold => "/F2",
        }
    }
}

/// One positioned line of text. The layout pass produces these and the write
/// pass turns them into content streams, so the arithmetic that decides where
/// a line sits is testable without producing a single byte of PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub face: Face,
    pub size: f32,
    /// Left edge, in points from the page's left edge.
    pub x: f32,
    /// Baseline, in points from the page's bottom edge.
    pub y: f32,
    /// Zero-based page index.
    pub page: usize,
}

// ---------------------------------------------------------------------------
// The public surface
// ---------------------------------------------------------------------------

/// Render a validated résumé as an ATS-readable PDF 1.4 document.
///
/// The output is a complete file: header, catalogue, page tree, one
/// uncompressed content stream per page, both core fonts, a byte-accurate
/// cross-reference table, and a trailer. Text is encoded WinAnsi, which is
/// what the font objects declare.
#[must_use]
pub fn ats_pdf(resume: &Resume) -> Vec<u8> {
    write(&layout(resume))
}

/// Every line the PDF will carry, already positioned and paginated.
///
/// Exposed so a test can assert on the document's structure rather than on
/// the bytes alone. A test that only reads bytes cannot tell a heading that
/// landed on the wrong page from one that landed on the right one.
#[must_use]
pub fn layout(resume: &Resume) -> Vec<Line> {
    let mut page = Cursor::new();
    let id = &resume.identity;

    page.line(&id.name, Face::Bold, NAME_SIZE);
    let contact = contact_line(resume);
    if !contact.is_empty() {
        page.wrapped(&contact, Face::Regular, BODY_SIZE, MARGIN, TEXT_W);
    }
    let links = link_line(resume);
    if !links.is_empty() {
        page.wrapped(&links, Face::Regular, BODY_SIZE, MARGIN, TEXT_W);
    }

    page.section("SUMMARY");
    page.wrapped(&id.summary, Face::Regular, BODY_SIZE, MARGIN, TEXT_W);

    page.section("EXPERIENCE");
    for (i, entry) in resume.entries.iter().enumerate() {
        if i > 0 {
            page.gap(ENTRY_GAP);
        }
        page.wrapped(&entry.role, Face::Bold, BODY_SIZE, MARGIN, TEXT_W);
        page.wrapped(
            &join(&[entry.org.as_str(), entry.when.as_str()]),
            Face::Regular,
            BODY_SIZE,
            MARGIN,
            TEXT_W,
        );
        for bullet in &entry.bullets {
            page.bullet(bullet);
        }
        for outcome in &entry.outcomes {
            page.bullet(&format!("{} {}", outcome.value, outcome.note));
        }
    }

    if !resume.education.is_empty() {
        page.section("EDUCATION");
        for (i, row) in resume.education.iter().enumerate() {
            if i > 0 {
                page.gap(ENTRY_GAP);
            }
            page.wrapped(&row.institution, Face::Bold, BODY_SIZE, MARGIN, TEXT_W);
            page.wrapped(
                &join(&[row.credential.as_str(), row.year.as_str()]),
                Face::Regular,
                BODY_SIZE,
                MARGIN,
                TEXT_W,
            );
        }
    }

    if !resume.skills.is_empty() {
        page.section("SKILLS");
        // One wrapped, comma-separated run. An ATS keyword scan reads a list;
        // a bar chart of proportions, which is what the page shows, has
        // nothing for it to read.
        let mut list = String::new();
        for skill in &resume.skills {
            if !list.is_empty() {
                list.push_str(", ");
            }
            list.push_str(&skill.label);
            list.push_str(" (");
            list.push_str(&skill.level);
            list.push(')');
        }
        page.wrapped(&list, Face::Regular, BODY_SIZE, MARGIN, TEXT_W);
    }

    if !resume.certifications.is_empty() {
        page.section("CERTIFICATIONS");
        for cert in &resume.certifications {
            page.bullet(&join(&[
                cert.label.as_str(),
                cert.issuer.as_str(),
                cert.year.as_str(),
            ]));
        }
    }

    page.lines
}

/// The contact line: location first, then every contact field as authored.
fn contact_line(resume: &Resume) -> String {
    let id = &resume.identity;
    let mut parts: Vec<&str> = Vec::with_capacity(id.contact.len() + 1);
    if !id.location.trim().is_empty() {
        parts.push(id.location.as_str());
    }
    parts.extend(id.contact.iter().map(|c| c.text.as_str()));
    join(&parts)
}

/// The links line. The label and the target both print, because a printed
/// résumé cannot be clicked and a bare label goes nowhere on paper.
fn link_line(resume: &Resume) -> String {
    let mut out = String::new();
    for link in &resume.identity.links {
        if !out.is_empty() {
            out.push_str(SEPARATOR);
        }
        out.push_str(&link.label);
        out.push_str(": ");
        out.push_str(&link.url);
    }
    out
}

/// What sits between two fields on one line.
const SEPARATOR: &str = " | ";

fn join(parts: &[&str]) -> String {
    let mut out = String::new();
    for part in parts {
        if part.trim().is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(SEPARATOR);
        }
        out.push_str(part);
    }
    out
}

// ---------------------------------------------------------------------------
// The layout cursor
// ---------------------------------------------------------------------------

/// A pen walking down the page, breaking to a new one when it runs out.
struct Cursor {
    lines: Vec<Line>,
    page: usize,
    y: f32,
}

impl Cursor {
    fn new() -> Self {
        Cursor {
            lines: Vec::new(),
            page: 0,
            y: PAGE_H - MARGIN,
        }
    }

    /// Drop the baseline by one line of `size`, starting a new page when the
    /// next baseline would fall into the bottom margin.
    fn advance(&mut self, size: f32) -> f32 {
        let step = size * LEADING;
        self.y -= step;
        if self.y < MARGIN {
            self.page += 1;
            self.y = PAGE_H - MARGIN - step;
        }
        self.y
    }

    fn gap(&mut self, points: f32) {
        self.y -= points;
    }

    fn line(&mut self, text: &str, face: Face, size: f32) {
        self.at(text, face, size, MARGIN);
    }

    fn at(&mut self, text: &str, face: Face, size: f32, x: f32) {
        let y = self.advance(size);
        self.lines.push(Line {
            text: text.to_owned(),
            face,
            size,
            x,
            y,
            page: self.page,
        });
    }

    /// A section heading, in the spelling an ATS is looking for.
    fn section(&mut self, title: &str) {
        self.gap(SECTION_GAP);
        self.line(title, Face::Bold, HEAD_SIZE);
    }

    fn wrapped(&mut self, text: &str, face: Face, size: f32, x: f32, width: f32) {
        for run in wrap(text, face, size, width) {
            self.at(&run, face, size, x);
        }
    }

    /// A bullet: the marker on the margin, the text hanging in from it.
    fn bullet(&mut self, text: &str) {
        let runs = wrap(text, Face::Regular, BODY_SIZE, TEXT_W - HANG);
        for (i, run) in runs.iter().enumerate() {
            if i == 0 {
                let y = self.advance(BODY_SIZE);
                self.lines.push(Line {
                    text: BULLET.to_owned(),
                    face: Face::Regular,
                    size: BODY_SIZE,
                    x: MARGIN,
                    y,
                    page: self.page,
                });
                self.lines.push(Line {
                    text: run.clone(),
                    face: Face::Regular,
                    size: BODY_SIZE,
                    x: MARGIN + HANG,
                    y,
                    page: self.page,
                });
            } else {
                self.at(run, Face::Regular, BODY_SIZE, MARGIN + HANG);
            }
        }
    }
}

/// The bullet marker. A hyphen, because an ATS strips glyphs it does not
/// recognise and a stripped bullet leaves the line starting mid-sentence.
const BULLET: &str = "-";

// ---------------------------------------------------------------------------
// Metrics and wrapping
// ---------------------------------------------------------------------------

/// Width of one line, in points, for the given face and size.
#[must_use]
pub fn text_width(text: &str, face: Face, size: f32) -> f32 {
    let mut units = 0.0_f32;
    for ch in text.chars() {
        units += f32::from(glyph_width(ch, face));
    }
    units * size / 1000.0
}

/// Break `text` into lines no wider than `width`.
///
/// A word longer than the whole measure is left on a line of its own rather
/// than hyphenated: a URL split across two lines stops being a URL.
#[must_use]
pub fn wrap(text: &str, face: Face, size: f32, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate_len = if line.is_empty() {
            word.len()
        } else {
            line.len() + 1 + word.len()
        };
        let mut candidate = String::with_capacity(candidate_len);
        candidate.push_str(&line);
        if !candidate.is_empty() {
            candidate.push(' ');
        }
        candidate.push_str(word);
        if !line.is_empty() && text_width(&candidate, face, size) > width {
            out.push(core::mem::take(&mut line));
            line.push_str(word);
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Advance width of one character, in 1/1000 em.
fn glyph_width(ch: char, face: Face) -> u16 {
    let table = match face {
        Face::Regular => &HELVETICA,
        Face::Bold => &HELVETICA_BOLD,
    };
    let code = ch as u32;
    if (0x20..0x7f).contains(&code) {
        return table[(code - 0x20) as usize];
    }
    match ch {
        '·' | '\u{2019}' | '\u{2018}' => 278,
        '—' => 1000,
        '–' | 'é' | 'è' | 'ê' | 'ë' => 556,
        '…' => 1000,
        '\u{201c}' | '\u{201d}' => 500,
        // Anything else lands on the replacement glyph, whose width is the
        // one the writer below will actually emit.
        _ => table[('?' as u32 - 0x20) as usize],
    }
}

/// Helvetica advance widths for the printable ASCII range, from the Adobe
/// core font metrics. Ninety-five entries, code 0x20 through 0x7e.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Helvetica-Bold, same range, same source.
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

// ---------------------------------------------------------------------------
// Encoding
// ---------------------------------------------------------------------------

/// Encode one character as its WinAnsi byte, escaping the three bytes a PDF
/// literal string reserves.
///
/// The font objects declare `/WinAnsiEncoding`, so a byte in the stream means
/// whatever WinAnsi says it means. Latin-1 passes through unchanged; the
/// punctuation Windows put in the 0x80..0x9f hole is mapped by hand; anything
/// else becomes `?`, which is visible rather than silent.
fn encode_into(text: &str, out: &mut Vec<u8>) {
    for ch in text.chars() {
        let byte = match ch {
            '\u{20ac}' => 0x80,
            '\u{201a}' => 0x82,
            '\u{2026}' => 0x85,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201c}' => 0x93,
            '\u{201d}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            c if (c as u32) >= 0x20 && (c as u32) < 0x7f => c as u8,
            c if (0xa0..=0xff).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        };
        // `(`, `)` and the backslash end or escape a literal string. Written
        // raw, a résumé with a parenthesis in it produces a file no reader
        // will open.
        if matches!(byte, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
}

// ---------------------------------------------------------------------------
// Writing the file
// ---------------------------------------------------------------------------

/// Turn laid-out lines into the bytes of a PDF file.
fn write(lines: &[Line]) -> Vec<u8> {
    let pages = lines.iter().map(|l| l.page).max().unwrap_or(0) + 1;

    // Object numbers. 1 catalogue, 2 page tree, 3 and 4 the fonts, then a
    // page object and a content stream for each page, in that order.
    const CATALOG: usize = 1;
    const PAGES: usize = 2;
    const FONT_REGULAR: usize = 3;
    const FONT_BOLD: usize = 4;
    let page_obj = |i: usize| 5 + i * 2;
    let stream_obj = |i: usize| 6 + i * 2;
    let count = 4 + pages * 2;

    let mut bodies: Vec<Vec<u8>> = vec![Vec::new(); count];

    let mut kids = String::new();
    for i in 0..pages {
        if i > 0 {
            kids.push(' ');
        }
        kids.push_str(&format!("{} 0 R", page_obj(i)));
    }
    bodies[CATALOG - 1] = format!("<< /Type /Catalog /Pages {PAGES} 0 R >>").into_bytes();
    bodies[PAGES - 1] = format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>").into_bytes();
    bodies[FONT_REGULAR - 1] = font_object("Helvetica");
    bodies[FONT_BOLD - 1] = font_object("Helvetica-Bold");

    for i in 0..pages {
        bodies[page_obj(i) - 1] = format!(
            "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {PAGE_W:.0} {PAGE_H:.0}] \
             /Resources << /Font << /F1 {FONT_REGULAR} 0 R /F2 {FONT_BOLD} 0 R >> >> \
             /Contents {} 0 R >>",
            stream_obj(i)
        )
        .into_bytes();

        let mut content = Vec::new();
        for line in lines.iter().filter(|l| l.page == i) {
            content.extend_from_slice(b"BT ");
            content.extend_from_slice(line.face.resource().as_bytes());
            content.extend_from_slice(format!(" {:.2} Tf ", line.size).as_bytes());
            content.extend_from_slice(format!("{:.2} {:.2} Td (", line.x, line.y).as_bytes());
            encode_into(&line.text, &mut content);
            content.extend_from_slice(b") Tj ET\n");
        }
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(&content);
        stream.extend_from_slice(b"\nendstream");
        bodies[stream_obj(i) - 1] = stream;
    }

    // The header's second line is a comment of high bytes. It is what tells a
    // transfer that treats the file as text that it is looking at binary.
    let mut out: Vec<u8> = Vec::with_capacity(4096);
    out.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");

    let mut offsets = Vec::with_capacity(count);
    for (i, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }

    // The cross-reference table. Every entry is exactly twenty bytes, which is
    // the part of the format a reader seeks into arithmetically, so a
    // miscounted digit is a file that will not open.
    let startxref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", count + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root {CATALOG} 0 R >>\nstartxref\n{startxref}\n%%EOF\n",
            count + 1
        )
        .as_bytes(),
    );
    out
}

fn font_object(base: &str) -> Vec<u8> {
    format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>")
        .into_bytes()
}

// ---------------------------------------------------------------------------
// The browser seam
// ---------------------------------------------------------------------------

/// The MIME type the viewer and the download both hand the browser.
pub const PDF_MIME: &str = "application/pdf";

/// Wrap bytes in a Blob and return an object url for it.
///
/// Returns `None` when the blob or its url is refused. This is the browser
/// half of the file and it is not reachable from a host test: `web_sys`
/// panics off `wasm32`, which is why the layout and the byte writing above
/// are pure and carry the whole test suite. The
/// caller must hand the url back to [`revoke_url`]: an object url pins its
/// blob in memory until the document unloads or the url is revoked.
#[must_use]
pub fn blob_url(bytes: &[u8]) -> Option<String> {
    use web_sys::js_sys::{Array, Uint8Array};
    web_sys::window()?;
    let view = Uint8Array::new_with_length(u32::try_from(bytes.len()).ok()?);
    view.copy_from(bytes);
    let parts = Array::new();
    parts.push(&view);
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(PDF_MIME);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    web_sys::Url::create_object_url_with_blob(&blob).ok()
}

/// Release an object url returned by [`blob_url`].
pub fn revoke_url(url: &str) {
    let _ = web_sys::Url::revoke_object_url(url);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED: &str = include_str!("../../../examples/data/resume.json");

    fn fixture() -> Resume {
        Resume::from_json(BUNDLED).expect("the bundled résumé loads")
    }

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    #[test]
    fn the_file_opens_and_closes_as_a_pdf() {
        let bytes = ats_pdf(&fixture());
        assert!(bytes.starts_with(b"%PDF-1.4"), "wrong header");
        assert!(bytes.ends_with(b"%%EOF\n"), "no end-of-file marker");
        assert!(bytes.len() > 2000, "suspiciously small: {}", bytes.len());
    }

    /// The cross-reference table is the one part of the format a reader trusts
    /// arithmetically. Walk it: read `startxref`, seek there, read every
    /// entry, and check that the byte at each offset begins the object the
    /// entry claims. A table that is off by one byte produces a file that
    /// opens in nothing.
    #[test]
    fn the_xref_offsets_are_byte_accurate() {
        let bytes = ats_pdf(&fixture());
        let marker = find(&bytes, b"startxref\n").expect("startxref is present");
        let tail = std::str::from_utf8(&bytes[marker..]).expect("the trailer is ASCII");
        let start: usize = tail
            .lines()
            .nth(1)
            .expect("startxref carries an offset")
            .trim()
            .parse()
            .expect("the offset is a number");

        assert_eq!(&bytes[start..start + 4], b"xref", "startxref misses xref");
        let table = std::str::from_utf8(&bytes[start..]).expect("the table is ASCII");
        let mut lines = table.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header = lines.next().expect("the subsection header");
        let size: usize = header
            .split_whitespace()
            .nth(1)
            .expect("count")
            .parse()
            .expect("count is a number");

        // Entry 0 is the free head; entries 1..size point at objects.
        let free = lines.next().expect("the free entry");
        assert_eq!(free, "0000000000 65535 f ", "entry 0 must be the free head");
        for number in 1..size {
            let entry = lines.next().expect("an entry per object");
            assert_eq!(entry.len(), 19, "an xref entry is 20 bytes with its EOL");
            assert!(entry.ends_with("n "), "entry {number} must be in use");
            let offset: usize = entry[..10].parse().expect("a ten-digit offset");
            let want = format!("{number} 0 obj");
            assert_eq!(
                &bytes[offset..offset + want.len()],
                want.as_bytes(),
                "xref entry {number} points at the wrong byte"
            );
        }
        // …and /Size agrees with the table it describes.
        let trailer = std::str::from_utf8(&bytes[marker.saturating_sub(200)..])
            .unwrap_or_default()
            .to_owned();
        assert!(trailer.contains(&format!("/Size {size}")), "{trailer}");
    }

    /// Every laid-out line has to survive into a content stream. This catches
    /// a writer that drops, reorders or truncates lines. It does not catch an
    /// escaping bug: the needle is built by the same `encode_into` the writer
    /// used, so both sides move together. `parentheses_and_backslashes_are_escaped`
    /// is the test that pins the escaping.
    #[test]
    fn every_laid_out_line_is_in_the_stream() {
        let resume = fixture();
        let bytes = ats_pdf(&resume);
        for line in layout(&resume) {
            if line.text.is_empty() {
                continue;
            }
            let mut want = Vec::new();
            encode_into(&line.text, &mut want);
            assert!(
                find(&bytes, &want).is_some(),
                "line {:?} did not reach the stream",
                line.text
            );
        }
    }

    /// The fixture's own words, section by section. Wrapping splits sentences,
    /// so each is checked at the granularity the writer emits: the name and
    /// the headings whole, the prose by its first wrapped line.
    #[test]
    fn the_fixture_content_reaches_the_document() {
        let resume = fixture();
        let bytes = ats_pdf(&resume);
        let text: Vec<String> = layout(&resume).into_iter().map(|l| l.text).collect();
        let joined = text.join(" ");

        for heading in [
            "SUMMARY",
            "EXPERIENCE",
            "EDUCATION",
            "SKILLS",
            "CERTIFICATIONS",
        ] {
            assert!(find(&bytes, heading.as_bytes()).is_some(), "{heading}");
            assert!(
                text.iter().any(|l| l == heading),
                "{heading} as its own line"
            );
        }
        assert!(text.contains(&resume.identity.name));
        assert!(joined.contains(&resume.identity.location));
        for entry in &resume.entries {
            assert!(joined.contains(&entry.org), "{} is missing", entry.org);
            assert!(joined.contains(&entry.when), "{} is missing", entry.when);
            for outcome in &entry.outcomes {
                assert!(joined.contains(&outcome.note), "{}", outcome.note);
            }
        }
        for row in &resume.education {
            assert!(joined.contains(&row.institution));
            assert!(joined.contains(&row.credential));
        }
        for skill in &resume.skills {
            assert!(joined.contains(&skill.label));
        }
        for cert in &resume.certifications {
            assert!(joined.contains(&cert.label));
            assert!(joined.contains(&cert.issuer));
        }
        for contact in &resume.identity.contact {
            assert!(joined.contains(&contact.text), "{}", contact.text);
        }
        for link in &resume.identity.links {
            assert!(joined.contains(&link.url), "{}", link.url);
        }
    }

    /// Wrapping reassembles. A wrapped paragraph that loses or duplicates a
    /// word is a résumé that says something its author did not write.
    #[test]
    fn wrapping_preserves_the_words() {
        let source = fixture().identity.summary;
        let runs = wrap(&source, Face::Regular, BODY_SIZE, TEXT_W);
        assert!(runs.len() > 1, "the summary is long enough to wrap");
        assert_eq!(runs.join(" "), source);
        for run in &runs {
            assert!(text_width(run, Face::Regular, BODY_SIZE) <= TEXT_W);
        }
    }

    /// A word wider than the measure keeps its own line rather than being cut
    /// in half. A URL split across two lines stops being a URL.
    #[test]
    fn an_overlong_word_is_not_broken() {
        let long = "https://example.invalid/".repeat(8);
        let runs = wrap(&format!("see {long} now"), Face::Regular, BODY_SIZE, TEXT_W);
        assert!(runs.iter().any(|r| r == &long), "{runs:?}");
    }

    #[test]
    fn parentheses_and_backslashes_are_escaped() {
        let mut out = Vec::new();
        encode_into(r"a (b) c\d", &mut out);
        assert_eq!(out, br"a \(b\) c\\d");
    }

    /// The page is US Letter and every line sits inside its margins.
    #[test]
    fn nothing_is_laid_out_off_the_page() {
        let resume = fixture();
        let bytes = ats_pdf(&resume);
        assert!(find(&bytes, b"/MediaBox [0 0 612 792]").is_some());
        for line in layout(&resume) {
            assert!(line.y >= 0.0 && line.y <= PAGE_H, "{line:?}");
            assert!(line.x >= MARGIN, "{line:?}");
            assert!(
                line.x + text_width(&line.text, line.face, line.size) <= PAGE_W - MARGIN + 1.0,
                "{line:?} runs into the right margin"
            );
        }
    }

    /// One page object and one content stream per page, and the page tree
    /// counts them. A `/Count` that disagrees with `/Kids` is a document that
    /// opens showing one page of several.
    #[test]
    fn the_page_tree_counts_its_pages() {
        let resume = fixture();
        let bytes = ats_pdf(&resume);
        let pages = layout(&resume).iter().map(|l| l.page).max().unwrap_or(0) + 1;
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains(&format!("/Count {pages}")), "count {pages}");
        assert_eq!(text.matches("/Type /Page ").count(), pages, "page objects");
        assert_eq!(text.matches("\nstream\n").count(), pages, "content streams");
    }

    /// `/Length` is how a reader finds the end of the bytes it is about to
    /// interpret. The xref walk above never reads it, so a stream that
    /// declares one byte too many passed every other test in this file while
    /// handing a strict reader a stream that runs past its own `endstream`.
    #[test]
    fn every_stream_length_reaches_its_own_endstream() {
        let bytes = ats_pdf(&fixture());
        let head = b"<< /Length ";
        let open = b" >>\nstream\n";
        let mut at = 0;
        let mut streams = 0;
        while let Some(found) = find(&bytes[at..], head) {
            let digits_at = at + found + head.len();
            let digits: String = bytes[digits_at..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .map(|b| char::from(*b))
                .collect();
            assert!(!digits.is_empty(), "/Length carries no number");
            let length: usize = digits.parse().expect("a stream length");
            let after = digits_at + digits.len();
            assert_eq!(&bytes[after..after + open.len()], open, "stream header");
            let body = after + open.len();
            assert_eq!(
                &bytes[body + length..body + length + 10],
                b"\nendstream",
                "/Length {length} does not land on endstream"
            );
            streams += 1;
            at = body + length;
        }
        assert!(streams > 0, "the file carries no content stream");
    }

    /// The writer emits WinAnsi bytes. Both font objects have to say so, or a
    /// reader maps byte 0xb7 through some other table and the middot in the
    /// fixture comes back as a different character.
    #[test]
    fn the_fonts_declare_the_encoding_the_writer_emits() {
        let bytes = ats_pdf(&fixture());
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(
            text.matches("/Encoding /WinAnsiEncoding").count(),
            2,
            "both faces must declare the encoding the bytes are in"
        );
        assert!(
            find(&bytes, &[0xb7]).is_some(),
            "the fixture's middot is not in the file as one WinAnsi byte"
        );
        assert!(
            find(&bytes, "\u{b7}".as_bytes()).is_none(),
            "UTF-8 reached the content stream"
        );
    }

    /// The shipped résumé fits on one page, so the page break runs against no
    /// shipped data and `/Count` could be written as the literal 1 with every
    /// other test still green. Build a longer document out of the fixture's
    /// own entries and hold the page tree to it.
    #[test]
    fn a_longer_resume_paginates_and_the_page_tree_follows() {
        let mut resume = fixture();
        let base = resume.entries.clone();
        for _ in 0..7 {
            resume.entries.extend(base.iter().cloned());
        }
        let lines = layout(&resume);
        let pages = lines.iter().map(|l| l.page).max().unwrap_or(0) + 1;
        assert!(pages > 1, "expected a page break, got {pages} page");
        for page in 0..pages {
            assert!(
                lines.iter().any(|l| l.page == page),
                "page {page} carries no line"
            );
        }
        // A page break resets the pen to the top of the next sheet, so every
        // baseline stays inside the margins on every page.
        for line in &lines {
            assert!(line.y >= MARGIN, "{line:?} sits in the bottom margin");
            assert!(line.y <= PAGE_H - MARGIN, "{line:?} sits in the top margin");
        }
        let bytes = ats_pdf(&resume);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains(&format!("/Count {pages}")), "page count");
        assert_eq!(text.matches("/Type /Page ").count(), pages, "page objects");
        assert_eq!(text.matches("\nstream\n").count(), pages, "content streams");
    }

    /// Non-ASCII text is WinAnsi, not UTF-8. The fixture carries `·` and the
    /// heading `Résumé` is a word this file's own doc comment uses, so the
    /// mapping is not hypothetical.
    #[test]
    fn non_ascii_becomes_winansi() {
        let mut out = Vec::new();
        encode_into("Résumé · dash — end", &mut out);
        assert_eq!(out, b"R\xe9sum\xe9 \xb7 dash \x97 end");
        let mut unknown = Vec::new();
        encode_into("\u{4e2d}", &mut unknown);
        assert_eq!(unknown, b"?");
    }
}
