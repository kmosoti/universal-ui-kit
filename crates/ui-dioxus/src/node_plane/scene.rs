//! The orchestration scene: decks, nodes, threads, and the buckets the
//! renderer needs.
//!
//! Everything expensive happens once, here, at load: ids become indices,
//! colour tokens become resolved colours, deck membership becomes a bucket,
//! and every agent trajectory is validated against the protocol state machine.
//! The frame loop then walks flat slices and allocates nothing.
//!
//! A fixture that does not validate is a load **error**. The plane never draws
//! a walk the machine forbids.

use ui_protocol::json::{self, Json};
use ui_protocol::trajectory::{AgentState, AgentTrajectory, TrajectoryError, TrajectoryStep};

use super::palette::{Rgb, TokenError, Tokens};

/// Display status of a node on the plane. Distinct from [`AgentState`]: the
/// state machine says where an agent is, this says how it reads at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Running,
    Done,
    Queued,
    Blocked,
}

impl RunStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            RunStatus::Running => "running",
            RunStatus::Done => "done",
            RunStatus::Queued => "queued",
            RunStatus::Blocked => "blocked",
        }
    }

    /// Every filter chip, in HUD order.
    pub const ALL: [RunStatus; 4] = [
        RunStatus::Running,
        RunStatus::Done,
        RunStatus::Queued,
        RunStatus::Blocked,
    ];

    /// The status a walk implies. The fixture states it too, and the loader
    /// rejects a fixture where the two disagree.
    #[must_use]
    pub fn of(walk: &AgentTrajectory) -> Option<Self> {
        match walk.last_state()? {
            AgentState::Blocked => Some(RunStatus::Blocked),
            AgentState::Returned => Some(RunStatus::Done),
            AgentState::Queued => Some(RunStatus::Queued),
            _ => Some(RunStatus::Running),
        }
    }
}

/// What a node is. Only [`NodeKind::Agent`] appears in the fleet roster and
/// carries a trajectory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Session,
    Orchestrator,
    Agent,
    Integration,
}

impl NodeKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            NodeKind::Session => "session",
            NodeKind::Orchestrator => "orchestrator",
            NodeKind::Agent => "agent",
            NodeKind::Integration => "integration",
        }
    }
}

/// Which way a link runs relative to the node being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkDir {
    /// Down a deck: this node dispatches to the other.
    Dispatches,
    /// Up a deck: this node reports to the other.
    Reports,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub node: usize,
    pub dir: LinkDir,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    pub id: String,
    pub z: f32,
    pub color: Rgb,
    pub name: String,
    pub sub: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub kind: NodeKind,
    pub deck: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
    pub status: RunStatus,
    pub defn: String,
    pub task: Option<String>,
    pub elapsed: String,
    pub tokens: String,
    /// Draw as the bright pole of the scene.
    pub pole: bool,
    /// Draw the permission-boundary ring.
    pub ring: bool,
    pub ring_blocked: bool,
    /// Present for agents; `None` for infrastructure nodes.
    pub walk: Option<AgentTrajectory>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thread {
    pub from: usize,
    pub to: usize,
    pub color: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamTone {
    Neutral,
    Ok,
    Warn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamRow {
    pub t: String,
    pub tone: StreamTone,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunMeta {
    pub title: String,
    pub eyebrow: String,
    pub summary: String,
    pub elapsed_seconds: f32,
    pub boundary_note: String,
}

/// Why a fixture is not a scene.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneError {
    Parse(String),
    /// The document is JSON, but not the shape the plane reads: a field is
    /// missing, has the wrong type, or is not one this loader knows.
    Field(String),
    UnknownDeck {
        node: String,
        deck: String,
    },
    UnknownNode {
        thread: String,
        node: String,
    },
    DuplicateNode {
        id: String,
    },
    UnknownColorToken {
        owner: String,
        token: String,
    },
    Token(TokenError),
    /// The walk is not a legal walk of the agent state machine.
    Trajectory {
        agent: String,
        source: TrajectoryError,
    },
    /// The fixture's stated status contradicts the walk it recorded.
    StatusDisagrees {
        agent: String,
        stated: RunStatus,
        walked: RunStatus,
    },
    /// A non-agent node carries a trajectory, or an agent carries none.
    TrajectoryMisplaced {
        node: String,
        kind: NodeKind,
    },
    /// A coordinate, radius or deck height the plane cannot draw.
    Geometry {
        owner: String,
        field: &'static str,
        found: f32,
    },
}

impl core::fmt::Display for SceneError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SceneError::Parse(m) => write!(f, "orchestration fixture is not valid JSON: {m}"),
            SceneError::Field(m) => {
                write!(f, "orchestration fixture is not shaped like a run: {m}")
            }
            SceneError::UnknownDeck { node, deck } => {
                write!(f, "node `{node}` sits on unknown deck `{deck}`")
            }
            SceneError::UnknownNode { thread, node } => {
                write!(f, "thread `{thread}` names unknown node `{node}`")
            }
            SceneError::DuplicateNode { id } => write!(f, "node id `{id}` appears twice"),
            SceneError::UnknownColorToken { owner, token } => {
                write!(f, "`{owner}` asks for undefined colour token `{token}`")
            }
            SceneError::Token(e) => write!(f, "{e}"),
            SceneError::Trajectory { agent, source } => {
                write!(f, "agent `{agent}`: {source}")
            }
            SceneError::StatusDisagrees {
                agent,
                stated,
                walked,
            } => write!(
                f,
                "agent `{agent}` is stated `{}` but its walk ends `{}`",
                stated.as_str(),
                walked.as_str()
            ),
            SceneError::TrajectoryMisplaced { node, kind } => write!(
                f,
                "node `{node}` is a {}, and trajectories belong to agents; every agent needs one",
                kind.as_str()
            ),
            SceneError::Geometry {
                owner,
                field,
                found,
            } => write!(
                f,
                "`{owner}` has {field} = {found}, outside the drawable range \
                 (|x|, |y|, |z| <= {WORLD_LIMIT}, 0 < radius <= {RADIUS_LIMIT})"
            ),
        }
    }
}

