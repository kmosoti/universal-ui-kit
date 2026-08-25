//! `Portfolio`: the portfolio template's validated fixture.
//!
//! The portfolio shows projects, each with the bindings the source export
//! actually carries. A binding with no value is the interesting part: it says
//! the export has nothing there, and the page prints that rather than hiding
//! the row. So [`Bound::value`] is `Option<String>` and `None` survives all
//! the way to the renderer. See [`Bound::is_missing`].
//!
//! Loading is strict, on `corpus.rs`'s discipline verbatim: **an unknown field
//! or an unknown enum value is an error, never a silent drop.** A project
//! naming a kind the document does not declare is a load error, because a
//! silently dropped project is a piece of work the page then asserts does not
//! exist.
//!
//! The same discipline covers the kit names a project cites. [`Vocabulary`]
//! declares every colour token, motion token, scene part and composite route
//! the document may mention; a project citing anything else is refused by
//! name, and a declared name no project cites is refused too. Each card also
//! names the live specimen it leads with ([`Demo`]), and a card that promises
//! a specimen while citing nothing to draw is a load error rather than an
//! empty box.
//!
//! The minimal JSON reader lives in [`crate::resume`]; see its `json` module
//! for why it is there rather than in a shared `ui_protocol::json`.

use core::fmt;

use crate::json;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// Everything the portfolio page renders. Passed in as props; the composite
/// never fetches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Portfolio {
    pub masthead: Masthead,
    /// The closed vocabulary of project kinds. A project may only name one of
    /// these; an unknown kind is a load error.
    pub kinds: Vec<Kind>,
    /// The closed vocabulary of kit names a project may cite. Declared once at
    /// the top of the fixture so a typo in a project is caught by name.
    pub vocabulary: Vocabulary,
    pub projects: Vec<Project>,
}

/// The page's own words: what this list is and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masthead {
    pub eyebrow: String,
    pub heading: String,
    pub lede: String,
    /// Stated provenance. Sample data stays labelled until a real feed
    /// replaces it, and the loader refuses a blank note.
    pub source_note: String,
}

/// A kind's identifier, as written in the fixture. A newtype so a project's
/// `kind` cannot be confused with its `name` at a call site.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KindId(pub String);

impl KindId {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for KindId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One declared kind. `label` is what the card prints above the title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    pub id: KindId,
    pub label: String,
}

/// Which list of kit names a citation belongs to.
///
/// The four are the four things the gallery publishes: colour tokens, motion
/// tokens, the scene parts inventory, and the composite routes. A project
/// cites names from these lists and the page turns each one into a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Facet {
    Tokens,
    Motion,
    Parts,
    Composites,
}

impl Facet {
    /// All four, in the order the fixture writes them.
    pub const ALL: [Facet; 4] = [
        Facet::Tokens,
        Facet::Motion,
        Facet::Parts,
        Facet::Composites,
    ];

    /// The fixture key this facet is written under. Also the word an error
    /// message uses, so a reader can find the line.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Facet::Tokens => "tokens",
            Facet::Motion => "motion",
            Facet::Parts => "parts",
            Facet::Composites => "composites",
        }
    }
}

impl fmt::Display for Facet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// The declared names a project may cite, one list per [`Facet`].
///
/// The lists are the fixture's own vocabulary, not the theme's. The gallery
/// route proves each name resolves to a real token, a real scene part, or a
/// real route, so a name that loads here and does not exist there fails a
/// test rather than rendering a dead link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vocabulary {
    pub tokens: Vec<String>,
    pub motion: Vec<String>,
    pub parts: Vec<String>,
    pub composites: Vec<String>,
}

impl Vocabulary {
    /// The declared names for one facet.
    #[must_use]
    pub fn names(&self, facet: Facet) -> &[String] {
        match facet {
            Facet::Tokens => &self.tokens,
            Facet::Motion => &self.motion,
            Facet::Parts => &self.parts,
            Facet::Composites => &self.composites,
        }
    }
}

/// What one project cites, one list per [`Facet`]. Every name here is checked
/// against [`Vocabulary`] at load.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exercises {
    pub tokens: Vec<String>,
    pub motion: Vec<String>,
    pub parts: Vec<String>,
    pub composites: Vec<String>,
}

