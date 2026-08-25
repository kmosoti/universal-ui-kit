//! `Resume` — the résumé template's validated fixture.
//!
//! The résumé route used to carry its content inline, which meant that using
//! the template required editing Rust. It now loads
//! `examples/data/resume.json` through this module and hands the result to the
//! page as props. The page is a renderer; this is the edge that decides
//! whether there is anything legal to render.
//!
//! Loading is strict, on `corpus.rs`'s discipline verbatim: **an unknown field
//! or an unknown enum value is an error, never a silent drop.** A fixture that
//! half-loads renders a document that quietly omits entries, and a résumé that
//! silently drops a job is worse than one that refuses to open.
//!
//! `placeholder` is how the document keeps its honesty. A bracketed field —
//! `[dates]`, `[level]` — is unfilled, and softening it into plausible filler
//! would hide that. The flag says so in the data rather than in the prose, and
//! [`Resume::unflagged_placeholders`] lets a test prove the two agree.
//!
//! JSON is read through [`crate::json`], the crate's one reader — the same
//! module `corpus.rs` and `portfolio.rs` use. The `ui-protocol` manifest
//! carries `serde` only and the repository's dependency rule forbids adding
//! a parser crate.

use core::fmt;

use crate::json;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// Everything the résumé page renders. Passed to the composite as props;
/// nothing downstream fetches anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    pub identity: Identity,
    pub entries: Vec<Entry>,
    /// Schools and credentials, in the order the page and the PDF print them.
    pub education: Vec<Education>,
    /// Named certifications. Empty is legal; an unfilled one is bracketed.
    pub certifications: Vec<Certification>,
    pub open_questions: Vec<String>,
    pub skills: Vec<Skill>,
    /// Stated caveat under the skill bars. Kept in the fixture because it
    /// describes the fixture's numbers, not the renderer's behaviour.
    pub skills_note: String,
    pub invariants: Vec<String>,
}

/// The masthead: who this is, how to reach them, and the headline counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub eyebrow: String,
    pub name: String,
    pub lede: String,
    /// The paragraph an ATS reads first. Prose, not a bullet list.
    pub summary: String,
    /// Where this person works from. Screened on by most applicant systems,
    /// so it is a field of its own rather than one more contact line.
    pub location: String,
    pub contact: Vec<Contact>,
    /// Labelled URLs. The label prints on the page; the PDF prints both.
    pub links: Vec<Link>,
    /// Provenance, stated on the page. Sample data stays labelled.
    pub contact_note: String,
    pub stats: Vec<Stat>,
}

/// One contact line. `placeholder` marks the ones the reader is expected to
/// fill in, so a test can prove the brackets survived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    pub text: String,
    pub placeholder: bool,
}

/// One labelled URL. `placeholder` marks the ones still bracketed, on the
/// same rule the contact lines follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    pub url: String,
    pub placeholder: bool,
}

/// One row of the education section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Education {
    pub institution: String,
    pub credential: String,
    pub year: String,
    pub placeholder: bool,
}

/// One certification: what it is, who issued it, when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certification {
    pub label: String,
    pub issuer: String,
    pub year: String,
    pub placeholder: bool,
}

/// A quantified result under an entry. `value` carries the number and its
/// unit as authored ("340 KiB", "5"), because the unit belongs to the number
/// and splitting them would let the two drift.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub value: String,
    pub note: String,
    pub placeholder: bool,
}

/// A headline count under the lede.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    pub label: String,
    pub value: String,
}

/// One expandable entry under "Selected work".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub org: String,
    pub role: String,
    pub when: String,
    pub bullets: Vec<String>,
    /// Quantified results, printed as their own line in the PDF.
    pub outcomes: Vec<Outcome>,
    pub tags: Vec<Tag>,
    /// True when this entry still carries `[bracketed]` fields the reader is
    /// meant to fill in. The words stay bracketed and the page marks the entry
    /// as unfilled rather than softening the gaps into plausible filler.
    pub placeholder: bool,
    /// Whether this entry starts expanded. Exactly one entry may.
    pub open: bool,
}