impl std::error::Error for SceneError {}

/// Largest world coordinate the plane will draw, in the same units as
/// `render::geom::DECK_EXTENT` (300.0 — a deck plate is 600 across). This is a
/// geometry bound, not a design token.
///
/// It exists because the renderer steps dashed threads by hand: `stroke_dashed`
/// walks `while at < len { at += DASH_ON + DASH_OFF }` over the *projected*
/// segment. A fixture with `x = 1e30` projects to a segment ~6.2e29 px long and
/// that loop runs ~8.8e28 times — the tab is gone. Unbounded input must not
/// reach an unbounded loop, so it is refused here, at load, by name.
/// 10_000 is ~33x a deck plate's half-width, so it constrains nothing anyone
/// would plot, and it caps the dash loop at roughly 2_000 steps per thread even
/// at full zoom.
const WORLD_LIMIT: f32 = 10_000.0;
/// Largest node radius, same units — the shipped fixture uses 3.4 to 6.0. A
/// radius must also be strictly positive: `arc()` throws on a negative radius
/// and the pick target would invert.
const RADIUS_LIMIT: f32 = 1_000.0;

/// Reject a coordinate that is not finite or is outside the drawable range.
fn bounded(owner: &str, field: &'static str, found: f32, limit: f32) -> Result<f32, SceneError> {
    if found.is_finite() && found.abs() <= limit {
        return Ok(found);
    }
    Err(SceneError::Geometry {
        owner: owner.to_owned(),
        field,
        found,
    })
}

impl From<TokenError> for SceneError {
    fn from(e: TokenError) -> Self {
        SceneError::Token(e)
    }
}

/// A loaded, validated orchestration scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub sample: bool,
    pub sample_label: String,
    pub note: String,
    pub run: RunMeta,
    pub decks: Vec<Deck>,
    pub nodes: Vec<Node>,
    pub threads: Vec<Thread>,
    pub stream: Vec<StreamRow>,
    /// Node indices per deck, deck-index aligned. Precomputed once; the frame
    /// loop sorts these in place and never rebuilds them.
    pub deck_nodes: Vec<Vec<usize>>,
    /// Thread indices bucketed by the deck their *destination* sits on, so a
    /// thread is drawn with the deck it lands on.
    pub deck_threads: Vec<Vec<usize>>,
    /// Neighbours per node, both directions.
    pub links: Vec<Vec<Link>>,
    /// Node indices of the agents, in fixture order — the fleet roster.
    pub agents: Vec<usize>,
}