impl Exercises {
    /// The names this project cites for one facet.
    #[must_use]
    pub fn names(&self, facet: Facet) -> &[String] {
        match facet {
            Facet::Tokens => &self.tokens,
            Facet::Motion => &self.motion,
            Facet::Parts => &self.parts,
            Facet::Composites => &self.composites,
        }
    }

    /// True when the project cites nothing at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        Facet::ALL.iter().all(|&f| self.names(f).is_empty())
    }
}

/// Which live specimen a card leads with.
///
/// A closed vocabulary, and the load refuses a card whose demonstration has
/// no subject: a card that says "watch the part" while citing no part would
/// render an empty box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demo {
    /// A scene part, painted by the observatory painter through real ops.
    Part,
    /// A colour token, drawn from the live stylesheet.
    Token,
    /// A motion token, played at its declared duration.
    Motion,
}

impl Demo {
    /// The facet this demonstration draws its subject from.
    #[must_use]
    pub const fn facet(self) -> Facet {
        match self {
            Demo::Part => Facet::Parts,
            Demo::Token => Facet::Tokens,
            Demo::Motion => Facet::Motion,
        }
    }

    /// The word the fixture writes.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Demo::Part => "part",
            Demo::Token => "token",
            Demo::Motion => "motion",
        }
    }

    fn read(word: &str) -> Option<Self> {
        match word {
            "part" => Some(Demo::Part),
            "token" => Some(Demo::Token),
            "motion" => Some(Demo::Motion),
            _ => None,
        }
    }
}

impl fmt::Display for Demo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// One project card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Stable identity, used as the render key and the expansion key.
    pub id: String,
    pub name: String,
    pub kind: KindId,
    pub summary: String,
    pub bounds: Vec<Bound>,
    /// What of the kit this project cites, checked against the document's
    /// vocabulary at load.
    pub exercises: Exercises,
    /// The live specimen this card leads with.
    pub demo: Demo,
    /// True when this card is a worked example carrying `[bracketed]` text
    /// the reader is meant to replace.
    pub placeholder: bool,
}

impl Project {
    /// The bound with this label, if the export has one at all.
    #[must_use]
    pub fn bound(&self, label: &str) -> Option<&Bound> {
        self.bounds.iter().find(|b| b.label == label)
    }

    /// Whether this project has a *stated* value for `label`. A bound that is
    /// present but empty counts as missing, which is what the filters mean.
    #[must_use]
    pub fn is_bound(&self, label: &str) -> bool {
        self.bound(label).is_some_and(|b| !b.is_missing())
    }

    /// The name this card's live specimen renders. Total by construction:
    /// `from_json` refuses a project whose demonstration cites nothing.
    #[must_use]
    pub fn demo_subject(&self) -> &str {
        self.exercises
            .names(self.demo.facet())
            .first()
            .map_or("", String::as_str)
    }
}

/// One binding row. `value: None` means the export genuinely has nothing
/// there. It is never filled in with a guess, and never dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub label: String,
    pub value: Option<String>,
}

impl Bound {
    /// True when this row must render as missing rather than as a value.
    #[must_use]
    pub fn is_missing(&self) -> bool {
        self.value.is_none()
    }
}

// ---------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------