/// A tag chip. The tint names a theme token — never a colour — because a hex
/// literal outside `tokens.json` is a KISS-invariant violation the compiler
/// cannot catch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub label: String,
    pub token: String,
}

/// One proficiency bar. `share` is a percentage of the bar's width, so it is
/// bounded at load: a 140% bar is a fixture bug, not a wide bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub label: String,
    pub level: String,
    pub share: u8,
    pub placeholder: bool,
}

// ---------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------

impl Resume {
    /// Parse and validate a résumé fixture.
    ///
    /// # Errors
    /// Returns [`ResumeError`] for malformed JSON, a missing or mistyped
    /// field, an unknown field, an out-of-range share, or more than one entry
    /// asking to start open.
    pub fn from_json(src: &str) -> Result<Self, ResumeError> {
        let doc = json::Json::parse(src).map_err(ResumeError::from)?;
        json::only(&doc, "document", RESUME_KEYS)?;

        let identity = Identity::read(json::field(&doc, "document", "identity")?)?;
        let entries = json::array(&doc, "document", "entries")?
            .iter()
            .map(Entry::read)
            .collect::<Result<Vec<_>, _>>()?;
        let education = json::array(&doc, "document", "education")?
            .iter()
            .map(Education::read)
            .collect::<Result<Vec<_>, _>>()?;
        let certifications = json::array(&doc, "document", "certifications")?
            .iter()
            .map(Certification::read)
            .collect::<Result<Vec<_>, _>>()?;
        let open_questions = json::strings(&doc, "document", "open_questions")?;
        let skills = json::array(&doc, "document", "skills")?
            .iter()
            .map(Skill::read)
            .collect::<Result<Vec<_>, _>>()?;
        let skills_note = json::text(&doc, "document", "skills_note")?;
        let invariants = json::strings(&doc, "document", "invariants")?;

        let open = entries.iter().filter(|e| e.open).count();
        if open > 1 {
            return Err(ResumeError::MultipleOpenEntries { count: open });
        }
        if entries.is_empty() {
            return Err(ResumeError::NoEntries);
        }

        Ok(Resume {
            identity,
            entries,
            education,
            certifications,
            open_questions,
            skills,
            skills_note,
            invariants,
        })
    }

    /// Every bracketed string whose owner is *not* flagged
    /// `placeholder: true`.
    ///
    /// Bracketed text is the template's way of saying "unfilled". If a field
    /// reads `[dates]` but its entry claims to be filled in, the page would
    /// render a stub as though it were real. Empty is the only healthy
    /// answer; the bundled fixture is asserted against it.
    #[must_use]
    pub fn unflagged_placeholders(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for c in &self.identity.contact {
            if !c.placeholder && is_bracketed(&c.text) {
                out.push(c.text.as_str());
            }
        }
        for l in &self.identity.links {
            if !l.placeholder && (is_bracketed(&l.url) || is_bracketed(&l.label)) {
                out.push(l.url.as_str());
            }
        }
        for e in &self.entries {
            if !e.placeholder {
                for text in e.texts() {
                    if is_bracketed(text) {
                        out.push(text);
                    }
                }
            }
            // An outcome carries its own flag. An entry that is otherwise
            // filled in may still be waiting on one number, and marking the
            // whole entry unfilled to say so would misreport it.
            for o in &e.outcomes {
                if !o.placeholder && (is_bracketed(&o.value) || is_bracketed(&o.note)) {
                    out.push(o.value.as_str());
                }
            }
        }
        for ed in &self.education {
            if !ed.placeholder {
                for text in ed.texts() {
                    if is_bracketed(text) {
                        out.push(text);
                    }
                }
            }
        }
        for c in &self.certifications {
            if !c.placeholder {
                for text in c.texts() {
                    if is_bracketed(text) {
                        out.push(text);
                    }
                }
            }
        }
        for s in &self.skills {
            if s.placeholder {
                continue;
            }
            for text in [s.label.as_str(), s.level.as_str()] {
                if is_bracketed(text) {
                    out.push(text);
                }
            }
        }
        out
    }

