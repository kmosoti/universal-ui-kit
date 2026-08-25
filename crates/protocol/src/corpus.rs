//! `KnowledgeCorpus` — the JSON-LD documented-corpus fixture.
//!
//! A corpus is a set of typed *bodies* joined by *typed relations*. It carries
//! no geometry: where a body is plotted and how high it stands are decided by
//! the renderer, from two disjoint inputs that this module keeps disjoint.
//!
//! Loading is strict by contract. An unknown relation, an unknown epistemic
//! status, an unknown body type, or a dangling relation target is a load
//! **error**. Nothing is ever silently dropped, because a silently dropped
//! relation is a claim the observatory would then draw as absent.
//!
//! JSON is read through [`crate::json`], the crate's one reader — the same
//! module `resume.rs` and `portfolio.rs` use. The crate parses JSON itself
//! rather than pulling in a JSON crate: the `ui-protocol` manifest carries
//! `serde` only, and the repository's dependency rule is that the pinned set
//! is the set. The reader is allocation-bounded and total — it returns `Err`,
//! never panics.

use core::fmt;

use crate::json::{self, Json};

// ---------------------------------------------------------------------------
// Vocabulary
// ---------------------------------------------------------------------------

/// The five typed relations. This list is closed: extending it is a contract
/// change, not a data change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Relation {
    Motivates,
    Implements,
    Constrains,
    Tests,
    Cites,
}

impl Relation {
    /// Every relation, in reader-panel display order.
    pub const ALL: [Relation; 5] = [
        Relation::Motivates,
        Relation::Implements,
        Relation::Constrains,
        Relation::Tests,
        Relation::Cites,
    ];

    /// Parse a JSON-LD predicate key. `None` means the key is not a relation
    /// this corpus understands; the caller decides whether that is an error.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "motivates" => Some(Relation::Motivates),
            "implements" => Some(Relation::Implements),
            "constrains" => Some(Relation::Constrains),
            "tests" => Some(Relation::Tests),
            "cites" => Some(Relation::Cites),
            _ => None,
        }
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Relation::Motivates => "motivates",
            Relation::Implements => "implements",
            Relation::Constrains => "constrains",
            Relation::Tests => "tests",
            Relation::Cites => "cites",
        }
    }
}

/// How well evidenced a body is. Drives **altitude only**. It must never reach
/// a plotting routine; see [`crate::corpus::Confidence`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EpistemicStatus {
    EvidenceSupported,
    Plausible,
    Hypothesis,
    Unresolved,
}

impl EpistemicStatus {
    pub const ALL: [EpistemicStatus; 4] = [
        EpistemicStatus::EvidenceSupported,
        EpistemicStatus::Plausible,
        EpistemicStatus::Hypothesis,
        EpistemicStatus::Unresolved,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "evidence_supported" => Some(EpistemicStatus::EvidenceSupported),
            "plausible" => Some(EpistemicStatus::Plausible),
            "hypothesis" => Some(EpistemicStatus::Hypothesis),
            "unresolved" => Some(EpistemicStatus::Unresolved),
            _ => None,
        }
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            EpistemicStatus::EvidenceSupported => "evidence_supported",
            EpistemicStatus::Plausible => "plausible",
            EpistemicStatus::Hypothesis => "hypothesis",
            EpistemicStatus::Unresolved => "unresolved",
        }
    }

    /// Plain-language resolution, as the reader panel says it.
    #[must_use]
    pub fn sharpness(self) -> &'static str {
        match self {
            EpistemicStatus::EvidenceSupported => "fully resolved",
            EpistemicStatus::Plausible => "partially resolved",
            EpistemicStatus::Hypothesis => "low resolution",
            EpistemicStatus::Unresolved => "unresolved — in the fog",
        }
    }
}

/// What kind of body this is. Kind is *structure*: it decides where a stem is
/// planted and what shape sits on top. It never decides altitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BodyKind {
    Theory,
    Claim,
    Hypothesis,
    Mechanism,
    Invariant,
    Experiment,
    Source,
}

impl BodyKind {
    /// Every kind, in plate order: beacon first, far light last.
    pub const ALL: [BodyKind; 7] = [
        BodyKind::Theory,
        BodyKind::Claim,
        BodyKind::Hypothesis,
        BodyKind::Mechanism,
        BodyKind::Invariant,
        BodyKind::Experiment,
        BodyKind::Source,
    ];