impl Portfolio {
    /// Parse and validate a portfolio fixture.
    ///
    /// # Errors
    /// Returns [`PortfolioError`] for malformed JSON, a missing or mistyped
    /// field, an unknown field, a duplicate project id, a duplicate kind, an
    /// unknown kind, or a blank provenance note.
    pub fn from_json(src: &str) -> Result<Self, PortfolioError> {
        let doc = json::Json::parse(src).map_err(PortfolioError::from)?;
        json::only(
            &doc,
            "document",
            &["masthead", "kinds", "vocabulary", "projects"],
        )?;

        let masthead = Masthead::read(json::field(&doc, "document", "masthead")?)?;
        let kinds = json::array(&doc, "document", "kinds")?
            .iter()
            .map(Kind::read)
            .collect::<Result<Vec<_>, _>>()?;
        for (i, k) in kinds.iter().enumerate() {
            if kinds[i + 1..].iter().any(|other| other.id == k.id) {
                return Err(PortfolioError::DuplicateKind {
                    kind: k.id.0.clone(),
                });
            }
        }

        let vocabulary = Vocabulary::read(json::field(&doc, "document", "vocabulary")?)?;
        for facet in Facet::ALL {
            let names = vocabulary.names(facet);
            for (i, name) in names.iter().enumerate() {
                if names[i + 1..].contains(name) {
                    return Err(PortfolioError::DuplicateVocabulary {
                        facet,
                        name: name.clone(),
                    });
                }
            }
        }

        let projects = json::array(&doc, "document", "projects")?
            .iter()
            .map(Project::read)
            .collect::<Result<Vec<_>, _>>()?;
        for (i, p) in projects.iter().enumerate() {
            if projects[i + 1..].iter().any(|other| other.id == p.id) {
                return Err(PortfolioError::DuplicateProject { id: p.id.clone() });
            }
            // An unknown kind is an error, never a silent drop: a project the
            // page quietly omitted would read as work that was never done.
            if !kinds.iter().any(|k| k.id == p.kind) {
                return Err(PortfolioError::UnknownKind {
                    id: p.id.clone(),
                    kind: p.kind.0.clone(),
                });
            }
        }
        if projects.is_empty() {
            return Err(PortfolioError::NoProjects);
        }

        for p in &projects {
            // A citation the vocabulary does not declare is a typo, and a typo
            // renders as a link to nothing. Refuse it by name.
            for facet in Facet::ALL {
                let cited = p.exercises.names(facet);
                for (i, name) in cited.iter().enumerate() {
                    if !vocabulary.names(facet).contains(name) {
                        return Err(PortfolioError::UnknownReference {
                            id: p.id.clone(),
                            facet,
                            name: name.clone(),
                        });
                    }
                    // The page renders one chip per cited name, keyed by the
                    // name. Citing the same name twice mints two chips with
                    // one key in one row, which is the duplicate-key fault the
                    // v030 reconciliation found in the node-plane's agent
                    // rows. Refuse it at the edge instead.
                    if cited[i + 1..].contains(name) {
                        return Err(PortfolioError::DuplicateReference {
                            id: p.id.clone(),
                            facet,
                            name: name.clone(),
                        });
                    }
                }
            }
            if p.exercises.names(p.demo.facet()).is_empty() {
                return Err(PortfolioError::DemoWithoutSubject {
                    id: p.id.clone(),
                    demo: p.demo,
                });
            }
        }
        // A declared name nothing cites is a claim the page never shows.
        for facet in Facet::ALL {
            for name in vocabulary.names(facet) {
                if !projects
                    .iter()
                    .any(|p| p.exercises.names(facet).contains(name))
                {
                    return Err(PortfolioError::UncitedVocabulary {
                        facet,
                        name: name.clone(),
                    });
                }
            }
        }

        Ok(Portfolio {
            masthead,
            kinds,
            vocabulary,
            projects,
        })
    }

    /// The kind record a project names. Total by construction: `from_json`
    /// rejects a project whose kind is not declared.
    #[must_use]
    pub fn kind_of(&self, project: &Project) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.id == project.kind)
    }

    /// Every distinct bound label in the document, in first-seen order. The
    /// page's filters are named against these, so a test can prove a filter
    /// never queries a label the fixture does not use.
    #[must_use]
    pub fn bound_labels(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for p in &self.projects {
            for b in &p.bounds {
                if !out.contains(&b.label.as_str()) {
                    out.push(b.label.as_str());
                }
            }
        }
        out
    }
}

impl Masthead {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        const KEYS: &[&str] = &["eyebrow", "heading", "lede", "source_note"];
        json::only(node, "masthead", KEYS)?;
        let source_note = json::text(node, "masthead", "source_note")?;
        if source_note.trim().is_empty() {
            return Err(PortfolioError::UnstatedProvenance);
        }
        Ok(Masthead {
            eyebrow: json::text(node, "masthead", "eyebrow")?,
            heading: json::text(node, "masthead", "heading")?,
            lede: json::text(node, "masthead", "lede")?,
            source_note,
        })
    }
}

impl Kind {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        json::only(node, "kind", &["id", "label"])?;
        Ok(Kind {
            id: KindId(json::text(node, "kind", "id")?),
            label: json::text(node, "kind", "label")?,
        })
    }
}