    /// The reverse reading: entries and rows flagged `placeholder: true` that
    /// carry no brackets at all. A flag that marks nothing is a claim the
    /// document does not support, so the bundled fixture is asserted against
    /// this too.
    #[must_use]
    pub fn hollow_flags(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for c in &self.identity.contact {
            if c.placeholder && !is_bracketed(&c.text) {
                out.push(c.text.as_str());
            }
        }
        for l in &self.identity.links {
            if l.placeholder && !is_bracketed(&l.url) && !is_bracketed(&l.label) {
                out.push(l.url.as_str());
            }
        }
        for e in &self.entries {
            if e.placeholder && !e.texts().any(is_bracketed) {
                out.push(e.role.as_str());
            }
            for o in &e.outcomes {
                if o.placeholder && !is_bracketed(&o.value) && !is_bracketed(&o.note) {
                    out.push(o.value.as_str());
                }
            }
        }
        for ed in &self.education {
            if ed.placeholder && !ed.texts().any(is_bracketed) {
                out.push(ed.institution.as_str());
            }
        }
        for c in &self.certifications {
            if c.placeholder && !c.texts().any(is_bracketed) {
                out.push(c.label.as_str());
            }
        }
        for s in &self.skills {
            if s.placeholder && !is_bracketed(&s.level) && !is_bracketed(&s.label) {
                out.push(s.label.as_str());
            }
        }
        out
    }
}

impl Entry {
    /// Every author-written string in this entry, for the placeholder audit.
    fn texts(&self) -> impl Iterator<Item = &str> {
        [self.role.as_str(), self.org.as_str(), self.when.as_str()]
            .into_iter()
            .chain(self.bullets.iter().map(String::as_str))
            .chain(self.tags.iter().map(|t| t.label.as_str()))
            .chain(
                self.outcomes
                    .iter()
                    .flat_map(|o| [o.value.as_str(), o.note.as_str()]),
            )
    }
}

impl Education {
    /// Every author-written string in this row, for the placeholder audit.
    fn texts(&self) -> impl Iterator<Item = &str> {
        [
            self.institution.as_str(),
            self.credential.as_str(),
            self.year.as_str(),
        ]
        .into_iter()
    }
}

impl Certification {
    /// Every author-written string in this row, for the placeholder audit.
    fn texts(&self) -> impl Iterator<Item = &str> {
        [
            self.label.as_str(),
            self.issuer.as_str(),
            self.year.as_str(),
        ]
        .into_iter()
    }
}

/// True when a string contains a `[bracketed]` run — the template's mark for
/// a field the reader has not filled in yet.
#[must_use]
pub fn is_bracketed(text: &str) -> bool {
    match (text.find('['), text.rfind(']')) {
        (Some(open), Some(close)) => close > open + 1,
        _ => false,
    }
}

const RESUME_KEYS: &[&str] = &[
    "identity",
    "entries",
    "education",
    "certifications",
    "open_questions",
    "skills",
    "skills_note",
    "invariants",
];

