# Native editor session

The current NCF editor opens a composition or standalone scene and supports
timeline edits, point and marquee selection, canvas transforms and literal
text editing, inspector scalar keys, source attribute edits and drawable removal. [NCF capabilities and editor work](../wg/ncf-authoring.md)

One session owns the working project, playhead, scope, selection, HUD and history. A client submits input or a typed edit and presents the result. The CLI and native sidecar share the same Rust commands.

## Addressing and state

An open session supplies a session ID, document revision and HUD version. An accepted edit advances the document revision. Seeking or selecting can advance the HUD version independently. A revision is meaningful within its session. Commands that depend on document content name the expected revision. A client picking from a displayed picture supplies the revision and frame of that picture. A request for a stale document receives a structured error.

A layer reference contains the concrete placement path and an array of zero-based authored child indexes. Two uses of the same definition have distinct occurrence paths. Both resolve to the same definition file. The selected track and placement point to the index that states them. Layer references are revision-scoped. Retain selection on reload only when the target still identifies the same authored layer unambiguously. A structural edit can clear selection.

The session returns the active scope, playhead, selection, track states, HUD geometry, a placement move in progress, whether it writes as it goes, dirty and conflict flags, and undo and redo availability. The `undoReplacesPreview` and `redoReplacesPreview` flags tell a host whether replaying the next step needs a new parked picture. Selection and marker-only steps keep the current preview. Rust resolves semantic selection and geometry. A presenter supplies pointer coordinates and measured viewport information as needed and paints the returned HUD. The first CLI accepts composition coordinates directly, in pixels from the top left of the output.

## Control API