impl Vocabulary {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        const KEYS: &[&str] = &["tokens", "motion", "parts", "composites"];
        json::only(node, "vocabulary", KEYS)?;
        Ok(Vocabulary {
            tokens: json::strings(node, "vocabulary", "tokens")?,
            motion: json::strings(node, "vocabulary", "motion")?,
            parts: json::strings(node, "vocabulary", "parts")?,
            composites: json::strings(node, "vocabulary", "composites")?,
        })
    }
}

impl Exercises {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        const KEYS: &[&str] = &["tokens", "motion", "parts", "composites"];
        json::only(node, "exercises", KEYS)?;
        Ok(Exercises {
            tokens: json::strings(node, "exercises", "tokens")?,
            motion: json::strings(node, "exercises", "motion")?,
            parts: json::strings(node, "exercises", "parts")?,
            composites: json::strings(node, "exercises", "composites")?,
        })
    }
}

impl Project {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        const KEYS: &[&str] = &[
            "id",
            "name",
            "kind",
            "summary",
            "bounds",
            "exercises",
            "demo",
            "placeholder",
        ];
        json::only(node, "project", KEYS)?;
        let id = json::text(node, "project", "id")?;
        let word = json::text(node, "project", "demo")?;
        let demo = Demo::read(&word).ok_or_else(|| PortfolioError::UnknownDemo {
            id: id.clone(),
            demo: word,
        })?;
        Ok(Project {
            id,
            name: json::text(node, "project", "name")?,
            kind: KindId(json::text(node, "project", "kind")?),
            summary: json::text(node, "project", "summary")?,
            bounds: json::array(node, "project", "bounds")?
                .iter()
                .map(Bound::read)
                .collect::<Result<Vec<_>, _>>()?,
            exercises: Exercises::read(json::field(node, "project", "exercises")?)?,
            demo,
            placeholder: json::flag(node, "project", "placeholder")?,
        })
    }
}