    /// Parse a `bs:`-prefixed or bare JSON-LD `@type`.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match strip_prefix(raw) {
            "Theory" => Some(BodyKind::Theory),
            "Claim" => Some(BodyKind::Claim),
            "Hypothesis" => Some(BodyKind::Hypothesis),
            "Mechanism" => Some(BodyKind::Mechanism),
            "Invariant" => Some(BodyKind::Invariant),
            "Experiment" => Some(BodyKind::Experiment),
            "Source" => Some(BodyKind::Source),
            _ => None,
        }
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            BodyKind::Theory => "theory",
            BodyKind::Claim => "claim",
            BodyKind::Hypothesis => "hypothesis",
            BodyKind::Mechanism => "mechanism",
            BodyKind::Invariant => "invariant",
            BodyKind::Experiment => "experiment",
            BodyKind::Source => "source",
        }
    }

    /// Legend label, as the design names each body.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            BodyKind::Theory => "Beacon",
            BodyKind::Claim => "Claim tower",
            BodyKind::Hypothesis => "Hypothesis",
            BodyKind::Mechanism => "Mechanism",
            BodyKind::Invariant => "Ring",
            BodyKind::Experiment => "Survey line",
            BodyKind::Source => "Far light",
        }
    }

    /// What this body *is*, in the reader panel's words.
    #[must_use]
    pub fn definition(self) -> &'static str {
        match self {
            BodyKind::Theory => {
                "The theory. Fully risen and self-lit; every stem on the plate is \
                 planted relative to it."
            }
            BodyKind::Claim => {
                "Empirical ground with altitude — a supported claim stands at full \
                 height, a plausible one only part-way."
            }
            BodyKind::Hypothesis => {
                "Conjecture at hypothesis altitude. It rises only when falsification \
                 work pushes it up."
            }
            BodyKind::Mechanism => {
                "An engineered component, hovering just above the hypothesis it \
                 implements."
            }
            BodyKind::Invariant => {
                "An invariant, stacked as a ring on the stem it bounds. A limit the \
                 mechanism can never rise past."
            }
            BodyKind::Experiment => {
                "An experiment — a falsification line dropped onto its hypothesis. \
                 The only thing that can change an altitude."
            }
            BodyKind::Source => {
                "External literature: light from outside the survey, cited but never \
                 surveyed."
            }
        }
    }

    /// An invariant is drawn as a ring stacked on its host stem, not as a body
    /// with a stem of its own.
    #[must_use]
    pub fn is_ring(self) -> bool {
        matches!(self, BodyKind::Invariant)
    }

    /// Design-token name for this body's colour. Never a hex literal: the value
    /// lives in `tokens.json`, and each name below is the token whose declared
    /// role already covers this body.
    #[must_use]
    pub fn color_token(self) -> &'static str {
        match self {
            // "…theory-level nodes"
            BodyKind::Theory => "accent-2",
            // "Claim nodes, motivates edges…"
            BodyKind::Claim => "claim",
            // "Hypothesis nodes - the load-bearing claims"
            BodyKind::Hypothesis => "accent",
            // "…mechanism nodes"
            BodyKind::Mechanism => "positive",
            // "Invariant nodes, constrains edges…"
            BodyKind::Invariant => "invariant",
            // "Experiment nodes, tests edges…"
            BodyKind::Experiment => "experiment",
            // Literature outside the survey reads in the secondary register.
            BodyKind::Source => "muted",
        }
    }
}

/// Design-token name for a relation's colour.
impl Relation {
    /// A relation is drawn in the colour of the thing it carries, so an edge
    /// and the body at its end never disagree.
    #[must_use]
    pub fn color_token(self) -> &'static str {
        match self {
            Relation::Motivates => "claim",
            Relation::Implements => "positive",
            Relation::Constrains => "invariant",
            Relation::Tests => "experiment",
            Relation::Cites => "muted",
        }
    }

    /// `tests` and `cites` are drawn dashed: they cross into or out of the survey.
    #[must_use]
    pub fn is_dashed(self) -> bool {
        matches!(self, Relation::Tests | Relation::Cites)
    }
}

// ---------------------------------------------------------------------------
// The one-way valve: confidence may only be built from status
// ---------------------------------------------------------------------------

/// Normalised confidence in `[0, 1]`.
///
/// This is the **only** input to altitude, and it can only be built from an
/// epistemic status or inherited from another `Confidence`. It carries no
/// position and exposes no way to obtain one, so a plotting routine that tried
/// to consult it would have nothing to consult. That is the design invariant
/// made structural rather than remembered:
///
/// > Structure sets position. Confidence sets altitude. The two never mix.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Confidence(f32);

impl Confidence {
    /// Below this, a body is in the fog: located and typed, but not made out.
    pub const FOG_CEILING: f32 = 0.25;

    #[must_use]
    pub fn of(status: EpistemicStatus) -> Self {
        Confidence(match status {
            EpistemicStatus::EvidenceSupported => 1.0,
            EpistemicStatus::Plausible => 0.66,
            EpistemicStatus::Hypothesis => 0.40,
            EpistemicStatus::Unresolved => 0.16,
        })
    }

