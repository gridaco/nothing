//! The state and commands of one open, editable project.
mod boxed_resize;
mod geometry;
mod handles;
mod history;
pub mod hud;
mod markers;
mod media;
mod ncf;
mod points;
mod preview;
mod properties;
mod remove;
mod selection;
mod text_edit;
pub mod transform;
mod viewport;

pub use crate::media::process::OpeningCancellation;
pub use boxed_resize::ResizeMode;
pub use geometry::{HitTest, LayerGeometry, LayerRef, Mark, Outline, Visibility};
pub use handles::{Handle, HandleKind, TransformPropertyValues, TransformState};
pub use media::{Drop, LandedRow, Landing, MediaItem, MediaKind, MediaPicture};
pub use points::{PointControl, PointControls, PointTool};
pub use properties::{KeyState, LayerProperties, PropertyList, PropertyState};
pub use text_edit::{TextAction, TextEditState};
pub use viewport::{Input as ViewportInput, State as ViewportGestureState};

use history::{Direction, History, SelectionChange, Step};
use selection::Bookmark;

use crate::{
    Frame, Project, RevisionChange,
    host::{OpenOptions, PendingReopen, PreparedSnapshot, ProjectSnapshot, Viewer},
    inspect::Inspection,
    project::{
        Drafts, Lane, MovedPlacement, Side, landing_track, lane, move_placement, move_to_track,
        reorder_placement, ripple_trim, roll_cut, set_track_enabled, trim_placement, trim_start,
    },
    project_watch::{ProjectInputs, ProjectWatch},
    render::interface::InterfacePainter,
};
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

const ROOT: &str = "root";

// TODO(editor): Address a mask under its owner and add targets for scene
// objects, cameras, and lights when their edit commands are defined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Layer {
        #[serde(flatten)]
        layer: LayerRef,
    },
    Placement {
        occurrence: String,
    },
    Track {
        scope: String,
        track: String,
    },
    Marker {
        file: PathBuf,
        id: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum EditorCommand {
    GetState,
    SetResizeMode {
        revision: u64,
        mode: ResizeMode,
    },
    SetPointTool {
        revision: u64,
        tool: Option<PointTool>,
    },
    CenterPivot {
        revision: u64,
    },
    SetGeometryAnchor {
        revision: u64,
        anchor: [f64; 2],
    },
    Inspect,
    Seek {
        frame: u32,
    },
    EnterScope {
        revision: u64,
        scope: String,
    },
    /// `pixel` is the size of one screen pixel in picture pixels, for a point
    /// that comes from a pointer.
    // TODO(editor): Let a near miss pick a slender layer. The point is exact.
    HitTest {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        #[serde(default)]
        pixel: Option<f64>,
    },
    SelectAt {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        #[serde(default)]
        pixel: Option<f64>,
    },
    HoverAt {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        #[serde(default)]
        pixel: Option<f64>,
    },
    SetHover {
        revision: u64,
        frame: u32,
        layer: LayerRef,
    },
    ClearHover {
        revision: u64,
    },
    ViewportInput {
        revision: u64,
        frame: u32,
        #[serde(flatten)]
        input: ViewportInput,
    },
    BeginTextEdit {
        revision: u64,
        frame: u32,
        layer: Option<LayerRef>,
    },
    TextEditInput {
        revision: u64,
        session: u64,
        action: TextAction,
    },
    TextEditPoint {
        revision: u64,
        session: u64,
        point: [f64; 2],
        sequence: Option<u64>,
        click_count: Option<u8>,
        #[serde(default)]
        extend: bool,
    },
    FinishTextEdit {
        revision: u64,
        session: u64,
        commit: bool,
    },
    BeginMarquee {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        threshold: Option<f64>,
        #[serde(default)]
        pixel: Option<f64>,
    },
    UpdateMarquee {
        revision: u64,
        point: [f64; 2],
    },
    FinishMarquee {
        revision: u64,
        point: [f64; 2],
    },
    CancelMarquee {
        revision: u64,
    },
    LayerGeometry {
        revision: u64,
        frame: u32,
        layer: LayerRef,
    },
    /// Replace the selection with one `target`, or with `targets` in the order
    /// given, of which the first is the primary. An empty list clears it.
    Select {
        revision: u64,
        #[serde(default)]
        target: Option<Target>,
        #[serde(default)]
        targets: Option<Vec<Target>>,
    },
    ClearSelection,
    SetTrackEnabled {
        revision: u64,
        scope: String,
        track: String,
        enabled: bool,
    },
    AddMarker {
        revision: u64,
        scope: String,
        occurrence: Option<String>,
        marker_id: Option<String>,
        span: nothing_format::index::MarkerSpan,
        label: Option<String>,
    },
    SetMarker {
        revision: u64,
        file: PathBuf,
        marker_id: String,
        span: nothing_format::index::MarkerSpan,
        label: Option<String>,
    },
    /// Move a placement in its enclosing scope as one edit. An overlay or a sound
    /// slides to `start`, on `track` or on the nearest free track of its kind. A
    /// shot takes position `index` among the shots. With an `edge`, the placement
    /// is trimmed there: its `end` moves, or its `start` moves and what it shows
    /// stays on its film frames. Where two shots touch, the edge is their cut, and
    /// the cut rolls.
    MovePlacement {
        revision: u64,
        occurrence: String,
        start: Option<u32>,
        index: Option<usize>,
        end: Option<u32>,
        #[serde(default)]
        edge: Option<Edge>,
        /// With an edge: `trim`, `ripple` or `roll`. A plain trim where left out.
        #[serde(default)]
        mode: Option<TrimMode>,
        #[serde(default)]
        track: Option<String>,
    },
    /// A drag installs each position it visits and leaves one history entry.
    /// Name the `edge` to trim it. Without one the whole placement moves.
    BeginPlacementMove {
        revision: u64,
        occurrence: String,
        edge: Option<Edge>,
        #[serde(default)]
        mode: Option<TrimMode>,
    },
    UpdatePlacementMove {
        revision: u64,
        start: Option<u32>,
        index: Option<usize>,
        end: Option<u32>,
        #[serde(default)]
        track: Option<String>,
    },
    FinishPlacementMove {
        revision: u64,
    },
    CancelPlacementMove {
        revision: u64,
    },
    /// What the pointer would hold of the selected layer: a side or corner to
    /// scale it by, the layer itself to move it, or a turn just outside a corner.
    HandleAt {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        #[serde(default)]
        pixel: Option<f64>,
    },
    /// Hold what is under the pointer. A drag then installs each place it
    /// visits and leaves one history entry. Where nothing can be held, the
    /// selection follows the pointer and the state reports no transform.
    BeginTransform {
        revision: u64,
        frame: u32,
        point: [f64; 2],
        #[serde(default)]
        pixel: Option<f64>,
    },
    /// With `constrain`, a move keeps to one axis, a turn stops on every
    /// fifteenth degree and a corner keeps the shape of the box.
    UpdateTransform {
        revision: u64,
        point: [f64; 2],
        #[serde(default)]
        constrain: bool,
    },
    FinishTransform {
        revision: u64,
    },
    CancelTransform {
        revision: u64,
    },
    /// Apply `matrix`, a change in the pixels of the picture written as two
    /// affine rows, to one layer as one edit.
    TransformLayer {
        revision: u64,
        frame: u32,
        layer: LayerRef,
        matrix: [[f64; 3]; 2],
    },
    /// Move the active editable selection by an exact picture-space delta.
    NudgeSelection {
        revision: u64,
        frame: u32,
        delta: [f64; 2],
    },
    /// What each selected layer has, or what `layer` has: every property of
    /// its kind, with the value its file states. A keyed value is read at
    /// `frame`, or at the playhead where none is given.
    Properties {
        revision: u64,
        #[serde(default)]
        layer: Option<LayerRef>,
        #[serde(default)]
        frame: Option<u32>,
    },
    /// Give one property of one layer a value as one edit. A keyed property
    /// takes it as a key at `frame`, or at the playhead. With `continues`,
    /// the edit joins the run of changes to the same property before it, so
    /// a number that is dragged leaves one history entry.
    SetProperty {
        revision: u64,
        layer: LayerRef,
        property: String,
        value: Value,
        #[serde(default)]
        continues: bool,
        #[serde(default)]
        frame: Option<u32>,
    },
    /// Set a base attribute on an NCF element, addressed by XML element-child indexes.
    SetNcfAttribute {
        revision: u64,
        occurrence: String,
        elements: Vec<usize>,
        attribute: String,
        value: String,
    },
    /// End the run of changes that `setProperty` with `continues` began. A
    /// session that writes as it goes writes what the run left.
    EndRun {
        revision: u64,
    },
    /// Switch the keys of one property on or off, at `frame` or the playhead.
    SetKeyed {
        revision: u64,
        layer: LayerRef,
        property: String,
        keyed: bool,
        #[serde(default)]
        frame: Option<u32>,
    },
    /// Move the key at `frame` of the film to the frame `to`.
    MoveKey {
        revision: u64,
        layer: LayerRef,
        property: String,
        frame: i64,
        to: i64,
    },
    /// Take the key at `frame` of the film away.
    RemoveKey {
        revision: u64,
        layer: LayerRef,
        property: String,
        frame: i64,
    },
    /// Choose how a value leaves the key at `frame` of the film: an easing
    /// by name, or `{"cubic": [x1, y1, x2, y2]}`.
    SetEasing {
        revision: u64,
        layer: LayerRef,
        property: String,
        frame: i64,
        easing: Value,
    },
    /// The compositions, the artwork and the media under the opened folder.
    ListMedia,
    /// Make files from outside the film placeable. Each is copied beside the
    /// film, or with `link` named where it is.
    ImportMedia {
        files: Vec<PathBuf>,
        #[serde(default)]
        link: bool,
    },
    /// What a drop would add and where, without changing anything.
    LandMedia {
        revision: u64,
        #[serde(flatten)]
        drop: Drop,
    },
    /// Bring one thing into the film as one edit, and select what was added.
    PlaceMedia {
        revision: u64,
        #[serde(flatten)]
        drop: Drop,
    },
    /// Take `targets` out of the film as one edit: clips from their index and
    /// layers from their artwork. The selection where none are named. With
    /// `close`, the film after a removed shot moves up to it. With `attached`,
    /// an overlay or a sound that starts under a removed shot goes with it.
    Remove {
        revision: u64,
        #[serde(default)]
        targets: Option<Vec<Target>>,
        #[serde(default)]
        close: bool,
        #[serde(default)]
        attached: bool,
    },
    /// Set the name on the opened timeline or on the composition at a scope.
    RenameTimeline {
        revision: u64,
        scope: Option<String>,
        name: String,
    },
    Undo {
        revision: u64,
    },
    Redo {
        revision: u64,
    },
    Save {
        revision: u64,
    },
    Reload {
        revision: u64,
        #[serde(default)]
        discard_changes: bool,
    },
    Render {
        revision: u64,
        frame: u32,
        #[serde(default)]
        points: Vec<[u32; 2]>,
    },
    EditorPreview {
        revision: u64,
        frame: u32,
        gesture: u64,
        sequence: u64,
        #[serde(default)]
        points: Vec<[u32; 2]>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct EditorError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<crate::render_policy::RenderDiagnostic>,
}

impl EditorError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            diagnostics: Vec::new(),
        }
    }

    fn operation(error: anyhow::Error) -> Self {
        let mut result = Self::new("operationFailed", format!("{error:#}"));
        result.diagnostics = crate::render_policy::diagnostics(&error);
        result
    }
}

impl std::fmt::Display for EditorError {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str(&self.message)
    }
}

impl std::error::Error for EditorError {}

/// Feedback about a recognized editor interaction. A host presents it from the reply.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditorFeedback {
    Rejection { code: &'static str, message: String },
}