impl Scene {
    /// Parse and validate an orchestration fixture.
    ///
    /// # Errors
    /// The first structural, token, or trajectory violation found.
    pub fn load(json: &str, tokens: &Tokens<'_>) -> Result<Self, SceneError> {
        Self::from_wire(read_scene(json)?, tokens)
    }

    fn from_wire(wire: WireScene, tokens: &Tokens<'_>) -> Result<Self, SceneError> {
        let mut decks = Vec::with_capacity(wire.decks.len());
        for d in &wire.decks {
            let color =
                tokens
                    .try_color(&d.color_token)
                    .ok_or_else(|| SceneError::UnknownColorToken {
                        owner: d.id.clone(),
                        token: d.color_token.clone(),
                    })?;
            decks.push(Deck {
                id: d.id.clone(),
                z: bounded(&d.id, "z", d.z, WORLD_LIMIT)?,
                color,
                name: d.name.clone(),
                sub: d.sub.clone(),
            });
        }

        let mut nodes = Vec::with_capacity(wire.nodes.len());
        for n in &wire.nodes {
            if wire.nodes.iter().filter(|o| o.id == n.id).count() > 1 {
                return Err(SceneError::DuplicateNode { id: n.id.clone() });
            }
            let deck = decks.iter().position(|d| d.id == n.deck).ok_or_else(|| {
                SceneError::UnknownDeck {
                    node: n.id.clone(),
                    deck: n.deck.clone(),
                }
            })?;

            let is_agent = n.kind == NodeKind::Agent;
            if is_agent != n.trajectory.is_some() {
                return Err(SceneError::TrajectoryMisplaced {
                    node: n.id.clone(),
                    kind: n.kind,
                });
            }

            let walk = match &n.trajectory {
                None => None,
                Some(steps) => {
                    let walk = AgentTrajectory::new(n.id.clone(), steps.clone());
                    walk.validate().map_err(|source| SceneError::Trajectory {
                        agent: n.id.clone(),
                        source,
                    })?;
                    let walked = RunStatus::of(&walk).ok_or_else(|| SceneError::Trajectory {
                        agent: n.id.clone(),
                        source: TrajectoryError::Empty,
                    })?;
                    if walked != n.status {
                        return Err(SceneError::StatusDisagrees {
                            agent: n.id.clone(),
                            stated: n.status,
                            walked,
                        });
                    }
                    Some(walk)
                }
            };

            nodes.push(Node {
                id: n.id.clone(),
                label: n.label.clone(),
                kind: n.kind,
                deck,
                x: bounded(&n.id, "x", n.x, WORLD_LIMIT)?,
                y: bounded(&n.id, "y", n.y, WORLD_LIMIT)?,
                z: decks[deck].z,
                radius: match bounded(&n.id, "radius", n.radius, RADIUS_LIMIT)? {
                    r if r > 0.0 => r,
                    found => {
                        return Err(SceneError::Geometry {
                            owner: n.id.clone(),
                            field: "radius",
                            found,
                        });
                    }
                },
                status: n.status,
                defn: n.defn.clone(),
                task: n.task.clone(),
                elapsed: n.elapsed.clone(),
                tokens: n.tokens.clone(),
                pole: n.pole,
                ring: n.ring,
                ring_blocked: n.ring_blocked,
                walk,
            });
        }

        let index_of = |id: &str, thread: &str| -> Result<usize, SceneError> {
            nodes
                .iter()
                .position(|n| n.id == id)
                .ok_or_else(|| SceneError::UnknownNode {
                    thread: thread.to_owned(),
                    node: id.to_owned(),
                })
        };

        let mut threads = Vec::with_capacity(wire.threads.len());
        let mut links: Vec<Vec<Link>> = vec![Vec::new(); nodes.len()];
        for t in &wire.threads {
            let name = format!("{} -> {}", t.from, t.to);
            let from = index_of(&t.from, &name)?;
            let to = index_of(&t.to, &name)?;
            let color =
                tokens
                    .try_color(&t.color_token)
                    .ok_or_else(|| SceneError::UnknownColorToken {
                        owner: name.clone(),
                        token: t.color_token.clone(),
                    })?;
            links[from].push(Link {
                node: to,
                dir: LinkDir::Dispatches,
            });
            links[to].push(Link {
                node: from,
                dir: LinkDir::Reports,
            });
            threads.push(Thread { from, to, color });
        }

        let mut deck_nodes = vec![Vec::new(); decks.len()];
        for (i, n) in nodes.iter().enumerate() {
            deck_nodes[n.deck].push(i);
        }
        let mut deck_threads = vec![Vec::new(); decks.len()];
        for (i, t) in threads.iter().enumerate() {
            deck_threads[nodes[t.to].deck].push(i);
        }
        let agents = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == NodeKind::Agent)
            .map(|(i, _)| i)
            .collect();