    /// Literature cited but never surveyed. Fixed, modest, and outside the
    /// survey: far light neither rises with evidence nor sinks into the fog.
    pub const EXTERNAL: Confidence = Confidence(0.27);

    /// Material nothing vouches for: located and typed, but in the fog.
    pub const UNVOUCHED: Confidence = Confidence(0.12);

    /// A mechanism hovers just above the hypothesis that implements it.
    #[must_use]
    pub fn hovering_above(host: Confidence) -> Self {
        Confidence((host.0 + 0.02).min(1.0))
    }

    /// A survey marker is dropped onto what it tests, standing clear of it so
    /// the falsification line stays readable.
    #[must_use]
    pub fn dropped_onto(host: Confidence) -> Self {
        Confidence((host.0 + 0.17).min(1.0))
    }

    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }

    #[must_use]
    pub fn in_fog(self) -> bool {
        self.0 < Self::FOG_CEILING
    }
}

// ---------------------------------------------------------------------------
// Corpus
// ---------------------------------------------------------------------------

/// A single documented body.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// Compact id with the vocabulary prefix stripped, e.g. `H003`.
    pub id: String,
    /// The id exactly as written in the source document, e.g. `bs:H003`.
    pub uri: String,
    pub kind: BodyKind,
    pub label: String,
    /// Declared status. `None` means the body inherits its altitude.
    pub status: Option<EpistemicStatus>,
}

/// A typed, directed relation between two bodies, stored as resolved indices so
/// no walk can dangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub rel: Relation,
}

/// Which way a relation runs, as seen from the body being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Out,
    In,
}

/// One walkable step out of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub other: usize,
    pub rel: Relation,
    pub dir: Direction,
}

/// The loaded corpus. Bodies keep source order; edges keep source order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnowledgeCorpus {
    bodies: Vec<Body>,
    edges: Vec<Edge>,
    /// `adjacency[i]` is every link out of body `i`, both directions.
    adjacency: Vec<Vec<Link>>,
}

impl KnowledgeCorpus {
    #[must_use]
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    #[must_use]
    pub fn body(&self, index: usize) -> Option<&Body> {
        self.bodies.get(index)
    }