#[derive(Debug, Serialize)]
pub struct TrackState {
    pub scope: String,
    pub track: String,
    pub enabled: bool,
    pub editable: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorState {
    pub session_id: String,
    pub revision: u64,
    pub hud_version: u64,
    pub frame: u32,
    pub scope: String,
    pub selection: Option<Target>,
    pub selections: Vec<Target>,
    pub selection_source: Option<SourceAddress>,
    pub marquee: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewport_gesture: Option<ViewportGestureState>,
    pub hover: Option<LayerRef>,
    pub hud: Option<LayerGeometry>,
    pub placement_move: Option<PlacementMoveState>,
    /// A move, a turn or a scale of a layer in progress.
    pub transform: Option<TransformState>,
    pub resize_mode: ResizeMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point_tool: Option<PointTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point_controls: Option<PointControls>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_edit: Option<TextEditState>,
    /// What the pointer would hold of the selected layer where it last hovered.
    pub handle: Option<Handle>,
    pub tracks: Vec<TrackState>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<crate::inspect::MarkerOccurrence>,
    /// The working edit holds something its files do not. Where the session
    /// writes as it goes this is so only while a gesture is in the hand, or
    /// when a write failed.
    pub dirty: bool,
    pub conflict: bool,
    /// The session writes each finished edit to its file, and takes a change
    /// from outside in. Where it does not, `save` writes.
    pub autosave: bool,
    /// Why the last write did not happen. The next one tries again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsaved: Option<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Replaying the next step requires a new parked preview.
    pub undo_replaces_preview: bool,
    pub redo_replaces_preview: bool,
}

/// The side of a placement a trim changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Edge {
    Start,
    End,
}

/// What dragging an edge does to the rest of the film. The host chooses: an
/// editor in the manner of Final Cut Pro ripples by default, one in the manner
/// of Premiere or Resolve trims, and both roll on the cut itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrimMode {
    /// Only this edge moves. A shorter shot leaves a gap, and a longer one
    /// stops at the next placement on its track.
    #[default]
    Trim,
    /// The film after a shot moves with its edge, so no gap opens or closes.
    Ripple,
    /// The cut between two touching shots moves. One gets longer and the other shorter.
    Roll,
}

/// A placement move in progress.
#[derive(Debug, Clone, Serialize)]
pub struct PlacementMoveState {
    /// `slide`, `trim`, `ripple` and `roll` count frames of the enclosing scope.
    /// `reorder` counts positions among its shots.
    pub kind: &'static str,
    /// The edge a trim, a ripple or a roll holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<Edge>,
    /// Address of the placement in the working revision.
    pub occurrence: String,
    /// The track it is on in the working revision.
    pub track: String,
    /// Start, end, cut or position before the gesture.
    pub from: u32,
    /// The inclusive values the gesture can take.
    pub range: [u32; 2],
    /// For a roll, the shot before the cut, as its index addresses it.
    #[serde(skip)]
    cut: Option<String>,
    /// For a slide, the other placements of its kind in the scope: track and interval.
    #[serde(skip)]
    lanes: Vec<(String, [u32; 2])>,
    /// The track the gesture began on, and for a slide the placement's length.
    #[serde(skip)]
    origin_track: String,
    #[serde(skip)]
    length: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct SourceAddress {
    pub file: PathBuf,
    pub layers: Vec<usize>,
}

#[derive(Serialize)]
struct EditResult {
    state: EditorState,
    change: Option<RevisionChange>,
    /// The exact terminal transform values for the new accepted revision.
    #[serde(rename = "transformValues", skip_serializing_if = "Vec::is_empty")]
    transform_values: Vec<TransformPropertyValues>,
    #[serde(skip_serializing_if = "Option::is_none")]
    picture_trace: Option<crate::RenderTrace>,
    /// What a drop added.
    #[serde(skip_serializing_if = "Option::is_none")]
    placed: Option<Landing>,
    /// What a person should be told of the change: an edit that was dropped
    /// because the film changed outside under it.
    #[serde(skip_serializing_if = "Option::is_none")]
    notice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feedback: Option<EditorFeedback>,
    #[serde(skip)]
    picture: Option<Frame>,
}

impl EditResult {
    fn into_reply(self) -> Result<EditorReply, EditorError> {
        let result = encode(&self)?;
        let transition = self.change.map(|change| match self.picture {
            Some(picture) => EditorTransition::Picture(picture, change),
            None => EditorTransition::Metadata(change),
        });
        Ok(EditorReply { result, transition })
    }
}

pub struct EditorReply {
    pub result: Value,
    pub transition: Option<EditorTransition>,
}

pub enum EditorTransition {
    Picture(Frame, RevisionChange),
    Metadata(RevisionChange),
}

/// The text of every index and every detail of the film, by the path the
/// reader opens it at. One revision of the working edit is one of these.
type Draft = Arc<Drafts>;

/// When the working edit reaches the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    /// Each finished edit is written when it is made. A change from outside
    /// is read in, and an edit in the hand is made again on it: the last
    /// writer of a value wins. This is how a session opens.
    Auto,
    /// Edits stay in a draft until `save`, and a change from outside under
    /// an unsaved draft is a conflict.
    Manual,
}

/// One entry of history.
struct DocumentStep {
    /// The film as it was before, while nothing outside has changed it since.
    files: Option<Draft>,
    markers: Vec<markers::MarkerEdit>,
}

impl DocumentStep {
    fn replaces_preview(&self) -> bool {
        self.markers.is_empty()
    }
}

/// Read the text of every index and detail of a film that `held` lacks.
fn read_texts(entry: &Path, film: &ProjectSnapshot, held: &Drafts) -> anyhow::Result<Drafts> {
    let mut texts = Drafts::new();
    for file in std::iter::once(entry)
        .chain(film.document.nested_indexes())
        .chain(film.document.detail_sources())
        .filter(|file| !held.contains_key(*file))
    {
        let bytes = fs::read(file).with_context(|| format!("read {}", file.display()))?;
        texts.insert(file.to_owned(), bytes.into());
    }
    if !texts.is_empty() {
        // No input has changed since the loader first looked at it, so these
        // are the bytes it read.
        film.inputs.check()?;
    }
    Ok(texts)
}

/// Where a row is written. A row inside a use of a composition is written in
/// that composition's index, so it has the same address under every use.
struct RowSite {
    file: PathBuf,
    /// The row's address inside that index.
    row: String,
    /// The use the row was reached through. Empty in the opened index.
    holder: String,
    /// Every use of the composition that holds the row.
    uses: Vec<String>,
}

fn under(holder: &str, row: &str) -> String {
    if holder.is_empty() {
        row.to_owned()
    } else {
        format!("{holder}/{row}")
    }
}

/// The draft in which one row has moved, the row's new address under the use it
/// was reached through, and every address the move changed, under each use.
fn move_row(
    draft: &Draft,
    site: &RowSite,
    state: &PlacementMoveState,
    to: MoveTo,
    track: Option<&str>,
    stepping: bool,
) -> Result<(Draft, String, Vec<(String, String)>), EditorError> {
    let bytes = draft
        .get(&site.file)
        .ok_or_else(|| EditorError::new("operationFailed", "the index is not part of the edit"))?;
    let moved = to.apply(state, track, bytes, &site.row, stepping)?;
    let renamed = site
        .uses
        .iter()
        .flat_map(|holder| {
            moved
                .renamed
                .iter()
                .map(move |(from, to)| (under(holder, from), under(holder, to)))
        })
        .collect();
    let mut files = Drafts::clone(draft);
    files.insert(site.file.clone(), moved.bytes.into());
    // The row the gesture holds may be one of several the edit renamed.
    let held = moved
        .renamed
        .iter()
        .find(|(from, _)| *from == site.row)
        .map_or(site.row.as_str(), |(_, to)| to.as_str());
    Ok((Arc::new(files), under(&site.holder, held), renamed))
}

struct PlacementMove {
    /// The working text and the row's place in it when the gesture began.
    origin: Draft,
    selection_before: Bookmark,
    site: RowSite,
    /// Addresses the gesture has changed so far, from the origin to the working revision.
    renamed: Vec<(String, String)>,
    /// The playhead when the gesture began. A trim parks it on the edge.
    frame: u32,
    state: PlacementMoveState,
}

/// Where a move puts its placement.
#[derive(Clone, Copy)]
enum MoveTo {
    Start(u32),
    Position(usize),
    End(u32),
}

impl MoveTo {
    fn new(
        start: Option<u32>,
        index: Option<usize>,
        end: Option<u32>,
    ) -> Result<Self, EditorError> {
        match (start, index, end) {
            (Some(start), None, None) => Ok(Self::Start(start)),
            (None, Some(index), None) => Ok(Self::Position(index)),
            (None, None, Some(end)) => Ok(Self::End(end)),
            _ => Err(EditorError::new(
                "invalidRequest",
                "supply one of start, index or end",
            )),
        }
    }

    /// The edge a request names, or the one its value implies.
    fn edge(self, edge: Option<Edge>) -> Option<Edge> {
        edge.or(matches!(self, Self::End(_)).then_some(Edge::End))
    }

    /// Rewrite the rows of one index for a gesture of this kind.
    fn apply(
        self,
        state: &PlacementMoveState,
        track: Option<&str>,
        rows: &[u8],
        row: &str,
        stepping: bool,
    ) -> Result<MovedPlacement, EditorError> {
        let (cut, held) = (state.cut.as_deref(), state.edge);
        match (state.kind, self, cut) {
            ("slide", Self::Start(start), _) => match track {
                Some(track) => move_to_track(rows, row, start, track),
                None => move_placement(rows, row, start),
            },
            ("reorder", Self::Position(index), _) => reorder_placement(rows, row, index),
            ("trim", Self::End(end), _) if held == Some(Edge::End) => {
                trim_placement(rows, row, end)
            }
            ("trim", Self::Start(start), _) if held == Some(Edge::Start) => {
                trim_start(rows, row, start)
            }
            ("ripple", Self::End(frame), _) if held == Some(Edge::End) => {
                ripple_trim(rows, row, Side::End, frame)
            }
            ("ripple", Self::Start(frame), _) if held == Some(Edge::Start) => {
                ripple_trim(rows, row, Side::Start, frame)
            }
            ("roll", Self::Start(frame) | Self::End(frame), Some(before)) => {
                roll_cut(rows, before, frame)
            }
            _ => {
                // A step of a gesture that takes another value is a bad request.
                // A one-step move that names the wrong value does not fit the placement.
                return Err(EditorError::new(
                    if stepping {
                        "invalidRequest"
                    } else {
                        "unsupportedPlacement"
                    },
                    match state.kind {
                        "reorder" => "a V1 placement is reordered; supply an index",
                        "trim" | "ripple" => "an end edge takes an end and a start edge a start",
                        "roll" => "a cut takes the frame it moves to, as start or end",
                        _ => "an overlay or a sound slides to a start",
                    },
                ));
            }
        }
        .map_err(EditorError::operation)
    }
}

/// Follow a placement, or anything addressed inside it, to its new address.
fn retarget(path: &mut String, renamed: &[(String, String)]) {
    for (from, to) in renamed {
        let rest = match path.strip_prefix(from.as_str()) {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => rest,
            _ => continue,
        };
        *path = format!("{to}{rest}");
        return;
    }
}

/// The size of one screen pixel in picture pixels, as a pointer command reports it.
fn screen_pixel(pixel: Option<f64>) -> Result<Option<f64>, EditorError> {
    match pixel {
        Some(size) if !size.is_finite() || size <= 0. => Err(EditorError::new(
            "invalidRequest",
            "pixel is the positive size of a screen pixel in picture pixels",
        )),
        pixel => Ok(pixel),
    }
}

#[derive(Clone, Copy)]
struct Marquee {
    frame: u32,
    anchor: [f64; 2],
    point: [f64; 2],
    threshold: f64,
    dragging: bool,
}

impl Marquee {
    fn move_to(&mut self, point: [f64; 2]) {
        self.point = point;
        self.dragging |=
            (point[0] - self.anchor[0]).hypot(point[1] - self.anchor[1]) >= self.threshold;
    }

    fn bounds(self) -> Option<[f64; 4]> {
        let [x, y] = self.anchor;
        let [u, v] = self.point;
        self.dragging
            .then_some([x.min(u), y.min(v), x.max(u), y.max(v)])
    }
}

/// The file state that will accompany a successful parked picture.
/// Neither the editable document nor its undo history changes while it paints.
pub struct EditorReload {
    revision: u64,
    disk: Option<(PendingReopen, Draft)>,
    retain_history: bool,
}