impl Bound {
    fn read(node: &json::Json) -> Result<Self, PortfolioError> {
        json::only(node, "bound", &["label", "value"])?;
        // `value` must be *present*. Writing `null` is how the fixture says
        // "the export has nothing here"; omitting the key would let a typo
        // read as an intentional gap.
        Ok(Bound {
            label: json::text(node, "bound", "label")?,
            value: json::maybe_text(node, "bound", "value")?,
        })
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every way a portfolio fixture can fail to load. Each names the offending
/// project, because an error the author cannot locate is not much better than
/// a silent drop.
#[derive(Clone, Debug, PartialEq)]
pub enum PortfolioError {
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
    UnknownField {
        object: &'static str,
        field: String,
    },
    /// A project named a kind the document does not declare.
    UnknownKind {
        id: String,
        kind: String,
    },
    DuplicateKind {
        kind: String,
    },
    /// A project cited a name the document's vocabulary does not declare.
    UnknownReference {
        id: String,
        facet: Facet,
        name: String,
    },
    /// A project cited the same name twice in one facet. The page keys a
    /// citation chip by its name, so a repeat is two chips with one key.
    DuplicateReference {
        id: String,
        facet: Facet,
        name: String,
    },
    /// A project named a demonstration outside the closed set.
    UnknownDemo {
        id: String,
        demo: String,
    },
    /// A project asked for a demonstration and cited nothing to demonstrate.
    DemoWithoutSubject {
        id: String,
        demo: Demo,
    },
    DuplicateVocabulary {
        facet: Facet,
        name: String,
    },
    /// The vocabulary declares a name no project cites.
    UncitedVocabulary {
        facet: Facet,
        name: String,
    },
    DuplicateProject {
        id: String,
    },
    /// Sample data stays labelled: a portfolio with a blank source note does
    /// not say where it came from, so it does not load.
    UnstatedProvenance,
    NoProjects,
}

impl From<json::Syntax> for PortfolioError {
    fn from(s: json::Syntax) -> Self {
        PortfolioError::Syntax {
            at: s.at,
            what: s.what,
        }
    }
}

impl From<json::Shape> for PortfolioError {
    fn from(s: json::Shape) -> Self {
        match s {
            json::Shape::NotAnObject { object } => PortfolioError::NotAnObject { object },
            json::Shape::Missing { object, field } => {
                PortfolioError::MissingField { object, field }
            }
            json::Shape::WrongType {
                object,
                field,
                want,
            } => PortfolioError::WrongType {
                object,
                field,
                want,
            },
            json::Shape::Unknown { object, field } => {
                PortfolioError::UnknownField { object, field }
            }
        }
    }
}

impl fmt::Display for PortfolioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PortfolioError::Syntax { at, what } => write!(f, "malformed JSON at byte {at}: {what}"),
            PortfolioError::NotAnObject { object } => write!(f, "{object} is not an object"),
            PortfolioError::MissingField { object, field } => {
                write!(f, "{object} has no {field:?}")
            }
            PortfolioError::WrongType {
                object,
                field,
                want,
            } => write!(f, "{object}.{field} is not {want}"),
            PortfolioError::UnknownField { object, field } => {
                write!(f, "{object} carries unknown field {field:?}")
            }
            PortfolioError::UnknownKind { id, kind } => {
                write!(f, "project {id} has undeclared kind {kind:?}")
            }
            PortfolioError::DuplicateKind { kind } => write!(f, "duplicate kind {kind:?}"),
            PortfolioError::UnknownReference { id, facet, name } => {
                write!(f, "project {id} cites undeclared {facet} {name:?}")
            }
            PortfolioError::DuplicateReference { id, facet, name } => {
                write!(f, "project {id} cites {facet} {name:?} twice")
            }
            PortfolioError::UnknownDemo { id, demo } => {
                write!(f, "project {id} asks for unknown demonstration {demo:?}")
            }
            PortfolioError::DemoWithoutSubject { id, demo } => {
                write!(
                    f,
                    "project {id} demonstrates {demo} and cites no {}",
                    demo.facet()
                )
            }
            PortfolioError::DuplicateVocabulary { facet, name } => {
                write!(f, "the {facet} vocabulary declares {name:?} twice")
            }
            PortfolioError::UncitedVocabulary { facet, name } => {
                write!(f, "no project cites {facet} {name:?}")
            }
            PortfolioError::DuplicateProject { id } => write!(f, "duplicate project id {id:?}"),
            PortfolioError::UnstatedProvenance => {
                f.write_str("the portfolio does not say where its data came from")
            }
            PortfolioError::NoProjects => f.write_str("the portfolio has no projects"),
        }
    }
}