impl Identity {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &[
            "eyebrow",
            "name",
            "lede",
            "summary",
            "location",
            "contact",
            "links",
            "contact_note",
            "stats",
        ];
        json::only(node, "identity", KEYS)?;
        // Provenance fails closed, exactly as `portfolio::Masthead` does: a
        // fixture that does not say where its content came from does not load.
        // Sample data stays labelled, and a blank note is how that silently
        // stops being true when someone swaps the JSON.
        let contact_note = json::text(node, "identity", "contact_note")?;
        if contact_note.trim().is_empty() {
            return Err(ResumeError::UnstatedProvenance);
        }
        // An ATS reads the summary before anything else. A blank one is not a
        // short résumé, it is a fixture that forgot a field, so it refuses
        // here rather than printing a heading with nothing under it.
        let summary = json::text(node, "identity", "summary")?;
        if summary.trim().is_empty() {
            return Err(ResumeError::EmptySummary);
        }
        Ok(Identity {
            eyebrow: json::text(node, "identity", "eyebrow")?,
            name: json::text(node, "identity", "name")?,
            lede: json::text(node, "identity", "lede")?,
            summary,
            location: json::text(node, "identity", "location")?,
            contact: json::array(node, "identity", "contact")?
                .iter()
                .map(Contact::read)
                .collect::<Result<Vec<_>, _>>()?,
            links: json::array(node, "identity", "links")?
                .iter()
                .map(Link::read)
                .collect::<Result<Vec<_>, _>>()?,
            contact_note,
            stats: json::array(node, "identity", "stats")?
                .iter()
                .map(Stat::read)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl Contact {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        json::only(node, "contact", &["text", "placeholder"])?;
        Ok(Contact {
            text: json::text(node, "contact", "text")?,
            placeholder: json::flag(node, "contact", "placeholder")?,
        })
    }
}

impl Stat {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        json::only(node, "stat", &["label", "value"])?;
        Ok(Stat {
            label: json::text(node, "stat", "label")?,
            value: json::text(node, "stat", "value")?,
        })
    }
}

impl Entry {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &[
            "role",
            "org",
            "when",
            "bullets",
            "outcomes",
            "tags",
            "placeholder",
            "open",
        ];
        json::only(node, "entry", KEYS)?;
        Ok(Entry {
            role: json::text(node, "entry", "role")?,
            org: json::text(node, "entry", "org")?,
            when: json::text(node, "entry", "when")?,
            bullets: json::strings(node, "entry", "bullets")?,
            outcomes: json::array(node, "entry", "outcomes")?
                .iter()
                .map(Outcome::read)
                .collect::<Result<Vec<_>, _>>()?,
            tags: json::array(node, "entry", "tags")?
                .iter()
                .map(Tag::read)
                .collect::<Result<Vec<_>, _>>()?,
            placeholder: json::flag(node, "entry", "placeholder")?,
            open: json::flag(node, "entry", "open")?,
        })
    }
}

impl Link {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        json::only(node, "link", &["label", "url", "placeholder"])?;
        let label = json::text(node, "link", "label")?;
        let url = json::text(node, "link", "url")?;
        // A résumé link that is not a link is dead ink on paper and a dead
        // anchor on screen. Bracketed text is exempt: it is the template
        // saying the field is unfilled, which the flag below has to agree with.
        if !is_bracketed(&url) && !LINK_SCHEMES.iter().any(|s| url.starts_with(s)) {
            return Err(ResumeError::LinkIsNotAUrl { label, url });
        }
        Ok(Link {
            label,
            url,
            placeholder: json::flag(node, "link", "placeholder")?,
        })
    }
}

/// The schemes a résumé link may carry. `http://` is absent on purpose: a
/// printed résumé outlives the redirect that would have upgraded it.
const LINK_SCHEMES: &[&str] = &["https://", "mailto:"];

impl Education {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &["institution", "credential", "year", "placeholder"];
        json::only(node, "education", KEYS)?;
        Ok(Education {
            institution: json::text(node, "education", "institution")?,
            credential: json::text(node, "education", "credential")?,
            year: json::text(node, "education", "year")?,
            placeholder: json::flag(node, "education", "placeholder")?,
        })
    }
}

impl Certification {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &["label", "issuer", "year", "placeholder"];
        json::only(node, "certification", KEYS)?;
        Ok(Certification {
            label: json::text(node, "certification", "label")?,
            issuer: json::text(node, "certification", "issuer")?,
            year: json::text(node, "certification", "year")?,
            placeholder: json::flag(node, "certification", "placeholder")?,
        })
    }
}

impl Outcome {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &["value", "note", "placeholder"];
        json::only(node, "outcome", KEYS)?;
        Ok(Outcome {
            value: json::text(node, "outcome", "value")?,
            note: json::text(node, "outcome", "note")?,
            placeholder: json::flag(node, "outcome", "placeholder")?,
        })
    }
}

impl Tag {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        json::only(node, "tag", &["label", "token"])?;
        let token = json::text(node, "tag", "token")?;
        if token.starts_with('#') {
            return Err(ResumeError::TagIsAColour { token });
        }
        Ok(Tag {
            label: json::text(node, "tag", "label")?,
            token,
        })
    }
}