impl EditorReload {
    pub fn is_ready(&mut self) -> bool {
        self.disk
            .as_mut()
            .is_none_or(|(pending, _)| pending.is_ready())
    }
}

/// Holds the accepted renderer and the written baseline separately from the draft.
pub struct EditorSession {
    path: PathBuf,
    viewer: Viewer,
    watch: ProjectWatch,
    saved_inputs: ProjectInputs,
    session_id: String,
    hud_version: u64,
    frame: u32,
    scope: String,
    selections: Vec<Target>,
    marquee: Option<Marquee>,
    viewport_gesture: Option<viewport::Gesture>,
    viewport_tap: Option<viewport::Tap>,
    transform: Option<handles::Gesture>,
    resize_mode: ResizeMode,
    point_tool: Option<PointTool>,
    text_edit: Option<text_edit::TextEdit>,
    handle: Option<Handle>,
    hover: Option<(u32, LayerRef)>,
    measurement: Option<viewport::MeasureTo>,
    placement_move: Option<PlacementMove>,
    property_run: Option<properties::PropertyRun>,
    media_cache: media::MediaCache,
    media_preview: Option<media::MediaPreview>,
    conflict: bool,
    saving: Saving,
    /// Why the last write did not happen.
    unsaved: Option<String>,
    saved: Draft,
    working: Draft,
    /// The text of each file that a drop brought in, as it was then. The steps
    /// from before the drop don't hold it.
    brought: Drafts,
    history: History<DocumentStep, Bookmark>,
    /// Paints the selection outline.
    interface: InterfacePainter,
}

/// A prepared editor open that can be accepted on the host's presentation
/// thread. Only a successful preparation can create an editor session.
pub struct EditorOpening {
    path: PathBuf,
    prepared: PreparedSnapshot,
}

impl EditorOpening {
    /// Prepare one editor candidate, offering an exact opening picture before
    /// completing full validation. A `None` outcome leaves first presentation
    /// on the ordinary accepted path. The picture has no accepted revision.
    pub fn prepare(
        path: &Path,
        options: impl Into<OpenOptions>,
        frame: u32,
        size: crate::render_runtime::RenderSize,
        cancellation: &OpeningCancellation,
        publish: impl FnOnce(Option<Frame>) -> anyhow::Result<()>,
    ) -> anyhow::Result<Self> {
        cancellation.run(|| {
            crate::media::process::check()?;
            let path = EditorSession::project_entry(path)?;
            let options = options.into();
            let prepared = PreparedSnapshot::load_opening(&path, options, frame, size, publish)?;
            crate::media::process::check()?;
            Ok(Self { path, prepared })
        })
    }

    pub fn accept(self, saving: Saving) -> anyhow::Result<EditorSession> {
        EditorSession::from_viewer(
            self.path,
            saving,
            Viewer::from_prepared(self.prepared, false)?,
        )
    }
}