    #[must_use]
    pub fn links(&self, index: usize) -> &[Link] {
        self.adjacency.get(index).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        let want = strip_prefix(id);
        self.bodies.iter().position(|b| b.id == want)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// Bodies with no typed relation at all. Orphans load fine — they are real
    /// material in the fog — but the renderer and the reader both say so.
    #[must_use]
    pub fn orphans(&self) -> Vec<usize> {
        (0..self.bodies.len())
            .filter(|&i| self.links(i).is_empty())
            .collect()
    }

    /// How many bodies depend on body `i` — its structural load. Structure only:
    /// this never consults a status.
    #[must_use]
    pub fn structural_load(&self, index: usize) -> usize {
        self.links(index)
            .iter()
            .filter(|l| l.dir == Direction::Out)
            .count()
    }

    /// The host a ring or a survey marker is planted on: the body at the other
    /// end of its defining relation. Structure only.
    #[must_use]
    pub fn host_of(&self, index: usize) -> Option<usize> {
        let body = self.bodies.get(index)?;
        let want = match body.kind {
            BodyKind::Invariant => Relation::Constrains,
            BodyKind::Experiment => Relation::Tests,
            BodyKind::Mechanism => Relation::Implements,
            _ => return None,
        };
        self.links(index)
            .iter()
            .find(|l| l.rel == want && l.dir == Direction::In)
            .map(|l| l.other)
            .or_else(|| {
                self.links(index)
                    .iter()
                    .find(|l| l.rel == want && l.dir == Direction::Out)
                    .map(|l| l.other)
            })
    }

    /// Confidence for every body.
    ///
    /// A declared status decides its own body outright. A body without one
    /// takes its altitude from the body it is planted on, so the resolution
    /// runs to a fixpoint over the host chain (mechanism → hypothesis, ring →
    /// mechanism). The chain is short and the pass count is bounded by the
    /// corpus size, so a cycle terminates instead of hanging.
    ///
    /// This returns altitudes and nothing else. There is no position anywhere
    /// in its output for a plotting routine to reach for.
    #[must_use]
    pub fn confidences(&self) -> Vec<Confidence> {
        let n = self.bodies.len();
        let mut out: Vec<Confidence> = Vec::with_capacity(n);
        let mut settled: Vec<bool> = Vec::with_capacity(n);
        for body in &self.bodies {
            match (body.status, body.kind) {
                (Some(status), _) => {
                    out.push(Confidence::of(status));
                    settled.push(true);
                }
                (None, BodyKind::Source) => {
                    out.push(Confidence::EXTERNAL);
                    settled.push(true);
                }
                (None, _) => {
                    out.push(Confidence::UNVOUCHED);
                    settled.push(false);
                }
            }
        }
        for _ in 0..n {
            let mut changed = false;
            for i in 0..n {
                if settled[i] {
                    continue;
                }
                let Some(host) = self.host_of(i) else {
                    continue;
                };
                if !settled[host] {
                    continue;
                }
                out[i] = match self.bodies[i].kind {
                    BodyKind::Experiment => Confidence::dropped_onto(out[host]),
                    _ => Confidence::hovering_above(out[host]),
                };
                settled[i] = true;
                changed = true;
            }
            if !changed {
                break;
            }
        }
        out
    }

    /// Parse a JSON-LD document. Strict: see [`CorpusError`].
    pub fn from_jsonld(src: &str) -> Result<Self, CorpusError> {
        let doc = Json::parse(src)?;
        let graph = match doc.get("@graph") {
            Some(Json::Array(items)) => items.as_slice(),
            Some(_) => return Err(CorpusError::GraphNotAnArray),
            None => return Err(CorpusError::MissingGraph),
        };

        let mut bodies: Vec<Body> = Vec::with_capacity(graph.len());
        // Relations are collected as (source index, relation, raw target) and
        // resolved only after every body is known, so declaration order in the
        // document is not load-bearing.
        let mut raw_edges: Vec<(usize, Relation, String)> = Vec::new();

        for node in graph {
            let Json::Object(fields) = node else {
                return Err(CorpusError::NodeNotAnObject);
            };
            let uri = string_field(node, "id")
                .or_else(|| string_field(node, "@id"))
                .ok_or(CorpusError::MissingId)?
                .to_owned();
            let raw_kind = string_field(node, "type")
                .or_else(|| string_field(node, "@type"))
                .ok_or_else(|| CorpusError::MissingType { id: uri.clone() })?;
            let kind = BodyKind::parse(raw_kind).ok_or_else(|| CorpusError::UnknownKind {
                id: uri.clone(),
                kind: raw_kind.to_owned(),
            })?;
            let label = string_field(node, "label")
                .or_else(|| string_field(node, "rdfs:label"))
                .unwrap_or(&uri)
                .to_owned();
            let status =
                match node.get("status").or_else(|| node.get("epistemicStatus")) {
                    None => None,
                    Some(Json::Str(raw)) => Some(EpistemicStatus::parse(raw).ok_or_else(|| {
                        CorpusError::UnknownStatus {
                            id: uri.clone(),
                            status: raw.clone(),
                        }
                    })?),
                    Some(_) => {
                        return Err(CorpusError::UnknownStatus {
                            id: uri.clone(),
                            status: "<non-string>".to_owned(),
                        });
                    }
                };

            let index = bodies.len();
            for (key, value) in fields {
                if is_reserved(key) {
                    continue;
                }
                let Some(rel) = Relation::from_key(key) else {
                    return Err(CorpusError::UnknownRelation {
                        id: uri.clone(),
                        relation: key.clone(),
                    });
                };
                collect_targets(value, index, rel, &uri, &mut raw_edges)?;
            }

            bodies.push(Body {
                id: strip_prefix(&uri).to_owned(),
                uri,
                kind,
                label,
                status,
            });
        }

        // Duplicate ids would make `index_of` ambiguous and a walk non-deterministic.
        for i in 0..bodies.len() {
            if bodies[..i].iter().any(|b| b.id == bodies[i].id) {
                return Err(CorpusError::DuplicateId {
                    id: bodies[i].id.clone(),
                });
            }
        }

        let mut edges = Vec::with_capacity(raw_edges.len());
        let mut adjacency: Vec<Vec<Link>> = vec![Vec::new(); bodies.len()];
        for (from, rel, target) in raw_edges {
            let want = strip_prefix(&target);
            let to = bodies.iter().position(|b| b.id == want).ok_or_else(|| {
                CorpusError::DanglingTarget {
                    id: bodies[from].uri.clone(),
                    relation: rel.key(),
                    target: target.clone(),
                }
            })?;
            adjacency[from].push(Link {
                other: to,
                rel,
                dir: Direction::Out,
            });
            adjacency[to].push(Link {
                other: from,
                rel,
                dir: Direction::In,
            });
            edges.push(Edge { from, to, rel });
        }

        Ok(KnowledgeCorpus {
            bodies,
            edges,
            adjacency,
        })
    }
}

fn collect_targets(
    value: &Json,
    from: usize,
    rel: Relation,
    owner: &str,
    out: &mut Vec<(usize, Relation, String)>,
) -> Result<(), CorpusError> {
    match value {
        Json::Str(s) => {
            out.push((from, rel, s.clone()));
            Ok(())
        }
        Json::Array(items) => {
            for item in items {
                collect_targets(item, from, rel, owner, out)?;
            }
            Ok(())
        }
        // `{"@id": "bs:X"}` is the expanded JSON-LD spelling of a link.
        Json::Object(_) => match string_field(value, "@id").or_else(|| string_field(value, "id")) {
            Some(s) => {
                out.push((from, rel, s.to_owned()));
                Ok(())
            }
            None => Err(CorpusError::RelationTargetNotAnId {
                id: owner.to_owned(),
                relation: rel.key(),
            }),
        },
        _ => Err(CorpusError::RelationTargetNotAnId {
            id: owner.to_owned(),
            relation: rel.key(),
        }),
    }
}

/// Keys that describe a body rather than relate it. Everything else in a node
/// must be a known relation.
fn is_reserved(key: &str) -> bool {
    matches!(
        key,
        "id" | "@id"
            | "type"
            | "@type"
            | "label"
            | "rdfs:label"
            | "status"
            | "epistemicStatus"
            | "@context"
    )
}

/// `bs:H003` → `H003`; `https://x#H003` → `H003`; `H003` → `H003`.
fn strip_prefix(raw: &str) -> &str {
    if let Some(i) = raw.rfind(['#', '/']) {
        return &raw[i + 1..];
    }
    match raw.rfind(':') {
        Some(i) => &raw[i + 1..],
        None => raw,
    }
}

fn string_field<'a>(node: &'a Json, key: &str) -> Option<&'a str> {
    match node.get(key) {
        Some(Json::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Every way a corpus can fail to load. Each names the offending body, because
/// an error the author cannot locate is not much better than a silent drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CorpusError {
    Syntax {
        at: usize,
        what: &'static str,
    },
    MissingGraph,
    GraphNotAnArray,
    NodeNotAnObject,
    MissingId,
    MissingType {
        id: String,
    },
    UnknownKind {
        id: String,
        kind: String,
    },
    UnknownStatus {
        id: String,
        status: String,
    },
    UnknownRelation {
        id: String,
        relation: String,
    },
    RelationTargetNotAnId {
        id: String,
        relation: &'static str,
    },
    DanglingTarget {
        id: String,
        relation: &'static str,
        target: String,
    },
    DuplicateId {
        id: String,
    },
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CorpusError::Syntax { at, what } => {
                write!(f, "malformed JSON at byte {at}: {what}")
            }
            CorpusError::MissingGraph => f.write_str("document has no @graph"),
            CorpusError::GraphNotAnArray => f.write_str("@graph is not an array"),
            CorpusError::NodeNotAnObject => f.write_str("@graph holds a non-object"),
            CorpusError::MissingId => f.write_str("a body has no id"),
            CorpusError::MissingType { id } => write!(f, "body {id} has no type"),
            CorpusError::UnknownKind { id, kind } => {
                write!(f, "body {id} has unknown type {kind:?}")
            }
            CorpusError::UnknownStatus { id, status } => {
                write!(f, "body {id} has unknown epistemic status {status:?}")
            }
            CorpusError::UnknownRelation { id, relation } => {
                write!(f, "body {id} declares unknown relation {relation:?}")
            }
            CorpusError::RelationTargetNotAnId { id, relation } => {
                write!(f, "body {id} relation {relation} does not name a body")
            }
            CorpusError::DanglingTarget {
                id,
                relation,
                target,
            } => {
                write!(
                    f,
                    "body {id} {relation} {target:?}, which is not in the corpus"
                )
            }
            CorpusError::DuplicateId { id } => write!(f, "duplicate body id {id:?}"),
        }
    }
}