impl std::error::Error for PortfolioError {}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED: &str = include_str!("../../../examples/data/portfolio.json");

    #[test]
    fn the_bundled_portfolio_loads() {
        let p = Portfolio::from_json(BUNDLED).expect("bundled portfolio loads");
        assert_eq!(p.projects.len(), 14, "four kit cards and ten mechanisms");
        assert_eq!(p.kinds.len(), 3);
        for project in &p.projects {
            assert!(p.kind_of(project).is_some(), "{} has a kind", project.id);
            assert_eq!(project.bounds.len(), 3, "{} has three bounds", project.id);
            assert!(
                !project.exercises.is_empty(),
                "{} cites nothing",
                project.id
            );
            assert!(
                !project.demo_subject().is_empty(),
                "{} demonstrates nothing",
                project.id
            );
        }
        assert_eq!(
            p.bound_labels(),
            vec!["implements", "constrained by", "tested by"]
        );
        // Every card class carries at least one live specimen, and all three
        // specimen kinds are on the page.
        for kind in &p.kinds {
            assert!(
                p.projects.iter().any(|x| x.kind == kind.id),
                "no card of kind {}",
                kind.id
            );
        }
        for demo in [Demo::Part, Demo::Token, Demo::Motion] {
            assert!(
                p.projects.iter().any(|x| x.demo == demo),
                "no card demonstrates a {demo}"
            );
        }
    }

    /// The vocabulary is closed in both directions: a project may not cite a
    /// name the document does not declare, and a declared name no project
    /// cites is a claim the page never shows.
    #[test]
    fn the_vocabulary_is_closed_in_both_directions() {
        let p = Portfolio::from_json(BUNDLED).expect("bundled portfolio loads");
        for facet in Facet::ALL {
            assert!(!p.vocabulary.names(facet).is_empty(), "{facet} is empty");
            for project in &p.projects {
                for name in project.exercises.names(facet) {
                    assert!(p.vocabulary.names(facet).contains(name));
                }
            }
        }

        // Declaring a name and citing it nowhere refuses the document.
        let src = BUNDLED.replacen(
            "[\"/observatory\", \"/node-plane\"",
            "[\"/nowhere\", \"/observatory\", \"/node-plane\"",
            1,
        );
        match Portfolio::from_json(&src) {
            Err(PortfolioError::UncitedVocabulary { facet, name }) => {
                assert_eq!(facet, Facet::Composites);
                assert_eq!(name, "/nowhere");
            }
            other => panic!("expected UncitedVocabulary, got {other:?}"),
        }
    }

    #[test]
    fn a_citation_outside_the_vocabulary_is_an_error() {
        let src = BUNDLED.replacen("[\"/observatory\"]", "[\"/telescope\"]", 1);
        match Portfolio::from_json(&src) {
            Err(PortfolioError::UnknownReference { id, facet, name }) => {
                assert_eq!(facet, Facet::Composites);
                assert_eq!(name, "/telescope");
                assert!(!id.is_empty(), "the error names the project");
            }
            other => panic!("expected UnknownReference, got {other:?}"),
        }
    }

    #[test]
    fn an_unknown_demonstration_is_an_error() {
        let src = BUNDLED.replacen("\"demo\": \"part\"", "\"demo\": \"screenshot\"", 1);
        match Portfolio::from_json(&src) {
            Err(PortfolioError::UnknownDemo { demo, .. }) => assert_eq!(demo, "screenshot"),
            other => panic!("expected UnknownDemo, got {other:?}"),
        }
    }

    /// A card that promises a specimen and cites nothing to draw would render
    /// an empty box. The résumé card cites no scene part, so asking it for a
    /// part demonstration must refuse the whole document.
    #[test]
    fn a_demonstration_with_no_subject_is_an_error() {
        let src = BUNDLED.replacen("\"demo\": \"motion\"", "\"demo\": \"part\"", 1);
        match Portfolio::from_json(&src) {
            Err(PortfolioError::DemoWithoutSubject { demo, id }) => {
                assert_eq!(demo, Demo::Part);
                assert_eq!(id, "ResumeTemplate");
            }
            other => panic!("expected DemoWithoutSubject, got {other:?}"),
        }
    }

    #[test]
    fn a_duplicate_vocabulary_entry_is_an_error() {
        let src = BUNDLED.replacen("\"accent-2\",", "\"accent\",", 1);
        match Portfolio::from_json(&src) {
            Err(PortfolioError::DuplicateVocabulary { facet, name }) => {
                assert_eq!(facet, Facet::Tokens);
                assert_eq!(name, "accent");
            }
            other => panic!("expected DuplicateVocabulary, got {other:?}"),
        }
    }

    /// A repeated citation renders two chips with one render key in one row.
    /// The loader refuses it by name rather than leaving the page to diff two
    /// siblings that claim to be the same node.
    #[test]
    fn a_repeated_citation_is_an_error() {
        let src = BUNDLED.replacen(
            "[\"plate\", \"fogged\"",
            "[\"plate\", \"plate\", \"fogged\"",
            1,
        );
        match Portfolio::from_json(&src) {
            Err(PortfolioError::DuplicateReference { id, facet, name }) => {
                assert_eq!(facet, Facet::Parts);
                assert_eq!(name, "plate");
                assert_eq!(id, "Observatory");
            }
            other => panic!("expected DuplicateReference, got {other:?}"),
        }
    }

    #[test]
    fn an_unknown_kind_is_an_error() {
        let src = BUNDLED.replacen("\"kind\": \"scene\"", "\"kind\": \"artefact\"", 1);
        match Portfolio::from_json(&src) {
            Err(PortfolioError::UnknownKind { id, kind }) => {
                assert_eq!(kind, "artefact");
                assert!(!id.is_empty(), "the error names the project");
            }
            other => panic!("expected UnknownKind, got {other:?}"),
        }
    }

    #[test]
    fn an_unknown_field_is_an_error() {
        let src = BUNDLED.replacen("\"summary\"", "\"sumary\"", 1);
        assert!(matches!(
            Portfolio::from_json(&src),
            Err(PortfolioError::UnknownField {
                object: "project",
                ..
            })
        ));
    }

    /// A binding with no value must reach the renderer as `None`, so the page
    /// can print "nothing in this export" instead of an empty row that looks
    /// like a rendering bug.
    #[test]
    fn a_bound_with_no_value_renders_as_missing() {
        let p = Portfolio::from_json(BUNDLED).expect("bundled portfolio loads");
        let holes: usize = p
            .projects
            .iter()
            .flat_map(|proj| &proj.bounds)
            .filter(|b| b.is_missing())
            .count();
        assert!(
            holes > 0,
            "the export has loose ends and the page shows them"
        );

        let loose = p
            .projects
            .iter()
            .find(|proj| proj.bounds.iter().all(Bound::is_missing))
            .expect("one project carries no relations at all");
        assert!(!loose.is_bound("implements"));
        assert_eq!(loose.bound("implements").map(Bound::is_missing), Some(true));
        // Missing is not the same as absent: the row is still there to print.
        assert_eq!(loose.bounds.len(), 3);
        assert!(loose.bound("no such label").is_none());
    }

    #[test]
    fn a_missing_value_key_is_an_error() {
        // Omitting `value` entirely would let a typo read as an intended gap.
        let src = BUNDLED.replacen("\"value\"", "\"vlaue\"", 1);
        assert!(matches!(
            Portfolio::from_json(&src),
            Err(PortfolioError::UnknownField {
                object: "bound",
                ..
            })
        ));
    }

    #[test]
    fn a_duplicate_project_id_is_an_error() {
        let p = Portfolio::from_json(BUNDLED).expect("bundled portfolio loads");
        let first = p.projects[0].id.clone();
        let second = p.projects[1].id.clone();
        let src = BUNDLED.replacen(
            &format!("\"id\": {second:?}"),
            &format!("\"id\": {first:?}"),
            1,
        );
        assert!(matches!(
            Portfolio::from_json(&src),
            Err(PortfolioError::DuplicateProject { .. })
        ));
    }

    #[test]
    fn unstated_provenance_is_an_error() {
        let p = Portfolio::from_json(BUNDLED).expect("bundled portfolio loads");
        let src = BUNDLED.replacen(&format!("{:?}", p.masthead.source_note), "\"\"", 1);
        assert!(matches!(
            Portfolio::from_json(&src),
            Err(PortfolioError::UnstatedProvenance)
        ));
        assert!(
            p.masthead.source_note.to_lowercase().contains("export"),
            "sample data stays labelled"
        );
    }

    #[test]
    fn malformed_json_is_an_error_not_a_panic() {
        assert!(matches!(
            Portfolio::from_json("{"),
            Err(PortfolioError::Syntax { .. })
        ));
        assert!(matches!(
            Portfolio::from_json("[]"),
            Err(PortfolioError::NotAnObject { object: "document" })
        ));
    }

    #[test]
    fn errors_read_as_sentences() {
        let e = PortfolioError::UnknownKind {
            id: "X".into(),
            kind: "artefact".into(),
        };
        assert!(e.to_string().contains("artefact"));
        assert!(!PortfolioError::NoProjects.to_string().is_empty());
        let e = PortfolioError::UnknownReference {
            id: "X".into(),
            facet: Facet::Parts,
            name: "sprocket".into(),
        };
        assert!(e.to_string().contains("parts"), "{e}");
        assert!(e.to_string().contains("sprocket"), "{e}");
        assert!(
            PortfolioError::DemoWithoutSubject {
                id: "X".into(),
                demo: Demo::Motion,
            }
            .to_string()
            .contains("motion")
        );
        let e = PortfolioError::DuplicateReference {
            id: "X".into(),
            facet: Facet::Parts,
            name: "plate".into(),
        };
        assert!(e.to_string().contains("twice"), "{e}");
        assert!(e.to_string().contains("plate"), "{e}");
        assert!(
            PortfolioError::UncitedVocabulary {
                facet: Facet::Composites,
                name: "/nowhere".into(),
            }
            .to_string()
            .contains("/nowhere")
        );
    }
}