        let sample_label = if wire.sample && wire.sample_label.trim().is_empty() {
            UNNAMED_SAMPLE.to_owned()
        } else {
            wire.sample_label
        };

        Ok(Scene {
            sample: wire.sample,
            sample_label,
            note: wire.note,
            run: wire.run,
            decks,
            nodes,
            threads,
            stream: wire.stream,
            deck_nodes,
            deck_threads,
            links,
            agents,
        })
    }

    /// Index of a node by id.
    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    /// How many agents carry each status.
    #[must_use]
    pub fn count(&self, status: RunStatus) -> usize {
        self.agents
            .iter()
            .filter(|&&i| self.nodes[i].status == status)
            .count()
    }
}

// ---- wire format -------------------------------------------------------
// Mirrors examples/data/orchestration.json exactly. Kept private so the
// renderer only ever sees the validated `Scene`.

/// KISS invariant 6: *sample data stays labelled until a real feed replaces
/// it.* A fixture with no `sample` key has unstated provenance, and defaulting
/// that to `false` drops the badge — the invariant failing open, silently. A
/// real feed says `"sample": false` and means it.
const fn assume_sample() -> bool {
    true
}

/// Badge text for a fixture that admits it is sample data but names no label.
const UNNAMED_SAMPLE: &str = "SAMPLE";

struct WireScene {
    sample: bool,
    sample_label: String,
    note: String,
    run: RunMeta,
    decks: Vec<WireDeck>,
    nodes: Vec<WireNode>,
    threads: Vec<WireThread>,
    stream: Vec<StreamRow>,
}

struct WireDeck {
    id: String,
    z: f32,
    color_token: String,
    name: String,
    sub: String,
}

struct WireNode {
    id: String,
    label: String,
    kind: NodeKind,
    deck: String,
    x: f32,
    y: f32,
    radius: f32,
    status: RunStatus,
    defn: String,
    task: Option<String>,
    elapsed: String,
    tokens: String,
    pole: bool,
    ring: bool,
    ring_blocked: bool,
    trajectory: Option<Vec<TrajectoryStep>>,
}

struct WireThread {
    from: String,
    to: String,
    color_token: String,
}

// ---------------------------------------------------------------------------
// Reading the fixture
//
// The wire structs above are filled by hand from `ui_protocol::json`, the
// workspace's one JSON reader. They carried `#[derive(Deserialize)]` until run
// refine-v040, which measured what the second parser cost: `serde_json` was in
// the gallery's wasm for this loader and `ui_theme::tokens` alone, at 57.4 KiB
// brotli. Reading by hand also puts this loader under the same rule as the
// four in `ui_protocol`: a key the loader does not know stops the load. Under
// serde's defaults it did not, and the fixture's own `"schema"` field went
// through unread for two runs, along with anything mistyped beside it.
// ---------------------------------------------------------------------------

impl From<json::Syntax> for SceneError {
    fn from(why: json::Syntax) -> Self {
        SceneError::Parse(format!("{} at byte {}", why.what, why.at))
    }
}

impl From<json::Shape> for SceneError {
    fn from(why: json::Shape) -> Self {
        SceneError::Field(match why {
            json::Shape::NotAnObject { object } => format!("`{object}` is not an object"),
            json::Shape::Missing { object, field } => format!("`{object}` has no `{field}`"),
            json::Shape::WrongType {
                object,
                field,
                want,
            } => format!("`{object}`.`{field}` is not {want}"),
            json::Shape::Unknown { object, field } => {
                format!("`{object}` has no field called `{field}`")
            }
        })
    }
}

/// A string field that may be absent. Absent reads as empty, which is what
/// `#[serde(default)]` did for `sample_label`, `note`, `elapsed` and `tokens`.
fn text_or_empty(
    node: &Json,
    object: &'static str,
    name: &'static str,
) -> Result<String, SceneError> {
    match node.get(name) {
        None => Ok(String::new()),
        Some(_) => Ok(json::text(node, object, name)?),
    }
}