impl std::error::Error for CorpusError {}

// ---------------------------------------------------------------------------
// JSON
// ---------------------------------------------------------------------------

/// A syntax failure from the shared reader, in this loader's vocabulary.
///
/// The corpus used to carry its own copy of [`crate::json`] — the same parser,
/// the same `MAX_DEPTH`, the same error strings, differing only in the type it
/// returned. This conversion is all that copy was ever for.
impl From<json::Syntax> for CorpusError {
    fn from(e: json::Syntax) -> Self {
        CorpusError::Syntax {
            at: e.at,
            what: e.what,
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../examples/data/corpus.jsonld");

    /// Re-emit a loaded corpus as JSON-LD. Test-only: production never writes a
    /// corpus, so this stays out of the public surface, but it is what makes
    /// the round-trip claim checkable rather than asserted.
    fn emit(corpus: &KnowledgeCorpus) -> String {
        let mut out = String::from("{\"@graph\":[");
        for (i, body) in corpus.bodies().iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":\"");
            out.push_str(&body.uri);
            out.push_str("\",\"type\":\"bs:");
            out.push_str(match body.kind {
                BodyKind::Theory => "Theory",
                BodyKind::Claim => "Claim",
                BodyKind::Hypothesis => "Hypothesis",
                BodyKind::Mechanism => "Mechanism",
                BodyKind::Invariant => "Invariant",
                BodyKind::Experiment => "Experiment",
                BodyKind::Source => "Source",
            });
            out.push_str("\",\"label\":\"");
            for ch in body.label.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    _ => out.push(ch),
                }
            }
            out.push('"');
            if let Some(s) = body.status {
                out.push_str(",\"status\":\"");
                out.push_str(s.key());
                out.push('"');
            }
            for rel in Relation::ALL {
                let targets: Vec<&str> = corpus
                    .edges()
                    .iter()
                    .filter(|e| e.from == i && e.rel == rel)
                    .map(|e| corpus.bodies()[e.to].uri.as_str())
                    .collect();
                if targets.is_empty() {
                    continue;
                }
                out.push_str(",\"");
                out.push_str(rel.key());
                out.push_str("\":[");
                for (j, t) in targets.iter().enumerate() {
                    if j > 0 {
                        out.push(',');
                    }
                    out.push('"');
                    out.push_str(t);
                    out.push('"');
                }
                out.push(']');
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    #[test]
    fn fixture_loads_with_every_body_and_relation() {
        let c = KnowledgeCorpus::from_jsonld(FIXTURE).expect("fixture must load");
        assert_eq!(c.bodies().len(), 33, "bodies");
        assert_eq!(c.edges().len(), 31, "typed relations");
        let fep = c.index_of("bs:FEP").expect("FEP present");
        assert_eq!(c.bodies()[fep].kind, BodyKind::Theory);
        assert_eq!(
            c.bodies()[fep].status,
            Some(EpistemicStatus::EvidenceSupported)
        );
        // `bs:HumanAmplification` declares an array of two `motivates` targets.
        let ha = c.index_of("HumanAmplification").unwrap();
        let motivated = c
            .links(ha)
            .iter()
            .filter(|l| l.rel == Relation::Motivates && l.dir == Direction::Out)
            .count();
        assert_eq!(motivated, 2);
    }

    #[test]
    fn round_trip_is_stable() {
        let once = KnowledgeCorpus::from_jsonld(FIXTURE).expect("first load");
        let text = emit(&once);
        let twice = KnowledgeCorpus::from_jsonld(&text).expect("reload of emitted document");
        assert_eq!(once.bodies(), twice.bodies(), "bodies survive a round trip");
        assert_eq!(once.edges().len(), twice.edges().len(), "edge count");
        for i in 0..once.bodies().len() {
            let mut a: Vec<_> = once.links(i).to_vec();
            let mut b: Vec<_> = twice.links(i).to_vec();
            a.sort_by_key(|l| (l.other, l.rel, l.dir == Direction::In));
            b.sort_by_key(|l| (l.other, l.rel, l.dir == Direction::In));
            assert_eq!(a, b, "adjacency of {}", once.bodies()[i].id);
        }
        // And a third pass is byte-identical to the second: the emitter is a fixpoint.
        assert_eq!(text, emit(&twice));
    }

    #[test]
    fn unknown_relation_is_a_load_error() {
        let src = r#"{"@graph":[
            {"id":"bs:A","type":"bs:Claim","label":"A","status":"plausible","refutes":"bs:B"},
            {"id":"bs:B","type":"bs:Claim","label":"B","status":"plausible"}
        ]}"#;
        match KnowledgeCorpus::from_jsonld(src) {
            Err(CorpusError::UnknownRelation { id, relation }) => {
                assert_eq!(id, "bs:A");
                assert_eq!(relation, "refutes");
            }
            other => panic!("expected UnknownRelation, got {other:?}"),
        }
    }

    #[test]
    fn unknown_status_is_a_load_error() {
        let src = r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","label":"A","status":"vibes"}]}"#;
        match KnowledgeCorpus::from_jsonld(src) {
            Err(CorpusError::UnknownStatus { id, status }) => {
                assert_eq!(id, "bs:A");
                assert_eq!(status, "vibes");
            }
            other => panic!("expected UnknownStatus, got {other:?}"),
        }
    }

    #[test]
    fn unknown_kind_and_dangling_target_are_load_errors() {
        let bad_kind = r#"{"@graph":[{"id":"bs:A","type":"bs:Rumour","label":"A"}]}"#;
        assert!(matches!(
            KnowledgeCorpus::from_jsonld(bad_kind),
            Err(CorpusError::UnknownKind { .. })
        ));
        let dangling =
            r#"{"@graph":[{"id":"bs:A","type":"bs:Claim","label":"A","motivates":"bs:Ghost"}]}"#;
        match KnowledgeCorpus::from_jsonld(dangling) {
            Err(CorpusError::DanglingTarget { target, .. }) => assert_eq!(target, "bs:Ghost"),
            other => panic!("expected DanglingTarget, got {other:?}"),
        }
    }

    #[test]
    fn empty_corpus_loads_and_is_empty() {
        let c =
            KnowledgeCorpus::from_jsonld(r#"{"@context":{},"@graph":[]}"#).expect("empty loads");
        assert!(c.is_empty());
        assert_eq!(c.bodies().len(), 0);
        assert_eq!(c.edges().len(), 0);
        assert_eq!(c.orphans().len(), 0);
        assert_eq!(c.confidences().len(), 0);
        assert!(c.links(0).is_empty(), "out-of-range index yields no links");
        assert!(c.body(0).is_none());
        assert!(c.index_of("bs:anything").is_none());
        // A document with no @graph at all is an error, not an empty corpus.
        assert_eq!(
            KnowledgeCorpus::from_jsonld("{}"),
            Err(CorpusError::MissingGraph)
        );
    }

    #[test]
    fn orphan_node_loads_and_is_reported() {
        let src = r#"{"@graph":[
            {"id":"bs:A","type":"bs:Hypothesis","label":"A","status":"hypothesis","implements":"bs:M"},
            {"id":"bs:M","type":"bs:Mechanism","label":"M"},
            {"id":"bs:Lonely","type":"bs:Mechanism","label":"Unbound material"}
        ]}"#;
        let c = KnowledgeCorpus::from_jsonld(src).expect("orphans are legal");
        let lonely = c.index_of("Lonely").unwrap();
        assert_eq!(c.orphans(), vec![lonely], "exactly one orphan");
        assert!(c.links(lonely).is_empty());
        assert_eq!(c.structural_load(lonely), 0);
        assert!(c.host_of(lonely).is_none());
        // An orphan mechanism inherits nothing, so it sits in the fog.
        let conf = c.confidences();
        assert!(conf[lonely].in_fog(), "unbound material stays in the fog");
        // The bound mechanism inherits from the hypothesis that implements it.
        let m = c.index_of("M").unwrap();
        assert!(!conf[m].in_fog());
        assert!(conf[m].get() > Confidence::of(EpistemicStatus::Hypothesis).get());
    }

    #[test]
    fn fixture_fog_is_exactly_the_undocumented_material() {
        let c = KnowledgeCorpus::from_jsonld(FIXTURE).unwrap();
        let conf = c.confidences();
        let mut fogged: Vec<&str> = (0..c.bodies().len())
            .filter(|&i| conf[i].in_fog() && !c.bodies()[i].kind.is_ring())
            .map(|i| c.bodies()[i].id.as_str())
            .collect();
        fogged.sort_unstable();
        assert_eq!(
            fogged,
            vec![
                "CGAModule",
                "EntropyMetricLayer",
                "H005",
                "LanguageCodec",
                "VerifierBoundary",
                "WorldModel",
            ]
        );
    }

    #[test]
    fn structural_load_never_consults_a_status() {
        // Two corpora identical in structure, differing only in status. Load is
        // the same for both; confidence is not. This is the design invariant
        // stated as a test.
        let shape = |status: &str| {
            format!(
                r#"{{"@graph":[
                    {{"id":"bs:H","type":"bs:Hypothesis","label":"H","status":"{status}",
                      "implements":["bs:M1","bs:M2"]}},
                    {{"id":"bs:M1","type":"bs:Mechanism","label":"M1"}},
                    {{"id":"bs:M2","type":"bs:Mechanism","label":"M2"}}
                ]}}"#
            )
        };
        let a = KnowledgeCorpus::from_jsonld(&shape("hypothesis")).unwrap();
        let b = KnowledgeCorpus::from_jsonld(&shape("evidence_supported")).unwrap();
        let ha = a.index_of("H").unwrap();
        let hb = b.index_of("H").unwrap();
        assert_eq!(
            a.structural_load(ha),
            b.structural_load(hb),
            "load is structural"
        );
        assert_eq!(a.structural_load(ha), 2);
        assert_ne!(
            a.confidences()[ha].get(),
            b.confidences()[hb].get(),
            "altitude is not"
        );
        assert_eq!(a.host_of(a.index_of("M1").unwrap()), Some(ha));
    }

    #[test]
    fn vocabulary_keys_round_trip() {
        for r in Relation::ALL {
            assert_eq!(Relation::from_key(r.key()), Some(r));
        }
        for s in EpistemicStatus::ALL {
            assert_eq!(EpistemicStatus::parse(s.key()), Some(s));
        }
        assert_eq!(Relation::from_key("supports"), None);
        assert_eq!(EpistemicStatus::parse("EVIDENCE_SUPPORTED"), None);
    }

    /// A recursive reader with no ceiling does not return an error on a deeply
    /// nested document — it exhausts the stack and aborts. This proves the
    /// reader is total, which is a stronger claim than panic-free.
    #[test]
    fn deep_nesting_is_refused_rather_than_overflowing_the_stack() {
        for depth in [json::MAX_DEPTH + 1, 1_000, 100_000] {
            let mut src = String::with_capacity(depth * 2 + 16);
            src.push_str("{\"@graph\":");
            for _ in 0..depth {
                src.push('[');
            }
            for _ in 0..depth {
                src.push(']');
            }
            src.push('}');
            assert_eq!(
                KnowledgeCorpus::from_jsonld(&src),
                Err(CorpusError::Syntax {
                    at: 9 + json::MAX_DEPTH,
                    what: "nesting is too deep"
                }),
                "depth {depth} was not refused"
            );
        }
        // A corpus nests four levels; the cap must not refuse a real document.
        assert!(KnowledgeCorpus::from_jsonld(FIXTURE).is_ok());
    }

    /// The corpus gained this the day the two JSON readers became one.
    ///
    /// The private copy this loader used to carry accepted a repeated key and
    /// kept both, so `Json::get` returned the *first* and the second was
    /// silently ignored — a corpus that says `"@id"` twice would have loaded
    /// under one of its two ids with no complaint. The reader in
    /// [`crate::json`] refuses it. That is the one behavioural difference
    /// between the two copies, and this test is the record of which way it
    /// was settled: strictly, in the direction the loader's own doc comment
    /// already claimed ("nothing is ever silently dropped").
    #[test]
    fn a_repeated_key_is_refused_rather_than_silently_halved() {
        let src = r#"{"@graph":[{"@id":"A","@id":"B","@type":"Hypothesis"}]}"#;
        assert!(
            matches!(
                KnowledgeCorpus::from_jsonld(src),
                Err(CorpusError::Syntax {
                    what: "duplicate key",
                    ..
                })
            ),
            "a repeated key must be refused, not resolved to the first value"
        );
        // The shipped corpus has no repeated key, so the stricter reader
        // does not cost it anything.
        assert!(KnowledgeCorpus::from_jsonld(FIXTURE).is_ok());
    }

    #[test]
    fn json_reader_rejects_malformed_input_without_panicking() {
        for bad in [
            "",
            "{",
            "[}",
            "{\"a\"}",
            "{\"a\":}",
            "{\"a\":1,}",
            "nul",
            "\"unterminated",
            "{\"a\":\"\\q\"}",
            "{\"a\":\"\\u00\"}",
            "{\"a\":\"\\ud800\"}",
            "{} {}",
        ] {
            assert!(
                matches!(
                    KnowledgeCorpus::from_jsonld(bad),
                    Err(CorpusError::Syntax { .. }) | Err(CorpusError::MissingGraph)
                ),
                "expected a clean error for {bad:?}"
            );
        }
        // Well-formed escapes do survive: the fixture's em dash arrives as one char.
        let c = KnowledgeCorpus::from_jsonld(FIXTURE).unwrap();
        let friston = c.index_of("Friston2010").unwrap();
        assert!(c.bodies()[friston].label.contains('\u{2014}'));
    }

    #[test]
    fn prefixes_are_stripped_consistently() {
        assert_eq!(strip_prefix("bs:H001"), "H001");
        assert_eq!(strip_prefix("https://mosoti.dev/bluesphere#H001"), "H001");
        assert_eq!(strip_prefix("H001"), "H001");
        // A corpus written with full IRIs loads identically to the prefixed one.
        let iri = r#"{"@graph":[
            {"@id":"https://mosoti.dev/bluesphere#A","@type":"https://mosoti.dev/bluesphere#Claim",
             "label":"A","status":"plausible","motivates":{"@id":"https://mosoti.dev/bluesphere#B"}},
            {"@id":"https://mosoti.dev/bluesphere#B","@type":"bs:Hypothesis","label":"B","status":"hypothesis"}
        ]}"#;
        let c = KnowledgeCorpus::from_jsonld(iri).expect("full-IRI corpus loads");
        assert_eq!(c.edges().len(), 1);
        assert_eq!(c.bodies()[c.edges()[0].to].id, "B");
    }
}
