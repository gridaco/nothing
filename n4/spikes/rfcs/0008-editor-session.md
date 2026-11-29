# RFC 0008 — Native editor session

One Rust session owns the working project, playhead, scope, selection, HUD and history. A client submits input or a typed edit and presents the answer. The Electron harness uses this boundary. A future MCP wrapper can translate tools into CLI commands. MCP schemas and transport belong to that harness.

## Addressing and state

An open session supplies a session ID, document revision and HUD version. An accepted edit advances the document revision. Seeking or selecting can advance the HUD version independently. A revision is meaningful within its session. Commands that depend on document content name the expected revision. A client picking from a displayed picture supplies the revision and frame of that picture. A request for a stale document receives a structured error.

A layer reference contains the concrete placement path and an array of zero-based authored child indexes. Two uses of the same definition have distinct occurrence paths. Both resolve to the same definition file. The selected track and placement point to the index that states them. Layer references are revision-scoped. Retain selection on reload only when the target still identifies the same authored layer unambiguously. A structural edit can clear selection.

The session returns the active scope, playhead, selection, track states, HUD geometry, a placement move in progress, whether it writes as it goes, dirty and conflict flags, and undo and redo availability. Rust resolves semantic selection and geometry. A presenter supplies pointer coordinates and measured viewport information as needed and paints the returned HUD. The first CLI accepts composition coordinates directly, in pixels from the top left of the output.

## Control API

Build the native tools with `just host-native`. Open a persistent control pipe with `spikes/engine/target/debug/n4 editor PROJECT`. Each JSON line has an integer `id` and an `op`. Replies retain the request ID and carry `result` or an `error` with `code` and `message`. The pipe owns one session until EOF. Clients that share one owner see the same state. A future attach adapter must route to the running owner to inspect its user selection.

```sh
printf '%s\n' '{"id":1,"op":"getState"}' '{"id":2,"op":"inspect"}' \
  | spikes/engine/target/debug/n4 editor spikes/examples/signal-atlas
```