Run `just host-native` from `runtime/`, then open a control pipe with `target/debug/nothing editor PROJECT`. Send one JSON line with an integer `id` and an `op` per request. Replies echo the ID and carry `result` or an `error` with `code` and `message`. The pipe owns one session until EOF. If you trust the project, `--allow-shaders` lets its shaders run. [Consent](host-protocol.md#shaders-need-consent)

An edit result can carry `feedback` for a recognized interaction the session declines. A rejection carries `kind: "rejection"`, a stable `code`, and a user-facing `message`. The reply includes the current state and has no document change for a rejected edit. Feedback belongs to that reply and is absent from later state queries. Hosts decide where and for how long to show it. Request failures continue to use the structured `error` reply.

```sh
printf '%s\n' '{"id":1,"op":"getState"}' '{"id":2,"op":"inspect"}' \
  | target/debug/nothing editor examples/route-card
```

| Operation | Arguments and result |
| --- | --- |
| `getState` | Return the session state, including `sessionId`, `revision`, `hudVersion`, `frame`, `scope`, `selection`, `selectionSource`, `hud` and the tracks in scope. |
| `inspect` | Return the working revision's placements, shared definitions, and `fontReport` with the authored uses of each missing family. |
| `seek` | Set the playhead to a project `frame`. Return state. |
| `enterScope` | Supply `revision` and `scope`. Use `root` or the occurrence of a placed composition. Return state. |
| `hitTest` | Supply `revision`, `frame` and `point` as `[x,y]`. Return hits ordered front to back and report unsupported coverage when it can obstruct the answer. A clear point over exposed implicit shot footage returns its `fallbackPlacement`. A pointer can send `pixel`, the size of one screen pixel in picture pixels, with its point, here and with `selectAt`, `hoverAt` and `beginMarquee`. It gives handles their reach. Layers are hit [exactly](#how-near-a-pointer-has-to-come). |
| `selectAt` | Use the hit test arguments to select the frontmost known layer or the fallback shot placement. A clear miss clears selection. Uncertain coverage ahead of every hit returns `indeterminateHit`. |
| `hoverAt`, `setHover`, `clearHover` | `hoverAt` supplies a `revision`, `frame` and `point`. `setHover` supplies a `revision`, displayed `frame` and `layer` as `{occurrence,layers}`. `clearHover` supplies a `revision`. Each returns state with an optional `hover` layer reference. |
| `viewportInput` | Supply a displayed `revision`, `frame` and input `phase`. The session resolves selection, marquee and transform actions. Return `state` and any document `change`. [Viewport pointer input](#viewport-pointer-input) |
| `beginTextEdit`, `textEditInput`, `textEditPoint`, `finishTextEdit` | Enter at a displayed `revision` and parked `frame`, optionally with a `layer`. Subsequent commands supply the current `revision` and text `session`. Send an `action`, a picture-space `point` with optional `extend`, `clickCount` and displayed `sequence`, or a boolean `commit`, respectively. Return state and any document change. [Editing plain text](#editing-plain-text) |
| `beginMarquee`, `updateMarquee`, `finishMarquee`, `cancelMarquee` | Begin at a revision, frame and point, with an optional drag `threshold` in picture pixels. Update and finish send the revision and point. A point outside the picture is taken at its nearest edge, so a drag may start beside the picture. Cancel sends the revision. Return state with the active `marquee` bounds and ordered `selections`. |
| `layerGeometry` | Supply `revision`, `frame` and `layer` as `{occurrence,layers}`. Return the sampled layer pose and visibility, and its `outline`: the part of its box that shows and the marks of its kind. |
| `select`, `clearSelection` | Select a checked `target` at the given `revision`, or clear it. A layer target has `kind: "layer"`, `occurrence` and `layers`. A placement has `kind: "placement"` and `occurrence`. A track has `kind: "track"`, `scope` and `track`. `targets` in place of `target` selects several in the order given, the primary first, and an empty list clears. A host uses it for what it found itself, such as the clips under a timeline marquee. |
| `setTrackEnabled` | Supply `revision`, `scope`, `track` and explicit `enabled`. The track is an overlay or a sound track of the film or of a placed composition. State lists each track in scope with `editable` and `enabled`. Return state and damage when the edit changes the document. |
| `renameTimeline` | Supply `revision` and `name`. Omit `scope` or pass `root` to rename the opened timeline. A composition occurrence selects its shared timeline. The edit changes the name on the composition line and enters history as one step. Return state and any document change. [Composition settings](../../timeline/spec/README.md#composition-settings) |
| `addMarker` | Supply `revision`, a timeline `scope` (`root` or a nested composition occurrence), a `span`, and optionally `label` and `markerId`. Omit `occurrence` for a ruler marker, or name a placement in the scope for a source-time marker. The editor selects the created marker and supplies an ID when a request leaves it blank. |
| `setMarker` | Supply `revision`, the marker's `file` and `markerId`, a replacement `span` and an optional `label`. Omitting the label clears it. The authoring owner stays the same. |
| `movePlacement` | Supply `revision`, an `occurrence` and one destination. An overlay or a sound slides to a `start` in the frames of the enclosing scope and keeps its length. It goes on `track` if one is named, and otherwise on its own track, or on the nearest free track of its kind where its own is taken. A V1 placement takes position `index` among the shots of its scope. With an `edge` of `"start"` or `"end"` the placement is edited there, and `mode` says how: `"trim"`, `"ripple"` or `"roll"`. An end edge takes an `end` and a start edge a `start`. An `end` alone implies the end edge, and no `mode` means a plain trim. Return state and damage as one history entry. |
| `beginPlacementMove`, `updatePlacementMove`, `finishPlacementMove`, `cancelPlacementMove` | Begin with a `revision` and `occurrence`. Add an `edge` of `"start"` or `"end"` and a `mode` of `"trim"`, `"ripple"` or `"roll"` to edit an edge. State then carries `placementMove` with its `kind`, its `edge`, the current `occurrence` and `track`, and `from` and an inclusive `range`. The kind is `slide`, `reorder`, `trim`, `ripple` or `roll`. A slide counts starts anywhere in the scope and a reorder counts positions among the shots. The others count the frame the edge is dragged to. Each update sends the current `revision` and a `start`, an `index` or an `end`, and for a slide an optional `track`. It installs the step and returns state and damage. Finish records the drag as one history entry. Cancel reinstalls the first position. |
| `handleAt` | Supply `revision`, `frame`, `point` and `pixel`. Return `handle` for the editable selection, or null. `hoverAt` reports the same in the state's `handle`. |
| `setPointTool` | Supply `revision` and optional `tool` (`pivot` or `geometryAnchor`). Omission returns to ordinary transform controls. Return state for the current selection. |
| `centerPivot`, `setGeometryAnchor` | Supply `revision` for the selected drawable. `setGeometryAnchor` also takes `anchor` as a pair of finite fractions. Return a single edit result with state and any document change. [Point controls](#pivot-and-geometry-registration-controls) |
| `beginTransform`, `updateTransform`, `finishTransform`, `cancelTransform` | Begin with a `revision`, `frame`, `point` and `pixel`. State then carries `transform`. Each update sends the starting `revision`, a `point` and an optional `constrain`. A gesture begun here uses exact pointer deltas. Update, finish and cancel return `state` and an optional document `change`. A changed finish publishes one revision and one history entry. [Moving, turning and scaling a selection](#moving-turning-and-scaling-a-selection) |
| `transformLayer` | Supply `revision`, `frame`, a `layer` and a `matrix`: a change in the pixels of the picture, as two affine rows. Apply it to the layer as one history entry. Return state and damage. |
| `nudgeSelection` | Supply `revision`, `frame`, and `delta` as `[x,y]` in picture pixels. Move the editable selection by that delta. Return state and damage as one history entry. |
| `properties` | Supply `revision` and optionally a `layer` and a `frame`. Return `layers`: for that layer, or for each selected layer, its `kind` and every property of that kind with what its file states. A keyed value is read at `frame`, or at the playhead. Also return that `frame` and the `easings` a key takes by name. A layer that is not written in an artwork file is left out. [Reading and setting a value](#reading-and-setting-a-value) |
| `setProperty` | Supply `revision`, a `layer`, a `property` by name and a `value`. Set it as one history entry. A keyed property takes the value as a key at `frame`, or at the playhead. With `continues`, the edit joins the run of changes to the same property before it, and the run is one entry. Return state and damage. |
| `setNcfAttribute` | Supply `revision`, an NCF `occurrence`, the owner's `elements` path, an `attribute` and a string `value`. Child indexes count element siblings from zero. An empty path addresses the `<scene>`. Editing `begin`, `dur` or `source-start` keeps its authored unit. The edited definition is shared by its uses. Return state and damage. |
| `endRun` | Supply `revision`. End the run of changes that `setProperty` with `continues` began, so the session writes what the run left. Return state. |
| `setKeyed` | Supply `revision`, a `layer`, a `property` and `keyed`. With `true` the property takes a key at `frame`, or at the playhead, and an adjacent key with the same value. With `false` it keeps the sampled value there and removes its track. Return state and damage. [Keying a value](#keying-a-value) |
| `moveKey` | Supply `revision`, a `layer`, a `property`, the `frame` of a key and the frame `to` move it to, both in frames of the film. A key that stands there is replaced. Return state and damage. |
| `removeKey` | Supply `revision`, a `layer`, a `property` and the `frame` of a key. If removal leaves one key, its value becomes the static base. Return state and damage. |
| `setEasing` | Supply `revision`, a `layer`, a `property`, the `frame` of a key and an `easing`: how the value goes from that key to the next. Return state and damage. |
| `listMedia` | Return `items`: the compositions, the artwork and the media under the opened folder. Each has a `source`, which is its path from that folder as a row names it, a `name`, a `kind` of `composition`, `artwork`, `movie`, `image` or `sound`, and where known its `frames`, its `size` and whether a movie has `sound`. [Bringing media in](#bringing-media-in) |
| `importMedia` | Supply `files` by their full paths. Copy each beside the film, or with `link` name it where it is. Return the `sources` they are listed at. Nothing in the film changes. |
| `landMedia` | Supply `revision` and a drop: a `source`, a `frame`, and the `track` or the `point` in the picture it was let go over. Optionally a `scope`, an `edit` of `insert` or `overwrite`, and a `length`. Return the `rows` the drop would add and the artwork file it `creates`. Nothing changes. |
| `placeMedia` | The same request. Add the rows as one history entry and select what was added. Return state and damage, with `placed` as `landMedia` reports it. |
| `remove` | Supply `revision` and optionally `targets`, a list of clips, layers and markers. Without it the selection is removed. With `close` the film after a removed shot moves up to it. With `attached`, an overlay or a sound that starts under a removed shot goes too. Remove them as one history entry and leave nothing selected. Return state and damage. [Removing clips and layers](#removing-clips-and-layers) |
| `undo`, `redo` | Supply `revision`. Replay one selection or document step. Return state and any document change. [Undo and redo](#undo-and-redo) |
| `save`, `reload` | Supply `revision`. A session writes each finished edit as it is made, so `save` has something to write only after a write that failed, or in a session opened to keep a draft. `reload` reads in a change from outside. It accepts `discardChanges: true` to discard a dirty draft explicitly. [Writing as it goes](#writing-as-it-goes-beside-another-writer) |
| `render` | Sample the accepted working document at `revision` and `frame`. Optional `points` request up to 64 in-bounds RGBA pixels for headless checks. Return the frame size, pixels and render trace. |
| `editorPreview` | Sample a tentative picture. Supply the `revision` and `frame`, plus the transform `gesture` or text `session` as `gesture` and a positive `sequence`. Return the requested or a newer completed sequence with the same picture fields as `render`. Like those of `render`, its pictures are finished, never drafts. Optional `points` use the same coordinates and limit. |

The CLI can emit `stateChanged` after an external save or conflict. The Electron harness runs `nothing-host --editor PROJECT`. It sends the same commands as the `command` field of a sidecar `editor` request. A picture-producing transition returns the new inspection and parked picture together. A marker-only transition returns the new inspection and keeps the current presentation. [Native host protocol](host-protocol.md)

- `hud` takes the displayed revision and frame and an optional `view`. The presenter draws the versioned transparent RGBA tile over the matching picture, at the returned origin. The origin is in view pixels when a view is supplied and in picture pixels otherwise. Keep the HUD separate from the exported film. [View coordinates](#the-view-an-outline-is-drawn-for)
- `media` takes a `source` from `listMedia`, a `frame` and a `width` of at most 1024 pixels. It returns the picture and its source length in `frames`, or `empty` for sound. Artwork uses its standalone preview extent on the film's frame grid, including animation-only scenes, when one exists. The default length of a dropped placement is independent of the preview extent. Movies and images keep their aspect ratio. Compositions and artwork use the film's aspect ratio. An overlay is drawn over grey squares. The preview uses an in-memory index and holds no edits. [Editor harness](../hosts/electron/README.md#try-the-editor)

## Geometry and HUD

Sample the same placement clock, content, transforms and camera as the painter. For NCF, `layerGeometry` returns the sampled layer pose, local bounds, and the box in picture coordinates.

Point queries traverse the active scopes front to back. NCF shapes use their fill and stroke geometry, and text uses shaped glyph outlines. A geometry, alpha or luminance mask can exclude a point from its owner's subtree. Marquee queries intersect geometry masks. Alpha and luminance coverage for a marquee remains open.

An image paint uses its host shape's hit area. A linked movie uses its prepared display bounds during the active sequence interval, with the authored transforms and applicable masks. A referenced NCF sequence hits as a single target in its parent. Clicking exposed timeline footage selects its placement after a clear point miss. Hover and marquee target authored layers.

The editor and render workers read the same accepted artwork, prepared media and bound font faces. A candidate replacement is prepared and validated before adoption. [NCF picking tests](../engine/tests/ncf_cutover.rs) · [Hit areas](../engine/src/render/ncf/pick.rs) · [Selection outlines](../engine/src/render/ncf/editor.rs)

### What the outline shows

The engine decides what is drawn for a layer, and a host presents the tile it rasterizes. `layerGeometry` returns the same description as `outline`, so a headless client can check it.

- **The box.** `showing` is the transformed layer box clipped to the picture viewport and expressed as a polygon in picture pixels. Mask extents for the NCF outline are tracked with contour and text baseline marks. [HUD follow-ups](../wg/todos/editor.md#ncf-baseline-parity)
- **Selected and hovered.** A selected layer shows its box and available transform handles. A hovered layer shows a lighter outline.
- **Size meter.** The selection shows one width × height label, in picture pixels, rounded to one decimal where needed. For one visible layer it measures the transformed lengths of the layer's own axes. Several visible selected layers use their combined picture-space bounds. During an active shared transform the meter follows the transformed shared box. The label sits just outside the edge that faces most directly down in the view. It follows that edge's angle with upright text and keeps its screen size as the host zooms. [Measurement and its tests](../engine/hud/src/size_meter.rs) · [Drawing and its tests](../engine/src/editor/hud.rs)
- **Precision cues.** An active alignment draws a red guide in picture space. Holding Option while hovering a different layer or open space in the frame shows the distances from the visible selection bounds to the hovered layer or picture frame, in picture pixels. These cues add no pointer targets. [Alignment](../engine/hud/src/snap.rs) · [Spacing](../engine/hud/src/measurement.rs)

[Outline drawing](../engine/src/editor/hud.rs) · [Window regression](../hosts/electron/test/electron-ncf.cjs)

### The view an outline is drawn for

A host may show the picture at any size and may show only part of it. The outline is drawn in the pixels of the host's surface, so a line is as wide and as sharp at every zoom while the film beneath it shows the pixels it has. The host owns zoom and pan. It sends the result with each `hud` request as `view`, and the session keeps none of it.

| Field | Meaning |
| --- | --- |
| `scale` | Surface pixels for one picture pixel. |
| `origin` | Where the picture's corner lands on the surface, as `[x, y]`. It may be negative when the picture is larger than the surface. |
| `size` | The surface in pixels, as `[width, height]`, at most 16384 on a side. The tile never leaves it, and a selection that is out of view returns no tile. |
| `density` | Surface pixels for one point of line width. It is two on a dense display and defaults to one. |

Line widths are in points and become whole surface pixels. The selected box uses a single one-point blue stroke. Detail marks use a one-point lighter blue stroke and hover uses two points in the lighter blue. The corners of a box and the ends of a baseline are snapped so a straight edge fills whole pixels. A contour is placed exactly. Visible corner grips are white eight-point squares with blue edges and follow the box's rotation. The size meter uses the same selection blue with white text. A view the engine cannot draw for is refused with `invalidRequest`.

A pointer command still reports `pixel` in the host's own pointer units, which are CSS pixels in a browser. A zoomed-in view therefore forgives fewer picture pixels. [Drawing and its tests](../engine/src/editor/hud.rs)

The presenter can reproject the last accepted tile on the same picture while a resize or zoom is being drawn. On a seek or edit, it can retain a compatible selection's tile briefly as visual feedback while requesting the HUD for the displayed picture. This provisional raster has no role in picking. An empty response clears the outline when it answers the current request for the current view. A reply for a superseded frame cannot replace the outline. [Presenter](../web/editor-kit/src/view/editor-hud.ts)

### How near a pointer has to come

NCF artwork uses exact point coverage. The hit list follows front-to-back
paint order and respects ancestor masks. `pixel` supplies the scale for HUD
controls. A click beside the picture clears selection.

The selected occurrence and its geometry produce the HUD at the current playhead. This also gives the live refresh viewer a way to draw a future layer cue in composition space. The existing occurrence damage report locates affected time ranges. Exact external layer attribution supplies a more specific target once the authoring diff can identify it.

`hoverAt` samples the frontmost supported hit and draws a lighter outline. With the direct marquee commands, release replaces selection with the eligible layers whose transformed regions intersect it. NCF marquee intersects the vector coverage of fills, strokes and glyphs, clipped through ancestor geometry masks. Layers under alpha or luminance masks are selectable by point. A point or marquee can select a referenced NCF sequence as one layer in its parent. Front-to-back order determines the primary selection. A release below the drag threshold performs a click. Cancel preserves the selection. The engine reports marquee bounds. The host draws the rectangle under the pointer across the whole preview.

`setHover` addresses an authored layer directly, including one covered by other artwork. The displayed frame may differ from the playhead. The HUD samples the layer at that frame and draws an outline when its geometry supports one. An already selected layer keeps its selection outline and clears the separate hover. The request leaves the current hover intact on `staleRevision`, `invalidFrame`, or `invalidTarget` for an unknown layer.

Picture pointer input and direct hover share one hover. A pointer leaving the picture clears hover when no viewport press holds the pointer. `clearHover`, accepted revisions, playhead changes and scope changes also clear it. `setHover` and `clearHover` leave an active viewport press, marquee, transform or text edit in control. Direct hover changes are limited to the HUD and its version.

### Viewport pointer input

The preview sends `viewportInput` events for the displayed revision and frame. Hit positions are in picture pixels. `pixel` is the size of one logical screen pixel in picture pixels. `travel` is the greatest distance from the press in logical screen pixels, including samples coalesced by the host. This preserves a drag even when the pointer crosses the threshold and returns to its origin before the next event is sent.

| Phase | Fields in addition to `revision` and `frame` |
| --- | --- |
| `hover` | `point`, `pixel`, optional `deep` and `alt` |
| `leave` | No additional fields |
| `down` | `pointer`, `point`, `pixel`, `time`, optional `shift`, `deep`, `alt` and `skipTextEdit` |
| `move` | `pointer`, `point`, `travel`, optional `shift`, `alt` and `samples` |
| `up` | `pointer`, `point`, `travel`, `time`, optional `shift`, `alt` and `samples` |
| `cancel` | `pointer` |

A double tap drills into a group or enters a selected plain text layer. A host without a text surface sends `skipTextEdit: true` to keep the selection behavior.

`pointer` identifies one press through its terminal event. `time` is a monotonic timestamp in milliseconds within the presenter. `shift` is Shift, `deep` is Command or Control, and `alt` is Option or Alt. The presenter can resend the last point when a modifier changes. `samples` contains up to 128 earlier `{point, shift?, alt?}` values in pointer order. The session evaluates them before the top-level point so rotation can cross a half-turn between replies. An active `viewportGesture` reports `pointer`, `kind` (`pending`, `marquee` or `transform`), `marqueeOnDrag` and `dragThreshold` for immediate rectangle feedback. The frame and revision stay pinned to the press. A changed release reports its new accepted revision.

- A resize or rotate handle claims the press immediately. A press that might be a tap or move resolves at release or at four screen pixels of travel. A new scene target selects on press. A tap within the selection narrows it on release, or toggles it with Shift. Dragging the body of an editable selection preserves the selection and moves it together.
- Scene hover and tap resolve the same authored target. The first tap into nested artwork selects its outer group. Later taps stay at the current focus depth where possible. A second tap on the same artwork within 350 milliseconds and four screen pixels steps one level inward. Command or Control resolves directly to the leaf when the press stays a tap. Shot fallback and unknown coverage follow the point-picking rules.
- Drag on empty space for a live marquee. Command or Control can start a marquee over artwork. Resize and rotation handles still take priority. Shift adds the current hits to the gesture-start selection, preserving its primary target. Escape restores the gesture-start selection. Release records the final selection as one history step.

[Internal interaction design](../engine/hud/README.md) · CLI regression (`b95c2ded:n4/engine/tests/editor_cli.rs`)

### Moving, turning and scaling a selection

The editor samples the same NCF local transform, ancestor transforms, camera
and attachment frame that place the drawable in the picture. It writes the
authored values of the changed transform fields. The authored pivot stays fixed.
[NCF transform](../../ncf/spec/spatial.md#local-to-parent) · [Gestures](../engine/src/editor/handles.rs)

Each effective member needs an active drawable with bounds and an invertible
pose at the requested frame. Rotate and Scale require static translation,
rotation, skew and scale. Group selections include their descendants. A
selection addressing overlapping branches of one definition through different
placements is ambiguous and has no shared controls.

**What the pointer holds.** Hit regions are measured in logical screen pixels, independently of the visible marks. A comfortable selection uses this priority:

| Where the pointer is | It holds | A drag |
| --- | --- | --- |
| Within seven screen pixels of a corner of the selection box | That corner | Scales both axes about the opposite corner |
| Within four screen pixels of a side | That side | Scales one axis about the opposite side |
| Inside the box | The selection | Moves it |
| Outside the box, within twenty-two screen pixels of a corner | A turn | Turns the selection about its pivot |

On a small selection, the body wins over overlapping corner regions and the sides keep a strip for resize. If either projected edge is shorter than 12 screen pixels, the perimeter controls are hidden and the body remains movable. The handle carries the `angle` it is pulled along on screen, so a host can choose a cursor. The engine draws a square at each available corner. Side and rotation hits are virtual. [Control layout](../engine/hud/src/controls.rs)

`beginTransform` takes a handle of the selection first. Otherwise it selects what is under the pointer, as `selectAt` does, and holds that layer to be moved. Where nothing can be held, the selection has still followed the pointer and the state has no `transform`. A host then draws its rectangle.

**What a step computes.** Every step starts from the values at press time. Returning to the same pose leaves the draft byte-for-byte as it was.

- A move is a translation by the pointer's travel.
- A single layer turns about its authored pivot and scales along its own axes. Several layers start from one picture-aligned envelope with a rotation pivot at its center. The members' outlines remain visible as they move with the envelope. The picture-aligned envelope is fitted again when the gesture ends.
- Resize keeps the opposite side or corner anchored. With Option on a viewport drag, the box center stays anchored. Pulling through the anchor can mirror an axis. The editor holds the last representable shared pose near singular scales.
- With Shift or `constrain`, a move keeps to its longer axis, a turn ends on a multiple of fifteen degrees, and a side or corner scales both axes alike.
- Viewport drags use press-time frame and neighbor bounds for snap alignment.
  Guides stay in picture coordinates. Direct transform commands use exact
  pointer deltas.
- Nudges apply a picture-space delta. In a focused Electron preview, arrows
  nudge by one picture pixel and Shift-arrows by ten.

Every member receives the same change in picture pixels under its own parent. The new local matrix is `M′ = P⁻¹ · G · P · M`. The adapter reads values back from `M′` using the values from before the gesture. An uneven parent scale can require writing a `skew`.

For static transforms the source patch changes only the affected scalar attributes. Existing
attributes keep their quote style. All occurrences sample the updated
definition on their own clocks, and their timeline rows keep their authored
values.

**Moving keyed translation.** A HUD body drag of one drawable with keyed
translation writes at the playhead. Map the picture delta into the parent's
or attachment's axes at the held sample. Update each changed keyed axis at
the exact source time. An existing key keeps its address spelling and easing.
An inserted key follows the inspector's scalar key rules. For a changed axis
with a static value, create a local track with its original value at the
adjacent film frames and the new value at the playhead. Axes with no change
require no source write. For the last frame of a standalone scene whose
duration comes from its keys, the new track ends on the playhead to preserve
the scene duration. Both axes commit together as one edit.

The keyed gesture needs a single editable occurrence of the source. Its
translation tracks must be active and unique per axis at the parked time,
with a single iteration. Reused artwork, a repeating track, and ambiguous
tracks leave this gesture unavailable. Timeline and inspector commands can
still address authored keys directly. [Native regressions](../engine/tests/ncf_properties.rs) · [Electron regression](../hosts/electron/test/electron-keyed-move.cjs)

**State for the host.** `transform` carries a session-scoped `gesture` and a `sequence` that starts at zero and advances on changed poses. It also carries `layer` (the first effective member), optional `layers` for a shared transform, and the `kind`, `edge` and `from` of the press. Its `matrix` projects the press-time box into picture pixels. The box's `anchor`, `held` and `scaleCenter` are in local box units. The turn `center` and the tentative `previewMatrix` are in picture coordinates. For a turn, `rotationStart` gives the starting angle in degrees for Shift increments. A presenter can lead move and rotation with the retained outline and cursor while
the compositor catches up. A resize keeps its last sharp tile until the native
HUD for an updated pose arrives. Grip sizes, line width and labels use the
current view density.

`transform.previewValues` is the complete set of values the current pose changes at the held frame. Each member carries a `layer` reference and a `values` map keyed by property name. Omitting it restores the display to accepted values. The inspector can overlay these values immediately on the accepted `properties` list. The list's property metadata and keys stay on the accepted revision. A changed `up` or `finishTransform` reply carries `transformValues` in the same shape for the exact terminal sample. So does the reply to `transformLayer`, `nudgeSelection`, `centerPivot` and `setGeometryAnchor`, for what the edit wrote. Cancel ends the overlay and reveals the accepted values.

While held, Rust samples the typed tentative pose for the HUD and picture.
The held transform publishes a new HUD version when the pose or guides change,
and increments its picture sequence when the pose changes. Coalesced input
submits the latest picture once per batch. The draft, artwork files, history,
and accepted revision stay fixed. `up` applies its terminal sample before committing. `finishTransform` commits the last direct update. A successful, changed commit publishes the exact parked picture and records all members as one undo step. Cancel drops the tentative pose and reveals the accepted picture. A new selection, playhead change or accepted external reload can end the gesture. Release checks the disk inputs before accepting the draft. If the input changed, release reports the conflict. [NCF editor regression](../engine/tests/ncf_cutover.rs)

### Boxed geometry controls

The viewer starts in Scale. The resize tool menu can switch one selected
rectangle, circle or ellipse to a geometry resize at the playhead or for the
whole shot. [NCF boxed geometry](../../ncf/spec/boxed-geometry.md)

| Edit | What the editor writes |
| --- | --- |
| Type Width on a rectangle | Write only `width`, on its geometry or its width key. The box grows about its sampled `anchor-u` and `anchor-v`. |
| Drag a geometry edge or corner | Change the local dimension or dimensions. At the parked frame, keep the opposite point at its press-time picture position throughout the drag. Solve any required drawable translation from the old and new geometry under the sampled transforms. |
| Scale | Change the drawable transform. The subtree scales with its strokes and attached artwork. |
| Slide the contour within the drawable | Write `offset-x` and `offset-y` on the geometry. A child located on the contour follows it. |
| Move an attached drawable | Change its translation in the attachment frame. To slide its attachment point on the host, edit the child's locator (`u`/`v`, `along` or `vertex`). |
| Edit the pivot coordinates | Write absolute local `pivot-x` and `pivot-y` in the inspector. |

A keyed gesture resolves the playhead to the property's exact local time.
Preview all affected fields together. Release commits the dimension or pivot
and its compensating translation as one undo step. Cancel discards them
together. A playhead edit preserves the preceding and following authored poses
of that occurrence, adding compensation keys when needed, and shows the
affected interval. Between those poses each track follows its own easing.
At the last frame of a standalone scene whose duration comes from its keys,
the edit keeps that frame as the last sample.
Whole-shot resize writes the selected static geometry and placement values.
Geometry resize handles leave shared artwork and edits with ambiguous time
scope to the inspector. An explicit property edit on shared artwork reaches
each occurrence that samples that property or key.

On a projected plane the dimensions still belong to the 2D primitive. Moving
the plane and moving the camera are separate operations. A two-axis drag maps
the pointer ray to the visible plane and then through the artwork's transforms
to local coordinates. Offer a drag only where the inverse for its controlled
axes is unique and well-conditioned. A single axis can qualify when a two-axis
drag cannot. Typed local dimensions remain editable at a singular projection.

**Center pivot** samples the current center once. When Nothing places a still with
known dimensions, it uses NCF's centered rectangle and places the drawable at
the displayed box's center. The NCF reader resolves omitted pivot coordinates
to drawable-local zero. `nothing init` writes a blank scene. [Rectangle registration](../../ncf/spec/boxed-geometry.md)

### Pivot and geometry registration controls

The session exposes optional `pointControls.pivot` and
`pointControls.geometryAnchor` with a sampled picture-space `point`,
`editable` capability, and optional disabled `reason`. The pivot is the
same point used by a turn. For multiple selection it is the shared rotation
center and has no source edit. Boxed geometry exposes its registration point
and sampled registration fractions as `anchor`. Both controls use the same
occurrence, time, and projection as the picture.

Selection shows a constant-screen-size pivot crosshair. The crosshair is
passive during ordinary Move. The session's `setPointTool` command chooses
`pivot`, `geometryAnchor`, or the ordinary transform tools when omitted.
Pivot mode gives the crosshair a pointer target. Geometry registration mode
also shows a distinct **Resize from** marker. Coincident points use one mark.

Dragging a pivot or applying `centerPivot` holds the sampled transform and
picture by adjusting the drawable's translation together with its pivot.
`setGeometryAnchor` changes the registration fractions and compensates the
geometry offset so the sampled contour holds. Later dimension edits grow
about the chosen registration. Edge resizing keeps its opposite-edge rule.
Numeric inspector fields still edit their named properties directly.

The session previews a pivot drag as a single tentative edit. Release applies
the terminal sample and commits one history step. Escape restores the
accepted edit state. A compound edit of animated properties uses the
occurrence's parked source time and preserves existing key addresses and
easing. When a compound edit cannot resolve its scope or pointer mapping,
the session can present a passive marker and reports an unavailable action.
The presenter routes pointer input, renders the returned HUD, and binds
its controls to these actions and capabilities.

### Editing plain text

Select a single NCF text layer with writable literal copy. Press Enter in the Electron preview or double-click the selected layer to edit. A host can send `beginTextEdit` for the current selection or an explicit layer. Entry selects the entire copy. The edit can leave an existing text layer empty.

Spans, animated copy, and text with separated literal ranges return `unsupportedCanvasText`. The attempted entry leaves the selection and source intact.

Inside text mode, consecutive completed taps within 500 ms and five CSS pixels cycle through the caret, word, visual line and entire copy. The next tap returns to the caret. Shift-click extends the range and starts a new sequence. A drag extends from its press point and clears the click sequence, including when it returns to the press point. `textEditPoint` takes the normalized click count from one to four, with one as the default.

An input `action` is an object with a `kind`. It can insert or paste `text`, delete by grapheme or word, move or extend a selection, select all, or undo and redo locally. IME actions are `compositionStart`, `compositionUpdate` with `text`, `compositionCommit` with `text`, and `compositionCancel`. Start captures the range the composition replaces. Updates change the displayed preedit. A terminal action either replaces the range once or restores the original selection.

`state.textEdit` carries the `session`, `sequence`, `layer`, draft `text`, `selectedText`, and `composing`. The `caret` and `preedit` are picture-space segments, and `selection` and `bounds` are picture-space quads. Selection-only changes advance `hudVersion` and reuse the picture sequence. A pointer sample stamped with an older text sequence leaves the selection alone. While held, the engine renders the draft using the bound project font and the same NCF shaping, wrapping and transforms as the accepted picture. Text attachments follow the draft layout. Ordinary renders and history use the accepted revision.

The viewer uses `bounds` to outline the text box on the matching draft picture. Transform knobs stay hidden during the edit.

In Electron, Escape, Command/Control-Enter and clicking outside finish the edit and commit after composition settles. While IME owns the keyboard, Escape goes to the input method. Other hosts finish with `commit: true`. A changed string writes one source-preserving copy edit and one undo step. An unchanged string or `commit: false` leaves the accepted bytes and document history alone. Validation errors keep the draft. After reload the draft can rebind when the same occurrence still resolves to byte-identical source at its parked frame. Otherwise the state marks it `detached` and keeps the buffer available for copying. Escape then closes the detached draft with `commit: false`.

### Bringing media in

A drop names what is brought in and where it was let go. The engine decides what that means, and a host draws it. [Rules](../engine/src/editor/media.rs) · [Row edits](../engine/src/project/rows.rs) · Headless tests (`b95c2ded:n4/engine/tests/editor_media.rs`)

**Copying files.** By default, an import from outside the film copies media into `assets/`. If a name is taken, the importer compares the bytes. It reuses a matching file or tries the next name, such as `take.wav`, `take-2.wav`, and `take-3.wav`. A file already inside the film folder keeps its path.

**What can be placed.** `listMedia` reads the opened folder six levels deep. It lists a folder with an index of the film's rate and size as a composition, a `.nothing` file as artwork, and a file with the extension of a movie, an image or a sound as that. The optional `thumbnail.nothing` file in the opened folder is excluded from the listing. A film can still reference it as artwork, and artwork with the same name in a subfolder appears in the list. A length comes from the container, so a decode can fall a frame short of it. A drop measures the file as the engine will read it and uses that.

**Where the kind sends it.** The kind of the thing decides the tracks it can go to, as it does in Final Cut Pro, Premiere and Resolve. The track it was let go over chooses among those.

| Kind | Over V1 | Over another picture track, or the picture | Over a sound track |
| --- | --- | --- | --- |
| Sound | A row on `A1` | A row on `A1` | A row on that track |
| Composition | A row on V1 | A row on V1 | A row on V1 |
| NCF scene | A row on V1 | A row on that track, or on `V2` | Refused |
| Movie in the shape of the film | A row on V1 that names the file | Artwork of its own on that track, or on `V2` | Its sound alone, on that track |
| Movie in another shape | Artwork of its own on V1 | The same, above V1 | Its sound alone |
| Image | Artwork of its own on V1 | The same, above V1 | Artwork of its own on `V2` |

A movie with sound adds a second row for the sound, on `A1` or the sound track it was let go over. The two rows are not tied together afterwards.

**Artwork of its own.** A still image, a movie above V1 or a movie whose
dimensions differ from the film creates a `.nothing` scene beside the index.
A still uses an image paint over its own rectangular geometry. A movie uses
a timed picture sequence and an audio row for a soundtrack, when present. The
sequence uses the indexed clip length, capped by any requested trim and by the
exact end of the picture. Its timeline row includes every frame whose start is
inside that interval, even when the interval ends partway through the last frame.
The media center lands on `point`, or at the canvas center without one.
A drop into the picture selects its drawable. A timeline drop selects its row.

**How a shot goes in.** `edit` applies to a row on V1.

- `insert`, the default, puts the shot at the nearest cut where the frame is inside a shot, and at the frame itself in a gap or after the last shot. Every row that starts there or later moves by the length of the shot, as a ripple moves them. A row that spans the cut on another track stays.
- `overwrite` puts the shot on the frame. A shot under it loses its end, loses its start with its in-point moved, is removed, or is split in two around it. No other track changes.

An overlay or a sound starts where the shot beside it lands, or on the frame without one. It never covers another: where its track is taken it lands on the nearest free one, as a slide does.

**Length.** A movie, a sound and a composition come in whole unless `length` is shorter. Artwork and an image last `length`, or five seconds, which is the default for a still in Premiere and Resolve.

**Scope and clock.** The rows go into the index of `scope`, a use of a composition, or of the scope the editor shows. `frame` counts on that index's clock. A path inside a new row or a new artwork file is written from the folder it is in.

**Import.** A file from outside the film is copied into `assets/` under the opened folder, so the folder stays one unit that can be moved. The same file brought in twice is one file, and another file of that name gets a number. With `link`, nothing is copied and the row names the file where it is. A file already under the opened folder is used in place, and an edit inside it is written to that file. Import is not part of the edit: undo does not remove the copy.

**New artwork files.** Auto-save writes the file with the drop. In manual-save mode, the file remains in the draft until `save`. Undo removes its row and drops any unwritten file from the draft. An already written file stays on disk.

### Removing clips and layers

One command takes clips and layers out as one edit. What it does to the film around a shot is the request's choice, because the editors differ, and a host maps its keys onto the two flags. [Command](../engine/src/editor/remove.rs) · [Row edit](../engine/src/project/rows.rs) · [NCF layer cut](../format/src/ncf.rs) · [Headless tests](../engine/tests/ncf_timeline.rs)

| Editor | Delete | With Shift, or Option in Premiere |
| --- | --- | --- |
| Final Cut Pro | Closes the gap, and connected clips go with their clip | Leaves a gap, and they stay over it |
| Premiere and Resolve | Leaves a gap | Closes the gap, and removes nothing on another track |

**A clip.** Its row leaves the index with the comment lines directly above it. A row inside a use of a composition leaves that composition's index, so it is gone from every use.

- With `close`, each row moves earlier by the length of every removed shot that ends at or before its start. An overlay or a sound that moves onto a taken track lands on a free one, as a ripple does. One that started under the removed shot keeps its film frames.
- With `attached`, an overlay or a sound that starts under a removed shot is removed too. This is the rule a ripple already uses for what belongs to a shot.
- An overlay or a sound goes alone. Neither flag changes that.

**A layer.** It is cut out of its artwork file with everything inside it, so it is gone from every use of that artwork. Where the element stands alone on its lines the lines go too, and every other byte stays. A group named together with one of its children goes once.

**The one layer of an overlay.** Artwork with no layers and no background shows nothing. Where a layer's removal would leave that and one row places the artwork, the row is removed in place of the layer. So Delete on a picture that was dropped on the viewer takes its clip away. Artwork placed more than once keeps its rows and loses the layer.

**Files.** An artwork file that the working edit created and never saved leaves the draft with its last row, so a drop followed by a delete leaves nothing to save. A file on disk stays, and is listed to be placed again.

**Afterwards.** Nothing is selected and the playhead stays, moved back only where the film got shorter. One undo restores everything the edit took.

**Refused.** The last row of an index, since a composition needs one. A track, which is switched off. A layer that is not written in an artwork file. A result the reader does not accept, such as a layer another one refers to. The film stays as it was.

### Reading and setting a value

The engine describes the properties of a drawable and its geometry, of a plane
and of a perspective camera. A host lists them and sends a value by name.
[Commands](../engine/src/editor/properties.rs) · [Native regression](../engine/tests/ncf_properties.rs)

| Property | Group | Unit | Owner | Default |
| --- | --- | --- | --- | --- |
| `translate-x`, `translate-y`, `pivot-x`, `pivot-y` | Transform | `px` | drawable | 0 |
| `rotate`, `skew-x` | Transform | `deg` | drawable | 0 |
| `scale-x`, `scale-y` | Transform | | drawable | 1 |
| `opacity`, from 0 to 1 | Appearance | | drawable | 1 |
| `u`, `v`, `along`, `vertex` | Attachment | | drawable that states them | none |
| `width`, `height` | Geometry | `px` | rectangle | none |
| `r` | Geometry | `px` | circle | none |
| `rx`, `ry` | Geometry | `px` | ellipse | none |
| `anchor-u`, `anchor-v` | Geometry | | rectangle, circle, ellipse | 0.5 |
| `offset-x`, `offset-y` | Geometry | `px` | rectangle, circle, ellipse | 0 |
| `copy` | Text | | text | empty |
| `translate-x`, `translate-y`, `translate-z` | Transform | | plane | 0 |
| `rotate-x`, `rotate-y`, `rotate` | Transform | `deg` | plane | 0 |
| `position-x`, `position-y`, `position-z` | Transform | | camera | the middle of the scene for x and y, 1000 for z |
| `rotate-x`, `rotate-y`, `roll` | Transform | `deg` | camera | 0 |
| `clip-near`, `clip-far` | Optics | | camera | 0.1, 100000 |
| `focal-length-mm`, `sensor-width-mm` | Optics | `mm` | camera | 50, 36 |
| `f-stop`, `focus-distance` | Optics | | camera | 0, 1000 |

**What `properties` returns.** Each property has its `name`, the `group` a pane lists it under, its `type`, which is `text` for `copy` and `number` for all others, its `default`, which is `null` where the file has to state the value, and where they apply a `range`, a `unit`, `lines` for a text that may break, and whether it is `keyable`. The properties of a group come together. Its `state` says what the file holds:

| `state` | The file | `value` | Can be set |
| --- | --- | --- | --- |
| `written` | states the value | that value | yes |
| `default` | states none | the default | yes, which writes it |
| `keyed` | changes it over time, through `keys` | the value at the frame asked for | yes, as a key at that frame |
| `held` | cannot be read or set here, and `reason` says why | none | no |

The inspector sets scalar keys on a single NCF track. A property with
overlapping tracks or structured copy explains why it is held. Canvas
transforms write static pose fields.

**What `setProperty` refuses.** The revision stays in each case.

| Code | When |
| --- | --- |
| `unknownProperty` | No property has the name, or the layer's kind does not have it |
| `invalidValue` | The value is of another type or out of range |
| `notEditable` | The value is `held`, the layer is not written in an artwork file, or the value is `keyed` and the layer does not show at the frame |
| `invalidTarget` | The layer is not in the working revision |

Writing the same static value or the same value on an existing key leaves the source unchanged. Writing an interpolated value between keys adds a key at that instant.

**A run.** A number that is dragged passes many values. Each is sent with `continues`. The first starts a run and the next ones join it while they name the same layer and property and no other edit has come between. The run is one history entry. A step that returns to the value the run began with restores the text as it was then and leaves no entry, which is how a host cancels a drag. A host ends the run with `endRun` when the pointer is let go. Until then the run is in the hand and is not written.

**What a host draws.** One field for each type, and nothing for a kind of layer: a number is typed, or dragged sideways as Premiere, Resolve and Figma change one, and a text is typed. The kit also has fields for a pair, a colour and a choice, but no property has one of these types today. The pane omits properties marked `canvasEditable` at the requested frame. For plain copy this means the canvas handles text editing while the layer is available there. The pane preserves its held reason or the editable fallback when the canvas is unavailable. The kit's pane shows the number under the pointer at once and sends it as a step of a run, with one step on its way and the newest waiting behind it. The picture follows the engine. [Pane](../web/editor-kit/src/view/properties-pane.ts) · [Fields](../web/editor-kit/src/view/property-fields.ts)

**Who reads the file.** The editor finds the attribute of a property, or the copy of a `<text>`, in the scene itself. [Properties of NCF](../engine/src/editor/ncf.rs) It writes a change through the format, which replaces that value and leaves every other byte. The gestures and `remove` go the same way. [NCF source edits](../format/src/ncf.rs)

### Keying a value

The inspector shows a keyframe diamond for supported scalar properties. The
first click creates a frozen NCF track with equal keys on the playhead and an
adjacent frame. An NCF track requires two distinct instants. Nothing prefers the
next visible frame and uses the previous visible frame at the end of a cut
when available. A one-frame standalone scene gains a second sample. Untimed
scenes adopt the project rate when their first track is written.
[NCF animation](../../ncf/spec/animation.md) · [Electron regression](../hosts/electron/test/electron-keys.cjs)

Clicking a hollow diamond adds a key at the sampled value. Clicking a filled
diamond removes that key. When removal leaves one key, its value becomes the
static base. Option-click removes the track and keeps the value at the
playhead. Edits participate in undo and save through the normal project boundary.

The kernel maps the chosen placement's project frame through its in-point
and internal sequence offsets to the exact local instant. A sequence's own
properties use its parent clock within its cut. Existing frame or seconds
addresses keep their units. The current inspector exposes keys that
land on the project's frame grid. It samples and preserves keys between
frames. Moving an authored frame key requires an integer destination in its
own clock. Properties with overlapping tracks stay held in the inspector.
The native sampler supplies `outgoingKeyFrame` for easing edits when the
active segment begins at an editable frame. A repeated segment points to
its original key. The easing control is hidden when the segment's start
falls between project frames.

Numeric edits on a keyed field write at the playhead. An existing key keeps
its easing. A new key inherits the preceding segment's easing when
available. A key's outgoing segment supports hold, linear, and the supported
spline easings. The last key has no outgoing segment. NCF's base, repeat,
freeze and release rules govern sampling.

## History and writeback

An index owns the track edit. `track V2 off` after the header hides the overlays of that track in that composition, and `track A1 off` leaves the sounds of that track out of the mix. Each switched track has a line of its own. Absence means enabled, and `track V2 on` enables it explicitly. The lane stays available for timeline selection, isolated thumbnails and waveforms. The shared frame planner and the mix omit its contribution to picture, picking, playback and export. A composition placed inside keeps its own switches. The switch is authored and saved, as a track's eye and mute are in Premiere and Resolve. V1 has no switch, and a monitor-only solo is not built.

A slide rewrites the interval of one overlay or sound row and keeps the rest of its text. `[0,56) V2 transmission` moved to frame 8 becomes `[8,64) V2 transmission`. When time-first order moves the row, it follows the last sibling that starts no later. Comment lines directly above it move with it. Its artwork and animation follow its placement clock. An overlap on a specified track is rejected and leaves the accepted revision intact. An occurrence path includes the start, so the reply carries the new address and selection or scope follows it.

A trim rewrites the end of one V2 or A1 row. Its start, address and artwork clock stay, so the frames it keeps are unchanged and only the tail between the two ends is damaged. During a drag each accepted end parks the playhead on the last frame the placement keeps, and the reply carries that picture. A cancel restores the playhead. A shorter placement cuts the timed layers of its artwork, as a trim does in Final Cut Pro and Blender, and `nothing check` lists them as warnings. The range of a sound stops where its source ends. A `<video>` layer inside the artwork must still fit, so the reader rejects an end before it.

A reorder moves a V1 placement among the shots of its scope. The shots and the gaps between them are laid out again in their new order and each keeps its length. The space the shot leaves closes, and a gap keeps its place in the order. V2 and A1 rows of the scope keep their intervals: an overlay or a sound at this level stays in film time. This follows Final Cut Pro's primary storyline for the shots and leaves its connected clips for a later format decision. [Precedent](../wg/research/video-editor/design-precedents.md#moving-clips-in-final-cut-pro-and-blender) Blocks of rows trade places in time-first order, and the lines between two blocks stay where they are. Every shot at a new start has a new address, and so does everything inside a composition placed there. A selection or scope inside a moved shot follows it.

A slide may pass the other placements of its track. Where its own track is taken over the new interval, the placement lands on the nearest free track of its kind, counting up first, and a track above the highest is always free. `[0,56) V2 transmission` slid over a second V2 overlay becomes `[100,156) V3 transmission`. Back in free space it returns to the track it began on. Nothing is overwritten. A named `track` is taken as asked, and the reader refuses an overlap there.

A front trim rewrites the start of a row and its in-point together, so what the placement still shows stays on the same film frames: `[0,56) V2 transmission` trimmed to frame 8 becomes `[8,56) V2 transmission in 8`. A start goes no earlier than the first frame of what the row shows. During a drag each accepted start parks the playhead on the first frame the placement keeps.

The edge of a shot takes one of three edits. The engine has all three, and the request names the one it wants.

| `mode` | What moves | Limits |
| --- | --- | --- |
| `trim` | That edge alone. A shorter shot leaves a gap, which is black. | A longer shot stops at the next shot. A start goes no earlier than the first frame the shot has. |
| `ripple` | The edge, and the film after the shot by as much. No gap opens and nothing is covered. | The shot keeps at least one frame and shows no more than it has. |
| `roll` | The cut between two touching shots. One gets longer and the other shorter. | The cut stays between the start of one and the end of the other, and inside what each has to show. Without a touching shot the request is refused. |

A ripple at the end of a shot moves every row that starts at or after its old end. A ripple at the start keeps the shot's first film frame, shows the shot from a later frame of itself, and moves the film after it earlier. An overlay or a sound goes with the shot under its first frame, as a connected clip does in Final Cut Pro. One that starts on a later shot moves with the film. One that starts on the trimmed shot stays with the picture it started on. One that moves onto a taken track lands on the nearest free one, so nothing is overwritten.

A roll keeps every picture on its film frame: the later shot's in-point moves with its start. A use of a composition shows no more than the composition has, which limits how far it can grow. An overlay or a sound takes only a plain trim. [Precedent](../wg/research/video-editor/design-precedents.md#trimming-a-shot)

The engine does not choose among these. A host maps its pointer gestures to a mode, and the kit carries that mapping as an editing model of three fields: what the edge of a shot does, what it does with the alternate key held, and what the few pixels on the cut itself do. `magneticEditing` ripples at the edge, as Final Cut Pro does, and `trackEditing` trims there, as Premiere and Resolve do. Both roll on the cut. A host switches by assigning the other one. [Editing models](../web/editor-kit/src/timeline/index.ts)

A row reached through a use of a composition is written in that composition's index. [Compositions](../wg/rfcs/0011-compositions.md) The edit shows in every use, and the reply carries the row's new address under each. Frames count on the composition's own clock. The limits come from its own rows, so a row that this use's window hides still stops a slide. `setTrackEnabled` on the V2 track of a use writes the directive in the composition's index. The session holds the text of every index and every detail of the film. A write changes only the files that changed, each through its own temporary file.

A drag computes every position from the text it began with. Returning to the first position restores that text exactly. While a move is active, other edits, undo, redo and save answer `gestureActive`. An accepted external reload ends the move.

Applying, undoing or redoing a picture-producing edit prepares a candidate and validates the parked frame before installing a revision. A semantic no-op leaves the revision and history alone. The saved track value is read back by a fresh process.

A write checks the accepted disk inputs, then atomically replaces each changed file through a temporary file in the same directory. A shared edit installs one revision and history entry in the session. If a later file fails during save, the session keeps the successful writes as its new disk baseline and retains the unsaved changes in its draft. An edit changes one directive, the rows it moves or the values it names, and preserves surrounding text. Cooperating writers take an advisory lock. Ordinary text editors can still race the final rename. The watcher acknowledges the editor's own write as the new disk baseline. The existing native reload transaction supplies validation and selective invalidation for both external and session edits.

### Undo and redo

A click, toggle, deselect or completed marquee that changes the selection records one step. Undo and redo restore the ordered targets, with the primary first. Intermediate pointer samples, canceled gestures and unchanged selections create no steps. Going into or out of a timeline scope creates no step of its own.

A document edit and the selection it causes share a step. Undo restores the selection from before the edit, and redo restores the selection after it. For example, undoing Delete brings back and selects the removed targets. If a picture or timeline drag starts on an unselected target, one undo takes back the move and restores the selection before the drag.

A fresh selection after undo discards pending selection steps in redo and preserves pending document edits. A new document edit clears redo. Replaying a selection step updates the session state and HUD at the current project frame without a new document revision or write. If the saved selection belongs to a different scope, replay can restore that scope when it still resolves. Document replay restores selection against the accepted result of the edit.

After an external reload, replay restores only selection targets the session can identify unambiguously. It keeps their original order. Missing or ambiguous selections do not prevent replay of an otherwise valid document edit.

### Writing as it goes, beside another writer

By default, the session writes completed edits and accepts external writes. The last writer of a value wins. [Session](../engine/src/editor/mod.rs) · [Inspector writeback](../engine/tests/ncf_properties.rs) · [Text reload](../engine/tests/ncf_text_edit.rs)

**When an edit is written.** A typed value, drop, delete, or replayed document edit is written at once. A drag on the timeline, a handle in the picture and a run of `setProperty` defer writeback until finish. A held picture transform leaves the working draft unchanged. The reply to a successful finish comes after the write, with `dirty` false. `dirty` reports a working draft that differs from disk. If a write fails, `unsaved` says why, and the next write or `save` tries again.

**A change from outside.** The session reads it in whenever it arrives, as `reload` does, and nothing stays in conflict. A film that does not open, such as one half written, is refused, and so is one whose current frame can't be painted, such as for a mistake in a shader. The session keeps the film it had until a later write mends it.

**An edit in the hand when it arrives.** An accepted external reload cancels a held canvas transform or timeline drag. If there is an unsaved inspector run, the session accepts the outside revision and reports the dropped edit in `notice`. A canvas text edit can rebind when its occurrence and source still match. Otherwise its draft detaches and remains available to copy.

**Finding the layer again.** A layer address belongs to a scene occurrence. After a reload, selection can stay at that address when it still points to the same source and either the source bytes are unchanged or the drawable branch at each level is unchanged and unique among its siblings. If a changed document makes the address ambiguous, the selection clears.

**Document history.** An undo restores the previous bytes of the edited files. An external reload drops steps stored as file snapshots, including artwork edits and changes to timeline placements. Marker steps can replay on the current files when their targets still resolve. A marker step whose target no longer resolves returns `stepLost` and leaves history.

**The order is the order of arrival.** No clock is compared. What is on disk is what the last writer left, and the next edit is made on it.

| Code | When |
| --- | --- |
| `outsideChange` | An edit met a file that changed on disk and has not been read in yet. The change is read in at once, and the edit can be sent again. |
| `stepLost` | An undo or a redo can no longer resolve the layer, marker, or owning clip it edited. The entry leaves history and the next step is available through `getState`. |

**A session that keeps a draft.** `nothing editor --manual-save` and `nothing-host --editor --manual-save` open a session as it was before: edits stay in a draft until `save`, undo and redo restore the text of every file and work across saves, and a change on disk under an unsaved draft is a conflict. The draft is kept, `conflict` is true, and `reload` with `discardChanges` reads the disk. If a cancel cannot reinstall the first position because the disk changed, the draft stays open and undo holds the way back.

**What stays in the folder.** A drop that creates an artwork file writes it with the drop. An undo or a delete takes the row away and leaves the file, which the media pane then lists to be placed again.

## First headless proof

Run `just editor-test` on a Mac with Metal.

- Compare picks and outlines against rendered pixels through masks, motion and repeated placements. Check exposed footage fallback and rejection of stale revisions. Geometry checks (`b95c2ded:n4/engine/tests/editor_geometry.rs`)
- Toggle root V2 in Signal Atlas. The badge changes at frames 42 and 140, with the middle shot at frame 86 and audio unaffected. Check the saved index after undo, redo and reopen. [Track checks](../engine/tests/editor_tracks.rs)
- Compare slides, reorders, trims, ripples and rolls with fresh renders. Check parked frames, moved addresses, unchanged regions, independent audio damage and one undo per drag. In a reused composition, check that the edit changes its index alone and reaches every use. [Placement checks](../engine/tests/editor_placements.rs) · Nested compositions (`b95c2ded:n4/engine/tests/compositions.rs`)
- Exercise automatic reload and the manual-save conflict path while a second writer changes the project. Auto-save checks (`b95c2ded:n4/engine/tests/editor_autosave.rs`) · Command pipe (`b95c2ded:n4/engine/tests/editor_cli.rs`)
## Marker views and edits

Marker selection has the form `{"kind":"marker","file":"act/composition.timeline","id":"cue"}`. A point span is `{"kind":"point","at":time}`. A range span is `{"kind":"range","start":time,"end":time}`. Time is `{"kind":"frames","frame":24}` or `{"kind":"seconds","numerator":1,"denominator":48000}`.

State lists the active ruler and projected clip cues in `markers` when that list is nonempty. `inspect` exposes the master timeline view in `markerOccurrences`. Each entry gives the authored `span`, owner file and ID, containing `scope`, `occurrence` and the display `clip` where there is one. A projected copy keeps its origin. `start` and `end` are approximate project frames for drawing, with exact rational frame strings in `exactStart` and `exactEnd`. A direct placement cue hidden by trim remains editable with `visible: false`.

Edits use the normal save and undo path. Marker-only commits advance the editor revision while the accepted preview worker, playback and caches carry on. A host keeps the current playhead when applying the reply. Marker-only history can replay against an unrelated change to the file. A conflicting edit to a marker or a replacement of its owning clip can produce `stepLost`. Lane moves and edge ripples leave ruler cues at their positions. Insert and close-delete map the ruler cues along the time edit. A marker-only edit reports empty picture and audio damage. [Saved syntax](../../timeline/spec/README.md#timeline-markers)