impl Skill {
    fn read(node: &json::Json) -> Result<Self, ResumeError> {
        const KEYS: &[&str] = &["label", "level", "share", "placeholder"];
        json::only(node, "skill", KEYS)?;
        let label = json::text(node, "skill", "label")?;
        let share = json::percent(node, "skill", "share")?.map_err(|found| {
            ResumeError::ShareOutOfRange {
                label: label.clone(),
                found,
            }
        })?;
        Ok(Skill {
            label,
            level: json::text(node, "skill", "level")?,
            share,
            placeholder: json::flag(node, "skill", "placeholder")?,
        })
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every way a résumé fixture can fail to load. Each names the offending field
/// and the object it sits in, because an error the author cannot locate is not
/// much better than a silent drop.
#[derive(Clone, Debug, PartialEq)]
pub enum ResumeError {
    Syntax {
        at: usize,
        what: &'static str,
    },
    NotAnObject {
        object: &'static str,
    },
    MissingField {
        object: &'static str,
        field: &'static str,
    },
    WrongType {
        object: &'static str,
        field: &'static str,
        want: &'static str,
    },
    /// An unknown field is an error, never a silent drop: a mistyped key would
    /// otherwise vanish and take its content with it.
    UnknownField {
        object: &'static str,
        field: String,
    },
    ShareOutOfRange {
        label: String,
        found: f64,
    },
    TagIsAColour {
        token: String,
    },
    /// A link whose target is neither `https:` nor `mailto:` and is not
    /// bracketed. Printed on paper it goes nowhere.
    LinkIsNotAUrl {
        label: String,
        url: String,
    },
    /// The summary is the first thing an applicant system reads. Blank is a
    /// missing field, not a short résumé.
    EmptySummary,
    MultipleOpenEntries {
        count: usize,
    },
    /// Sample data stays labelled: a résumé whose contact block says nothing
    /// about where its content came from does not load.
    UnstatedProvenance,
    NoEntries,
}

impl From<json::Syntax> for ResumeError {
    fn from(s: json::Syntax) -> Self {
        ResumeError::Syntax {
            at: s.at,
            what: s.what,
        }
    }
}

impl From<json::Shape> for ResumeError {
    fn from(s: json::Shape) -> Self {
        match s {
            json::Shape::NotAnObject { object } => ResumeError::NotAnObject { object },
            json::Shape::Missing { object, field } => ResumeError::MissingField { object, field },
            json::Shape::WrongType {
                object,
                field,
                want,
            } => ResumeError::WrongType {
                object,
                field,
                want,
            },
            json::Shape::Unknown { object, field } => ResumeError::UnknownField { object, field },
        }
    }
}

impl fmt::Display for ResumeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResumeError::Syntax { at, what } => write!(f, "malformed JSON at byte {at}: {what}"),
            ResumeError::NotAnObject { object } => write!(f, "{object} is not an object"),
            ResumeError::MissingField { object, field } => {
                write!(f, "{object} has no {field:?}")
            }
            ResumeError::WrongType {
                object,
                field,
                want,
            } => write!(f, "{object}.{field} is not {want}"),
            ResumeError::UnknownField { object, field } => {
                write!(f, "{object} carries unknown field {field:?}")
            }
            ResumeError::ShareOutOfRange { label, found } => {
                write!(f, "skill {label:?} share {found} is not 0..=100")
            }
            ResumeError::TagIsAColour { token } => {
                write!(f, "tag tint {token:?} is a colour; name a theme token")
            }
            ResumeError::LinkIsNotAUrl { label, url } => {
                write!(f, "link {label:?} target {url:?} is not https: or mailto:")
            }
            ResumeError::EmptySummary => f.write_str("the résumé has no summary"),
            ResumeError::MultipleOpenEntries { count } => {
                write!(f, "{count} entries start open; at most one may")
            }
            ResumeError::UnstatedProvenance => {
                f.write_str("the résumé does not say where its content came from")
            }
            ResumeError::NoEntries => f.write_str("the résumé has no entries"),
        }
    }
}