| Operation | Arguments and result |
| --- | --- |
| `getState` | Return the session state, including `sessionId`, `revision`, `hudVersion`, `frame`, `scope`, `selection`, `selectionSource`, `hud` and the tracks in scope. |
| `inspect` | Return the working revision's placements and shared definitions. |
| `seek` | Set the playhead to a project `frame`. Return state. |
| `enterScope` | Supply `revision` and `scope`. Use `root` or the occurrence of a placed composition. Return state. |
| `hitTest` | Supply `revision`, `frame` and `point` as `[x,y]`. Return hits ordered front to back and report unsupported coverage when it can obstruct the answer. A clear point over exposed implicit shot footage returns its `fallbackPlacement`. With `pixel`, the size of one screen pixel in picture pixels, the point comes from a pointer and a near miss of a slender layer still picks it. Without it the point is exact. `selectAt`, `hoverAt` and `beginMarquee` take `pixel` too. |
| `selectAt` | Use the hit test arguments to select the frontmost known layer or the fallback shot placement. A clear miss clears selection. Uncertain coverage ahead of every hit returns `indeterminateHit`. |
| `hoverAt`, `clearHover` | Hover at a revision, frame and point, or clear hover at a revision. Return state with an optional `hover` layer reference. |
| `beginMarquee`, `updateMarquee`, `finishMarquee`, `cancelMarquee` | Begin at a revision, frame and point, with an optional drag `threshold` in picture pixels. Update and finish send the revision and point. A point outside the picture is taken at its nearest edge, so a drag may start beside the picture. Cancel sends the revision. Return state with the active `marquee` bounds and ordered `selections`. |
| `layerGeometry` | Supply `revision`, `frame` and `layer` as `{occurrence,layers}`. Return the sampled layer pose and visibility, and its `outline`: the part of its box that shows and the marks of its kind. |
| `select`, `clearSelection` | Select a checked `target` at the given `revision`, or clear it. A layer target has `kind: "layer"`, `occurrence` and `layers`. A placement has `kind: "placement"` and `occurrence`. A track has `kind: "track"`, `scope` and `track`. `targets` in place of `target` selects several in the order given, the primary first, and an empty list clears. A host uses it for what it found itself, such as the clips under a timeline marquee. |
| `setTrackEnabled` | Supply `revision`, `scope`, `track` and explicit `enabled`. The track is an overlay or a sound track of the film or of a placed composition. State lists each track in scope with `editable` and `enabled`. Return state and damage when the edit changes the document. |
| `movePlacement` | Supply `revision`, an `occurrence` and one destination. An overlay or a sound slides to a `start` in the frames of the enclosing scope and keeps its length. It goes on `track` if one is named, and otherwise on its own track, or on the nearest free track of its kind where its own is taken. A V1 placement takes position `index` among the shots of its scope. With an `edge` of `"start"` or `"end"` the placement is edited there, and `mode` says how: `"trim"`, `"ripple"` or `"roll"`. An end edge takes an `end` and a start edge a `start`. An `end` alone implies the end edge, and no `mode` means a plain trim. Return state and damage as one history entry. |
| `beginPlacementMove`, `updatePlacementMove`, `finishPlacementMove`, `cancelPlacementMove` | Begin with a `revision` and `occurrence`. Add an `edge` of `"start"` or `"end"` and a `mode` of `"trim"`, `"ripple"` or `"roll"` to edit an edge. State then carries `placementMove` with its `kind`, its `edge`, the current `occurrence` and `track`, and `from` and an inclusive `range`. The kind is `slide`, `reorder`, `trim`, `ripple` or `roll`. A slide counts starts anywhere in the scope and a reorder counts positions among the shots. The others count the frame the edge is dragged to. Each update sends the current `revision` and a `start`, an `index` or an `end`, and for a slide an optional `track`. It installs the step and returns state and damage. Finish records the drag as one history entry. Cancel reinstalls the first position. |
| `handleAt` | Supply `revision`, `frame`, `point` and `pixel`. Return `handle`: what the pointer would hold of the selected layer, or null. `hoverAt` reports the same in the state's `handle`. |
| `beginTransform`, `updateTransform`, `finishTransform`, `cancelTransform` | Begin with a `revision`, `frame`, `point` and `pixel`. State then carries `transform`. Each update sends the current `revision`, a `point` and an optional `constrain`. Finish leaves one history entry. Cancel puts the layer back. [Moving, turning and scaling a layer](#moving-turning-and-scaling-a-layer) |
| `transformLayer` | Supply `revision`, `frame`, a `layer` and a `matrix`: a change in the pixels of the picture, as two affine rows. Apply it to the layer as one history entry. Return state and damage. |
| `properties` | Supply `revision` and optionally a `layer` and a `frame`. Return `layers`: for that layer, or for each selected layer, its `kind` and every property of that kind with what its file states. A keyed value is read at `frame`, or at the playhead. Also return that `frame` and the `easings` a key takes by name. A layer that is not written in an artwork file is left out. [Reading and setting a value](#reading-and-setting-a-value) |
| `setProperty` | Supply `revision`, a `layer`, a `property` by name and a `value`. Set it as one history entry. A keyed property takes the value as a key at `frame`, or at the playhead. With `continues`, the edit joins the run of changes to the same property before it, and the run is one entry. Return state and damage. |
| `endRun` | Supply `revision`. End the run of changes that `setProperty` with `continues` began, so the session writes what the run left. Return state. |
| `setKeyed` | Supply `revision`, a `layer`, a `property` and `keyed`. With `true` the property takes one key at `frame`, or at the playhead, with the value it has. With `false` it keeps the value it has there for every frame and its keys go. Return state and damage. [Keying a value](#keying-a-value) |
| `moveKey` | Supply `revision`, a `layer`, a `property`, the `frame` of a key and the frame `to` move it to, both in frames of the film. A key that stands there is replaced. Return state and damage. |
| `removeKey` | Supply `revision`, a `layer`, a `property` and the `frame` of a key. The last key leaves its value for every frame. Return state and damage. |
| `setEasing` | Supply `revision`, a `layer`, a `property`, the `frame` of a key and an `easing`: how the value goes from that key to the next. Return state and damage. |
| `listMedia` | Return `items`: the compositions, the artwork and the media under the opened folder. Each has a `source`, which is its path from that folder as a row names it, a `name`, a `kind` of `composition`, `artwork`, `movie`, `image` or `sound`, and where known its `frames`, its `size` and whether a movie has `sound`. [Bringing media in](#bringing-media-in) |
| `importMedia` | Supply `files` by their full paths. Copy each beside the film, or with `link` name it where it is. Return the `sources` they are listed at. Nothing in the film changes. |
| `landMedia` | Supply `revision` and a drop: a `source`, a `frame`, and the `track` or the `point` in the picture it was let go over. Optionally a `scope`, an `edit` of `insert` or `overwrite`, and a `length`. Return the `rows` the drop would add and the artwork file it `creates`. Nothing changes. |
| `placeMedia` | The same request. Add the rows as one history entry and select what was added. Return state and damage, with `placed` as `landMedia` reports it. |
| `remove` | Supply `revision` and optionally `targets`, a list of clips and layers. Without it the selection is removed. With `close` the film after a removed shot moves up to it. With `attached`, an overlay or a sound that starts under a removed shot goes too. Remove them as one history entry and leave nothing selected. Return state and damage. [Removing clips and layers](#removing-clips-and-layers) |
| `undo`, `redo`, `save`, `reload` | Supply `revision`. A session writes each finished edit as it is made, so `save` has something to write only after a write that failed, or in a session opened to keep a draft. `reload` reads in a change from outside. It accepts `discardChanges: true` to discard a dirty draft explicitly. [Writing as it goes](#writing-as-it-goes-beside-another-writer) |
| `render` | Sample the working document at `revision` and `frame`. Optional `points` request a bounded list of RGBA pixels for headless checks. |

The CLI control pipe can announce a `stateChanged` event after an external save or conflict. The Electron harness opens `n4-host --editor PROJECT` and sends the same commands through its existing control pipe. An accepted edit sends the new inspection and parked picture together. A `hud` request supplies the displayed revision and frame, and the `view` the host shows the picture in. It returns a versioned transparent RGBA tile with an origin in the pixels of that view. Without a view the tile is in picture pixels. Rust draws that tile. A `media` request names a `source` from `listMedia`, a `frame` and a `width` of at most 1024 pixels. It returns a picture of that entry, with its `frames`, or `empty` for a sound. A movie and an image keep their own shape; a composition and artwork are drawn at the film's size, and an overlay over grey squares. The picture comes from an index made in memory that places the one entry, so the film, its history and its files are untouched, and one engine serves every entry while the draft stays the same. The presenter blits it over the matching picture, separately from the film that it exports. [The view an outline is drawn for](#the-view-an-outline-is-drawn-for) [Run the editor harness](../host/README.md#try-the-editor)

## Geometry and HUD

Sample the same placement clock, content, motion, transforms and camera as the painter. `layerGeometry` returns the nominal layer pose, authored bounds, and the sampled clips from its ancestors through the layer itself. Each clip supplies its coordinate map, its mask's raster extent when present, and the active wipe edge when present. An outline can use known authored bounds when painted coverage is uncertain.

Point queries traverse the active scopes front to back. Rectangles, paths and imported SVGs use alpha coverage. An SVG is one selectable asset. Native text uses the occupied part of each visible line, including spaces within it. The region follows sampled reveal and glyph displacement. An isolated group's mask can rule out its subtree. Inside the mask, a point query reaches the frontmost eligible child. The group remains addressable from the hierarchy. Unsupported artwork or compositing can return uncertain coverage. A known clip that excludes the point permits traversal to continue below it.

Image and video hit areas use rectangular display bounds with the authored transforms, wipes and masks. Image dimensions come from the accepted asset. Independent video uses its declared size and the owning paint scope's active source interval. An explicit `<footage>` layer uses the project size. Clicking exposed implicit shot footage selects the shot placement after a clear point miss. Hover and marquee target authored layers.

The accepted revision owns image dimensions, prepared SVG rasters, shaped labels, pinned font faces and resolved text anchor offsets. The editor reads these on demand and stores sampled native coverage in a bounded editor cache. Render workers use the same accepted artwork with private GPU caches. Playback and export do not execute editor queries. A candidate replacement is prepared and validated before adoption. [SVG regression](../engine/tests/editor_svg.rs) · [Media, text and isolated-group regressions](../engine/tests/editor_geometry.rs)

### What the outline shows

The engine decides what is drawn for a layer, and a host presents the tile it rasterizes. `layerGeometry` returns the same description as `outline`, so a headless client can check it.

- **The box.** `showing` is the layer's box cut by the masks and wipes from its ancestors through the layer itself. It is the corners of a convex polygon in picture pixels, and it is empty where none of the layer shows. A child of a masked group is outlined only where the mask lets it show. The cut uses the bounds of a mask, so a rounded mask cuts square.
- **The marks.** `marks` say what kind of layer it is. Text has a `baseline` for each line that shows glyphs, from its `from` to its `to`. A path or a rounded rectangle has a `contour`, with its edge as SVG path data in `d`. An unfilled stroke drawn part of the way traces the part that is drawn. A plain rectangle, an image, a video, an imported SVG and a group have no marks: the box describes them.
- **Selected and hovered.** A selected layer shows its box and its marks. A hovered layer shows its marks in a lighter line, or its box where it has none. Marks are drawn inside the part of the picture the same masks leave.

Each kind has a rule and the rules are tried in order. A layer no rule knows, or whose shape a rule cannot work out, keeps the box. A new kind is one more rule. [Rules](../engine/src/editor/geometry/outline.rs) · [Drawing](../engine/src/editor/hud.rs) · [Regression](../engine/tests/editor_outline.rs)

### The view an outline is drawn for

A host may show the picture at any size and may show only part of it. The outline is drawn in the pixels of the host's surface, so a line is as wide and as sharp at every zoom while the film beneath it shows the pixels it has. The host owns zoom and pan. It sends the result with each `hud` request as `view`, and the session keeps none of it.

| Field | Meaning |
| --- | --- |
| `scale` | Surface pixels for one picture pixel. |
| `origin` | Where the picture's corner lands on the surface, as `[x, y]`. It may be negative when the picture is larger than the surface. |
| `size` | The surface in pixels, as `[width, height]`, at most 16384 on a side. The tile never leaves it, and a selection that is out of view returns no tile. |
| `density` | Surface pixels for one point of line width. It is two on a dense display and defaults to one. |

Line widths are in points and become whole surface pixels. A selected box is a point and a half wide, and a mark or a hovered line is one point, each over a darker line that shows three quarters of a point on either side. The corners of a box and the ends of a baseline are moved to the nearest pixel, so a straight edge fills whole pixels. A contour is placed exactly. A view the engine cannot draw for is refused with `invalidRequest`.

A pointer command still reports `pixel` in the host's own pointer units, which are CSS pixels in a browser. A zoomed-in view therefore forgives fewer picture pixels. [Drawing](../engine/src/editor/hud.rs) · [Regression](../engine/tests/editor_outline.rs)

### How near a pointer has to come

A point that a program sends is exact. A point that carries `pixel` comes from a pointer on a screen. The engine then lets a miss by up to three screen pixels pick a slender layer: something is painted that near, and nothing is painted six screen pixels further in the same direction. A hairline, a thin rule and a small dot pass. The edge of a large shape fails the second test and stays exact, so a click beside a card does not select the card. A slender layer in front is picked over what lies behind it under the pointer. An ancestor's mask still decides: a near point must be inside it. What cannot be known is reported for the point itself only. A host reports the size of its screen pixel and has no say in the distance. A click beside the picture hits nothing and clears the selection.

The selected occurrence and its geometry produce the HUD at the current playhead. This also gives the live refresh viewer a way to draw a future layer cue in composition space. The existing occurrence damage report locates affected time ranges. Exact external layer attribution supplies a more specific target once the authoring diff can identify it.

Hover samples the frontmost supported hit and draws a lighter outline. The marquee follows the pointer while dragging. Release replaces selection with the eligible layers whose transformed regions intersect it. It clips the region through the ancestor mask bounds and wipes in their own coordinate spaces. Mask alpha, including transparent holes inside those bounds, is sampled by point queries. Front-to-back order determines the primary selection. A release below the drag threshold performs a click. Cancel preserves the selection. Hover updates affect HUD state and Rust-rasterized pixels. The engine reports the bounds of the marquee and does not draw it: the host draws the rectangle under the pointer, over the whole preview, without waiting for a reply.

### Moving, turning and scaling a layer

A layer is drawn through an affine matrix and written as five values: `position`, `pivot`, `rotation`, `skew` and `scale`. A gesture changes the matrix and the engine writes the values. [The transform](0012-authoring-model.md#decision-1--the-transform) · [Values and reading back](../engine/src/editor/transform.rs) · [Gestures](../engine/src/editor/handles.rs)

**What can be held.** One selected layer has handles when all of these hold. `handleAt` and `beginTransform` answer `notTransformable` in words where one does not.

- It is written in an artwork XML file.
- Its place is not keyed: it has no `<animate>` for `translate-x`, `translate-y`, `rotation`, `scale`, `scale-x` or `scale-y`, and no `<motion>`. Keys take handles when keys are one kind of thing.
- It does not follow a point of a text through `<text-anchor>`.
- It shows at the frame, and neither it nor its parents are flat there.

**What the pointer holds.** The engine decides, from the point and the size of a screen pixel, in this order:

| Where the pointer is | It holds | A drag |
| --- | --- | --- |
| Within seven screen pixels of a corner of the layer's box | That corner | Scales both axes about the opposite corner |
| Within four screen pixels of a side | That side | Scales one axis about the opposite side |
| Inside the box | The layer | Moves it |
| Outside the box, within twenty-two screen pixels of a corner | A turn | Turns the layer about its pivot |

A box without extent on an axis is not scaled on that axis. The handle carries the `angle` it is pulled along on screen, so a host can choose a cursor. The engine draws a square on each corner in the outline tile. The sides and the turn have no mark, as in Figma.

`beginTransform` takes a handle of the selection first. Otherwise it selects what is under the pointer, as `selectAt` does, and holds that layer to be moved. Where nothing can be held, the selection has still followed the pointer and the state has no `transform`. A host then draws its rectangle.

**What a step computes.** Every step starts from the text the gesture began with, so the pointer back at its start restores that text exactly.

- A move is a translation by the pointer's travel.
- A turn is a rotation about the pivot by the angle the pointer has swept. It keeps counting past half a turn.
- A scale is along the layer's own axes, about the opposite side or corner, so only `scale` and `position` change. A handle pulled through the opposite side mirrors that axis. The scale stops a thousandth short of zero, because the painter cannot draw a flat layer yet.
- With `constrain`, a move keeps to its longer axis, a turn ends on a multiple of fifteen degrees, and a corner scales both axes alike.

The change is applied in the pixels of the picture, under the layer's parents: `M′ = P⁻¹ · G · P · M`. The values are read back from `M′` with the values before the gesture as a hint. Under a parent scaled unevenly, a turn writes a `skew`.

**What is written.** Only the values that changed, and each to a hundredth of a pixel, a hundredth of a degree or four decimals of a scale. An attribute that is there has its value replaced between its quotes. One that is not is added after the last attribute. Every other byte of the file stays. `scale` is one number when both axes are alike and two when they differ.

**State for the host.** `transform` carries the `layer`, the `kind` and `edge` held, the `matrix` from layer pixels to picture pixels when the gesture began, the pointer's `from`, the `center` of a turn, and the `anchor` and `held` points of a scale in layer pixels. With these a host draws the outline under the pointer before the engine has answered a step. The kit does so, and the engine's picture and outline replace it as they arrive.

While a transform is active, other edits, undo, redo and save answer `gestureActive`. An accepted external reload ends it.

### Bringing media in

A drop names what is brought in and where it was let go. The engine decides what that means, and a host draws it. [Rules](../engine/src/editor/media.rs) · [Row edits](../engine/src/project/rows.rs) · [Headless tests](../engine/tests/editor_media.rs)

**What can be placed.** `listMedia` reads the opened folder six levels deep. It lists a folder with an index of the film's rate and size as a composition, an `.xml` file as artwork, and a file with the extension of a movie, an image or a sound as that. A length comes from the container, so a decode can fall a frame short of it. A drop measures the file as the engine will read it and uses that.

**Where the kind sends it.** The kind of the thing decides the tracks it can go to, as it does in Final Cut Pro, Premiere and Resolve. The track it was let go over chooses among those.

| Kind | Over V1 | Over another picture track, or the picture | Over a sound track |
| --- | --- | --- | --- |
| Sound | A row on `A1` | A row on `A1` | A row on that track |
| Composition, or artwork that states a background or footage | A row on V1 | A row on V1 | A row on V1 |
| Artwork without either | A row on `V2` | A row on that track, or on `V2` | A row on `V2` |
| Movie in the shape of the film | A row on V1 that names the file | Artwork of its own on that track, or on `V2` | Its sound alone, on that track |
| Movie in another shape | Artwork of its own on V1 | The same, above V1 | Its sound alone |
| Image | Artwork of its own on V1 | The same, above V1 | Artwork of its own on `V2` |

A movie with sound adds a second row for the sound, on `A1` or the sound track it was let go over. The two rows are not tied together afterwards.

**Artwork of its own.** A row can place a movie on V1 and a sound on a sound track. It cannot yet place an image, a movie above V1, or a movie in another shape than the film. Such a picture becomes the one layer of a new artwork file beside the index: an `<image>`, or a `<video>` as long as the row. The file takes the name of the media, with a number where that is taken. On V1 it states a black background. The layer lies at its own size with its middle on `point`, or in the middle of the frame without one. Let go over the picture, the layer is selected, so its handles are there at once. Otherwise the new row is selected.

**How a shot goes in.** `edit` applies to a row on V1.

- `insert`, the default, puts the shot at the nearest cut where the frame is inside a shot, and at the frame itself in a gap or after the last shot. Every row that starts there or later moves by the length of the shot, as a ripple moves them. A row that spans the cut on another track stays.
- `overwrite` puts the shot on the frame. A shot under it loses its end, loses its start with its in-point moved, is removed, or is split in two around it. Camera cuts follow their shot through each. No other track changes.

An overlay or a sound starts where the shot beside it lands, or on the frame without one. It never covers another: where its track is taken it lands on the nearest free one, as a slide does.

**Length.** A movie, a sound and a composition come in whole unless `length` is shorter. Artwork and an image last `length`, or five seconds, which is the default for a still in Premiere and Resolve.

**Scope and clock.** The rows go into the index of `scope`, a use of a composition, or of the scope the editor shows. `frame` counts on that index's clock. A path inside a new row or a new artwork file is written from the folder it is in.

**Import.** A file from outside the film is copied into `assets/` under the opened folder, so the folder stays one unit that can be moved. The same file brought in twice is one file, and another file of that name gets a number. With `link`, nothing is copied and the row names the file where it is. A file already under the opened folder is used in place. Import is not part of the edit: undo does not remove the copy.

**New files in the draft.** An artwork file a drop creates is part of the working edit. It is written by `save` and not before. Undo takes the row and the file out together. A file that was saved and then undone stays on disk, unused.

### Removing clips and layers

One command takes clips and layers out as one edit. What it does to the film around a shot is the request's choice, because the editors differ, and a host maps its keys onto the two flags. [Command](../engine/src/editor/remove.rs) · [Row edit](../engine/src/project/rows.rs) · [Layer cut](../engine/src/project/xml/authored.rs) · [Headless tests](../engine/tests/editor_remove.rs)

| Editor | Delete | With Shift, or Option in Premiere |
| --- | --- | --- |
| Final Cut Pro | Closes the gap, and connected clips go with their clip | Leaves a gap, and they stay over it |
| Premiere and Resolve | Leaves a gap | Closes the gap, and removes nothing on another track |

**A clip.** Its row leaves the index with the comment lines directly above it and, for a shot, its camera cuts. A row inside a use of a composition leaves that composition's index, so it is gone from every use.

- With `close`, each row moves earlier by the length of every removed shot that ends at or before its start. An overlay or a sound that moves onto a taken track lands on a free one, as a ripple does. One that started under the removed shot keeps its film frames.
- With `attached`, an overlay or a sound that starts under a removed shot is removed too. This is the rule a ripple already uses for what belongs to a shot.
- An overlay or a sound goes alone. Neither flag changes that.

**A layer.** It is cut out of its artwork file with everything inside it, so it is gone from every use of that artwork. Where the element stands alone on its lines the lines go too, and every other byte stays. A group named together with one of its children goes once.

**The one layer of an overlay.** Artwork with no layers and no background shows nothing. Where a layer's removal would leave that and one row places the artwork, the row is removed in place of the layer. So Delete on a picture that was dropped on the viewer takes its clip away. Artwork placed more than once keeps its rows and loses the layer.

**Files.** An artwork file that the working edit created and never saved leaves the draft with its last row, so a drop followed by a delete leaves nothing to save. A file on disk stays, and is listed to be placed again.

**Afterwards.** Nothing is selected and the playhead stays, moved back only where the film got shorter. One undo restores everything the edit took.

**Refused.** The last row of an index, since a composition needs one. A camera cut, which is changed by trimming its shot. A track, which is switched off. A layer that is not written in an artwork file. A result the reader does not accept, such as a layer another one refers to. The film stays as it was.

### Reading and setting a value

A layer has properties. The engine keeps one table of them, and says of a layer what its file states for each. A host lists them and sets one by its name. [Table and value types](../engine/src/model.rs) · [Command](../engine/src/editor/properties.rs) · [Headless tests](../engine/tests/editor_properties.rs) · [Electron test](../host/test/electron-properties.cjs)

The table is short on purpose. It holds one property of each value type and the five values of the transform, which is enough to show how a property is described, read, set, refused and drawn. The rest of a layer's values join it with the format they are written in. [What is next](../docs/research/video-editor/toolings.md#e3--see-and-change-any-value-of-a-layer--a-first-slice-is-built)

| Property | Type | On | Where a file states none |
| --- | --- | --- | --- |
| `name` | text, one line | every layer | empty |
| `position`, `pivot` | pair, in pixels | every layer | `0 0` |
| `rotation` | number, in degrees | every layer | `0` |
| `skew` | number, in degrees, within a quarter turn either way | every layer | `0` |
| `scale` | pair of factors, neither zero | every layer | `1 1` |
| `blend` | choice of `source-over`, `multiply` and `destination-out` | every layer | `source-over` |
| `fill` | colour | a rectangle and a text | white |
| `copy` | text, which may run over lines | a text | — |

**What `properties` returns.** Each property has its `name`, the `group` a pane lists it under (`layer`, `transform`, `compositing`, `fill` or `text`, each listed together), its `type` of `number`, `pair`, `colour`, `text` or `choice`, its `default`, and where they apply a `range`, a `unit` of `px` or `deg`, the `choices`, `lines` for a text that may break, and whether it is `keyable`. A value is a number, two numbers, a colour as `#rrggbb` or `#rrggbbaa`, or a string. Its `state` says what the file holds:

| `state` | The file | `value` | Can be set |
| --- | --- | --- | --- |
| `written` | states the value | that value | yes |
| `default` | states none | the default | yes, which writes it |
| `keyed` | changes it over time, through `keys` | the value at the frame asked for | yes, as a key at that frame |
| `held` | cannot be read or set here, and `reason` says why | none | no |

A `held` value is one the reader cannot make out, a copy with named spans, a shape with no fill, the place of a layer that follows a point of a text, or a value keyed in a way this editor does not edit yet. The handles of a layer use the same states: a layer is moved, turned and scaled while none of its five transform values is `held`, and a handle sets a key on a value that is `keyed`.

**What `setProperty` refuses.** The revision stays in each case.

| Code | When |
| --- | --- |
| `unknownProperty` | No property has the name, or the layer's kind does not have it |
| `invalidValue` | The value is of another type, out of range, not one of the choices, or cannot be written, such as a colour with alpha on a text |
| `notEditable` | The value is `held`, the layer is not written in an artwork file, or the value is `keyed` and the layer does not show at the frame |
| `invalidTarget` | The layer is not in the working revision |

A value equal to the one the layer has changes nothing and returns no damage.

**A run.** A number that is dragged and a colour that is picked through pass many values. Each is sent with `continues`. The first starts a run and the next ones join it while they name the same layer and property and no other edit has come between. The run is one history entry. A step that returns to the value the run began with restores the text as it was then and leaves no entry, which is how a host cancels a drag. A host ends the run with `endRun` when the pointer is let go. Until then the run is in the hand and is not written.

**What a host draws.** One field for each type, and nothing for a kind of layer: a number is typed, or dragged sideways as Premiere, Resolve and Figma change one, and a colour is picked or typed. The kit's pane shows the number under the pointer at once and sends it as a step of a run, with one step on its way and the newest waiting behind it. The picture follows the engine. [Pane](../host/kit/src/view/properties-pane.ts) · [Fields](../host/kit/src/view/property-fields.ts)

**Where the format is.** The editor does not know how a file spells a property. It asks the format for a layer as the model sees it and hands it an edit: set a value, give a value its keys, or remove a layer. The gestures, `remove` and the file a drop creates go the same way. [The layers](0012-authoring-model.md#layers-that-outlast-a-format) · [Format module](../engine/src/project/xml/authored.rs) · [The check that keeps it so](../engine/tests/format_seam.rs)

### Keying a value

A value that can be keyed has one value for every frame, or keys. This is a first slice: `position` and `rotation` take keys, written in the `<animate>` tracks a file has today. [Keys and easing in the model](../engine/src/model.rs) · [Requests](../engine/src/editor/properties.rs) · [Headless tests](../engine/tests/editor_keys.rs) · [Electron test](../host/test/electron-keys.cjs) · [What is next](../docs/research/video-editor/toolings.md#e4--animate-a-value-and-shape-its-easing--a-first-slice-is-built)

**A key** is a frame, a value and an easing: how the value goes from this key to the next. The value holds before the first key and after the last. A keyed property lists its `keys` in the order of their frames.

**Frames are frames of the film.** A layer keeps its keys on its own clock, which a use starts at its in-point and each `span` on the way down to the layer starts again. A host does not need that clock. `properties` gives each key the frame of the film at which this use of the layer shows it, and `moveKey`, `removeKey` and `setEasing` name a key by that frame. A key may lie outside the film, where its use is cut short of it. A key is set only at a frame where the layer shows.

**An easing** is a name from `easings`, or `{"cubic": [x1, y1, x2, y2]}` for a curve of one's own, with the control points of `cubic-bezier` in CSS and each from 0 to 1. The names are `linear`, `hold`, `ease-in`, `ease-out` and `ease-in-out`. The three eases are curves with the control points CSS gives those names. The painter draws by the same curve the editor samples.

**Setting a value where it is keyed** sets a key at the frame. A key that stands there takes the value and keeps its easing. A new key takes the easing of the key before it, so a held stretch stays held. A handle in the picture does the same: a move of a layer whose position is keyed sets a position key at the playhead, and leaves its other values as they are. A run of changes at one frame is one history entry, and a run that returns to the value it began with leaves no key and no entry.

**What these requests refuse.** The revision stays in each case.

| Code | When |
| --- | --- |
| `notEditable` | The property takes no keys, the value is `held`, or `setKeyed` or `setProperty` names a frame at which the layer does not show |
| `notKeyed` | `moveKey`, `removeKey` or `setEasing` names a property that is not keyed |
| `unknownKey` | No key of the property is at `frame` |
| `invalidFrame` | `to` is before the layer's clock starts |
| `invalidValue` | The easing is no name of the list and no curve, or a control point is outside 0 to 1 |

Switching on what is keyed, or off what is not, changes nothing.

**What a host draws.** The kit's pane puts a key button beside a value that can be keyed, as Final Cut Pro, Premiere and Resolve do. It is filled where the playhead is on a key and hollow where it is not. A click adds a key at the playhead or takes away the one that stands there, and with Option takes every key away. Between two keys the pane lists the easing of that stretch. The value shown is the one at the playhead: the viewer asks for the list again when the playhead moves under a keyed value, one question at a time while the film plays. The timeline draws a row for each keyed property under the clip of the selected layer, with a mark for each key. A press on a mark parks the playhead on it and holds the key. A drag moves the mark with the pointer at once and tells the engine where it was let go. Delete takes a held key away. [Pane](../host/kit/src/view/properties-pane.ts) · [Timeline](../host/kit/src/timeline/index.ts)

## History and writeback

An index owns the track edit. `track V2 off` after the header hides the overlays of that track in that composition, and `track A1 off` leaves the sounds of that track out of the mix. Each switched track has a line of its own. Absence means enabled, and `track V2 on` enables it explicitly. The lane stays available for timeline selection, isolated thumbnails and waveforms. The shared frame planner and the mix omit its contribution to picture, picking, playback and export. A composition placed inside keeps its own switches. The switch is authored and saved, as a track's eye and mute are in Premiere and Resolve. V1 has no switch, and a monitor-only solo is not built.

A slide rewrites the interval of one V2 or A1 row and keeps the rest of its text. `[0,56) V2 transmission` moved to frame 8 becomes `[8,64) V2 transmission`. The row keeps its position unless the time-first order of its scope requires a new one. It then follows the last sibling that starts no later, after that sibling's camera cuts, and takes the comment lines directly above it along. The placement's clock starts at its first frame, so its artwork and animation move with it. The reader rejects an overlap on the lane or a placement that ends beyond the picture, and the accepted revision stays. An occurrence path includes the start, so the reply carries the new address and a selection or scope that named the placement follows it.

A trim rewrites the end of one V2 or A1 row. Its start, address and artwork clock stay, so the frames it keeps are unchanged and only the tail between the two ends is damaged. During a drag each accepted end parks the playhead on the last frame the placement keeps, and the reply carries that picture. A cancel restores the playhead. A shorter placement cuts the timed layers of its artwork, as a trim does in Final Cut Pro and Blender, and `n4 validate` lists them as warnings. The range of a sound stops where its source ends. A `<video>` layer inside the artwork must still fit, so the reader rejects an end before it.

A reorder moves a V1 placement among the shots of its scope. The shots and the gaps between them are laid out again in their new order and each keeps its length. The space the shot leaves closes, and a gap keeps its place in the order. A shot takes its camera cuts along, which use its own frames. V2 and A1 rows of the scope keep their intervals: an overlay or a sound at this level stays in film time. This follows Final Cut Pro's primary storyline for the shots and leaves its connected clips for a later format decision. [Precedent](../docs/research/video-editor/design-precedents.md#moving-clips-in-final-cut-pro-and-blender) Blocks of rows trade places in time-first order, and the lines between two blocks stay where they are. Every shot at a new start has a new address, and so does everything inside a composition placed there. A selection or scope inside a moved shot follows it.

A slide may pass the other placements of its track. Where its own track is taken over the new interval, the placement lands on the nearest free track of its kind, counting up first, and a track above the highest is always free. `[0,56) V2 transmission` slid over a second V2 overlay becomes `[100,156) V3 transmission`. Back in free space it returns to the track it began on. Nothing is overwritten. A named `track` is taken as asked, and the reader refuses an overlap there.

A front trim rewrites the start of a row and its in-point together, so what the placement still shows stays on the same film frames: `[0,56) V2 transmission` trimmed to frame 8 becomes `[8,56) V2 transmission in 8`. A start goes no earlier than the first frame of what the row shows. During a drag each accepted start parks the playhead on the first frame the placement keeps.

The edge of a shot takes one of three edits. The engine has all three, and the request names the one it wants.

| `mode` | What moves | Limits |
| --- | --- | --- |
| `trim` | That edge alone. A shorter shot leaves a gap, which is black. | A longer shot stops at the next shot. A start goes no earlier than the first frame the shot has. |
| `ripple` | The edge, and the film after the shot by as much. No gap opens and nothing is covered. | The shot keeps at least one frame and shows no more than it has. |
| `roll` | The cut between two touching shots. One gets longer and the other shorter. | The cut stays between the start of one and the end of the other, and inside what each has to show. Without a touching shot the request is refused. |

A ripple at the end of a shot moves every row that starts at or after its old end. A ripple at the start keeps the shot's first film frame, shows the shot from a later frame of itself, and moves the film after it earlier. An overlay or a sound goes with the shot under its first frame, as a connected clip does in Final Cut Pro. One that starts on a later shot moves with the film. One that starts on the trimmed shot stays with the picture it started on. One that moves onto a taken track lands on the nearest free one, so nothing is overwritten.

A roll keeps every picture on its film frame: the later shot's in-point moves with its start, and the camera cuts of both shots keep their film frames. A use of a composition shows no more than the composition has, which limits how far it can grow. An overlay or a sound takes only a plain trim. [Precedent](../docs/research/video-editor/design-precedents.md#trimming-a-shot)

The engine does not choose among these. A host maps its pointer gestures to a mode, and the kit carries that mapping as an editing model of three fields: what the edge of a shot does, what it does with the alternate key held, and what the few pixels on the cut itself do. `magneticEditing` ripples at the edge, as Final Cut Pro does, and `trackEditing` trims there, as Premiere and Resolve do. Both roll on the cut. A host switches by assigning the other one. [Editing models](../host/kit/src/timeline/index.ts)

A row reached through a use of a composition is written in that composition's index. [Compositions](0011-compositions.md) The edit shows in every use, and the reply carries the row's new address under each. Frames count on the composition's own clock. The limits come from its own rows, so a row that this use's window hides still stops a slide. `setTrackEnabled` on the V2 track of a use writes the directive in the composition's index. The session holds the text of every index and every detail of the film. A write changes only the files that changed, each through its own temporary file.

A drag computes every position from the text it began with. Returning to the first position restores that text exactly. While a move is active, other edits, undo, redo and save answer `gestureActive`. An accepted external reload ends the move.

Apply, undo and redo prepare a candidate and validate the parked frame before installing a revision. A semantic no-op leaves the revision and history alone. The saved track value is read back by a fresh process.

A write checks the accepted disk inputs, then atomically replaces each changed file through a temporary file in the same directory. An edit changes one directive, the rows it moves or the values it names, and preserves surrounding text. Cooperating writers take an advisory lock. Ordinary text editors can still race the final rename. The watcher acknowledges the editor's own write as the new disk baseline. The existing native reload transaction supplies validation and selective invalidation for both external and session edits.

### Writing as it goes, beside another writer

A person's edits and an agent's edits to the files are both the way to work on a film, and neither waits for the other. So a session keeps no draft to be saved and stops at no conflict. It writes each edit as it is made, reads in what is written from outside, and the last writer of a value wins. [Session](../engine/src/editor/mod.rs) · [Edits as history](../engine/src/editor/properties.rs) · [Headless tests](../engine/tests/editor_autosave.rs) · [Electron test](../host/test/electron-autosave.cjs) · [What is next](../docs/research/video-editor/toolings.md#e8--work-beside-an-agent-without-losing-work--a-first-slice-is-built)

This is the default of the session, so no host can leave it out. Final Cut Pro writes as it goes and has no Save. Resolve calls the same thing Live Save. Figma sends each change as it is made, and where two people change one property of one object the later one stands.

**When an edit is written.** An edit is written when it is finished: a typed value, a drop, a delete, an undo and a redo at once, and a gesture when it is let go. A drag on the timeline, a handle in the picture and a run of `setProperty` are in the hand until `finishPlacementMove`, `finishTransform` or `endRun`, and no step of them is written. The reply to the request that finishes an edit comes after the write, with `dirty` false. `dirty` is true only while something is in the hand, or after a write that did not happen. `unsaved` then says why, and the next write, or `save`, tries again.

**A change from outside.** The session reads it in whenever it arrives, as `reload` does, and nothing stays in conflict. A film that does not open, such as one half written, is refused, and the session keeps the film it had until a later write mends it.

**An edit in the hand when it arrives.** The session makes the edit again on the new text. An edit to a value names a layer and a value, so it changes those bytes and leaves what came from outside in the same file. A run of `setProperty` then goes on from the film as it now is, and is still one history entry. A handle gesture ends with what it had done kept: the state has no `transform`, and the kit lets go of the layer. A drag on the timeline is dropped. The reply carries a `notice` where an edit was dropped, with the reason, for a host to show.

**Finding the layer again.** An edit names a layer by its place among its siblings. An edit from outside can give that place to another layer. So an edit made again, and a history entry made on a changed film, is refused unless a layer of the same kind and name is still at that place. A selection is kept on the same rule, so a selected layer whose own values an agent changed stays selected. An id will replace this when the format writes one.

**History.** An entry for a change to the values of a layer holds the edits that take it back and make it again, beside the film as it was. While nothing has changed outside, an undo puts those files back, byte for byte. After a change from outside the files as they were would take that change away, so they are let go: an undo then makes the earlier value again on the text as it is now, and leaves what came from outside. It makes the earlier value whoever wrote the one it replaces, as Figma's undo does. An entry whose layer is gone answers `stepLost` and leaves history. An entry that has no edits is dropped when a change from outside is read in: a row moved, trimmed or switched, a removed layer and dropped media are still kept as copies of files.

**The order is the order of arrival.** No clock is compared. What is on disk is what the last writer left, and the next edit is made on it.

| Code | When |
| --- | --- |
| `outsideChange` | An edit met a file that changed on disk and has not been read in yet. The change is read in at once, and the edit can be sent again. |
| `stepLost` | An undo or a redo named a layer that is gone, or another layer is where it was. The entry leaves history. |

**A session that keeps a draft.** `n4 editor --manual-save` and `n4-host --editor --manual-save` open a session as it was before: edits stay in a draft until `save`, undo and redo restore the text of every file and work across saves, and a change on disk under an unsaved draft is a conflict. The draft is kept, `conflict` is true, and `reload` with `discardChanges` reads the disk. If a cancel cannot reinstall the first position because the disk changed, the draft stays open and undo holds the way back.

**What stays in the folder.** A drop that creates an artwork file writes it with the drop. An undo or a delete takes the row away and leaves the file, which the media pane then lists to be placed again.

## First headless proof

Run `just editor-test`.

1. Compare a masked, animated pair of native layers against rendered witness pixels. Query geometry twice and use the same layer address for hit testing and selection.
2. Toggle root V2 in Signal Atlas. Check the badge at frames 42 and 140, the unaffected middle shot at 86, the two disjoint picture ranges and clean audio.
3. Undo, redo and save. Check the exact diff of the index and fresh-open the result. Write the index from outside and check that the session reads it in with nothing in conflict. In a session that keeps a draft, keep it dirty while a second writer changes the index and verify that a conflicting save preserves both edits.
4. Pick the station symbol and wrapped survey title in their composed picture. Check click-through, marquee and geometry across a transformed isolated mask and a repeated placement. Edit a wrapped label, reload, verify the attached graphic moves, and reject a query for the old revision.
5. Pick the relief image through the plate mask. Check that a transformed video only picks during its source interval and that exposed implicit footage selects its shot placement.
6. Slide the opening `transmission` overlay of Signal Atlas by eight frames as a drag. Compare six frames with a fresh open of the expected index. Check the reordered row, the carried selection, a rejected overlap, the exact original text on return, one undo step, save and reopen. Slide a sound and check that only the mix is damaged. Write the index during a drag and check that the draft and the way back survive. Trim the end of the opening overlay. Check the parked edge frame, the damaged tail, the samples a longer tail adds, a rejected overlap and a sound that would run past its source. Reorder the nested `analysis` shot to the front from inside its own scope. Check the scope and selection at their new addresses, the overlay and sound rows, and two uses of `survey` trading addresses. [Placement tests](../engine/tests/editor_placements.rs) · [Row rewrite tests](../engine/src/project/rows.rs)
7. In a film that places one composition twice, enter the use that shows a window of it. Slide an overlay there, trim it with a drag from the other use, and reorder the composition's shots. Check the addresses reported under both uses, the limits from the composition's own rows, and the parked frame. Undo three steps to a clean film, redo, save, and check that only that composition's index changed and holds the expected text. Switch the composition's V2 track, write its index from outside, and check that the save reports a conflict. Repeat slide, trim and reorder inside `analysis` of Signal Atlas. [Composition regressions](../engine/tests/compositions.rs)
9. Hold the end of the first Signal Atlas shot in each mode. A plain trim eight frames shorter leaves eight black frames and moves nothing after them. A ripple brings each later picture eight frames sooner and makes the film eight frames shorter, and one undo returns it. A ripple at the head of the middle shot keeps its first film frame. A ripple or a roll on an overlay, and a roll with no shot on the other side, are refused. [Placement regressions](../engine/tests/editor_placements.rs) · [Row rewrite](../engine/src/project/rows.rs)
8. Trim the start of the opening Signal Atlas overlay by eight frames as a drag. Frame 4 loses the badge and every later frame is unchanged. Check the row with its in-point, the parked frame and one undo step. Roll the cut at frame 64 six frames later, held by the start of the shot after it, and check that only the frames between the two cuts change. Trim the end of the last shot and check its camera cuts and the black frames after it. Slide an overlay over another on its track and check that it lands on V3 and that a named track is refused. [Placement regressions](../engine/tests/editor_placements.rs) · [Reader rules](../engine/tests/index.rs)