impl EditorSession {
    /// Open a film to edit. The session writes each edit as it is made.
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::open_saving(path, Saving::Auto)
    }

    pub fn open_saving(path: &Path, saving: Saving) -> anyhow::Result<Self> {
        Self::open_with(path, saving, OpenOptions::default())
    }

    pub fn open_with(path: &Path, saving: Saving, options: OpenOptions) -> anyhow::Result<Self> {
        Self::open_with_presentation(path, saving, |path, revision| {
            Viewer::open_with(path, revision, options)
        })
    }

    #[doc(hidden)]
    pub fn open_unpresented(path: &Path, saving: Saving) -> anyhow::Result<Self> {
        Self::open_with_presentation(path, saving, Viewer::open_unpresented)
    }

    pub fn open_unpresented_with(
        path: &Path,
        saving: Saving,
        options: impl Into<OpenOptions>,
    ) -> anyhow::Result<Self> {
        Self::open_with_presentation(path, saving, |path, revision| {
            Viewer::open_unpresented_with(path, revision, options.into())
        })
    }

    fn open_with_presentation(
        path: &Path,
        saving: Saving,
        viewer: impl FnOnce(&Path, u64) -> anyhow::Result<Viewer>,
    ) -> anyhow::Result<Self> {
        let path = Self::project_entry(path)?;
        let viewer = viewer(&path, 0)?;
        Self::from_viewer(path, saving, viewer)
    }

    fn project_entry(path: &Path) -> anyhow::Result<PathBuf> {
        let path = Project::entry_path(path).canonicalize()?;
        ensure!(
            Project::is_editable(&path),
            "editor requires a composition folder or a .nothing scene"
        );
        Ok(path)
    }

    fn from_viewer(path: PathBuf, saving: Saving, viewer: Viewer) -> anyhow::Result<Self> {
        let saved_inputs = viewer.snapshot.inputs.clone();
        let saved: Draft = Arc::new(read_texts(&path, &viewer.snapshot, &Drafts::new())?);
        let watch = ProjectWatch::new(&saved_inputs)?;
        let mut id = [0; 16];
        getrandom::fill(&mut id).context("identify editor session")?;
        Ok(Self {
            path,
            viewer,
            watch,
            saved_inputs,
            session_id: format!("{:032x}", u128::from_be_bytes(id)),
            hud_version: 0,
            frame: 0,
            scope: ROOT.into(),
            selections: vec![],
            marquee: None,
            viewport_gesture: None,
            viewport_tap: None,
            transform: None,
            resize_mode: ResizeMode::Scale,
            point_tool: None,
            text_edit: None,
            handle: None,
            hover: None,
            measurement: None,
            placement_move: None,
            property_run: None,
            media_cache: Default::default(),
            media_preview: None,
            conflict: false,
            saving,
            unsaved: None,
            saved: Arc::clone(&saved),
            working: saved,
            brought: Drafts::new(),
            history: History::default(),
            interface: InterfacePainter::default(),
        })
    }

    pub fn state(&self) -> EditorState {
        let selection = self.selections.first();
        let hud = match selection {
            Some(Target::Layer { layer }) if self.text_edit.is_none() => {
                self.geometry(self.frame, layer).ok()
            }
            _ => None,
        };
        let undo = self.history.peek(Direction::Undo);
        let redo = self.history.peek(Direction::Redo);
        let replaces_preview = |step: Option<&Step<DocumentStep, Bookmark>>| matches!(step, Some(Step::Document(step, _)) if step.replaces_preview());
        let point_controls = self.point_controls(self.frame);
        EditorState {
            session_id: self.session_id.clone(),
            revision: self.viewer.snapshot.revision,
            hud_version: self.hud_version,
            frame: self.frame,
            scope: self.scope.clone(),
            selection: selection.cloned(),
            selections: self.selections.clone(),
            selection_source: selection.and_then(|target| self.selection_source(target)),
            marquee: self.marquee.and_then(Marquee::bounds),
            viewport_gesture: self.viewport_gesture.as_ref().map(viewport::Gesture::state),
            hover: self.hover.as_ref().map(|(_, layer)| layer.clone()),
            hud,
            placement_move: self.placement_move.as_ref().map(|m| m.state.clone()),
            transform: self.transform.as_ref().map(handles::Gesture::state),
            resize_mode: self.resize_mode,
            point_tool: self.point_tool_at(point_controls),
            point_controls,
            text_edit: self.text_edit.as_ref().map(text_edit::TextEdit::state),
            handle: self.handle.clone(),
            tracks: self.tracks(&self.scope),
            markers: self.inspection().markers(&self.scope),
            dirty: self.dirty(),
            conflict: self.conflict,
            autosave: self.saving == Saving::Auto,
            unsaved: self.unsaved.clone(),
            can_undo: undo.is_some(),
            can_redo: redo.is_some(),
            undo_replaces_preview: replaces_preview(undo),
            redo_replaces_preview: replaces_preview(redo),
        }
    }

    pub fn inspection(&self) -> &Inspection {
        &self.viewer.inspection
    }

    fn root(&self) -> &Path {
        self.path.parent().expect("an index has a folder")
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// The host's preview transport uses this same accepted renderer.
    pub fn viewer(&self) -> &Viewer {
        &self.viewer
    }

    pub fn viewer_mut(&mut self) -> &mut Viewer {
        &mut self.viewer
    }

    pub fn take_input_change(&self) -> bool {
        self.watch.take_changed()
    }

    pub fn hud_version(&self) -> u64 {
        self.hud_version
    }

    /// Validate a playhead change before a host moves the frame transport.
    pub fn check_playhead(&self, frame: u32) -> Result<(), EditorError> {
        self.frame_in_project(frame)?;
        if self.frame != frame {
            self.no_text_edit()?;
        }
        Ok(())
    }

    pub fn check_playback(&self) -> Result<(), EditorError> {
        self.no_text_edit()
    }

    pub fn set_playhead(&mut self, frame: u32) -> Result<(), EditorError> {
        self.check_playhead(frame)?;
        if self.frame != frame {
            let ended_run = self.property_run.take().is_some();
            self.reset_viewport_input();
            self.frame = frame;
            self.marquee = None;
            self.hover = None;
            self.hud_version += 1;
            if ended_run {
                self.settle();
            }
        }
        Ok(())
    }

    /// Select a picture time independently of the transient scrub preview.
    ///
    /// `view` is where the host shows the picture. Without one the outline is
    /// drawn in picture pixels.
    pub fn render_hud(
        &mut self,
        frame: u32,
        view: Option<&hud::View>,
    ) -> Result<Option<hud::HudImage>, EditorError> {
        self.frame_in_project(frame)?;
        let view = view
            .copied()
            .unwrap_or_else(|| hud::View::picture(self.project().size));
        view.check()
            .map_err(|error| EditorError::new("invalidRequest", format!("{error:#}")))?;
        if self.text_edit.is_some() {
            return Ok(None);
        }
        let geometry = self
            .selections
            .iter()
            .filter_map(|target| match target {
                Target::Layer { layer } => Some(self.geometry(frame, layer)),
                _ => None,
            })
            .collect::<Result<Vec<_>, _>>()?;
        let hover = self
            .hover
            .as_ref()
            .filter(|(hover_frame, _)| *hover_frame == frame)
            .map(|(_, layer)| self.geometry(frame, layer))
            .transpose()?;
        let target = match self.measurement {
            Some(viewport::MeasureTo::Hover(at)) if at == frame => {
                hover.as_ref().and_then(LayerGeometry::visible_bounds)
            }
            Some(viewport::MeasureTo::Frame(at)) if at == frame => {
                let [width, height] = self.project().size.map(f64::from);
                Some([0., 0., width, height])
            }
            _ => None,
        };
        let measurement = target.and_then(|target| {
            let selected = geometry::picture_bounds(
                geometry
                    .iter()
                    .filter_map(LayerGeometry::visible_outline)
                    .flat_map(|outline| outline.showing.iter().copied()),
            )?;
            nothing_editor_hud::Measurements::between(selected, target)
        });
        let pixel = view.density / view.scale;
        let controls = self.transform_chrome(frame, pixel);
        let points = self.point_controls(frame);
        let tool = self.point_tool_at(points);
        hud::render_selection(
            &geometry,
            hover.as_ref(),
            controls.as_ref().and_then(|chrome| chrome.corners.as_ref()),
            hud::Extras {
                envelope: controls
                    .as_ref()
                    .and_then(|chrome| chrome.envelope.as_ref()),
                alignment: self
                    .transform
                    .as_ref()
                    .map_or(&[][..], |held| held.guides(frame)),
                measurement,
                points: points
                    .map(|points| hud::PointMarks {
                        pivot: points.pivot.map(|pivot| pivot.point),
                        active_pivot: tool == Some(PointTool::Pivot),
                        anchor: points
                            .geometry_anchor
                            .filter(|_| tool == Some(PointTool::GeometryAnchor))
                            .map(|anchor| anchor.point),
                    })
                    .unwrap_or_default(),
            },
            &view,
            &mut self.interface,
        )
        .map_err(EditorError::operation)
    }

    /// Identify the tentative pose independently of the picture transport.
    pub fn hud_transform(&self, frame: u32) -> Option<hud::Transform> {
        self.transform.as_ref()?.hud_transform(frame)
    }

    fn project(&self) -> &Project {
        &self.viewer.snapshot.document.project
    }

    fn tracks(&self, scope: &str) -> Vec<TrackState> {
        let placements = if scope == ROOT {
            self.inspection().placements.as_slice()
        } else if let Some(placement) = self.inspection().placement(scope) {
            placement.children.as_slice()
        } else {
            return Vec::new();
        };
        let tracks: BTreeSet<_> = placements
            .iter()
            .map(|placement| &placement.track)
            .collect();
        // An overlay or a sound track of the film, or of the composition a use
        // places, has a switch in that index.
        let document = &self.viewer.snapshot.document;
        let composition = self.composition_of(scope);
        tracks
            .into_iter()
            .map(|track| {
                let enabled = if !lane(track).is_some_and(Lane::is_free) {
                    None
                } else if scope == ROOT {
                    document.root_track_enabled(track)
                } else {
                    composition.and_then(|key| document.composition_track_enabled(key, track))
                };
                TrackState {
                    scope: scope.into(),
                    track: track.clone(),
                    enabled: enabled.unwrap_or(true),
                    editable: enabled.is_some(),
                }
            })
            .collect()
    }

    /// The composition a use places, by its definition key.
    fn composition_of(&self, occurrence: &str) -> Option<&str> {
        let key = self
            .inspection()
            .placement(occurrence)?
            .definition
            .as_deref()?;
        self.viewer
            .snapshot
            .document
            .composition_index(key)
            .map(|_| key)
    }

    /// Where the row at an occurrence path is written: in the index of the
    /// nearest composition used above it, or else in the opened index.
    fn row_site(&self, occurrence: &str) -> RowSite {
        let mut scope = occurrence;
        while let Some((parent, _)) = scope.rsplit_once('/') {
            scope = parent;
            let Some(key) = self.composition_of(parent) else {
                continue;
            };
            let file = self.viewer.snapshot.document.composition_index(key);
            return RowSite {
                file: file.expect("a placed composition has an index").into(),
                row: occurrence[parent.len() + 1..].into(),
                holder: parent.into(),
                uses: self
                    .inspection()
                    .uses(key)
                    .iter()
                    .map(|use_| use_.path.clone())
                    .collect(),
            };
        }
        RowSite {
            file: self.path.clone(),
            row: occurrence.into(),
            holder: String::new(),
            uses: vec![String::new()],
        }
    }

    /// The film frame at which the clock a row is placed on reads zero. It lies
    /// before the film where a window cuts the head of the use that holds the row.
    fn clock_zero(&self, occurrence: &str) -> i64 {
        occurrence
            .rsplit_once('/')
            .and_then(|(parent, _)| self.inspection().placement(parent))
            .map_or(0, |parent| {
                i64::from(parent.project[0]) - i64::from(parent.inpoint)
            })
    }

    fn dirty(&self) -> bool {
        self.working != self.saved
    }

    fn check_revision(&self, revision: u64) -> Result<(), EditorError> {
        let current = self.viewer.snapshot.revision;
        if revision != current {
            return Err(EditorError::new(
                "staleRevision",
                format!("revision {revision} is stale, current revision is {current}"),
            ));
        }
        Ok(())
    }

    fn frame_in_project(&self, frame: u32) -> Result<(), EditorError> {
        self.viewer
            .check_frame(frame)
            .map_err(|error| EditorError::new("invalidFrame", error.to_string()))
    }

    fn geometry(&self, frame: u32, layer: &LayerRef) -> Result<LayerGeometry, EditorError> {
        self.frame_in_project(frame)?;
        geometry::resolve(
            self.project(),
            self.inspection(),
            frame,
            layer,
            self.transform.as_ref().and_then(|held| held.pose(frame)),
        )
        .map_err(EditorError::operation)
    }

    fn valid_target(&self, target: &Target) -> bool {
        match target {
            Target::Layer { layer } => {
                geometry::layer_exists(self.project(), self.inspection(), layer)
            }
            Target::Placement { occurrence } => self.inspection().placement(occurrence).is_some(),
            Target::Track { scope, track } => {
                self.tracks(scope).iter().any(|lane| lane.track == *track)
            }
            Target::Marker { file, id } => self.has_marker(file, id),
        }
    }

    fn change_selection(&mut self, targets: Vec<Target>) {
        self.cancel_marquee();
        self.replace_selection(targets);
    }

    fn replace_selection(&mut self, targets: Vec<Target>) {
        if targets != self.selections {
            self.selections = targets;
            self.point_tool = None;
            if let Some((_, layer)) = &self.hover
                && self.layer_selected(layer)
            {
                self.hover = None;
            }
            self.hud_version += 1;
        }
    }

    fn layer_selected(&self, layer: &LayerRef) -> bool {
        self.selections.iter().any(|target| match target {
            Target::Layer { layer: selected } => selected == layer,
            _ => false,
        })
    }

    fn point_hits(
        &self,
        frame: u32,
        point: [f64; 2],
        order: geometry::PickOrder,
    ) -> Result<HitTest, EditorError> {
        self.frame_in_project(frame)?;
        geometry::point_hits(self.project(), self.inspection(), frame, point, order)
            .map_err(EditorError::operation)
    }

    fn select_at(&mut self, frame: u32, point: [f64; 2]) -> Result<(), EditorError> {
        let hit = self.point_hits(frame, point, geometry::PickOrder::Target)?;
        if hit.hits.is_empty() && hit.indeterminate {
            return Err(EditorError::new(
                "indeterminateHit",
                "unsupported coverage may hide the selection target",
            ));
        }
        let target = hit
            .hits
            .into_iter()
            .next()
            .map(|layer| Target::Layer { layer })
            .or_else(|| {
                hit.fallback_placement
                    .map(|occurrence| Target::Placement { occurrence })
            });
        self.change_selection(target.into_iter().collect());
        Ok(())
    }

    fn change_hover(&mut self, hover: Option<(u32, LayerRef)>) {
        if hover != self.hover {
            self.hover = hover;
            self.hud_version += 1;
        }
    }

    fn set_direct_hover(&mut self, hover: Option<(u32, LayerRef)>) {
        if self.viewport_gesture.is_some()
            || self.marquee.is_some()
            || self.transform.is_some()
            || self.text_edit.is_some()
        {
            return;
        }
        self.change_hover(hover.filter(|(_, layer)| !self.layer_selected(layer)));
        self.set_handle(None);
        self.change_measurement(None);
    }

    fn change_measurement(&mut self, measurement: Option<viewport::MeasureTo>) {
        if measurement != self.measurement {
            self.measurement = measurement;
            self.hud_version += 1;
        }
    }

    fn hover_at(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: Option<f64>,
    ) -> Result<(), EditorError> {
        if self.marquee.is_some() {
            return Ok(());
        }
        self.change_measurement(None);
        let found = self.point_hits(frame, point, geometry::PickOrder::Leaf)?;
        self.set_handle(self.handle_at(frame, point, pixel)?);
        self.change_hover(
            (found.hits.into_iter().next())
                .filter(|layer| !self.layer_selected(layer))
                .map(|layer| (frame, layer)),
        );
        Ok(())
    }

    fn marquee_point(&self, point: [f64; 2]) -> Result<[f64; 2], EditorError> {
        if !point.iter().all(|value| value.is_finite()) {
            return Err(EditorError::new(
                "invalidPoint",
                "pointer coordinates must be finite",
            ));
        }
        let [w, h] = self.project().size.map(f64::from);
        Ok([point[0].clamp(0., w), point[1].clamp(0., h)])
    }

    fn begin_marquee(
        &mut self,
        frame: u32,
        point: [f64; 2],
        threshold: Option<f64>,
        pixel: Option<f64>,
    ) -> Result<(), EditorError> {
        self.frame_in_project(frame)?;
        screen_pixel(pixel)?;
        let point = self.marquee_point(point)?;
        let threshold = threshold.unwrap_or(3.);
        if !threshold.is_finite() || threshold < 0. {
            return Err(EditorError::new(
                "invalidThreshold",
                "drag threshold must be finite and nonnegative",
            ));
        }
        self.cancel_marquee();
        self.change_hover(None);
        self.marquee = Some(Marquee {
            frame,
            anchor: point,
            point,
            threshold,
            dragging: false,
        });
        Ok(())
    }

    fn update_marquee(&mut self, point: [f64; 2]) -> Result<(), EditorError> {
        let point = self.marquee_point(point)?;
        if let Some(gesture) = &mut self.marquee {
            let previous = gesture.bounds();
            gesture.move_to(point);
            if previous != gesture.bounds() {
                self.hud_version += 1;
            }
        }
        Ok(())
    }

    fn finish_marquee(&mut self, released: [f64; 2]) -> Result<(), EditorError> {
        let point = self.marquee_point(released)?;
        let Some(mut gesture) = self.marquee else {
            return Ok(());
        };
        self.cancel_marquee();
        gesture.move_to(point);
        let Some(area) = gesture.bounds() else {
            // A click is taken where it was made. Beside the picture it hits
            // nothing, which lets go of the selection.
            return self.select_at(gesture.frame, released);
        };
        let layers = geometry::marquee_hits(self.project(), self.inspection(), gesture.frame, area)
            .map_err(EditorError::operation)?;
        self.change_selection(
            layers
                .into_iter()
                .map(|layer| Target::Layer { layer })
                .collect(),
        );
        Ok(())
    }

    fn cancel_marquee(&mut self) {
        if self.marquee.take().and_then(Marquee::bounds).is_some() {
            self.hud_version += 1;
        }
    }

    /// The index that states the rows at an occurrence path: the nearest use
    /// of a composition at or above it, or else the opened index.
    fn index_file(&self, scope: Option<&str>) -> Option<PathBuf> {
        let inspection = self.inspection();
        let mut scope = scope.filter(|path| !path.is_empty());
        while let Some(path) = scope {
            let composition = inspection
                .placement(path)
                .and_then(|use_| use_.definition.as_ref())
                .and_then(|id| inspection.definitions.get(id))
                .filter(|definition| definition.duration.is_some());
            if let Some(composition) = composition {
                return Some(composition.file.clone());
            }
            scope = path.rsplit_once('/').map(|(parent, _)| parent);
        }
        Some(self.path.file_name()?.into())
    }

    fn selection_source(&self, target: &Target) -> Option<SourceAddress> {
        let (occurrence, layers) = match target {
            Target::Layer { layer } => (&layer.occurrence, layer.layers.clone()),
            // A row is written in the index of the composition that holds it.
            Target::Placement { occurrence } => {
                let holder = occurrence.rsplit_once('/').map(|(parent, _)| parent);
                return Some(SourceAddress {
                    file: self.index_file(holder)?,
                    layers: vec![],
                });
            }
            Target::Track { scope, .. } => {
                return Some(SourceAddress {
                    file: self.index_file(Some(scope))?,
                    layers: vec![],
                });
            }
            Target::Marker { file, .. } => {
                return Some(SourceAddress {
                    file: file.clone(),
                    layers: vec![],
                });
            }
        };
        let definition = self
            .inspection()
            .placement(occurrence)?
            .definition
            .as_ref()?;
        let file = self.inspection().definitions.get(definition)?.file.clone();
        Some(SourceAddress { file, layers })
    }

    fn check_disk(&self) -> anyhow::Result<()> {
        self.saved_inputs.check()?;
        for (file, bytes) in self.saved.iter() {
            ensure!(
                fs::read(file)? == **bytes,
                "{} changed on disk",
                file.display()
            );
        }
        Ok(())
    }

    fn disk_conflict(&mut self) -> EditorError {
        if self.saving == Saving::Auto {
            // The change is read in when the watch reports it, and what is
            // in the hand is made again on it. Nothing stays in conflict.
            return EditorError::new(
                "outsideChange",
                "the film changed on disk, and the change is being read",
            );
        }
        if !self.conflict {
            self.conflict = true;
            self.hud_version += 1;
        }
        EditorError::new(
            "diskConflict",
            "project inputs changed on disk; the working edit is still open",
        )
    }

    fn result(&self, transition: Option<(Frame, RevisionChange)>) -> EditResult {
        let (picture, change) = match transition {
            Some((picture, change)) => (Some(picture), Some(change)),
            None => (None, None),
        };
        EditResult {
            state: self.state(),
            picture_trace: picture
                .as_ref()
                .filter(|p| p.trace.artwork_candidate_us.is_some())
                .map(|p| p.trace.clone()),
            change,
            transform_values: Vec::new(),
            placed: None,
            notice: None,
            feedback: None,
            picture,
        }
    }

    fn result_with_change(&self, picture: Option<Frame>, change: RevisionChange) -> EditResult {
        if let Some(picture) = picture {
            self.result(Some((picture, change)))
        } else {
            let mut result = self.result(None);
            result.change = Some(change);
            result
        }
    }

    /// Capture the accepted context when another edit interrupts a viewport press.
    fn edit_baseline(&mut self) -> (Draft, Bookmark) {
        self.reset_viewport_input();
        (Arc::clone(&self.working), self.selection_bookmark())
    }

    /// Enter a change in history. `before` is the film it was made on.
    fn remember(&mut self, before: Draft, selection: Bookmark) {
        self.remember_markers(before, selection, vec![]);
    }

    fn remember_markers(
        &mut self,
        before: Draft,
        selection: Bookmark,
        markers: Vec<markers::MarkerEdit>,
    ) {
        self.history.record_document(
            DocumentStep {
                files: Some(before),
                markers,
            },
            SelectionChange {
                before: selection,
                after: self.selection_bookmark(),
            },
        );
    }

    fn remember_selection(&mut self, before: Bookmark) {
        let after = self.selection_bookmark();
        if !before.same_selection(&after) {
            self.history
                .record_selection(SelectionChange { before, after });
        }
    }

    fn in_hand(&self) -> bool {
        self.placement_move.is_some()
            || self.transform.is_some()
            || self.text_edit.is_some()
            || self.property_run.is_some()
    }

    /// Write what is finished, where the session writes as it goes.
    fn settle(&mut self) {
        if self.saving != Saving::Auto || self.in_hand() {
            return;
        }
        if !self.dirty() {
            self.unsaved = None;
            return;
        }
        self.unsaved = self.save().err().map(|error| error.message);
    }

    /// Load a draft, or what is on disk, as the candidate for the next revision.
    fn prepare(&self, draft: Option<&Draft>) -> anyhow::Result<(RevisionChange, PreparedSnapshot)> {
        let (document, inputs) = ProjectInputs::load_candidate(
            &self.path,
            draft.map(Arc::as_ref),
            Some(&self.viewer.snapshot.document),
        )?;
        PreparedSnapshot::candidate(
            document,
            inputs,
            &self.viewer.snapshot,
            Some(&self.viewer.prepared),
        )
    }

    fn activate(
        &mut self,
        pending: PendingReopen,
        external: bool,
    ) -> anyhow::Result<(Frame, RevisionChange)> {
        // A position in a changed layer tree has no durable identity. Compare
        // the containing authored branch before retaining it after reload.
        // TODO(editor): Attribute external changes to authored properties and
        // keys so the preview can highlight the affected layer.
        let next = &pending.next;
        let selection = self
            .viewport_gesture
            .as_ref()
            .map(|gesture| gesture.selection_before.targets.as_slice())
            .unwrap_or(&self.selections);
        let retained: Vec<_> = selection
            .iter()
            .filter(|target| {
                !external
                    || match target {
                        Target::Layer { layer } => geometry::retains_layer(
                            (self.project(), self.inspection()),
                            (&next.snapshot.document.project, &next.inspection),
                            layer,
                        ),
                        _ => true,
                    }
            })
            .cloned()
            .collect();
        let (parked, change) = self.viewer.finish_reopen(pending)?;
        if external {
            self.property_run = None;
        }
        self.after_activation(retained, &parked);
        Ok((parked, change))
    }

    fn after_activation(&mut self, retained: Vec<Target>, parked: &Frame) {
        self.frame = parked.trace.request.timeline_frame;
        if self.scope != ROOT && self.inspection().placement(&self.scope).is_none() {
            self.scope = ROOT.into();
        }
        self.selections = retained
            .into_iter()
            .filter(|target| self.valid_target(target))
            .collect();
        self.viewport_gesture = None;
        self.viewport_tap = None;
        self.transform = None;
        self.handle = None;
        self.marquee = None;
        self.hover = None;
        self.measurement = None;
        self.hud_version += 1;
    }

    fn install_edit(&mut self, bytes: Draft) -> Result<(Frame, RevisionChange), EditorError> {
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        let candidate = self.prepare(Some(&bytes));
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        let (change, next) = candidate.map_err(EditorError::operation)?;
        let brought =
            read_texts(&self.path, &next.snapshot, &bytes).map_err(EditorError::operation)?;
        let pending = self
            .viewer
            .begin_candidate(next, change, Some(self.frame))
            .map_err(EditorError::operation)?;
        let transition = self
            .activate(pending.wait(), false)
            .map_err(EditorError::operation)?;
        self.working = bytes;
        if !brought.is_empty() {
            // What a drop brought in is part of the film from here on, as its file has it.
            Arc::make_mut(&mut self.working).extend(brought.clone());
            Arc::make_mut(&mut self.saved).extend(brought.clone());
            self.brought.extend(brought);
            self.saved_inputs.adopt(&self.viewer.snapshot.inputs);
            self.watch.accepted(&self.saved_inputs);
        }
        Ok(transition)
    }

    fn rename_timeline(&mut self, scope: &str, name: &str) -> Result<EditResult, EditorError> {
        let file = if scope == ROOT {
            Project::is_composition(&self.path).then(|| self.path.clone())
        } else {
            self.composition_of(scope)
                .and_then(|key| self.viewer.snapshot.document.composition_index(key))
                .map(Path::to_owned)
        };
        let file = file.ok_or_else(|| {
            EditorError::new("unsupportedScope", "the requested scope has no timeline")
        })?;
        let current = self.working.get(&file).ok_or_else(|| {
            EditorError::new("operationFailed", "the timeline is not part of the edit")
        })?;
        let bytes = nothing_format::index::rename_timeline(current, name)
            .map_err(EditorError::operation)?;
        if bytes == **current {
            return Ok(self.result(None));
        }
        let mut files = Drafts::clone(&self.working);
        files.insert(file, bytes.into());
        let (previous, selection) = self.edit_baseline();
        let transition = self.install_edit(Arc::new(files))?;
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }

    fn toggle_track(
        &mut self,
        scope: &str,
        track: &str,
        enabled: bool,
    ) -> Result<EditResult, EditorError> {
        // The switch is authored: it is saved in the index and export follows it,
        // as a track's eye and mute do in Premiere and Resolve.
        // TODO(editor): Switch V1. Add a monitor-only solo.
        let Some(lane) = self
            .tracks(scope)
            .into_iter()
            .find(|lane| lane.track == track && lane.editable)
        else {
            return Err(EditorError::new(
                "unsupportedTrack",
                "the editor switches an overlay or a sound track of the film or of a composition",
            ));
        };
        if lane.enabled == enabled {
            return Ok(self.result(None));
        }
        // The directive is written in the index of the composition the scope shows.
        let document = &self.viewer.snapshot.document;
        let file = match self.composition_of(scope) {
            Some(key) => document.composition_index(key).map(Path::to_owned),
            None => Some(self.path.clone()),
        };
        let current = file.as_ref().and_then(|file| self.working.get(file));
        let (Some(file), Some(current)) = (file, current) else {
            return Err(EditorError::new(
                "operationFailed",
                "the index is not part of the edit",
            ));
        };
        let bytes = set_track_enabled(current, track, enabled).map_err(EditorError::operation)?;
        let mut files = Drafts::clone(&self.working);
        files.insert(file, bytes.into());
        let (previous, selection) = self.edit_baseline();
        let transition = self.install_edit(Arc::new(files))?;
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }

    /// What a placement can do in its scope: the frames a V2 or A1 placement can
    /// start on, or the positions a V1 placement can take among the shots.
    fn placement_range(
        &self,
        occurrence: &str,
        edge: Option<Edge>,
        mode: TrimMode,
    ) -> Result<PlacementMoveState, EditorError> {
        let inspection = self.inspection();
        let Some(placement) = inspection.placement(occurrence) else {
            return Err(EditorError::new("invalidTarget", "unknown placement"));
        };
        if Project::is_ncf(&self.path) {
            return Err(EditorError::new(
                "notEditable",
                "edit a standalone master's cuts on its NCF sequence elements",
            ));
        }
        // Inside a use of a composition the limits come from the composition's own
        // rows. A row that this use's window hides is still in the way.
        let (siblings, duration) = match occurrence.rsplit_once('/') {
            Some((parent, _)) => {
                let parent = inspection.placement(parent).expect("enclosing placement");
                let composition = parent
                    .definition
                    .as_ref()
                    .and_then(|key| inspection.definitions.get(key))
                    .and_then(|definition| Some((&definition.rows, definition.duration?)));
                match composition {
                    Some((rows, duration)) => (rows.as_slice(), duration),
                    None => (
                        parent.children.as_slice(),
                        parent.local[1] - parent.local[0],
                    ),
                }
            }
            None => (inspection.placements.as_slice(), inspection.duration),
        };
        let [start, end] = placement.local;
        let kind = lane(&placement.track);
        let same_row = |other: &&crate::inspect::Placement| {
            other.track == placement.track
                && other.local == placement.local
                && other.name == placement.name
        };
        // The row's own in-point. In a use that cuts its head, the placement's is later.
        let inpoint = siblings
            .iter()
            .find(same_row)
            .map_or(placement.inpoint, |row| row.inpoint);
        let on_track = || {
            siblings
                .iter()
                .filter(|other| other.track == placement.track)
        };
        // Where the placements beside it on its track stop and start.
        let before = on_track()
            .filter(|other| other.local[1] <= start)
            .max_by_key(|other| other.local[1]);
        let after = on_track()
            .filter(|other| other.local[0] >= end)
            .min_by_key(|other| other.local[0]);
        let floor = before.map_or(0, |other| other.local[1]);
        let ceiling = after.map_or(duration.max(end), |other| other.local[0]);
        // A start can go no earlier than the first frame of what it shows.
        let earliest = floor.max(start.saturating_sub(inpoint));
        let row_address = |other: &crate::inspect::Placement| {
            crate::inspect::Placement::address("", &other.track, &other.name, other.local[0])
        };
        // The last end a use of a composition can have: it shows no more than there is.
        let supply = |shot: &crate::inspect::Placement| {
            let length = inspection
                .definitions
                .get(shot.definition.as_ref()?)?
                .duration?;
            Some(shot.local[0] + length.saturating_sub(shot.inpoint))
        };
        let (mut cut, mut lanes) = (None, Vec::new());
        let no_cut = || {
            EditorError::new(
                "unsupportedPlacement",
                "no shot touches this edge; a cut rolls between two touching shots",
            )
        };
        let (kind, from, range) = match (kind, edge, mode) {
            (None, ..) => {
                return Err(EditorError::new(
                    "unsupportedPlacement",
                    "unknown placement track",
                ));
            }
            (Some(Lane::Picture), None, _) => {
                let position = on_track().filter(|other| other.local[0] < start).count();
                (
                    "reorder",
                    position as u32,
                    [0, on_track().count() as u32 - 1],
                )
            }
            // An overlay or a sound goes anywhere in its scope. Where its own track
            // is taken, it lands on another.
            (Some(Lane::Overlay(_) | Lane::Sound(_)), None, _) => {
                let same_kind = |other: &&crate::inspect::Placement| {
                    lane(&other.track).is_some_and(|other| {
                        std::mem::discriminant(&other) == std::mem::discriminant(&kind.unwrap())
                    })
                };
                lanes = siblings
                    .iter()
                    .filter(same_kind)
                    .filter(|other| !same_row(other))
                    .map(|other| (other.track.clone(), other.local))
                    .collect();
                let last = duration.max(end) - (end - start);
                ("slide", start, [0, last])
            }
            // The cut between two touching shots rolls: one gets longer, the other
            // shorter, and no picture leaves its film frame. It can be held from either side.
            (Some(Lane::Picture), Some(Edge::End), TrimMode::Roll) => {
                let Some(next) = after.filter(|next| next.local[0] == end) else {
                    return Err(no_cut());
                };
                cut = Some(row_address(placement));
                let low = (start + 1).max(end.saturating_sub(next.inpoint));
                let high =
                    supply(placement).map_or(next.local[1] - 1, |most| most.min(next.local[1] - 1));
                ("roll", end, [low.min(end), high.max(end)])
            }
            (Some(Lane::Picture), Some(Edge::Start), TrimMode::Roll) => {
                let Some(last) = before.filter(|last| last.local[1] == start) else {
                    return Err(no_cut());
                };
                cut = Some(row_address(last));
                let low = (last.local[0] + 1).max(start.saturating_sub(inpoint));
                let high = supply(last).map_or(end - 1, |most| most.min(end - 1));
                ("roll", start, [low.min(start), high.max(start)])
            }
            // A ripple moves the film after the shot with its edge. The end goes
            // as far as the shot has pictures. The start counts the frames that
            // come off the head, back to the first frame the shot has.
            (Some(Lane::Picture), Some(Edge::End), TrimMode::Ripple) => {
                let last = supply(placement).map_or(duration.max(end), |most| most);
                ("ripple", end, [start + 1, last.max(end)])
            }
            (Some(Lane::Picture), Some(Edge::Start), TrimMode::Ripple) => {
                ("ripple", start, [start.saturating_sub(inpoint), end - 1])
            }
            (_, Some(_), TrimMode::Ripple | TrimMode::Roll) => {
                return Err(EditorError::new(
                    "unsupportedPlacement",
                    "an overlay or a sound is trimmed; a ripple or a roll edits the shots",
                ));
            }
            // A plain trim moves one edge. An end may reach the next placement on
            // its track or the end of the scope, and a sound no further than its
            // source supplies.
            (_, Some(Edge::End), TrimMode::Trim) => {
                let last = self
                    .source_end(occurrence, placement, duration)
                    .map_or(ceiling, |limit| limit.min(ceiling));
                let last = supply(placement).map_or(last, |most| most.min(last));
                ("trim", end, [start + 1, last.max(end)])
            }
            (_, Some(Edge::Start), TrimMode::Trim) => {
                ("trim", start, [earliest.min(start), end - 1])
            }
        };
        Ok(PlacementMoveState {
            kind,
            edge,
            occurrence: occurrence.to_owned(),
            track: placement.track.clone(),
            from,
            range,
            cut,
            lanes,
            origin_track: placement.track.clone(),
            length: (kind == "slide").then_some(end - start),
        })
    }

    /// The last local end at which a sound placement still reads inside its
    /// source, in a scope that is `duration` long.
    fn source_end(
        &self,
        occurrence: &str,
        placement: &crate::inspect::Placement,
        duration: u32,
    ) -> Option<u32> {
        let Some(crate::project_watch::InputOwner::Audio(index)) = placement.owner else {
            return None;
        };
        let project = self.project();
        let clip = project.audio.get(index)?;
        let supply = self.viewer.prepared.sources.get(&clip.source)?;
        // The clip is the part of the row this use plays, from its first film frame.
        let available = supply.checked_sub(clip.source_in_sample)?;
        let zero = self.clock_zero(occurrence);
        let fits = |end: u32| {
            u32::try_from(zero + i64::from(end))
                .ok()
                .and_then(|frame| crate::export::sample_boundary(project.fps, frame).ok())
                .is_some_and(|sample| sample.saturating_sub(clip.start_sample) <= available)
        };
        // The sample clock grows with the frame, so search for the last end that fits.
        let (mut low, mut high) = (placement.local[1], duration.max(placement.local[1]));
        if !fits(low) {
            return Some(low);
        }
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if fits(middle) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        Some(low)
    }

    /// What a one-step move does to a placement, given the edge it names.
    fn check_move(
        &self,
        occurrence: &str,
        to: MoveTo,
        edge: Option<Edge>,
        mode: Option<TrimMode>,
    ) -> Result<PlacementMoveState, EditorError> {
        self.placement_range(occurrence, to.edge(edge), mode.unwrap_or_default())
    }

    /// No placement move is in progress.
    fn no_placement_move(&self) -> Result<(), EditorError> {
        if self.placement_move.is_some() {
            return Err(EditorError::new(
                "gestureActive",
                "finish or cancel the placement move first",
            ));
        }
        Ok(())
    }

    /// Install a draft in which placements changed their addresses, carrying
    /// the selection and scope that named them.
    fn install_move(
        &mut self,
        bytes: Draft,
        renamed: &[(String, String)],
    ) -> Result<(Frame, RevisionChange), EditorError> {
        let selections = self.selections.clone();
        let scope = self.scope.clone();
        for target in &mut self.selections {
            match target {
                Target::Layer { layer } => retarget(&mut layer.occurrence, renamed),
                Target::Placement { occurrence } => retarget(occurrence, renamed),
                Target::Track { scope, .. } => retarget(scope, renamed),
                Target::Marker { .. } => {}
            }
        }
        retarget(&mut self.scope, renamed);
        let transition = self.install_edit(bytes);
        if transition.is_err() {
            self.selections = selections;
            self.scope = scope;
        }
        transition
    }

    fn move_placement(
        &mut self,
        occurrence: &str,
        to: MoveTo,
        edge: Option<Edge>,
        mode: Option<TrimMode>,
        track: Option<String>,
    ) -> Result<EditResult, EditorError> {
        let state = self.check_move(occurrence, to, edge, mode)?;
        let track = Self::slide_track(&state, to, track);
        let site = self.row_site(occurrence);
        let (draft, _, renamed) =
            move_row(&self.working, &site, &state, to, track.as_deref(), false)?;
        if draft == self.working {
            return Ok(self.result(None));
        }
        let (previous, selection) = self.edit_baseline();
        let transition = self.install_move(draft, &renamed)?;
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }

    /// The track a slide writes: the one asked for, or where the placement
    /// lands when its own track is taken. Nothing when it stays on its own.
    fn slide_track(
        state: &PlacementMoveState,
        to: MoveTo,
        asked: Option<String>,
    ) -> Option<String> {
        let ("slide", MoveTo::Start(start)) = (state.kind, to) else {
            return None;
        };
        let span = [
            start,
            start.saturating_add(state.length.unwrap_or_default()),
        ];
        let track = asked.unwrap_or_else(|| landing_track(&state.origin_track, span, &state.lanes));
        (track != state.origin_track).then_some(track)
    }

    fn begin_placement_move(
        &mut self,
        occurrence: String,
        edge: Option<Edge>,
        mode: Option<TrimMode>,
    ) -> Result<EditorState, EditorError> {
        self.no_placement_move()?;
        let state = self.placement_range(&occurrence, edge, mode.unwrap_or_default())?;
        self.reset_viewport_input();
        let selection_before = self.selection_bookmark();
        let target = Target::Placement {
            occurrence: occurrence.clone(),
        };
        let within = |path: &str| {
            path == occurrence
                || path
                    .strip_prefix(occurrence.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        if !self.selections.iter().any(|selected| match selected {
            Target::Layer { layer } => within(&layer.occurrence),
            Target::Placement { occurrence } => within(occurrence),
            Target::Track { .. } | Target::Marker { .. } => false,
        }) {
            self.change_selection(vec![target]);
        }
        self.placement_move = Some(PlacementMove {
            origin: Arc::clone(&self.working),
            selection_before,
            site: self.row_site(&occurrence),
            renamed: vec![],
            frame: self.frame,
            state,
        });
        self.hud_version += 1;
        Ok(self.state())
    }

    /// Every position is computed from the text the gesture began with, so
    /// returning to the first position restores it exactly.
    fn update_placement_move(
        &mut self,
        to: MoveTo,
        track: Option<String>,
    ) -> Result<EditResult, EditorError> {
        let Some(gesture) = &self.placement_move else {
            return Err(EditorError::new("noGesture", "no placement move is active"));
        };
        let track = Self::slide_track(&gesture.state, to, track);
        let (draft, path, renamed) = move_row(
            &gesture.origin,
            &gesture.site,
            &gesture.state,
            to,
            track.as_deref(),
            true,
        )?;
        if draft == self.working {
            return Ok(self.result(None));
        }
        // Step from the addresses of the working revision to those of the new
        // one. An address the last step changed may be back where it began.
        let find = |list: &[(String, String)], origin: &String| {
            list.iter()
                .find(|(from, _)| from == origin)
                .map(|(_, to)| to.clone())
        };
        let mut step = Vec::new();
        for (origin, working) in &gesture.renamed {
            let new = find(&renamed, origin).unwrap_or_else(|| origin.clone());
            if *working != new {
                step.push((working.clone(), new));
            }
        }
        for (origin, new) in &renamed {
            if find(&gesture.renamed, origin).is_none() {
                step.push((origin.clone(), new.clone()));
            }
        }
        // A trim or a roll shows the frame at the edge, so the cut is in view:
        // the last frame an end keeps, or the first frame a start keeps.
        let playhead = self.frame;
        let edge = match (gesture.state.kind, to) {
            ("trim" | "roll" | "ripple", MoveTo::End(end)) => Some(i64::from(end) - 1),
            ("trim" | "roll", MoveTo::Start(start)) => Some(i64::from(start)),
            // A rippled shot keeps its first film frame and shows a later picture on it.
            ("ripple", MoveTo::Start(_)) => Some(i64::from(gesture.state.from)),
            _ => None,
        };
        if let Some(edge) = edge {
            // Where a window cuts the row, stay inside the use that shows it.
            let occurrence = &gesture.state.occurrence;
            let [first, end] = occurrence
                .rsplit_once('/')
                .and_then(|(parent, _)| self.inspection().placement(parent))
                .map_or([0, self.inspection().duration], |parent| parent.project);
            let frame = self.clock_zero(occurrence) + edge;
            let last = i64::from(end.max(first + 1)) - 1;
            self.frame = frame.clamp(i64::from(first), last) as u32;
        }
        let transition = self
            .install_move(draft, &step)
            .inspect_err(|_| self.frame = playhead)?;
        if let Some(gesture) = &mut self.placement_move {
            gesture.state.occurrence = path;
            gesture.state.track = track.unwrap_or_else(|| gesture.state.origin_track.clone());
            gesture.renamed = renamed;
        }
        Ok(self.result(Some(transition)))
    }

    fn finish_placement_move(&mut self) -> Result<EditorState, EditorError> {
        let Some(gesture) = self.placement_move.take() else {
            return Err(EditorError::new("noGesture", "no placement move is active"));
        };
        if gesture.origin != self.working {
            self.remember(gesture.origin, gesture.selection_before);
        } else {
            self.remember_selection(gesture.selection_before);
        }
        self.hud_version += 1;
        Ok(self.state())
    }

    fn cancel_placement_move(&mut self) -> Result<EditResult, EditorError> {
        let Some(gesture) = self.placement_move.take() else {
            return Ok(self.result(None));
        };
        self.hud_version += 1;
        if gesture.origin == self.working {
            self.restore_selection(&gesture.selection_before);
            return Ok(self.result(None));
        }
        let back: Vec<_> = gesture
            .renamed
            .iter()
            .map(|(origin, working)| (working.clone(), origin.clone()))
            .collect();
        let parked = std::mem::replace(&mut self.frame, gesture.frame);
        let restored = self.install_move(Arc::clone(&gesture.origin), &back);
        if restored.is_err() {
            self.frame = parked;
        }
        match restored {
            Ok(transition) => {
                self.restore_selection(&gesture.selection_before);
                Ok(self.result(Some(transition)))
            }
            Err(error) => {
                // The draft stays open. Keep the way back to the first position.
                self.remember(gesture.origin, gesture.selection_before);
                Err(error)
            }
        }
    }

    /// Take the last change back, or make the last one taken back again. A
    /// step that still has the film as it was puts those files back. One that
    /// has outlived a change from outside makes its edits on the text as it
    /// is now, which leaves what was written from outside.
    fn step_history(&mut self, direction: Direction) -> Result<EditResult, EditorError> {
        self.reset_viewport_input();
        let Some(step) = self.history.take(direction) else {
            return Ok(self.result(None));
        };
        let (document, selection) = match step {
            Step::Selection(selection) => {
                self.restore_selection(&selection.before);
                self.history
                    .complete(direction, Step::Selection(selection.reversed()));
                self.hud_version += 1;
                return Ok(self.result(None));
            }
            Step::Document(document, selection) => (document, selection),
        };
        let draft = if let Some(files) = &document.files {
            let mut draft = Arc::clone(files);
            for (file, text) in &self.brought {
                if !draft.contains_key(file) {
                    Arc::make_mut(&mut draft).insert(file.clone(), Arc::clone(text));
                }
            }
            draft
        } else if !document.markers.is_empty() {
            let mut files = Drafts::clone(&self.working);
            for marker in document.markers.iter().rev() {
                marker
                    .apply_undo(&mut files)
                    .map_err(|reason| self.lost_history_step(format!("{reason:#}")))?;
            }
            Arc::new(files)
        } else {
            return Ok(self.result(None));
        };
        let previous = Arc::clone(&self.working);
        let transition = if document.replaces_preview() {
            self.install_edit(draft)
                .map(|(picture, change)| (Some(picture), change))
        } else {
            self.install_marker_metadata(draft)
                .map(|change| (None, change))
        };
        let transition = match transition {
            Ok(transition) => transition,
            Err(error) => {
                self.history
                    .retry(direction, Step::Document(document, selection));
                return Err(error);
            }
        };
        let reverse = DocumentStep {
            files: document.files.is_some().then_some(previous),
            markers: document
                .markers
                .into_iter()
                .rev()
                .map(markers::MarkerEdit::reversed)
                .collect(),
        };
        self.restore_selection(&selection.before);
        self.history
            .complete(direction, Step::Document(reverse, selection.reversed()));
        Ok(self.result_with_change(transition.0, transition.1))
    }

    fn lost_history_step(&mut self, reason: String) -> EditorError {
        self.hud_version += 1;
        EditorError::new(
            "stepLost",
            format!("this step cannot be made on the film as it is now: {reason}"),
        )
    }

    fn save(&mut self) -> Result<EditorState, EditorError> {
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        if !self.dirty() {
            return Ok(self.state());
        }
        // Write each file that changed, and no other. The working edit may
        // read files the saved one did not: what a drop brought in.
        let mut inputs = self.saved_inputs.clone();
        inputs.adopt(&self.viewer.snapshot.inputs);
        let mut saved = Drafts::clone(&self.saved);
        let mut failure = None;
        for (file, bytes) in self.working.iter() {
            let written = match self.saved.get(file) {
                Some(baseline) if bytes == baseline => continue,
                Some(baseline) => {
                    crate::project::storage::write_document(file, baseline, bytes, || {
                        inputs.check()
                    })
                }
                // A file the edit created. One already there with other bytes is not ours.
                None => match fs::read(file) {
                    Ok(there) if there == **bytes => Ok(()),
                    Ok(_) => Err(anyhow::anyhow!(
                        "{} already exists; the edit would create it",
                        file.display()
                    )),
                    Err(_) => inputs
                        .check()
                        .and_then(|()| crate::project::storage::create_document(file, bytes)),
                },
            };
            if let Err(error) = written {
                failure = Some(error);
                break;
            }
            inputs.written(file);
            saved.insert(file.clone(), Arc::clone(bytes));
        }
        // A file an undone edit had created stays on disk and leaves the edit.
        if failure.is_none() {
            saved.retain(|file, _| self.working.contains_key(file));
        }
        // What was written is the baseline from here on, also when a later file failed.
        if *self.saved != saved {
            self.saved = Arc::new(saved);
            self.saved_inputs = inputs;
            self.watch.accepted(&self.saved_inputs);
        }
        if let Some(error) = failure {
            return if self.check_disk().is_err() {
                Err(self.disk_conflict())
            } else {
                Err(EditorError::operation(error))
            };
        }
        if self.check_disk().is_err() {
            return Err(self.disk_conflict());
        }
        self.conflict = false;
        self.hud_version += 1;
        Ok(self.state())
    }

    /// Read a replacement before giving up the working edit. The sidecar
    /// polls the new transport while the accepted revision stays usable.
    pub fn begin_reload(
        &mut self,
        revision: u64,
        discard: bool,
    ) -> Result<EditorReload, EditorError> {
        self.check_revision(revision)?;
        let disk_changed = self.check_disk().is_err();
        let retain_history = self.saving == Saving::Auto && disk_changed && !discard;
        if !retain_history && self.dirty() && !discard && disk_changed {
            return Err(self.disk_conflict());
        }
        let disk = if disk_changed || (discard && self.dirty()) {
            let load = || -> anyhow::Result<_> {
                let pending = self.viewer.begin_reopen(&self.path, Some(self.frame))?;
                let bytes = read_texts(&self.path, &pending.next.snapshot, &Drafts::new())?;
                Ok((pending, Arc::new(bytes)))
            };
            Some(load().map_err(|error| self.reject(error))?)
        } else {
            None
        };
        Ok(EditorReload {
            revision,
            disk,
            retain_history,
        })
    }

    fn reload(&mut self, discard: bool) -> Result<EditResult, EditorError> {
        let mut reload = self.begin_reload(self.viewer.snapshot.revision, discard)?;
        while !reload.is_ready() {
            thread::sleep(Duration::from_millis(1));
        }
        self.apply_reload(reload)
    }

    pub fn finish_reload(&mut self, reload: EditorReload) -> Result<EditorReply, EditorError> {
        let mut edit = self.apply_reload(reload)?;
        self.property_run = None;
        self.settle();
        edit.state = self.state();
        edit.into_reply()
    }

    fn apply_reload(&mut self, reload: EditorReload) -> Result<EditResult, EditorError> {
        self.check_revision(reload.revision)?;
        let Some((pending, bytes)) = reload.disk else {
            if self.viewer.snapshot.has_new_consent() {
                return self.paint_again();
            }
            return Ok(self.result(None));
        };
        let inputs = pending.next.snapshot.inputs.clone();
        let notice = (reload.retain_history && self.dirty())
            .then(|| "An unsaved edit was dropped because the project changed outside.".into());
        let transition = self
            .activate(pending, true)
            .map_err(|error| self.reject(error))?;
        self.saved = Arc::clone(&bytes);
        self.working = bytes;
        self.brought.clear();
        self.saved_inputs = inputs;
        self.watch.accepted(&self.saved_inputs);
        if reload.retain_history {
            self.retain_external_history();
        } else {
            self.history = History::default();
            self.placement_move = None;
        }
        self.conflict = false;
        self.rebind_text_edit();
        let mut result = self.result(Some(transition));
        result.notice = notice;
        Ok(result)
    }

    fn retain_external_history(&mut self) {
        let mut selection_before = self
            .placement_move
            .take()
            .map(|gesture| gesture.selection_before);
        // A copy of the film as it was would undo what came from outside.
        let mut history = std::mem::take(&mut self.history);
        history.retain_mut(|step| match step {
            Step::Selection(selection) => {
                selection.before.rebind(self);
                selection.after.rebind(self);
                !selection.before.same_selection(&selection.after)
            }
            Step::Document(step, selection) => {
                step.files = None;
                selection.before.rebind(self);
                selection.after.rebind(self);
                !step.markers.is_empty()
            }
        });
        self.history = history;
        if let Some(before) = &mut selection_before {
            before.rebind(self);
            self.restore_selection(before);
        }
    }

    /// Watch the files of a revision that wasn't accepted, so that repairing
    /// one of them is noticed.
    fn reject(&mut self, error: anyhow::Error) -> EditorError {
        self.watch.rejected(&error);
        EditorError::operation(error)
    }

    /// Take over what only the session knows, such as that shaders may run now.
    /// The files and the steps to undo stay as they are.
    fn paint_again(&mut self) -> Result<EditResult, EditorError> {
        let transition = self.install_edit(Arc::clone(&self.working))?;
        self.placement_move = None;
        self.rebind_text_edit();
        Ok(self.result(Some(transition)))
    }

    pub fn poll_changes(&mut self) -> Option<Result<Value, EditorError>> {
        self.watch.take_changed().then(|| {
            let mut result = self.reload(false)?;
            self.settle();
            result.state = self.state();
            encode(result)
        })
    }

    /// Sample the working edit using the accepted native renderer.
    pub fn render(&mut self, revision: u64, frame: u32) -> Result<Frame, EditorError> {
        self.check_revision(revision)?;
        self.frame_in_project(frame)?;
        self.viewer.seek(frame).map_err(EditorError::operation)?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(picture) = self.viewer.poll().map_err(EditorError::operation)? {
                return Ok(picture);
            }
            if Instant::now() >= deadline {
                return Err(EditorError::new(
                    "operationFailed",
                    "timed out waiting for the editor picture",
                ));
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn dispatch(&mut self, command: EditorCommand) -> Result<Value, EditorError> {
        self.dispatch_with_picture(command)
            .map(|reply| reply.result)
    }

    /// An edit's already validated parked picture accompanies its state and change.
    pub fn dispatch_with_picture(
        &mut self,
        command: EditorCommand,
    ) -> Result<EditorReply, EditorError> {
        let mut transition = None;
        let history_replay = matches!(
            command,
            EditorCommand::Undo { .. } | EditorCommand::Redo { .. }
        );
        let direct_hover = matches!(
            command,
            EditorCommand::SetHover { .. } | EditorCommand::ClearHover { .. }
        );
        // Inspection and presentation can run between two number-drag samples.
        // A different accepted action makes the current run its own undo step.
        let closes_property_run = !direct_hover
            && !matches!(
                command,
                EditorCommand::SetProperty { .. }
                    | EditorCommand::GetState
                    | EditorCommand::Inspect
                    | EditorCommand::Properties { .. }
                    | EditorCommand::LayerGeometry { .. }
                    | EditorCommand::HitTest { .. }
                    | EditorCommand::HandleAt { .. }
                    | EditorCommand::HoverAt { .. }
                    | EditorCommand::ViewportInput {
                        input: viewport::Input::Hover { .. } | viewport::Input::Leave,
                        ..
                    }
                    | EditorCommand::ListMedia
                    | EditorCommand::LandMedia { .. }
                    | EditorCommand::Render { .. }
                    | EditorCommand::EditorPreview { .. }
            );
        if (closes_property_run || matches!(command, EditorCommand::SetProperty { .. }))
            && !matches!(
                command,
                EditorCommand::BeginTextEdit { .. }
                    | EditorCommand::TextEditInput { .. }
                    | EditorCommand::TextEditPoint { .. }
                    | EditorCommand::FinishTextEdit { .. }
                    | EditorCommand::Reload { .. }
                    | EditorCommand::Seek { .. }
            )
        {
            self.no_text_edit()?;
        }
        let mut result = self.dispatch_command(command, &mut transition)?;
        let ended_run = closes_property_run && self.property_run.take().is_some();
        // What the command finished is written before its reply says what is unwritten.
        let unwritten = (self.dirty(), self.unsaved.clone());
        if !direct_hover && (!history_replay || transition.is_some() || ended_run) {
            self.settle();
        }
        if unwritten != (self.dirty(), self.unsaved.clone()) {
            let state = encode(self.state())?;
            if let Some(held) = result.get_mut("state") {
                *held = state;
            } else if result.get("sessionId").is_some() {
                result = state;
            }
        }
        Ok(EditorReply { result, transition })
    }

    fn dispatch_command(
        &mut self,
        command: EditorCommand,
        transition: &mut Option<EditorTransition>,
    ) -> Result<Value, EditorError> {
        let mut finish_edit = |edit: EditResult| {
            let reply = edit.into_reply()?;
            *transition = reply.transition;
            Ok(reply.result)
        };
        match command {
            EditorCommand::GetState => encode(self.state()),
            EditorCommand::Inspect => encode(self.inspection()),
            EditorCommand::BeginTextEdit {
                revision,
                frame,
                layer,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.begin_text_edit(frame, layer)?)
            }
            EditorCommand::TextEditInput {
                revision,
                session,
                action,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.text_edit_input(session, action)?)
            }
            EditorCommand::TextEditPoint {
                revision,
                session,
                point,
                sequence,
                click_count,
                extend,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.text_edit_point(session, point, sequence, click_count, extend)?)
            }
            EditorCommand::FinishTextEdit {
                revision,
                session,
                commit,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.finish_text_edit(session, commit)?)
            }
            EditorCommand::Seek { frame } => {
                self.set_playhead(frame)?;
                encode(self.state())
            }
            EditorCommand::EnterScope { revision, scope } => {
                self.check_revision(revision)?;
                if scope != ROOT && self.inspection().placement(&scope).is_none() {
                    return Err(EditorError::new("invalidTarget", "unknown timeline scope"));
                }
                if scope != self.scope {
                    self.no_placement_move()?;
                    self.reset_viewport_input();
                    self.scope = scope;
                    self.selections.clear();
                    self.marquee = None;
                    self.hover = None;
                    self.hud_version += 1;
                }
                encode(self.state())
            }
            EditorCommand::HitTest {
                revision,
                frame,
                point,
                pixel,
            } => {
                self.check_revision(revision)?;
                screen_pixel(pixel)?;
                encode(self.point_hits(frame, point, geometry::PickOrder::All)?)
            }
            EditorCommand::SelectAt {
                revision,
                frame,
                point,
                pixel,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                screen_pixel(pixel)?;
                self.reset_viewport_input();
                let before = self.selection_bookmark();
                self.select_at(frame, point)?;
                self.remember_selection(before);
                encode(self.state())
            }
            EditorCommand::HoverAt {
                revision,
                frame,
                point,
                pixel,
            } => {
                self.check_revision(revision)?;
                self.hover_at(frame, point, pixel)?;
                encode(self.state())
            }
            EditorCommand::SetHover {
                revision,
                frame,
                layer,
            } => {
                self.check_revision(revision)?;
                self.frame_in_project(frame)?;
                if !geometry::layer_exists(self.project(), self.inspection(), &layer) {
                    return Err(EditorError::new("invalidTarget", "unknown hover layer"));
                }
                self.set_direct_hover(Some((frame, layer)));
                encode(self.state())
            }
            EditorCommand::ClearHover { revision } => {
                self.check_revision(revision)?;
                self.set_direct_hover(None);
                encode(self.state())
            }
            EditorCommand::ViewportInput {
                revision,
                frame,
                input,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.viewport_input(revision, frame, input)?)
            }
            EditorCommand::BeginMarquee {
                revision,
                frame,
                point,
                threshold,
                pixel,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                self.reset_viewport_input();
                self.begin_marquee(frame, point, threshold, pixel)?;
                encode(self.state())
            }
            EditorCommand::UpdateMarquee { revision, point } => {
                self.check_revision(revision)?;
                self.update_marquee(point)?;
                encode(self.state())
            }
            EditorCommand::FinishMarquee { revision, point } => {
                self.check_revision(revision)?;
                let before = self.selection_bookmark();
                self.finish_marquee(point)?;
                self.remember_selection(before);
                encode(self.state())
            }
            EditorCommand::CancelMarquee { revision } => {
                self.check_revision(revision)?;
                self.cancel_marquee();
                encode(self.state())
            }
            EditorCommand::LayerGeometry {
                revision,
                frame,
                layer,
            } => {
                self.check_revision(revision)?;
                encode(self.geometry(frame, &layer)?)
            }
            EditorCommand::Select {
                revision,
                target,
                targets,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                let mut chosen = match (target, targets) {
                    (Some(target), None) => vec![target],
                    (None, Some(targets)) => targets,
                    _ => {
                        return Err(EditorError::new(
                            "invalidRequest",
                            "select takes one target or a list of targets",
                        ));
                    }
                };
                if !chosen.iter().all(|target| self.valid_target(target)) {
                    return Err(EditorError::new(
                        "invalidTarget",
                        "unknown selection target",
                    ));
                }
                // The first mention of a target keeps its place.
                let mut seen = Vec::with_capacity(chosen.len());
                chosen.retain(|target| {
                    let fresh = !seen.contains(target);
                    if fresh {
                        seen.push(target.clone());
                    }
                    fresh
                });
                self.reset_viewport_input();
                let before = self.selection_bookmark();
                self.change_selection(chosen);
                self.remember_selection(before);
                encode(self.state())
            }
            EditorCommand::ClearSelection => {
                self.no_placement_move()?;
                self.reset_viewport_input();
                let before = self.selection_bookmark();
                self.change_selection(vec![]);
                self.remember_selection(before);
                encode(self.state())
            }
            EditorCommand::SetTrackEnabled {
                revision,
                scope,
                track,
                enabled,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.toggle_track(&scope, &track, enabled)?)
            }
            EditorCommand::AddMarker {
                revision,
                scope,
                occurrence,
                marker_id,
                span,
                label,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.add_marker(
                    &scope,
                    occurrence.as_deref(),
                    marker_id,
                    span,
                    label,
                )?)
            }
            EditorCommand::SetMarker {
                revision,
                file,
                marker_id,
                span,
                label,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.set_marker(file, marker_id, span, label)?)
            }
            EditorCommand::MovePlacement {
                revision,
                occurrence,
                start,
                index,
                end,
                edge,
                mode,
                track,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                let to = MoveTo::new(start, index, end)?;
                finish_edit(self.move_placement(&occurrence, to, edge, mode, track)?)
            }
            EditorCommand::BeginPlacementMove {
                revision,
                occurrence,
                edge,
                mode,
            } => {
                self.check_revision(revision)?;
                encode(self.begin_placement_move(occurrence, edge, mode)?)
            }
            EditorCommand::UpdatePlacementMove {
                revision,
                start,
                index,
                end,
                track,
            } => {
                self.check_revision(revision)?;
                let to = MoveTo::new(start, index, end)?;
                finish_edit(self.update_placement_move(to, track)?)
            }
            EditorCommand::FinishPlacementMove { revision } => {
                self.check_revision(revision)?;
                encode(self.finish_placement_move()?)
            }
            EditorCommand::CancelPlacementMove { revision } => {
                self.check_revision(revision)?;
                finish_edit(self.cancel_placement_move()?)
            }
            EditorCommand::SetResizeMode { revision, mode } => {
                self.check_revision(revision)?;
                if self.resize_mode != mode {
                    self.reset_viewport_input();
                    self.resize_mode = mode;
                    self.hud_version += 1;
                }
                encode(self.state())
            }
            EditorCommand::SetPointTool { revision, tool } => {
                self.check_revision(revision)?;
                if self.point_tool != tool {
                    self.reset_viewport_input();
                    self.point_tool = tool;
                    self.hud_version += 1;
                }
                encode(self.state())
            }
            EditorCommand::CenterPivot { revision } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.center_pivot()?)
            }
            EditorCommand::SetGeometryAnchor { revision, anchor } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.set_geometry_anchor(anchor)?)
            }
            EditorCommand::HandleAt {
                revision,
                frame,
                point,
                pixel,
            } => {
                self.check_revision(revision)?;
                encode(json!({ "handle": self.handle_at(frame, point, pixel)? }))
            }
            EditorCommand::BeginTransform {
                revision,
                frame,
                point,
                pixel,
            } => {
                self.check_revision(revision)?;
                encode(self.begin_transform(frame, point, pixel)?)
            }
            EditorCommand::UpdateTransform {
                revision,
                point,
                constrain,
            } => {
                self.check_revision(revision)?;
                self.update_transform(point, constrain)?;
                finish_edit(self.result(None))
            }
            EditorCommand::FinishTransform { revision } => {
                self.check_revision(revision)?;
                finish_edit(self.finish_transform()?)
            }
            EditorCommand::CancelTransform { revision } => {
                self.check_revision(revision)?;
                finish_edit(self.cancel_transform()?)
            }
            EditorCommand::TransformLayer {
                revision,
                frame,
                layer,
                matrix,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.transform_layer(
                    frame,
                    &layer,
                    transform::Affine::from_rows(matrix),
                )?)
            }
            EditorCommand::NudgeSelection {
                revision,
                frame,
                delta,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.nudge_selection(frame, delta)?)
            }
            EditorCommand::Properties {
                revision,
                layer,
                frame,
            } => {
                self.check_revision(revision)?;
                encode(self.properties(layer, frame.unwrap_or(self.frame))?)
            }
            EditorCommand::SetProperty {
                revision,
                layer,
                property,
                value,
                continues,
                frame,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                let frame = frame.unwrap_or(self.frame);
                finish_edit(self.set_property(layer, &property, &value, continues, frame)?)
            }
            EditorCommand::SetNcfAttribute {
                revision,
                occurrence,
                elements,
                attribute,
                value,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.set_ncf_attribute(&occurrence, &elements, &attribute, &value)?)
            }
            EditorCommand::EndRun { revision } => {
                self.check_revision(revision)?;
                encode(self.state())
            }
            EditorCommand::SetKeyed {
                revision,
                layer,
                property,
                keyed,
                frame,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.set_keyed(layer, &property, keyed, frame.unwrap_or(self.frame))?)
            }
            EditorCommand::MoveKey {
                revision,
                layer,
                property,
                frame,
                to,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.move_key(layer, &property, frame, to)?)
            }
            EditorCommand::RemoveKey {
                revision,
                layer,
                property,
                frame,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.remove_key(layer, &property, frame)?)
            }
            EditorCommand::SetEasing {
                revision,
                layer,
                property,
                frame,
                easing,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.set_easing(layer, &property, frame, &easing)?)
            }
            EditorCommand::ListMedia => encode(json!({ "items": self.list_media()? })),
            EditorCommand::ImportMedia { files, link } => {
                encode(json!({ "sources": self.import_media(&files, link)? }))
            }
            EditorCommand::LandMedia { revision, drop } => {
                self.check_revision(revision)?;
                encode(self.landing(&drop)?)
            }
            EditorCommand::PlaceMedia { revision, drop } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.place_media(&drop)?)
            }
            EditorCommand::Remove {
                revision,
                targets,
                close,
                attached,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.remove(targets, close, attached)?)
            }
            EditorCommand::RenameTimeline {
                revision,
                scope,
                name,
            } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.rename_timeline(scope.as_deref().unwrap_or(ROOT), &name)?)
            }
            EditorCommand::Undo { revision } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.step_history(Direction::Undo)?)
            }
            EditorCommand::Redo { revision } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                finish_edit(self.step_history(Direction::Redo)?)
            }
            EditorCommand::Save { revision } => {
                self.check_revision(revision)?;
                self.no_placement_move()?;
                encode(self.save()?)
            }
            EditorCommand::Reload {
                revision,
                discard_changes,
            } => {
                self.check_revision(revision)?;
                finish_edit(self.reload(discard_changes)?)
            }
            EditorCommand::Render {
                revision,
                frame,
                points,
            } => {
                self.check_picture_points(&points)?;
                let picture = self.render(revision, frame)?;
                Ok(picture_sample(&picture, &points))
            }
            EditorCommand::EditorPreview {
                revision,
                frame,
                gesture,
                sequence,
                points,
            } => {
                self.check_picture_points(&points)?;
                self.check_revision(revision)?;
                let (sequence, picture) =
                    self.wait_artwork_preview(revision, frame, gesture, sequence)?;
                let mut sample = picture_sample(&picture, &points);
                sample["sequence"] = json!(sequence);
                Ok(sample)
            }
        }
    }

    fn check_picture_points(&self, points: &[[u32; 2]]) -> Result<(), EditorError> {
        let [width, height] = self.project().size;
        if points.len() > 64 || points.iter().any(|&[x, y]| x >= width || y >= height) {
            return Err(EditorError::new(
                "invalidPoint",
                "request up to 64 in-bounds output pixels",
            ));
        }
        Ok(())
    }
}

fn picture_sample(picture: &Frame, points: &[[u32; 2]]) -> Value {
    let [width, _] = picture.size;
    let pixels = points
        .iter()
        .map(|&[x, y]| {
            let offset = (y as usize * width as usize + x as usize) * 4;
            &picture.rgba[offset..offset + 4]
        })
        .collect::<Vec<_>>();
    json!({
        "revision": picture.trace.revision, "frame": picture.trace.request.timeline_frame,
        "size": picture.size, "pixels": pixels, "trace": picture.trace,
    })
}

fn encode(value: impl Serialize) -> Result<Value, EditorError> {
    serde_json::to_value(value).map_err(|error| EditorError::operation(error.into()))
}