impl std::error::Error for ResumeError {}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped fixture, read from the repository rather than retyped: a
    /// copy would let the two drift and the test would still pass.
    const BUNDLED: &str = include_str!("../../../examples/data/resume.json");

    #[test]
    fn the_bundled_resume_loads() {
        let r = Resume::from_json(BUNDLED).expect("bundled résumé loads");
        assert_eq!(r.identity.name, "Kennedy Mosoti");
        assert_eq!(r.entries.len(), 3, "three selected-work entries");
        assert_eq!(r.identity.stats.len(), 4);
        assert_eq!(r.identity.contact.len(), 4);
        assert_eq!(r.identity.links.len(), 3);
        assert_eq!(r.education.len(), 1);
        assert_eq!(r.certifications.len(), 1);
        assert!(!r.identity.summary.trim().is_empty());
        assert_eq!(r.identity.location, "[city, country]");
        assert_eq!(
            r.entries.iter().map(|e| e.outcomes.len()).sum::<usize>(),
            7,
            "seven quantified outcomes across three entries"
        );
        assert_eq!(r.skills.len(), 5);
        assert_eq!(r.invariants.len(), 7);
        assert_eq!(r.open_questions.len(), 2);
        assert_eq!(
            r.entries.iter().filter(|e| e.open).count(),
            1,
            "exactly one entry starts open"
        );
        assert_eq!(
            r.entries.iter().filter(|e| e.placeholder).count(),
            2,
            "two entries still carry bracketed fields"
        );
    }

    #[test]
    fn an_unknown_field_is_an_error() {
        // A mistyped key must stop the load. If it were skipped, this entry
        // would render with no bullets at all and nothing would say why.
        let src = BUNDLED.replacen("\"bullets\"", "\"bulets\"", 1);
        match Resume::from_json(&src) {
            Err(ResumeError::UnknownField { object, field }) => {
                assert_eq!(object, "entry");
                assert_eq!(field, "bulets");
            }
            other => panic!("expected UnknownField, got {other:?}"),
        }
        // …and so must one at the top level.
        let src = BUNDLED.replacen("\"invariants\"", "\"invariant\"", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::UnknownField {
                object: "document",
                ..
            })
        ));
    }

    /// Bracketed text means "unfilled". Every such field must say so in the
    /// data too, or the page would render a stub as though it were real.
    #[test]
    fn every_placeholder_is_flagged() {
        let r = Resume::from_json(BUNDLED).expect("bundled résumé loads");
        assert_eq!(
            r.unflagged_placeholders(),
            Vec::<&str>::new(),
            "bracketed text must carry placeholder: true"
        );
        assert_eq!(
            r.hollow_flags(),
            Vec::<&str>::new(),
            "a placeholder flag must mark something actually bracketed"
        );
        // And the flag is load-bearing: unflag the first flagged row and the
        // check finds its brackets.
        let src = BUNDLED.replacen("\"placeholder\": true", "\"placeholder\": false", 1);
        let loosened = Resume::from_json(&src).expect("still legal, just dishonest");
        assert!(!loosened.unflagged_placeholders().is_empty());

        // The reverse audit must detect too. Without this, `hollow_flags` can
        // be gutted to `Vec::new()` and every test above still passes — the
        // "audited in both directions" claim would be resting on an assertion
        // that a broken implementation satisfies for free.
        let src = BUNDLED.replacen("\"placeholder\": false", "\"placeholder\": true", 1);
        let overclaimed = Resume::from_json(&src).expect("still legal, just overclaiming");
        assert!(
            !overclaimed.hollow_flags().is_empty(),
            "a flag on an unbracketed row must be reported"
        );
    }

    #[test]
    fn a_missing_field_is_an_error() {
        let src = BUNDLED.replacen("\"skills_note\"", "\"skills_note_x\"", 1);
        // Renaming trips the unknown-field guard first; drop the key instead.
        assert!(Resume::from_json(&src).is_err());
        assert!(matches!(
            Resume::from_json(
                r#"{"identity":{},"entries":[],"open_questions":[],"skills":[],"skills_note":"","invariants":[]}"#
            ),
            Err(ResumeError::MissingField {
                object: "identity",
                ..
            })
        ));
    }

    #[test]
    fn malformed_json_is_an_error_not_a_panic() {
        assert!(matches!(
            Resume::from_json("{"),
            Err(ResumeError::Syntax { .. })
        ));
        assert!(matches!(
            Resume::from_json("[]"),
            Err(ResumeError::NotAnObject { object: "document" })
        ));
        assert!(Resume::from_json("").is_err());
    }

    #[test]
    fn a_share_over_one_hundred_is_an_error() {
        let src = BUNDLED.replacen("\"share\": 88", "\"share\": 140", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::ShareOutOfRange { found, .. }) if (found - 140.0).abs() < 1e-9
        ));
    }

    #[test]
    fn a_second_open_entry_is_an_error() {
        let src = BUNDLED.replace("\"open\": false", "\"open\": true");
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::MultipleOpenEntries { .. })
        ));
    }

    #[test]
    fn a_hex_tag_tint_is_an_error() {
        let src = BUNDLED.replacen("\"token\": \"accent\"", "\"token\": \"#ff0000\"", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::TagIsAColour { .. })
        ));
    }

    #[test]
    fn brackets_are_detected_only_when_they_hold_something() {
        assert!(is_bracketed("[dates]"));
        assert!(is_bracketed("a [level] bar"));
        assert!(!is_bracketed("[]"));
        assert!(!is_bracketed("plain"));
        assert!(!is_bracketed("] backwards ["));
    }

    /// Sample data stays labelled (invariant 6), and it fails closed: swap the
    /// fixture for one whose contact block states no provenance and it does not
    /// load. `portfolio::Masthead` already refused a blank `source_note`; the
    /// résumé did not, so a swapped fixture could quietly drop the line that
    /// says which parts are real.
    #[test]
    fn unstated_provenance_is_an_error() {
        let r = Resume::from_json(BUNDLED).expect("bundled résumé loads");
        let src = BUNDLED.replacen(&format!("{:?}", r.identity.contact_note), "\"\"", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::UnstatedProvenance)
        ));
        let src = BUNDLED.replacen(&format!("{:?}", r.identity.contact_note), "\"   \"", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::UnstatedProvenance)
        ));
    }

    /// A link that goes nowhere is worse on paper than no link at all, so the
    /// loader refuses it. Bracketed targets stay legal: those are unfilled.
    #[test]
    fn a_link_that_is_not_a_url_is_an_error() {
        let src = BUNDLED.replacen("https://mosoti.dev", "mosoti.dev", 1);
        match Resume::from_json(&src) {
            Err(ResumeError::LinkIsNotAUrl { label, url }) => {
                assert_eq!(label, "Site");
                assert_eq!(url, "mosoti.dev");
            }
            other => panic!("expected LinkIsNotAUrl, got {other:?}"),
        }
        let src = BUNDLED.replacen("https://mosoti.dev", "http://mosoti.dev", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::LinkIsNotAUrl { .. })
        ));
        // A bracketed target is the template saying "unfilled", not a broken
        // link, and the fixture ships one.
        let r = Resume::from_json(BUNDLED).expect("bundled résumé loads");
        assert!(r.identity.links.iter().any(|l| is_bracketed(&l.url)));
    }

    #[test]
    fn a_blank_summary_is_an_error() {
        let r = Resume::from_json(BUNDLED).expect("bundled résumé loads");
        let src = BUNDLED.replacen(&format!("{:?}", r.identity.summary), "\"  \"", 1);
        assert!(matches!(
            Resume::from_json(&src),
            Err(ResumeError::EmptySummary)
        ));
    }

    /// The new sections obey the same rule as the old ones: unknown key stops
    /// the load. Without this, a mistyped `credential` would print an
    /// education row with a blank degree and say nothing.
    #[test]
    fn the_new_sections_reject_unknown_fields() {
        for (from, to, object) in [
            ("\"credential\"", "\"credentials\"", "education"),
            ("\"issuer\"", "\"issued_by\"", "certification"),
            ("\"note\"", "\"notes\"", "outcome"),
            ("\"url\"", "\"href\"", "link"),
        ] {
            let src = BUNDLED.replacen(from, to, 1);
            match Resume::from_json(&src) {
                Err(ResumeError::UnknownField { object: got, .. }) => assert_eq!(got, object),
                other => panic!("expected UnknownField in {object}, got {other:?}"),
            }
        }
    }

    /// The audit reaches the new sections in both directions. Without this,
    /// `unflagged_placeholders` could skip education entirely and every other
    /// test here would still pass.
    #[test]
    fn the_audit_reaches_education_certifications_and_outcomes() {
        for anchor in [
            "\"institution\": \"[institution]\"",
            "\"label\": \"[certification]\"",
            "\"value\": \"[n]\"",
        ] {
            let at = BUNDLED.find(anchor).expect("fixture carries {anchor}");
            let tail = BUNDLED[at..].replacen("\"placeholder\": true", "\"placeholder\": false", 1);
            let src = format!("{}{tail}", &BUNDLED[..at]);
            let loosened = Resume::from_json(&src).expect("still legal, just dishonest");
            assert!(
                !loosened.unflagged_placeholders().is_empty(),
                "unflagging {anchor} went unreported"
            );
        }
    }

    /// The reverse audit reaches the new sections too, and the forward one
    /// reaches links.
    ///
    /// The test above walks the audit in one direction only. Deleting the
    /// links arm of `unflagged_placeholders`, or the links, education,
    /// certification and outcome arms of `hollow_flags`, left the suite green,
    /// so four of the sections this run added were audited by no assertion.
    /// Forward: unflag a bracketed row and the brackets are reported.
    /// Reverse: unbracket a flagged row and the flag is reported.
    #[test]
    fn the_reverse_audit_reaches_the_new_sections() {
        /// Rewrite the fixture from `anchor` onward, one replacement each.
        /// Scoped so that a string the fixture repeats, `"[year]"` in both the
        /// education and the certification row, is edited in the row named.
        fn edit(anchor: &str, pairs: &[(&str, &str)]) -> String {
            let at = BUNDLED
                .find(anchor)
                .expect("the fixture carries the anchor");
            let mut tail = BUNDLED[at..].to_owned();
            for (from, to) in pairs {
                assert!(
                    tail.contains(from),
                    "{from} is not in the tail from {anchor}"
                );
                tail = tail.replacen(from, to, 1);
            }
            format!("{}{tail}", &BUNDLED[..at])
        }

        // Forward, for links: the bracketed mailto target loses its flag.
        let src = edit(
            "\"url\": \"mailto:[email address]\"",
            &[("\"placeholder\": true", "\"placeholder\": false")],
        );
        let loosened = Resume::from_json(&src).expect("still legal, just dishonest");
        assert!(
            loosened
                .unflagged_placeholders()
                .contains(&"mailto:[email address]"),
            "an unflagged bracketed link went unreported"
        );

        // Reverse: each row keeps `placeholder: true` and loses its brackets.
        for (anchor, pairs, want) in [
            (
                "\"url\": \"https://github.com/[github handle]/universal-ui-kit\"",
                &[(
                    "https://github.com/[github handle]/universal-ui-kit",
                    "https://example.invalid/repo",
                )][..],
                "https://example.invalid/repo",
            ),
            (
                "\"institution\": \"[institution]\"",
                &[
                    ("[institution]", "State University"),
                    ("[degree, field]", "BSc, computer science"),
                    ("[year]", "2016"),
                ][..],
                "State University",
            ),
            (
                "\"label\": \"[certification]\"",
                &[
                    ("[certification]", "Certified operator"),
                    ("[issuing body]", "Standards body"),
                    ("[year]", "2021"),
                ][..],
                "Certified operator",
            ),
            (
                "\"value\": \"[n]\"",
                &[
                    ("[n]", "12"),
                    (
                        "[what the number counts, and over what period]",
                        "deployments in a quarter",
                    ),
                ][..],
                "12",
            ),
        ] {
            let src = edit(anchor, pairs);
            let overclaimed = Resume::from_json(&src).expect("still legal, just overclaiming");
            assert!(
                overclaimed.hollow_flags().contains(&want),
                "a flag on the unbracketed row {want:?} went unreported: {:?}",
                overclaimed.hollow_flags()
            );
        }
    }

    #[test]
    fn errors_read_as_sentences() {
        let e = ResumeError::UnknownField {
            object: "entry",
            field: "bulets".to_string(),
        };
        assert!(e.to_string().contains("bulets"));
        assert!(!ResumeError::NoEntries.to_string().is_empty());
    }
}