/// A boolean field that may be absent, with the default the fixture assumes.
fn flag_or(
    node: &Json,
    object: &'static str,
    name: &'static str,
    default: bool,
) -> Result<bool, SceneError> {
    match node.get(name) {
        None => Ok(default),
        Some(_) => Ok(json::flag(node, object, name)?),
    }
}

/// A world coordinate: read as a number, then bounded by the caller.
fn number(node: &Json, object: &'static str, name: &'static str) -> Result<f32, SceneError> {
    #[allow(clippy::cast_possible_truncation)]
    Ok(json::num(node, object, name)? as f32)
}

/// One of a closed set of names. The `as_str` of each variant is the wire
/// spelling, so the enum and the fixture cannot drift apart.
fn named<T: Copy>(
    node: &Json,
    object: &'static str,
    name: &'static str,
    all: &[T],
    spelling: fn(T) -> &'static str,
) -> Result<T, SceneError> {
    let found = json::text(node, object, name)?;
    all.iter()
        .copied()
        .find(|v| spelling(*v) == found)
        .ok_or_else(|| {
            SceneError::Field(format!(
                "`{object}`.`{name}` is not a {object} {name}: `{found}`"
            ))
        })
}

const STREAM_TONES: [StreamTone; 3] = [StreamTone::Neutral, StreamTone::Ok, StreamTone::Warn];
const NODE_KINDS: [NodeKind; 4] = [
    NodeKind::Session,
    NodeKind::Orchestrator,
    NodeKind::Agent,
    NodeKind::Integration,
];

impl StreamTone {
    const fn as_str(self) -> &'static str {
        match self {
            StreamTone::Neutral => "neutral",
            StreamTone::Ok => "ok",
            StreamTone::Warn => "warn",
        }
    }
}

fn read_run(node: &Json) -> Result<RunMeta, SceneError> {
    json::only(
        node,
        "run",
        &[
            "title",
            "eyebrow",
            "summary",
            "elapsed_seconds",
            "boundary_note",
        ],
    )?;
    Ok(RunMeta {
        title: json::text(node, "run", "title")?,
        eyebrow: json::text(node, "run", "eyebrow")?,
        summary: json::text(node, "run", "summary")?,
        elapsed_seconds: number(node, "run", "elapsed_seconds")?,
        boundary_note: json::text(node, "run", "boundary_note")?,
    })
}

fn read_deck(node: &Json) -> Result<WireDeck, SceneError> {
    json::only(node, "deck", &["id", "z", "color_token", "name", "sub"])?;
    Ok(WireDeck {
        id: json::text(node, "deck", "id")?,
        z: number(node, "deck", "z")?,
        color_token: json::text(node, "deck", "color_token")?,
        name: json::text(node, "deck", "name")?,
        sub: json::text(node, "deck", "sub")?,
    })
}

fn read_step(node: &Json) -> Result<TrajectoryStep, SceneError> {
    json::only(node, "trajectory step", &["state", "t_seconds"])?;
    Ok(TrajectoryStep::new(
        named(
            node,
            "trajectory step",
            "state",
            &AgentState::ALL,
            AgentState::as_str,
        )?,
        number(node, "trajectory step", "t_seconds")?,
    ))
}

fn read_node(node: &Json) -> Result<WireNode, SceneError> {
    json::only(
        node,
        "node",
        &[
            "id",
            "label",
            "kind",
            "deck",
            "x",
            "y",
            "radius",
            "status",
            "defn",
            "task",
            "elapsed",
            "tokens",
            "pole",
            "ring",
            "ring_blocked",
            "trajectory",
        ],
    )?;
    let trajectory = match node.get("trajectory") {
        None | Some(Json::Null) => None,
        Some(_) => {
            let mut steps = Vec::new();
            for step in json::array(node, "node", "trajectory")? {
                steps.push(read_step(step)?);
            }
            Some(steps)
        }
    };
    Ok(WireNode {
        id: json::text(node, "node", "id")?,
        label: json::text(node, "node", "label")?,
        kind: named(node, "node", "kind", &NODE_KINDS, NodeKind::as_str)?,
        deck: json::text(node, "node", "deck")?,
        x: number(node, "node", "x")?,
        y: number(node, "node", "y")?,
        radius: number(node, "node", "radius")?,
        status: named(node, "node", "status", &RunStatus::ALL, RunStatus::as_str)?,
        defn: json::text(node, "node", "defn")?,
        task: json::maybe_text(node, "node", "task").ok().flatten(),
        elapsed: text_or_empty(node, "node", "elapsed")?,
        tokens: text_or_empty(node, "node", "tokens")?,
        pole: flag_or(node, "node", "pole", false)?,
        ring: flag_or(node, "node", "ring", false)?,
        ring_blocked: flag_or(node, "node", "ring_blocked", false)?,
        trajectory,
    })
}

fn read_thread(node: &Json) -> Result<WireThread, SceneError> {
    json::only(node, "thread", &["from", "to", "color_token"])?;
    Ok(WireThread {
        from: json::text(node, "thread", "from")?,
        to: json::text(node, "thread", "to")?,
        color_token: json::text(node, "thread", "color_token")?,
    })
}

fn read_row(node: &Json) -> Result<StreamRow, SceneError> {
    json::only(node, "stream row", &["t", "tone", "text"])?;
    Ok(StreamRow {
        t: json::text(node, "stream row", "t")?,
        tone: named(
            node,
            "stream row",
            "tone",
            &STREAM_TONES,
            StreamTone::as_str,
        )?,
        text: json::text(node, "stream row", "text")?,
    })
}

fn read_scene(src: &str) -> Result<WireScene, SceneError> {
    let doc = Json::parse(src)?;
    json::only(
        &doc,
        "orchestration fixture",
        &[
            "sample",
            "sample_label",
            "note",
            "schema",
            "run",
            "decks",
            "nodes",
            "threads",
            "stream",
        ],
    )?;
    let mut decks = Vec::new();
    for deck in json::array(&doc, "orchestration fixture", "decks")? {
        decks.push(read_deck(deck)?);
    }
    let mut nodes = Vec::new();
    for node in json::array(&doc, "orchestration fixture", "nodes")? {
        nodes.push(read_node(node)?);
    }
    let mut threads = Vec::new();
    for thread in json::array(&doc, "orchestration fixture", "threads")? {
        threads.push(read_thread(thread)?);
    }
    let mut stream = Vec::new();
    if doc.get("stream").is_some() {
        for row in json::array(&doc, "orchestration fixture", "stream")? {
            stream.push(read_row(row)?);
        }
    }
    Ok(WireScene {
        sample: flag_or(&doc, "orchestration fixture", "sample", assume_sample())?,
        sample_label: text_or_empty(&doc, "orchestration fixture", "sample_label")?,
        note: text_or_empty(&doc, "orchestration fixture", "note")?,
        run: read_run(json::field(&doc, "orchestration fixture", "run")?)?,
        decks,
        nodes,
        threads,
        stream,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped sample run.
    const FIXTURE: &str = include_str!("../../../../examples/data/orchestration.json");

    /// The theme's tokens, as the gallery route supplies them. Nothing here is
    /// a literal: a colour that is wrong is wrong in `tokens.json`.
    fn tokens() -> Tokens<'static> {
        Tokens {
            colors: ui_theme::color_pairs(),
            motion_ms: ui_theme::motion_pairs(),
        }
    }

    fn scene() -> Scene {
        Scene::load(FIXTURE, &tokens()).expect("the shipped fixture must validate")
    }

    #[test]
    fn the_sample_run_loads_and_is_labelled_sample() {
        let s = scene();
        assert!(s.sample, "sample data must stay labelled");
        assert!(!s.sample_label.is_empty());
        assert!(s.note.to_lowercase().contains("sample"));
    }

    #[test]
    fn the_sample_run_has_the_shape_the_composite_was_designed_for() {
        let s = scene();
        assert_eq!(s.agents.len(), 9, "nine agents");
        assert_eq!(s.decks.len(), 4, "four decks");
        assert_eq!(s.count(RunStatus::Blocked), 1, "one blocked at the gate");
        assert_eq!(s.count(RunStatus::Running), 2, "two in flight");
        assert_eq!(s.count(RunStatus::Queued), 2, "two queued");
        assert_eq!(s.count(RunStatus::Done), 4);
    }

    #[test]
    fn one_agent_took_the_retry_loop_and_one_halted_at_the_gate() {
        let s = scene();
        let retried: Vec<&str> = s
            .agents
            .iter()
            .filter(|&&i| {
                s.nodes[i]
                    .walk
                    .as_ref()
                    .is_some_and(|w| w.walked_edge(AgentState::Retrying, AgentState::Executing))
            })
            .map(|&i| s.nodes[i].label.as_str())
            .collect();
        assert_eq!(retried, ["fetch-1"]);

        let blocked: Vec<&str> = s
            .agents
            .iter()
            .filter(|&&i| {
                s.nodes[i]
                    .walk
                    .as_ref()
                    .is_some_and(|w| w.last_state() == Some(AgentState::Blocked))
            })
            .map(|&i| s.nodes[i].label.as_str())
            .collect();
        assert_eq!(blocked, ["search-mcp"]);
    }

    #[test]
    fn deck_buckets_and_links_cover_the_whole_fixture() {
        let s = scene();
        let bucketed: usize = s.deck_nodes.iter().map(Vec::len).sum();
        assert_eq!(bucketed, s.nodes.len());
        let threaded: usize = s.deck_threads.iter().map(Vec::len).sum();
        assert_eq!(threaded, s.threads.len());
        // every thread is reachable from both of its endpoints
        for t in &s.threads {
            assert!(s.links[t.from].iter().any(|l| l.node == t.to));
            assert!(s.links[t.to].iter().any(|l| l.node == t.from));
        }
    }

    #[test]
    fn an_illegal_walk_is_a_load_error_not_a_drawing() {
        // search-mcp skips the permission gate straight into executing.
        let tampered = FIXTURE.replace(
            "{ \"state\": \"permission\", \"t_seconds\": 5.08 },\n        { \"state\": \"blocked\", \"t_seconds\": 5.1 }",
            "{ \"state\": \"permission\", \"t_seconds\": 5.08 },\n        { \"state\": \"synthesizing\", \"t_seconds\": 5.1 }",
        );
        assert_ne!(tampered, FIXTURE, "the tamper must actually apply");
        let err = Scene::load(&tampered, &tokens()).expect_err("must be rejected");
        assert!(
            matches!(
                err,
                SceneError::Trajectory { .. } | SceneError::StatusDisagrees { .. }
            ),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn a_status_that_contradicts_the_walk_is_rejected() {
        let tampered = FIXTURE.replace(
            "\"id\": \"searchC\", \"label\": \"search-mcp\", \"kind\": \"agent\", \"deck\": \"fleet\",\n      \"x\": 225.0, \"y\": -105.0, \"radius\": 4.0, \"status\": \"blocked\"",
            "\"id\": \"searchC\", \"label\": \"search-mcp\", \"kind\": \"agent\", \"deck\": \"fleet\",\n      \"x\": 225.0, \"y\": -105.0, \"radius\": 4.0, \"status\": \"done\"",
        );
        assert_ne!(tampered, FIXTURE, "the tamper must actually apply");
        assert_eq!(
            Scene::load(&tampered, &tokens()).unwrap_err(),
            SceneError::StatusDisagrees {
                agent: "searchC".to_owned(),
                stated: RunStatus::Done,
                walked: RunStatus::Blocked,
            }
        );
    }

    #[test]
    fn an_unknown_colour_token_is_a_load_error() {
        let tampered = FIXTURE.replace("\"color_token\": \"accent\"", "\"color_token\": \"nope\"");
        assert_ne!(tampered, FIXTURE);
        assert!(matches!(
            Scene::load(&tampered, &tokens()),
            Err(SceneError::UnknownColorToken { .. })
        ));
    }

    /// `stroke_dashed` steps a dashed thread by hand over the *projected*
    /// segment length. Before this bound existed, a node at `x = 1e30`
    /// projected to a segment 6.2e29 px long and that loop ran 8.8e28 times:
    /// unbounded fixture input reaching an unbounded loop.
    #[test]
    fn a_coordinate_the_plane_cannot_draw_is_a_load_error() {
        for (needle, replacement, field) in [
            (
                "\"x\": 225.0, \"y\": -105.0",
                "\"x\": 1e30, \"y\": -105.0",
                "x",
            ),
            (
                "\"x\": 225.0, \"y\": -105.0",
                "\"x\": 225.0, \"y\": -1e30",
                "y",
            ),
            (
                "\"x\": 225.0, \"y\": -105.0, \"radius\": 4.0",
                "\"x\": 225.0, \"y\": -105.0, \"radius\": -4.0",
                "radius",
            ),
            (
                "\"x\": 225.0, \"y\": -105.0, \"radius\": 4.0",
                "\"x\": 225.0, \"y\": -105.0, \"radius\": 0.0",
                "radius",
            ),
            (
                "{ \"id\": \"fleet\", \"z\": 108.0",
                "{ \"id\": \"fleet\", \"z\": 1e30",
                "z",
            ),
        ] {
            let tampered = FIXTURE.replace(needle, replacement);
            assert_ne!(tampered, FIXTURE, "the tamper must apply: {replacement}");
            match Scene::load(&tampered, &tokens()) {
                Err(SceneError::Geometry { field: got, .. }) => assert_eq!(got, field),
                other => panic!("{replacement} was not refused: {other:?}"),
            }
        }
        // the shipped fixture is comfortably inside the bound
        let s = scene();
        for n in &s.nodes {
            assert!(n.x.abs() <= WORLD_LIMIT && n.y.abs() <= WORLD_LIMIT);
            assert!(n.radius > 0.0 && n.radius <= RADIUS_LIMIT);
        }
    }

    /// KISS invariant 6. A fixture that says nothing about its provenance must
    /// keep the badge, not lose it.
    #[test]
    fn a_fixture_that_omits_the_sample_flag_is_still_labelled_sample() {
        let unlabelled = FIXTURE.replace("\"sample\": true,", "");
        assert_ne!(unlabelled, FIXTURE, "the tamper must apply");
        let s = Scene::load(&unlabelled, &tokens()).expect("still loads");
        assert!(s.sample, "provenance unstated must mean `sample`");

        // ...and a sample with no label of its own still renders a badge
        let nameless = unlabelled.replace("\"sample_label\": \"SAMPLE RUN\",", "");
        assert_ne!(nameless, unlabelled, "the second tamper must apply");
        let s = Scene::load(&nameless, &tokens()).expect("still loads");
        assert!(s.sample && !s.sample_label.trim().is_empty());

        // a real feed opts out explicitly, and then carries no badge
        let live = FIXTURE.replace("\"sample\": true,", "\"sample\": false,");
        assert_ne!(live, FIXTURE, "the third tamper must apply");
        let s = Scene::load(&live, &tokens()).expect("still loads");
        assert!(!s.sample);
    }

    /// Under `serde_json`'s defaults an unknown key was dropped in silence,
    /// which is the opposite of the rule every loader in `ui_protocol`
    /// follows. The fixture's own `"schema"` key rode through unread for two
    /// runs. It is declared now, and anything mistyped beside it stops the
    /// load and names itself.
    #[test]
    fn a_key_this_loader_does_not_know_stops_the_load() {
        for (needle, replacement, named) in [
            ("\"schema\":", "\"schemaa\":", "schemaa"),
            ("\"radius\": 4.0", "\"radiusss\": 4.0", "radiusss"),
            ("\"t_seconds\": 0.0", "\"t_secondz\": 0.0", "t_secondz"),
        ] {
            let tampered = FIXTURE.replacen(needle, replacement, 1);
            assert_ne!(tampered, FIXTURE, "the tamper must apply: {replacement}");
            let err = Scene::load(&tampered, &tokens()).expect_err("must be refused");
            assert!(
                err.to_string().contains(named),
                "the error must name `{named}`: {err}"
            );
        }
        // The fixture as shipped declares `schema` and still loads.
        assert!(FIXTURE.contains("\"schema\""));
        assert!(Scene::load(FIXTURE, &tokens()).is_ok());
    }

    /// The document must be JSON before it can be a run, and a syntax error
    /// is an error rather than a panic.
    #[test]
    fn malformed_json_is_an_error_not_a_panic() {
        let truncated = &FIXTURE[..FIXTURE.len() / 2];
        assert!(matches!(
            Scene::load(truncated, &tokens()),
            Err(SceneError::Parse(_))
        ));
    }

    #[test]
    fn a_thread_to_a_missing_node_is_a_load_error() {
        let tampered = FIXTURE.replace(
            "\"from\": \"orch\", \"to\": \"synth\"",
            "\"from\": \"orch\", \"to\": \"ghost\"",
        );
        assert_ne!(tampered, FIXTURE);
        assert!(matches!(
            Scene::load(&tampered, &tokens()),
            Err(SceneError::UnknownNode { .. })
        ));
    }
}
