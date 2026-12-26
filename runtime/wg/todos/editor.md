# Editor backlog

The [NCF editor inventory](../ncf-authoring.md) describes current authoring. Earlier implementation notes and archived regression references below record the interaction designs for future NCF work. The notes of E3 and E4 describe a model of layers with a table of properties and a list of edits. [Its code](../../format/src/model.rs) is still there, but nothing has used the table or the edits since the move to NCF (`0f9e99a9c`, December 2, 2026). The editor finds each attribute itself.

Track planned editor work and open decisions here. For supported behavior and current verification, see the [editor session contract](../../spec/editor-session.md) and [regression guide](../../docs/tests.md). Milestone notes retain the implementation context and evidence from when each slice landed.

## Scripts and the working edit

**Open question.** When would a saved cut or a suggestion applied by the artist fail to preserve the intended edit and its history? [RFC 0017](../rfcs/0017-scripted-edits.md) records the question. [Route Card](../sdk-harness/received-edits.md) demonstrates the difference between two writers. No SDK feature is scheduled.

## Mesh-point attachment

- [x] **Test mesh-point rebinding.** The [handoff experiment](../../../sdk/python/experiments/attachment/README.md) restored contact after independent drawing edits, preserved unrelated source and verified a byte-identical second save. [Discussion #200](https://github.com/gridaco/nothing/issues/200)
- [ ] **Deferred · Adopt rebinding in the Python authoring SDK.** Replay the triangle and folding map through the documented editing API once it supports coordinated, conflict-checked edits from a clean install. [When to resume](../rfcs/0015-mesh-point-attachment.md#when-to-resume) · [Follow-up #201](https://github.com/gridaco/nothing/issues/201)

## Render and hit-test latency

- [ ] **Make first visits and pointer misses responsive on text-heavy scenes.** After removing duplicate outline work, first renders at frames 72 and 240 of Hinge Study took a median 727 ms on M2 Pro Metal in debug. At frame 0, Electron pointer moves over whitespace near (640, 298) still took about 615 ms. Compare cold and warm frames, full hit lists and ordinary hover against the same artwork with the labels removed. Profile repeated glyph outline construction on a parked frame. Verify exact glyph, stroke and mask coverage after text, font, frame and revision changes. [Example](../../examples/hinge-study/README.md) · [Measurement guide](../../docs/performance.md)

## NCF baseline parity

Use `b95c2ded` as the comparison for existing interaction behavior. Restore
each interaction through the NCF kernel and qualify it through its normal
host. Keep new authoring affordances in the [NCF inventory](../ncf-authoring.md).

- [x] **Canvas transform gesture.** Cover continuous move and resize,
  rotating and flipping the selection, immediate HUD handles, snap alignment,
  exact release, and one undo step. The Electron regression holds a picture
  while the HUD advances. The native case verifies that the live resize
  reuses the untouched prefix and matches the committed render.
  [Native regression](../../engine/tests/ncf_cutover.rs) · [Window regression](../../hosts/electron/test/electron-ncf.cjs)
- [x] **Geometry, opacity, static transform, and literal copy fields.** Read,
  write, undo, and reopen through the existing property commands.
  [Native regression](../../engine/tests/ncf_properties.rs)
- [x] **Continuous inspector edits.** A scrub has one history step and saves
  when it ends. Returning to the initial value restores the original bytes.
  [Native regression](../../engine/tests/ncf_properties.rs)
- [x] **Inspector scalar keys.** Restore the diamond, scalar key commands, and
  unit-preserving edits on the occurrence's clock.
  [Session contract](../../spec/editor-session.md#keying-a-value)
- [ ] **Keyframes beyond the inspector.** Expose fractional key addresses and
  overlapping tracks. Restore displaying and moving keys in the timeline and
  extend canvas keying beyond the existing Move gesture at the playhead.
- [ ] **V1 · Scale and Rotate a keyed 2D layer from the HUD.** Keep the handles
  available when position is animated and the gesture has an editable target.
  Verify a turn about the authored pivot that preserves every position key, and
  a scale drag that holds the opposite edge by writing scale and the required
  translation at the playhead. Cover existing and inserted keys, live preview,
  cancel, one-step undo and save/reopen through the native editor and Electron.
- [x] **Center the rotation pivot of a dropped still.** Center the wrapped
  geometry while preserving the drop position. Verify a quarter turn and reopen.
  [Native regression](../../engine/tests/ncf_timeline.rs)
- [ ] **Center registration when the editor gains rectangle drawing.** Put the
  rectangle's geometric center at the drawable origin. Draw an off-center
  rectangle and verify the center stays fixed throughout a HUD rotation.
- [x] **Show the pivot on the transform HUD.** On selection and during rotation,
  draw a crosshair at the pivot sampled at the playhead. Dragging through it in
  Move mode moves the artwork. Make the crosshair draggable in **Edit pivot**.
  Verify a centered rectangle, an animated pivot, an off-box hinge, and the
  shared rotation center of a multiple selection. [Point controls](../../spec/editor-session.md#pivot-and-geometry-registration-controls)
- [x] **Show the geometry anchor while editing Resize from.** Expose this
  control for rectangles, circles, and ellipses. While it is active, distinguish
  the geometry anchor from the passive pivot crosshair. Draw one marker when
  they coincide. Test a sign registered at its left edge with a bolt near its
  right edge. Increasing its width must hold the left edge fixed. Rotating it
  must hold the bolt fixed. [Electron regression](../../hosts/electron/test/electron-pivot.cjs)
- [ ] **Later · Revisit passive pivot visibility.** Check how often the pivot
  and resize handles overlap on edge-registered or offset artwork. Consider showing the pivot only in
  **Edit pivot**, as a HUD display rule using the existing point tool.
- [ ] **Shape and text HUD details.** Restore contour and baseline marks,
  mask-clipped selection outlines, and near-hit selection for slender
  artwork. The protocol, the client and the overlay still hold the two marks.
  Qualify coverage with geometry, alpha and luminance masks and
  image paint. How labels and paths did it:
  marks (`9da0cfeae:runtime/engine/src/editor/geometry/outline.rs`) and
  near hits and masks (`9da0cfeae:runtime/engine/src/editor/geometry.rs`)
- [ ] **Warm release and outside saves.** Retain the accepted render worker
  through eligible pose-only commits. Restore semantic undo and compatible
  reload around a held edit once target identity is reliable.
  [Headless replay](../../engine/tests/measure_transform_drag.py)
- [ ] **Name tests that run.** Ten places in the
  [editor session](../../spec/editor-session.md), the
  [host protocol](../../spec/host-protocol.md) and
  [image formats](../../spec/image-formats.md) name a test in `b95c2ded` as the
  regression of a rule. These tests no longer run. Name the test of today that
  holds the rule, or write one.

## Text editing

The NCF editor supports plain multiline copy through the canvas and the inspector fallback. It holds copy containing spans read-only because the current edit replaces the whole string and animations can target span IDs. [Current property contract](../../spec/editor-session.md#reading-and-setting-a-value) · Animated headline (`b95c2ded:n4/examples/kinetic-headline/call.xml`)

- [ ] **Edit copy that contains spans.** Let an author edit an existing span on the canvas or in the inspector while preserving its ID, other spans, and the animations and attachments that refer to the text. Define how edits across span boundaries and deletion of a referenced span affect those references. Prove it by changing `2.0` to `2.10` in Kinetic Headline and checking that the colour passes still target the version at the same times. Kinetic Headline edit case (`b95c2ded:n4/examples/kinetic-headline/README.md`)
- [ ] **Author rich text.** Let an author select a character range and apply formatting, such as a different font or fill, within the same paragraph. Expose paragraph controls for font, size, and wrap width. Preserve range formatting and animation bindings through editing, undo, and reopening saved files. Define the range model in terms of authored text, with serialization owned by the format adapter. [Format boundary](../rfcs/0012-authoring-model.md#layers-that-outlast-a-format) · [NCF text vocabulary](../../../ncf/spec/text.md)
- [x] **Edit existing plain text directly on the canvas.** The engine supplies shaped caret and range geometry, the Electron host bridges keyboard and IME input, and the editor commits through Copy. [Text edit contract](../../spec/editor-session.md#editing-plain-text)
- [ ] **Carry a timeline selection through text click-away.** A click on a clip can commit a draft before its queued timeline selection runs. Preserve the click intent across that commit when the target still exists, including while IME composition settles.
- [ ] **Use visual-order arrow navigation across bidirectional runs.** Keep logical grapheme ranges for editing and follow the shaped visual caret order for horizontal arrow keys. Qualify native IME candidate placement with the OS input source as well as Chromium's composition harness.
- [ ] **Qualify shaped text for direct manipulation.** Shaped text already retains glyph positions and logical source ranges. Exercise those mappings with ligatures, combining marks, and bidirectional text as the editor gains range editing and character-level transforms. Compare glyph edges and preview/export agreement when enlarging or rotating an outlined glyph. [Layout tests](../../engine/src/render/ncf/text/edit/layout.rs) · [Kinetic headline exercise](../research/video-editor/production-recipes.md#a-kinetic-headline)

## Editor milestone

1. **Live project reload — complete.** A save is validated by the open session. The windowless client and viewer consume the same accepted revision and damage report. [Reload contract](../../hosts/electron/README.md#live-project-reload)
2. **Editor session.** A user selects an authored object in the picture, issues an edit and can reopen the result from disk. Rust owns interaction state, HUD geometry, history and writeback. Electron and MCP are development harnesses for the same editor contract. [Editor session RFC](../../spec/editor-session.md)
3. **Editing what is in the film.** A user changes a property, a key or text, adds and removes things, and drops media in, alongside an agent that writes the same files. [Editing milestones](#editing-milestones)

### Editor session tasks

- [x] **Pick and inspect native 2D layers headlessly.** Rust exposes selection and sampled geometry at a given document revision and project frame. The test checks a masked overlap against rendered pixels and distinguishes two uses of shared artwork. [Geometry and HUD](../../spec/editor-session.md#geometry-and-hud)
- [x] **Pick images and video by their display bounds.** Apply transforms and masks to media layers. A click on exposed implicit shot footage selects its timeline placement. [Geometry and HUD](../../spec/editor-session.md#geometry-and-hud)
- [x] **Prove the first persisted edit.** Root V2 visibility is a typed intent against a split master. The CLI exercises undo, redo, save and reopen, preserves comments, and rejects a conflicting external write. The [headless test](../../engine/tests/editor_tracks.rs) checks root-track visibility, picture damage and persistence across reopen. [First headless proof](../../spec/editor-session.md#first-headless-proof)
- [x] **Wire the Electron harness to the core session.** Picture and timeline selection use the same native editor state. Rust rasterizes the preview outline. Signal Atlas exercises the track switch, undo, redo and save. [Try the editor](../../hosts/electron/README.md#try-the-editor)
- [x] **Slide an overlay or sound on the timeline.** Dragging a V2 or A1 clip rewrites one master row through a typed intent. The timeline moves the clip under the pointer at once, the picture follows as the engine installs each step, and the whole gesture is one undo step. The [headless test](../../engine/tests/editor_placements.rs) compares the result with a fresh open and the Electron test (`b95c2ded:n4/hosts/electron/test/electron-slide.cjs`) drives the real pointer. [History and writeback](../../spec/editor-session.md#history-and-writeback)
- [x] **Reorder shots on the timeline.** Dragging a V1 clip lifts it. The other shots close up and leave room where it would land, and it drops into the nearest gap. Overlays and sound at that level stay in film time. [Headless test](../../engine/tests/editor_placements.rs) · [Precedent](../research/video-editor/design-precedents.md#moving-clips-in-final-cut-pro-and-blender)
- [x] **Author timeline and placement markers.** Create a point or range, edit it, or remove it through the editor and headless session. A parent timeline displays the shared child cues within each use's window. [Timeline contract](../../../timeline/spec/README.md#timeline-markers) · [Editor contract](../../spec/editor-session.md#marker-views-and-edits)
- [ ] **Let attached clips follow their shot when shots are reordered.** A ripple already carries an overlay or a sound with the shot under its first frame, and a reorder leaves them in film time. Users of a magnetic editor expect a title to travel with its shot: Final Cut Pro moves connected clips when storyline clips are rearranged, and its grave accent key holds them in place. Users of a track editor expect only the dragged clip to move. Make this a fourth field of the kit's editing model, on for `magneticEditing` and off for `trackEditing`, with the alternate key giving the other. The engine takes it as a parameter of the reorder, as it takes the trim mode. A music bed that starts under the first shot then moves with it in the magnetic model, which is Final Cut Pro's behavior and the reason for the key. [Precedent](../research/video-editor/design-precedents.md#trimming-a-shot) · [Editing models](../../web/editor-kit/src/timeline/index.ts)
- [ ] **Store a connection where the first frame is not the right one.** Attachment is read from the rows: a clip belongs to the shot under its first frame. Final Cut Pro lets the author move the connection point. A stored connection would need a place in the row grammar and a rule for a clip that starts before its shot or runs past its end.
- [x] **Trim the end of an overlay or a sound.** The end of a V2 or A1 clip is a handle. The edge follows the pointer, the playhead and picture park on the last frame the clip keeps, and only the tail is damaged. [Headless test](../../engine/tests/editor_placements.rs) · [History and writeback](../../spec/editor-session.md#history-and-writeback)
- [x] **Show the film's end boundary when playback finishes.** At natural completion, move the timeline playhead to the film's exclusive end and hold its last picture. Frame stepping still targets playable frames. Left from the completed position returns to the start of the last frame. A pause on that frame parks at its start, and looping wraps directly to the first frame. [Playback protocol](../../spec/host-protocol.md#natural-completion) · [Editor transport](../../web/editor-kit/README.md#transport-and-markers)
- [x] **Let the end of a placement cut its artwork.** A layer timed past the end of its placement is cut there, through groups that have no span of their own. `n4 check` reports each one as a warning, so an author still learns that a shorter use shows less. Span rule (`b95c2ded:n4/format/spec/sequence-xml.md`)
- [x] **Stop a sound's edge at the end of its source.** The prepared mix keeps how many samples each source supplies, and the trim range ends there.
- [ ] **Cut a `<video>` layer at the end of its placement.** It must still fit, so an overlay or shot holding one cannot be trimmed shorter than that layer.
- [ ] **Finish the edits that change one row.** Roll a camera cut, point a placement at another detail and mute a sound track. Each reuses the row rewrite and the gesture history of the slide.
- [x] **Give a placement an in-point.** A row may end with `in <frames>`, as in `[128,192) A1 score in 128`. The placement's clock reads that frame at its first frame, for artwork, footage and sound. Camera cut rows stay in placement frames. Every established format stores this on the use. [Format](../../../timeline/spec/README.md#in-point) · [Precedent](../research/video-editor/design-precedents.md#where-a-clips-in-point-lives) · Render comparisons (`b95c2ded:n4/engine/tests/placement_inpoint.rs`)
- [x] **Let a nested edit show a window of itself.** A composition has its own length and a row shows `in` to `in` plus its length of it. [Compositions](../rfcs/0011-compositions.md)
- [x] **Trim, ripple and roll by hand.** Either end of a clip is a handle. The edge of a shot takes a plain trim, a ripple or a roll as the request names it, and the kit's editing model maps the pointer to one of them. A trimmed start writes `in` and leaves what remains on its film frames. [History and writeback](../../spec/editor-session.md#history-and-writeback) · [Headless test](../../engine/tests/editor_placements.rs) · Electron test (`b95c2ded:n4/hosts/electron/test/electron-slide.cjs`)
- [x] **Allow gaps and numbered tracks.** V1 may have gaps, which are black. `V2` and up are overlays and `A1` and up are sound. A slide onto a taken track lands on the nearest free one. [Format](../../../timeline/spec/README.md#rows) · [Precedent](../research/video-editor/design-precedents.md#tracks-gaps-and-overlaps)
- [ ] **Slip a clip and split at the playhead.** A slip changes `in` and keeps the interval. A split writes two rows from one.
- [ ] **Mirror the ripple of Premiere and Resolve in the track model.** Their manuals could not be read, so `trackEditing` ripples with Final Cut Pro's rule for connected clips. Find what they do with a clip on another track that spans the rippled edge.
- [ ] **Drag inside a use that shows a window of its composition.** The timeline lists only the rows in the window. Show the whole composition with the part outside the window shaded, as Final Cut Pro does for a compound clip.
- [ ] **Let a drag make the film longer.** An end stops at the current end of the film. A command can go past it.
- [ ] **Draw in-points in the SDL inspector.** Its reported frames account for an in-point. Its drawn layer bars and keys do not yet.
- [ ] **List a scene's keys in the inspection.** The timeline of the app and the SDL inspector draw the keys in a layer's `tracks`, and `nothing inspect` prints them. No scene fills that list yet. Read them from its `<animate>` elements, on the clock of the layer that owns them. Test: the keys of a turned layer in [the SDL inspector](../../hosts/native/src/player/inspector.rs).
- [x] **Place the Signal Atlas reprise with an in-point.** Both sound rows name `assets/pings.wav`, and the reprise reads it from frame 128. The two one-line details are gone.
- [x] **Switch any overlay or sound track.** `track V3 off` and `track A1 off` are lines of the index, one for each track. The switch is authored: it is saved and the export follows it, as a track's eye and mute are in Premiere and Resolve. The timeline shows a switch on each such lane. [Format](../../../timeline/spec/README.md#rows) · [Headless test](../../engine/tests/editor_tracks.rs)
- [x] **Show each sound's waveform on its clip.** The mix writer keeps the peaks of each clip, and the timeline draws them on the clip in place of the single mix row. [Host](../../hosts/electron/README.md)
- [x] **Select with a marquee in the timeline, and start one anywhere in the preview.** The host draws both rectangles under the pointer. The engine selects layers from the preview's area, and takes the clips a timeline rectangle covers as a list of targets. Electron test (`b95c2ded:n4/hosts/electron/test/electron-editor.cjs`)
- [x] **Draw an outline that shows what a layer is, and forgive a near miss.** The editor core describes each layer's outline: the part of its box that its ancestors' masks leave showing, baselines for text and the contour of a path or a rounded rectangle. Each kind is a rule in an ordered list and a layer without one keeps its box. A pointer picks a slender layer from three screen pixels away, and the edge of a large shape stays exact. The host only reports the size of its screen pixel. [What the outline shows](../../spec/editor-session.md#what-the-outline-shows) · Headless test (`b95c2ded:n4/engine/tests/editor_outline.rs`)
- [x] **Zoom the preview and draw the outline at the size of the screen.** The host kit owns zoom and pan: fit, true size at one screen pixel for each picture pixel, zoom about the pointer, and a pan that stops at the pane's edge. It reports the view with each outline request. The engine draws the outline in the pixels of that view, with line widths in points, so a line is as wide and as sharp at every zoom. The session keeps no view. Handles for direct manipulation can be drawn for the same view. [The view an outline is drawn for](../../spec/editor-session.md#the-view-an-outline-is-drawn-for) · [Zoom model](../../web/editor-kit/src/view/viewport.ts) · Headless test (`b95c2ded:n4/engine/tests/editor_outline.rs`)

Open decisions. Each needs a policy first and then a regression test at the headless engine level, beside the tests named.

- [ ] **Decide how far the preview pans and which keys zoom it.** The picture stops at the pane's edge and is centered when it fits, as a video viewer does. Figma lets the canvas move freely, which leaves room beside a zoomed picture to start a marquee. Space plays, so there is no Space-drag hand. The middle button and the wheel pan. Command with plus, minus and zero belongs to Electron's page zoom in the default menu, so stepping in and out has no key yet. Test: the limits in [viewport.test.ts](../../web/editor-kit/test/viewport.test.ts).
- [ ] **Bound the cost of an outline tile.** A tile covers the selection's box inside the pane, in screen pixels. A layer that fills a large pane on a dense display is tens of megabytes of mostly empty pixels for each change of hover, selection or view. The host moves the last tile with the view until the next one arrives, so a zoom does not wait. Decide between strips along the edges, a mask with two levels, and a limit on the tile. Test: the bytes of a tile for a full-pane box, in [hud.rs](../../engine/src/editor/hud.rs).
- [ ] **Follow the shape of a mask, an SVG and an image.** The outline is cut by the bounds of a mask, so a rounded mask cuts square. An imported SVG, an image with transparent padding and a 3D object are outlined by their boxes. Each needs a contour from its source. Test: `outline` of a child under a rounded mask, in editor_outline.rs (`b95c2ded:n4/engine/tests/editor_outline.rs`).
- [ ] **Reach a layer occluded by a sibling.** A second tap drills down the hierarchy of the frontmost hit, and Command or Control reaches its leaf. Decide whether to offer a way to pick siblings beneath that hit. [Current viewport picking](../../spec/editor-session.md)
- [ ] **Act on several selected clips.** A marquee can select several clips, and every edit still takes one. Decide what a move does with clips on different tracks, and what a ripple does when it meets a clip outside the selection. Deleting needs the delete edit itself, and shift-click should extend a selection. Test: one `movePlacement` over several occurrences compared with a fresh open, in [editor_placements.rs](../../engine/tests/editor_placements.rs).
- [ ] **Switch V1 and add a solo.** A shot has no switched-off state in the painter, so V1 has no switch. Decide whether a switched-off V1 is black or shows the tracks beneath, and whether its sound and camera cuts stay. A solo is a monitor state of the live session and is not saved. Test: picture and mix with V1 off, in [editor_tracks.rs](../../engine/tests/editor_tracks.rs).
- [ ] **Decide the size the preview renders at.** The preview renders the film's size and the window scales it, which is what Premiere, Resolve and Final Cut Pro do with a sequence. Zoomed in, the film shows the pixels it has. Vector and text artwork could instead be rendered at the size of the viewer on a dense display, as a design tool does. That makes the preview differ from the export in antialiasing and in any effect measured in pixels. Test: a frame rendered at twice the size against the export frame scaled up.
- [x] **Let a person keep working when files change externally.** The default session writes finished edits as they happen and replays supported edits over outside changes. The remaining cases are tracked in [E8](#e8--work-beside-an-agent-without-losing-work--a-first-slice-is-built).

- [x] **Build direct manipulation on those commands.** Convert a selected layer's gesture through the evaluated parent transform, distinguish a base edit from setting a key, preview the gesture and commit one undo step. See [E1](#e1--move-turn-and-scale-a-layer-in-the-picture--built) and [E4](#e4--animate-a-value-and-shape-its-easing--a-first-slice-is-built).
- [ ] **Identify the changed property or key inside an occurrence.** Use an authored identity that remains meaningful across a revision and can serve editor commands. [Review walkthrough](../research/video-editor/live-edit-demo.md)
- [ ] **Pick through transparent image pixels.** Add an alpha-aware image hit area over the accepted asset. Prove that transparent padding and holes can pass a click to the layer beneath.
- [ ] **Resolve picking through effects.** Keep an authored layer pickable for coverage-preserving effects such as RGB grade. Define how blur, shadows, erasure, and custom shaders contribute to the hit area or obscure targets underneath.
- [ ] **Select backdrop adjustments.** Expose the authored adjustment region for editing and define how its preview hit competes with the picture underneath.
- [ ] **Edit masks and spatial elements directly.** Give an attached mask an edit target under its owner. Add depth-aware picking for 3D meshes and planes and explicit editor targets for cameras and lights.

### Editing milestones

The first editor slice rewrote timeline rows and track switches. The [authoring model RFC](../rfcs/0012-authoring-model.md) records the decisions for editing artwork and creating or removing objects. The [November 30 handoff](../research/video-editor/editor-status.md) records the state when the first slices landed.

Each milestone below ends in something a person can do in the editor that they could not do before. The engineering it needs is listed under it and is built for that milestone and no further. In each, the editor core decides what an action means, and the host draws it and reports input. They are in the order they build on each other.

| | A person can | The model work it carries |
| --- | --- | --- |
| E1 — built | Move, turn and scale a layer in the picture | The transform, and writing one value back into a detail |
| E2 — built | Bring media in by browsing and dropping | Media placed by a row, one unit of time, and adding a row and an artwork file |
| E3 — a first slice is built | See and change any value of a layer | One property type, one vocabulary, a version in every file |
| E4 — a first slice is built | Animate a value and shape its easing | One kind of key |
| E5 — delete is built | Delete, duplicate, copy and add | Identity, and the film kept as a tree |
| E6 | Give a clip its own look and level | Properties of a use |
| E7 | Use a composition like any clip, and open it | A composition on any track |
| E8 — a first slice is built | Work beside an agent without losing work | Edits written as they are made, and made again on a film changed from outside |
| E9 | Edit a long film | Measured cost of every step above at scale |

Bringing media in came second. It builds on E1 and needs nothing from the properties pane or from keys. It did need the first edits that create something, a row and an artwork file, so those were built there and are reused when E5 adds the rest.

**First slices, from E3 on.** Decided November 30, 2026. The format of a film is going to change, more than once, and a proposal for the first change is written and is to be read after these slices. So each milestone from E3 is built first as a slice: the whole path from a gesture to the file, for a few properties, on the format as it is today. A slice shows the pattern and how it grows. What a milestone would change in the format waits for the format change, so no film is converted twice.

- **Built in full in each slice:** the part that outlasts a format. The model says what a film is made of, the format module alone knows how a file spells it, and the editor and the host speak only in the model's terms. [The layers](../rfcs/0012-authoring-model.md#layers-that-outlast-a-format)
- **Kept narrow:** how many properties, kinds and examples a slice covers.
- **Left for the format change:** every change to what a file says, the converters, the replacement of the painter's reader, and the names the Python SDK exposes.

| | The first slice | What it needs of the format |
| --- | --- | --- |
| E3 — built | An inspector with one property of each value type and the transform | Nothing new |
| E4 — built | Keys on a number and a pair in today's `<animate>`: add, move and delete a key, and choose an easing from a list | Nothing new |
| E8 — built | Each edit written to its file as it is made, and an outside change taken in with the pending edit made again on top of it | Nothing |
| E5 | Duplicate a clip and add a rectangle, with ids held in the session | A layer added to a file. No id is written. |
| E7 | A composition on V2, drawn in place, with no properties of its own | A composition row above V1 |
| E6 | One property of a use, such as a sound's level | A new syntax under a row |

- [ ] **Decide the order of the slices.** E3, E4 and E8 are built. Proposed for the rest: the format proposal, then E5, E7 and E6. E3, E4 and E8 rest on a property, a value, a key and an edit made again on a changed file, which any format of layers with named values keeps. E8 came before the proposal because it says what a format has to give for a person and an agent to write the same film: an id that outlasts an outside edit, an edit that can be taken back, and rows that are edits as values are. E5, E6 and E7 are about identity, rows and what a clip holds, which is where a new format is most likely to differ, and E6 cannot be built without inventing syntax under a row. Open question for the owner of the proposal: does it change the index and how files divide a film, or only how artwork is written? If only artwork, all six can be sliced now.
- [ ] **Carry the public examples through the format change.** Convert the example films, render their poster frames for comparison with the checked-in posters, and validate them with `just examples-check`. [Example films](../../examples/README.md)

**What remains, as six steps.** Recorded November 30, 2026, after the slices of E3 and E4. The E numbers say what a person can do. Underneath them are fewer steps, and each is a change the later ones stand on. A slice shows a pattern on today's format. A step is where a milestone becomes whole.

| Step | Underneath | A person then | Finishes |
| --- | --- | --- | --- |
| 1 · The files are the film — a first slice is built | Each edit written to its file as it is made. An outside change read in, with an edit that was pending made again on what is there. History kept as edits, so it outlasts a reload. Nothing of the format. | Never saves, loses no work to a crash, and keeps working while an agent writes | The first half of E8 |
| 2 · The format change | One vocabulary and a version in every file. Opacity as a value and alpha on a colour. One kind of key and one clock rule. The painter read through the format module, and the older reader and its JSON vocabulary retired. Converters for every film, and the names the Python SDK exposes. | Reads every value of a layer in the inspector and keys any of them. A film made before opens as it did. | E3 and E4 |
| 3 · Identity and the film as a tree | An id on what the editor has touched. The model holds the film as a tree. The index goes behind the format module as artwork has. A writer that adds a layer to a file. | Adds a title and a shape, duplicates, copies, pastes and splits. What is selected stays selected through each. | E5 |
| 4 · A clip with values of its own | Properties under a row. A clip with a transform or an opacity drawn apart. A mix that reads a keyed level. V1 a track like the others. | Fades a clip in, sets the level of a sound, scales a clip in the picture, and puts a composition on any track and opens it | E6 and E7 |
| 5 · Work beside an agent | A layer found by its id after an outside edit. Rows made again as values are. A review of an outside change. | Sees what an agent changed, and takes it back as they take back their own edit | The second half of E8 |
| 6 · Scale | An edit that rereads what it changed and not the whole film. Every cost measured on a generated long film. | Edits a film of an hour without waiting | E9 |

- **Step 2 is the large one.** It shows a person nothing new on the day it lands, and steps 3 and 4 cannot be finished before it: an id, a property under a row and an opacity each need a place in a file. Steps 1 and 6 need nothing from it.
- **How thin the slices are.** The inspector lists nine values, and a layer has many more: its size, opacity, stroke, a text's font and width, each effect. Two of the nine take keys. The editor creates a clip from a dropped file and nothing else, so a film cannot yet be started in it from an empty folder.
- **What a person will expect that no milestone holds.** Each needs a decision before it has a place here.
  - [ ] **A transition between two shots, and the speed of a clip.** E5 and E6 name both as not yet.
  - **Type in the picture and choose the font and size.** See [text editing](#text-editing).
  - [ ] **Snap to a neighbour.** A shot lands in the nearest gap and a drop on V1 at the nearest cut. Viewport drags snap to visible layers and the picture frame. Timeline snapping for slid clips and dragged keys is pending. [Viewport snapping](../../spec/editor-session.md#moving-turning-and-scaling-a-selection)
  - [ ] **Change several things at once.** "Act on several selected clips" and "Change several layers at once" record the two halves.
  - [ ] **Edit a mask, an effect and a 3D object.** "Edit masks and spatial elements directly" records it.
  - [ ] **Cut, copy and paste, and the keys an editor has for them.** These come with step 3, and their shortcuts are not chosen.

#### E1 · Move, turn and scale a layer in the picture — built

- **A person can** select layers in the preview, drag them together, turn them from just outside a corner, scale them by the sides and corners of their box, and flip them by pulling a handle through. The cursor shows what a press would hold. Shift constrains each gesture and Escape restores the original pose. One gesture is one undo step. Save writes the edited layer values. [Gestures](../../spec/editor-session.md#moving-turning-and-scaling-a-selection)
- **In the file** a layer has `position`, `pivot`, `rotation`, `skew` and `scale`. A position may be a fraction and a scale may be negative. `scale` is one factor or two, and the `scale-x` and `scale-y` attributes are gone. XML (`b95c2ded:n4/format/spec/sequence-xml.md`) · Converter (`b95c2ded:n4/format/migrations/convert-transforms.py`)
- **Underneath:**
  - The five values, the matrix made from them and the reading back. [Code and tests](../../engine/src/editor/transform.rs)
  - A layer found in its XML by the indexes of a layer reference, and its attributes rewritten in place. [Code and tests](../../format/src/ncf/source.rs)
  - Details are part of the draft, with undo, save and the conflict check.
  - Gesture intents in the core, and a square on each corner in the outline tile. [Code](../../engine/src/editor/handles.rs)
  - The painter takes a skew, a mirrored scale and a position that is not on whole pixels.
- **Done:**
  - A headless edit on a turned child of an unevenly scaled group lands on the matrix asked for, and the bytes outside the changed element are the same. Headless tests (`b95c2ded:n4/engine/tests/editor_transform.rs`)
  - The Electron test drags a layer, turns it, scales it, cancels a drag and undoes each, with real pointer input. Electron test (`b95c2ded:n4/hosts/electron/test/electron-transform.cjs`)
  - One step of a drag takes 14 ms on Signal Atlas and 25 ms on a generated film of an hour with 2,160 rows over 40 files, in an optimized headless build on the development Mac. Each step still rereads the whole film. Measurement (`b95c2ded:n4/engine/tests/measure_transform_drag.py`)
- **Short of the plan:**
  - [ ] **Allow a scale of zero.** The reader refuses it and a handle stops a thousandth short. The painter's bounds divide by a scale. It matters once a scale is keyed from nothing, in E4.
  - [x] **Hold several layers at once.** Move, turn, or scale the eligible selection with shared handles. [Shared transforms](../../spec/editor-session.md#moving-turning-and-scaling-a-selection)
  - [ ] **Reach a handle outside the pane.** A layer turned or moved past the edge of the picture has corners the fitted pane does not show. This joins "Decide how far the preview pans and which keys zoom it".
  - [ ] **Move the pivot by hand.** A turn goes about the pivot the file states, which is the layer's origin unless written. The intent that moves a pivot and keeps the picture is not built.
  - [ ] **Carry a position as one number in the model.** The reader splits a position into whole pixels and a remainder for the painter. E3 rebuilds the model on properties.
  - [ ] **Measure a drag in Electron with an optimized sidecar.** The harness runs a debug sidecar, where the engine drew 7 of 30 pointer steps in 0.7 seconds. The headless numbers above are the optimized ones.
- **Not yet:** a layer whose scale is keyed, or whose place is keyed by grouped poses or on each axis apart, shows its outline without handles. A keyed position or rotation has handles since E4. Every handle changes `scale`; a rectangle and a text get handles for their own box in E3. A pivot is in pixels until E3.

#### E2 · Bring media in by browsing and dropping — built

- **A person can** see the compositions, the artwork and the media of a film in a pane, with the length and size of each, and drag one onto the timeline. Where it would land is drawn as it is dragged. Over V1 it goes in at the nearest cut and the film after it moves later, or with Option it overwrites what is there. Over another track it lands on the nearest free one. A movie or an image dragged onto the picture becomes a layer about the pointer, selected, with the handles of E1. A movie brings its sound. A file dragged in from the Finder is copied into the film and placed. One drop is one undo step. [What a drop means](../../spec/editor-session.md#bringing-media-in)
- **In the file** a row names a movie or a sound as it is on disk, with its extension, and says where it starts with `in <frames>`. A path with a space is in double quotes. [Format](../../../timeline/spec/README.md#media-in-a-row) · Converter (`b95c2ded:n4/format/migrations/convert-media-rows.py`)
- **Underneath:**
  - Rows that name media, read into the same shot and sound the one-line details gave. [Reader](../../engine/src/project/composition.rs)
  - One edit that adds rows to an index: an insert that ripples, an overwrite that trims, removes and splits the shots under it, and a landing on a free track. The writer that removes a row is here, because an overwrite needs it. [Row edits](../../engine/src/project/rows.rs)
  - A file the working edit creates. It is part of the draft, is written by save and leaves with undo.
  - The list, the measuring of a file as the engine will read it, the rules for each kind, and import. [Code](../../engine/src/editor/media.rs) · [Probe](../../engine/src/media/probe.rs)
  - In the kit: the pane, a drag by pointer, ghosts on the timeline and the picture, and the drop from the Finder. The ghost is drawn from what the kit knows and redrawn when the engine has said where the drop lands. [Pane](../../web/editor-kit/src/view/media-pane.ts) · [Ghosts](../../web/editor-kit/src/view/media-drop.ts)
- **Done:**
  - Each kind of drop is compared byte for byte with the film written by hand, and the saved film equals a fresh open. Headless tests (`b95c2ded:n4/engine/tests/editor_media.rs`)
  - The Electron test drags a movie onto the timeline, plays through it, drags an image onto the picture and holds it, and brings a sound in from outside, with real pointer input. Electron test (`b95c2ded:n4/hosts/electron/test/electron-media.cjs`)
  - Signal Atlas and Field Unit name their sound in the row.
  - On Signal Atlas, in a debug build on the development Mac: the first list of its eight entries takes 84 ms and the next is answered from what was measured. The first landing of a sound takes 41 ms, which is the decode that counts it. Placing that sound takes 186 ms and placing an image on the picture 94 ms, each with the reread of the film an edit has today.
- **The look, after E2.** The window now follows Final Cut Pro, with the person's reference as a second cue: a toolbar, the browser beside the viewer and the timeline under both, parted by hairlines that resize the browser and the timeline and are remembered. Clips are coloured by what they place, a selection is outlined in yellow, the playhead is white and the skimmer red, and a track's switch is an eye or a speaker. No feature was added for the look. [Host guide](../../hosts/electron/README.md)
  - **Skim an entry in the browser.** Each entry shows a poster. Moving over it skims it in the entry and over the film in the viewer, as a browser clip does in Final Cut Pro. The engine draws the entry from an index of its own made in memory, so looking changes nothing. A `media` request, beside `hud`. [Session](../../spec/editor-session.md) · Headless test (`b95c2ded:n4/engine/tests/editor_media.rs`)
- **Decided while building.** Each follows the editors named, and can be reopened.
  - A drop onto the picture adds a clip at the playhead on a free track above V1, as a drop onto the viewer does in Premiere, Resolve and Final Cut Pro. It does not add a layer to the artwork of the shot under the pointer, which would change every use of that artwork.
  - A drag onto V1 goes in at the nearest cut. Final Cut Pro splits a clip only for an insert at the playhead, which waits for the split in E5.
  - A picture that a row cannot place yet becomes the one layer of an artwork file of its own, at its own size, as Premiere places a clip. A movie row on V1 fills the frame, as a footage shot always has.
  - An import copies into `assets/`, as Final Cut Pro copies into its library by default. Linking is a flag of the command.
  - A still lasts five seconds, as in Premiere and Resolve.
- **Short of the plan:**
  - [ ] **Save a color interpretation override for a footage source.** Let a user correct an assumed input profile. Every use of the source shares the saved interpretation across preview, thumbnails, and export.
  - [ ] **Retire the one-line details for a movie and a sound.** They still open, because a sound's level has no other home until E6, and the engine's own fixtures use the JSON vocabulary until the format changes. The examples, the editor and the format page use rows.
  - [ ] **Give every layer the clock of its parent.** A `<video>` still reads the clock of its shot from inside a timed group. This changes what existing films show, and belongs with the one kind of key in E4. A dropped movie is a top-level layer, where both clocks agree.
  - [ ] **Add a layer to an artwork file that exists.** A drop writes a new file with one layer. Adding into a file comes with the title and the rectangle of E5.
  - [ ] **Tie a movie's sound to its picture.** The two rows are added together and move apart. This joins "Store a connection where the first frame is not the right one".
  - [ ] **List an SVG, and artwork the draft has created.** An SVG needs its size without being painted. A new artwork file shows in the pane after a save.
  - [ ] **Place every file of a drop from the Finder.** All are copied in and the first is placed.
  - [ ] **Drive the drag from the Finder in a test.** The Electron test calls the import through the bridge.
  - [ ] **Remove what an undone drop created.** A saved artwork file that an undo or a delete no longer uses stays on disk, and is listed to be placed again. A copied import stays too. A file that was never saved does leave with its row.
  - [ ] **Hear a sound when it is skimmed, and show its waveform.** A sound's tile is a plain green card. Final Cut Pro plays audio while skimming. Open decision: whether a skim plays sound by default. Test needed: a headless `media` request that returns the peaks of a sound, and an Electron check that its tile draws them.
  - [ ] **Choose a poster frame.** A poster is the first frame, which is blank for a film that fades in. Final Cut Pro uses the first frame and Premiere lets a person set one. Open decision: first frame, a set frame, or the first frame that is not empty. Test needed: a headless `media` request for an entry that fades in.
  - [ ] **Draw the browser's posters and skimmed frames off the editor's thread.** A media picture is drawn on the session's own thread, between edits, like a `hud` tile. Measure on a long film with E9.
  - [ ] **Measure a list and a drop on a long film.** Each file is measured once with `ffprobe` and kept while it does not change. A drop decodes the whole sound of a file to count it, as the mix does. This joins E9.
- **Not yet:**
  - A dropped clip cannot be fitted, scaled, faded or levelled as a clip, until E6. It lands as it is.
  - A composition is dropped on V1 only, and a movie or an image above V1 is a layer in an artwork file of its own, until E7.
  - What was dropped is selected by its place, as a row is today. Ids come with E5.

#### E3 · See and change any value of a layer — a first slice is built

- **A person can** select a layer in the picture and read its values in an inspector beside the viewer: its name, position, pivot, rotation, skew, scale and blend, the fill of a rectangle or a text, and the copy of a text. They type a number or drag it sideways, pick or type a colour, edit the copy and choose a blend. A value the file leaves out shows its default. A keyed value says it is keyed. A wrong value is refused with the reason. Each change is one undo step, and a whole drag is one. Save writes the artwork file, which changes by those values. [Requests](../../spec/editor-session.md#reading-and-setting-a-value)
- **In the file** nothing is new. Each value is in the attribute or the element that already held it.
- **Underneath:**
  - The model: kinds of layer, five value types, a table of nine properties, what a file states of each, addresses and edits. [Code and tests](../../format/src/model.rs)
  - The format module: it reads an artwork file as the model sees it, applies edits to the text and writes a new file. Nothing else spells an element or an attribute. Code and tests (`b95c2ded:n4/format/src/xml/authored.rs`)
  - The gestures of E1, the removal of a layer and the file a drop creates now go through the format module, and write the bytes they wrote before.
  - `properties` and `setProperty`, with a run of changes that is one history entry. [Code](../../engine/src/editor/properties.rs)
  - In the kit: a pane that draws one field for each value type and knows no kind of layer, and the logic of a field apart from the page. [Pane](../../web/editor-kit/src/view/properties-pane.ts) · [Fields](../../web/editor-kit/src/view/property-fields.ts)
- **Done:**
  - A headless test lists the properties of a text, sets three, and matches the list of the same film written by hand through undo, redo, save and reopen. It asks through the requests and opens films that are files. Headless tests (`b95c2ded:n4/engine/tests/editor_properties.rs`) · Films (`b95c2ded:n4/engine/tests/films/README.md`)
  - A wrong value is refused with a code and a reason, and the revision stays.
  - The Electron test selects a rectangle and a text, types a colour and reads it in the preview, drags a rotation as one step, cancels a drag with Escape, and compares the saved file with the original changed by those values only. Electron test (`b95c2ded:n4/hosts/electron/test/electron-properties.cjs`)
  - The new reader and the painter's give the same value for every property both read, in every artwork file of the examples. Test (`b95c2ded:n4/format/src/xml/authored.rs`)
  - A check reads the engine's source and fails when the editor spells a property or an element, or when anything but the format module parses artwork. Check (`b95c2ded:n4/engine/tests/format_seam.rs`)
- **Decided while building.** Each follows the editors named, and can be reopened.
  - A number is dragged on the number itself and clicked to type, as in Premiere, Resolve and Final Cut Pro. Figma drags the label beside it.
  - A drag takes a pixel or a degree for each pixel of travel and a hundredth for a factor. Shift goes ten times as far and Option a tenth, as in Premiere and Figma.
  - The inspector stands at the right of the viewer, as in Final Cut Pro, Resolve and Figma.
  - Values are listed under a heading for each group: Layer, Transform, Compositing, Fill and Text. The table names each property's group, so the kit still knows no kind of layer. Compositing is Final Cut Pro's word for the blend mode's section. Premiere calls it Opacity and Resolve Composite.
  - Each value sits in a box of its own, with its axis letter or its unit inside. A single number takes half the width, so it lines up with the first number of a pair, as in Final Cut Pro and Figma.
  - The window follows the system between light and dark and has no setting of its own, as Final Cut Pro, Premiere and Resolve do not: none of them follows the system. A scheme is a few greys: one for the panes, a slightly deeper one around the picture, one for controls and one for hairlines. The picture's surround follows the scheme, where the three editors keep it dark. It is the host's colour, so the engine draws only the picture and knows no scheme.
  - Setting a value writes it, also where it equals the default. A handle of E1 does the same.
  - A drag that returns to the value it began with leaves no undo step, as a layer dragged back to where it was leaves none.
- **Waits for the format change.** These are what the full milestone says of the file, and none is built:
  - [ ] **Opacity as a value of its own.** It has only a keyed form today.
  - [ ] **Alpha on every colour.** A text is drawn in an opaque colour, and a colour with alpha is refused there.
  - [ ] **A version in every file.**
  - [ ] **A pivot as a share of the layer's box, and an alignment for a text.**
  - [ ] **A rectangle and a text resized by their own box.** Their width and height are not in the table.
  - [ ] **The painter read through the format module.** The older reader still turns XML into the JSON vocabulary for the painter.
  - [ ] **Retire the JSON layer vocabulary,** in film files, in the engine's fixtures and in the names the Python SDK exposes.
- **Short of the plan:**
  - [ ] **Change several layers at once.** With more than one layer selected the inspector says so and sets nothing. Final Cut Pro and Figma show the values the selection shares.
  - [ ] **Lead the outline while a number is dragged.** The number follows the pointer at once. The outline and the picture wait for the engine, where a handle of E1 leads both.
  - [ ] **Put a value back to its default from the inspector.** The history path can clear a value. Decide how the inspector offers reset, such as a double-click or a menu.
  - [ ] **Give a shape without a fill one.** `fill="none"` is held, and the inspector cannot set it.
  - [ ] **Set alpha by hand.** The colour well keeps the alpha a colour has. A new alpha is typed as `#rrggbbaa`.
  - [ ] **Show the values of a clip.** With a clip selected the inspector is empty, until E6.
  - [ ] **Hold the index to the same rule.** The editor writes rows and an index header as text when it brings media in, and names the extension of an artwork file. The row grammar and the ripple rules share one file.
  - [ ] **Drive the colour picker in a test.** The Electron test types a colour. The system picker is not driven.
  - [ ] **Measure a step of a dragged number.** Each step rereads the film, as a step of a handle does. This joins E9.
- **The full milestone,** for when the format has changed: a person reads every value a layer has. `opacity` is an attribute, every colour may carry alpha and every file states a version. The reader goes from the file to the model through the table, and the inspector lists every row of it. [Decision 2](../rfcs/0012-authoring-model.md#decision-2--values-and-properties) · [Decision 6](../rfcs/0012-authoring-model.md#decision-6--the-source-text)

#### E4 · Animate a value and shape its easing — a first slice is built

- **A person can** give a layer's position or rotation keys from the inspector. The key button beside the value sets a key at the playhead. From then on the inspector shows the value at the playhead, and a typed number, a dragged number or a handle in the picture sets a key there. The button is filled on a key and hollow off one, and a click adds a key or takes away the one under the playhead. Between two keys they choose the easing of that stretch from a list: linear, hold, ease in, ease out, or ease in and out. The timeline shows a row for each keyed value under the clip of the selected layer, with a mark for each key. A mark is pressed to park the playhead on it, dragged to another frame, and deleted. Each of these is one undo step. Save writes the artwork file, which changes by those keys. [Requests](../../spec/editor-session.md#keying-a-value)
- **In the file** nothing is new. A key is a `<key>` of the `<animate>` track that already held it. A position's keys are `translate-x` and `translate-y`, counted from the position the layer states. XML (`b95c2ded:n4/format/spec/sequence-xml.md`)
- **Underneath:**
  - The model: a key, an easing, the named easings, the value keys give at a frame, and an edit that names every key of a property. The painter draws by the model's curve, so the number shown is the one drawn. [Code and tests](../../format/src/model.rs)
  - The format module reads a track as keys of the property it moves, and writes an edit to keys as the difference: a value or an easing changed in place, a key put in beside its neighbours as they are written, a key taken out. A value that takes keys gets its tracks under the layer, and one that gives them up loses them. Code and tests (`b95c2ded:n4/format/src/xml/authored.rs`)
  - The clock of a layer against the film's, so a host names a key by a frame of the film. [Code](../../engine/src/editor/geometry.rs)
  - `setKeyed`, `moveKey`, `removeKey` and `setEasing`, and `setProperty` and the handles of E1 set a key where a value is keyed. [Code](../../engine/src/editor/properties.rs)
  - In the kit: the key button and the easing list of a row, the list asked again as the playhead moves, and key marks on the timeline that follow the pointer. [Pane](../../web/editor-kit/src/view/properties-pane.ts) · [Timeline](../../web/editor-kit/src/timeline/index.ts)
- **Done:**
  - A headless test switches keys on, sets a second key, eases the first and moves the second, and matches the list of the same film written by hand at six frames, through undo, redo, save and reopen. Its film starts its card twelve frames in and keeps a layer in a group that starts later, so the frames of the film and of the layer differ. Headless tests (`b95c2ded:n4/engine/tests/editor_keys.rs`) · Films (`b95c2ded:n4/engine/tests/films/README.md`)
  - The picture is read on each key, half way between and with the stretch held. A handle sets a key on a keyed position. A wrong request is refused with a code and a reason, and the revision stays.
  - The Electron test keys a move across twelve frames from the inspector, reads it in the preview, eases and holds it, drags a key later on the timeline, deletes it, plays the move, moves a keyed text by its handles, and compares the saved file with the original changed by those keys only. Electron test (`b95c2ded:n4/hosts/electron/test/electron-keys.cjs`)
  - Every key this reader gives, in every artwork file of the examples, has the frame and the value the painter's reader gives. Test (`b95c2ded:n4/format/src/xml/authored.rs`)
- **Decided while building.** Each follows the editors named, and can be reopened.
  - One button adds a key at the playhead and takes away the one under it, as the keyframe button of Final Cut Pro, Premiere and Resolve does. Removing the last key leaves its value for every frame. Option-click takes every key away, where Premiere has a stopwatch for it.
  - A new key takes the easing of the key before it, so a held stretch that is split stays held. After Effects and Premiere give a new key the default instead.
  - A key moved onto another replaces it, as in Premiere and After Effects, and a key may pass another.
  - The easing belongs to the key a stretch leaves, as the file states it. The inspector lists the easing of the stretch the playhead is in. The three eases are the curves CSS gives those names.
  - Switching keys on keeps the `position` a layer states and counts its keys from there, so the file changes by the keys alone.
  - A press on a key mark parks the playhead on the key, as a click on a keyframe does in Premiere and Resolve.
- **Waits for the format change.** These are what the full milestone says of the file, and none is built:
  - [ ] **One kind of key.** A position is still two tracks counted from the layer's position, and the nine key mechanisms of today are still nine. The converter that rewrites existing films comes with it.
  - [ ] **The name that replaces `<animate attributeName>`.** It is still open.
  - [ ] **One rule for every clock.** A `<video>` still reads the clock of its shot from inside a timed group.
  - [ ] **A steps easing, a bounce and an elastic.** A file has linear, hold and a cubic curve.
- **Short of the plan:**
  - [ ] **Shape a curve in a graph.** A curve of one's own is kept and listed as "Custom". The request takes any cubic. The graph, and the request that samples a curve for it, are not built.
  - [ ] **Key a scale.** The painter takes a keyed scale above zero only, and a file states it as one factor or as two. A keyed scale is read and left alone.
  - [ ] **Edit a position keyed on each axis apart, or by `<motion>`.** Each is read and left alone, and the layer has no handles. A pair is keyed whole.
  - [ ] **Drag a key inside an opened clip.** The marks that follow the pointer are on the rows under a clip in the film. Inside a clip the timeline still shows the file's own tracks, which are pressed and not dragged.
  - [ ] **Hold several keys, and copy them.** One key is held at a time. A drag moves one key of one property.
  - [ ] **Step to the next and the last key.** A press on a mark goes to its key. There is no key for it.
  - [ ] **Show the picture while a key is dragged.** The mark follows the pointer and the picture changes when it is let go.
  - [ ] **Set a key where the layer does not show.** It is refused, and the inspector then shows the value nearest to the playhead.
  - [ ] **Keep a layer written in one tag when its keys go.** A layer that was `<rect/>` is left as an opening and a closing tag.
  - [ ] **Hold a thin layer by its middle.** A press in the middle of a layer a few pixels tall can grab a side resize handle. Use the 5 px rule in Signal Atlas to reproduce it.
  - [ ] **Measure a key set and a list asked while playing.** Each edit rereads the film, as every edit does. This joins E9.
- **The full milestone,** for when the format has changed: a person shapes the easing between two keys as a curve in a graph. Every keyed value is written one way, under the name of the value it belongs to. One key type and one easing type replace the nine mechanisms, and a converter rewrites existing films. A layer reads the clock of its parent, a `<video>` included. A pair is keyed whole or split. Not yet then: a bounce or an elastic as one easing, repeating, and a position that follows a drawn path. Done when every frame of every example is the same before and after its conversion. [Decision 2](../rfcs/0012-authoring-model.md#decision-2--values-and-properties) · [Decision 6](../rfcs/0012-authoring-model.md#decision-6--the-source-text)

#### E5 · Delete, duplicate, copy and add — delete is built

[Editorial timeline proposal](../rfcs/0013-editorial-timeline.md) reviews gaps, duration, split, audio routing and shared sources. It includes a reproduced fractional-rate split failure and the qualification cases for a format cutover.

- **A person can** delete a clip with or without closing the gap, split a clip at the playhead, slip it, and duplicate, copy and paste a clip or a layer. They add a title and a rectangle, and delete a layer. An edit acts on every selected clip. The selection stays on the same thing through each of these.
- **In the file** a row or a layer the editor has touched carries an `id`.
- **Built ahead of the rest: delete.** A drop could not be taken back except by undo, so removing came first.
  - Delete or Backspace removes the selected clips and layers as one undo step, wherever the focus is. With `magneticEditing` a shot's gap closes and what starts under it goes too, and Shift keeps the gap and keeps them. With `trackEditing` it leaves a gap, and Shift or Option closes it. An overlay or a sound goes alone. [Rules](../../spec/editor-session.md#removing-clips-and-layers)
  - A layer leaves its artwork in every use. The one layer of a dropped picture takes its clip with it.
  - Backspace no longer steps out of a scope. Escape does.
  - Each case is compared byte for byte with the film written by hand, through undo, save and reopen. Headless tests (`b95c2ded:n4/engine/tests/editor_remove.rs`) · Electron test (`b95c2ded:n4/hosts/electron/test/electron-remove.cjs`)
  - [ ] **Remove an emptied group.** A group whose last child is deleted stays, empty. Figma removes it.
  - [ ] **Remove the last row of an index.** The reader does not open an empty film, so the last row is refused.
  - [ ] **Remove a camera cut.** A cut is selected on the timeline and Delete refuses it.
  - [ ] **Say why a layer cannot go.** A layer another one refers to is refused with the reader's message, which names the reference and not the delete.
  - [ ] **Close a gap as Premiere and Resolve do.** The film after the shot moves by the ripple rule of Final Cut Pro, as "Mirror the ripple of Premiere and Resolve in the track model" records.
  - [ ] **Delete from the media pane.** An entry has no delete. Final Cut Pro moves a clip to the Trash from its browser.
- **Underneath:**
  - Ids, written on first edit and used by selection, undo and references. [Decision 5](../rfcs/0012-authoring-model.md#decision-5--identity)
  - The model keeps the film as a tree, with what the files say apart from what is resolved. [Decision 3](../rfcs/0012-authoring-model.md#decision-3--the-structure-of-a-film)
  - A writer that adds a layer to an artwork file. Adding a row is E2's, and removing a row and a layer came with delete.
- **Not yet:** a transition between two shots.
- **Done when:** each edit matches the same film written by hand, and a selection held across a slide, a reorder, a delete of its neighbour and an outside edit still names the same thing.

#### E6 · Give a clip its own look and level

- **A person can** select a clip on the timeline and set its opacity, its sound level, and its place and size in the picture, by the pane or by handles on the clip. They key any of them, so a clip fades in and a sound fades out. Two uses of one sound play at two levels.
- **In the file** a row has a block of properties beneath it. A sound's level leaves its detail.
- **Underneath:**
  - Properties of a use, in the same names and values as a layer's. [Decision 4](../rfcs/0012-authoring-model.md#decision-4--properties-of-a-use)
  - A clip with a transform, an opacity or an effect is drawn apart from the rest. The mix reads a keyed level.
- **Not yet:** speed, and a transition as its own thing.
- **Done when:** the picture and the mix of a faded clip match a film that fades the same layers by hand, and the Electron test fades a clip from the timeline.

#### E7 · Use a composition like any clip, and open it

- **A person can** place a composition on any picture track, fade and scale it as one clip, step into it from the picture or the timeline, edit it in place and step back out. Where a composition is used twice they choose whether an edit changes every use or makes this use its own.
- **Underneath:**
  - V1 becomes a track like the others. A composition is drawn apart when it has properties of its own. [Decision 3](../rfcs/0012-authoring-model.md#decision-3--the-structure-of-a-film)
  - Picking that goes into a group and a composition on a second click.
- **Done when:** an edit inside the second use of a shared composition shows or does not show in the first, as chosen, and a composition on V2 at half size matches the same layers scaled by hand.

#### E8 · Work beside an agent without losing work — a first slice is built

- **A person can** edit a film that an agent is writing at the same time, and never saves. Each edit is in its file as soon as it is made. A change from outside shows at once. Where both changed the same value, the later one stands. They see what the agent changed and take it back as they take back an edit of their own. The editor gives the agent the selection and the playhead. After a crash nothing is lost but a gesture that was in the hand.
- **Direction, from the owner, November 30, 2026.** A product on this engine saves by itself. A person's edits and an agent's edits to the files are both the way to work, and neither waits for the other. So the editor does not keep a draft to be saved and does not stop at a conflict: it writes as it goes and the last writer of a value wins. This replaces the draft saved beside the film and offered back after a crash, which an editor that writes as it goes does not need.
- **Underneath:**
  - The session writes each history entry to disk when it is made: a typed value at once, and a gesture or a dragged number when it ends. This is the default of the session, so no host can leave it out. A host that wants a Save command asks for it and gets today's draft and today's conflict.
  - An outside change is read in whenever it arrives. An edit that was pending then, in the hand or not yet written, is made again on the new text, through the format module that made it the first time. An edit names a layer and a value, so it changes those bytes and leaves what the agent wrote. An edit whose layer is gone is dropped, and the person is told.
  - The order is the order in which writes reach the disk. No clock is compared: two clocks disagree, and a file's time is coarse.
  - History holds edits and what each replaced, in place of copies of files. An undo makes the earlier value again on the text as it is now, so it takes back the person's edit and leaves an agent's later work.
  - A write replaces a file whole and at once, so an agent never reads half of one.
- **What this asks of the format.** These go to the review of the format proposal.
  - An id on a layer and a row, so an edit finds its layer after an agent has added or moved another. A place among siblings does not survive that.
  - An edit for each thing that can be taken back: a value cleared to its default, and a layer put back where one was removed.
  - Rows changed by edits, as values are. Today the editor rewrites the text of an index itself, so a row edit cannot be made again on a changed index.
- **Open decisions:**
  - [ ] **How long a write waits.** Built for now: at once after each history entry. The other answer is a pause of a fraction of a second so a burst is one write. Final Cut Pro writes as it goes and has no Save. Resolve calls the same thing Live Save. Figma sends each change as it is made.
  - [ ] **What an undo does to a value an agent has changed since.** Built for now: it makes the earlier value again, which takes back the agent's change to that value. The other answer is to skip the entry. Figma skips nothing and makes the earlier value again.
  - [ ] **What stands in for "revert to saved".** With no Save there is no saved state to return to. Final Cut Pro has only undo. A version kept at each open is a second answer.
  - [ ] **Whether an agent's change is one step a person can take back.** It needs the text before the change, which the session has only for files it had read.
- **Built in the first slice.** [How it works](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)
  - The session writes each finished edit as it is made, and the harness says "Saved" where it had a Save to press. A gesture and a dragged number are written when they are let go.
  - A change from outside is read in whenever it arrives, with nothing in conflict.
  - An edit to a value that is in the hand is made again on the new text. A dragged number goes on from there. A handle gesture ends with its move kept.
  - History entries for values and keys hold their edits. After a change from outside an undo makes the earlier value again and leaves what came from outside.
  - A value can be cleared to its default as an edit, which is how an undo leaves a file as it found it.
  - A selected layer whose own values were changed from outside stays selected.
- **Done:**
  - Headless: a typed value is on disk at once and no step of a gesture before it is let go. An outside edit to another layer under a handle gesture and under a dragged number leaves both changes in the file and one undo step. The same value written from both sides is the later one. An undo after an outside change takes back the person's value and leaves the other. An edit whose layer is gone is dropped with a notice. A film that does not open is refused and a mended one is read. A session ended without notice leaves every finished edit. Headless tests (`b95c2ded:n4/engine/tests/editor_autosave.rs`)
  - The Electron test types a value and reads it in the file with no Save, rewrites the artwork from outside and reads it in the preview, rewrites it again under a dragged number, undoes, and writes one value from both sides. Electron test (`b95c2ded:n4/hosts/electron/test/electron-autosave.cjs`)
  - Every older test runs on the new default. The ones that asserted a draft now assert the write. The two conflict tests open a session that keeps a draft.
- **Decided while building.** Each follows the editors named, and can be reopened.
  - A write happens at once after each history entry, with no pause. It is one small file, and a pause is a window in which the other writer reads a film that is behind.
  - An undo makes the earlier value again, whoever wrote the one it replaces, as Figma's does.
  - A layer is found again by its kind and its name at the same place, until it has an id. A layer with no name, or with a name a sibling shares, is not found, and its pending edit is dropped.
  - An undone drop leaves the artwork file it created in the folder, as a file brought into Final Cut Pro stays in the library when its clip is deleted.
  - A session that keeps a draft is still there for a host that wants a Save, behind `--manual-save`.
- **Short of the plan:**
  - [ ] **Make rows, a removed layer and dropped media edits.** Their history entries are copies of files, and are dropped when a change from outside is read in. A drag on the timeline that is in the hand then is dropped too, and the person is told. This is what the three requirements on the format above are for.
  - [ ] **Carry a handle gesture across a change from outside.** It ends with its move kept, and the pointer holds nothing until it is pressed again. A dragged number goes on.
  - [ ] **Say what changed outside, and let it be taken back.** The change shows in the picture and the timeline marks its frames. Nothing names the layer or the value, and an outside change is no step of history.
  - [x] **Open a local agent beside the film.** The Electron Assistant uses the film directory with Codex or Claude Code over ACP. Smoke test (`b95c2ded:n4/hosts/electron/test/electron-assistant.cjs`)
  - [x] **Start a film with local agent guidance.** The CLI and Electron create the same [editable starter](../../templates/blank/README.md) and bundle the [film authoring skill](../../skills/nothing-film/SKILL.md).
  - [x] **Open or resume a film from the Electron welcome screen.** Starting without a path offers open, create, and recent projects. [Startup smoke test](../../hosts/electron/test/electron-project-init.cjs)
  - [ ] **Define a project thumbnail for the welcome screen.** Decide how a film exposes its cover image and when it changes. Recent entries leave that space blank.
  - [x] **Send a comment with editor context.** [Controls and capture](#editor-context-in-assistant)
  - [x] **Drop file and folder references anywhere in the Assistant window.** [Assistant controls](../../hosts/electron/README.md#try-the-assistant)
  - [ ] **Retry an edit that met a file not yet read in.** It answers `outsideChange` and the person makes it again. The window is the fraction of a second the watch takes to see a write.
  - [ ] **Let a host ask for a session that keeps a draft.** The sidecar takes `--manual-save`. The kit has no option for it.
  - [ ] **Remove an artwork file that nothing places.** An undone drop leaves one. Decide whether the editor ever deletes a file.
  - [ ] **Make a write and its read one step for the other writer.** A file is replaced whole, so no reader sees half of one. An edit to two files is two writes, and a reader between them sees one.
  - [ ] **Test a drag on the timeline and a handle gesture across an outside change in Electron.** The headless tests cover the handle. The Electron test covers a dragged number.
- **Done when,** for the whole milestone: an outside edit to another layer of the same file during a drag leaves both changes in the file, an outside edit to the same value after the person's edit is the value that stands, an undo after an outside edit takes back the person's value and leaves the agent's, a session ended without notice leaves every finished edit on disk, and each holds for a row as it does for a value.

#### E9 · Edit a long film

- **A person can** open a film of an hour with thousands of rows and do everything above without waiting.
- **Underneath:** the cost of opening, the timeline, filmstrips, waveforms, outline tiles and each edit, measured and bounded. "Decide the size the preview renders at" belongs here.
- [x] **Commit marker edits without a preview restart.** The host receives an accepted marker revision with zero pixel bytes. A held-worker regression and the native host suite exercise reuse, history, transforms and trims after the commit. On December 1, 60 autosaved debug CLI marker commits on a copy of `n4-test` took 9.5 ms at p95 on Metal. The earlier debug baseline with writes deferred was 189–416 ms per edit. [Protocol](../../spec/host-protocol.md#live-project-reload) · Native editor test (`b95c2ded:n4/web/editor-kit/test/native-editor.mjs`)
- [ ] **Measure trim release with an update still in flight.** The same debug CLI baseline put autosaved trim updates at 283–411 ms and the final write at 14 ms. Measure pointer-to-picture and release-to-acceptance in the Electron harness before qualifying a trim path that reuses the current worker.
- **Done when:** a generated long film passes the headless session inside stated times.

## Editor context in Assistant

An editor comment is a message in the project's most recently viewed active Assistant chat. That chat receives comments while the list is visible or the window is hidden. N4 saves chat metadata and drafts, and loads transcripts from ACP. The editor kit owns target and coordinate lookup. The Electron harness owns the menu, composer and delivery to Assistant.

1. **Send a preview comment.** Right-click a layer or point and choose **Comment to Assistant**. An anchored composer sends to the active chat on explicit submit. A right-click inside the existing selection keeps the selected targets together. A right-click elsewhere addresses what was clicked while preserving the editor selection. The comment queues while the chat is busy. Keep the draft if the chat cannot accept it. The composer offers to open the Assistant when the project has no chat yet.
2. **Add timeline and media targets.** Offer the same action on clips and in the media picker. Reuse the timeline hit test and add a focusable media selection that preserves skimming and drag to place.
3. **Add the comment cursor and picture regions.** `C` toggles the tool. Click a target or drag a rectangle in the preview to open the composer beside a point marker or dashed outline. `V` and `Esc` return to the normal cursor. Electron draws the marks and composer in one DOM overlay and reads the editor kit's view snapshot. For preview comments, attach a bounded clean frame or region crop when the agent advertises image support.

Capture the project frame, rational frame rate, scope and revision from one accepted view. A preview comment uses the picture actually displayed and top-left picture pixels. A layer attachment includes its occurrence and authored child path. A clip attachment includes the occurrence, track and half-open project interval, with the clicked timeline frame identified separately from the preview frame. A media attachment names the source as listed in the media pane and labels any source frame separately. When a reload invalidates a captured address, keep the draft text and ask for a fresh target.

The transcript stores the note and a typed context part. ACP receives the note as text and the context as a separate embedded resource with a text fallback. The normal send path preserves the chat's turn state and transcript. The starter's [AGENTS.md](../../templates/blank/AGENTS.md) and [llms.txt](../../templates/blank/llms.txt) describe `nothing inspect . --placement …` and `nothing render . --frames …`. The host passes the matching development CLI through `NOTHING_BIN` when available. The CLI reads the saved film, and a separate `nothing editor` session uses its own revision.

The Electron regression (`b95c2ded:n4/hosts/electron/test/electron-assistant.cjs`) sends a normal message and layer, clip, media and region comments into the same ACP session and checks their attachments. It covers a zoomed and panned preview, reused artwork, a busy chat and a reload during drafting with local test adapters.

- [x] **Manage multiple project chats.** Use a chat list behind Back to create, archive, restore, and delete chats. Route editor comments to the most recently viewed active chat.
- [x] **Queue and steer Assistant messages.** Keep pending inputs per chat in Electron and use ACP steering when the active adapter supports it. [Assistant controls](../../hosts/electron/README.md#try-the-assistant)
- [ ] **Coordinate chat saves across simultaneous editor launches of the same film.** Separate processes each hold a copy of the project chat list, so the last writer can overwrite another window's chat or draft changes.

## Electron harness follow-ups

These reports came from the [November 30 handoff](../research/video-editor/editor-status.md). Reproduce the issues against the current harness before changing behavior.

- [ ] **Check transparency in timeline thumbnails.** The Signal Atlas overlay thumbnail was reported as a solid black strip in the light scheme.
- [ ] **Investigate intermittent input focus in the inspector and key tests.** One run lost keyboard focus and missed a typed edit. Later runs passed. Check whether another Electron window taking focus explains the failure.
- [ ] **Investigate stale revisions in the transform and key tests.** Each failed once on a stale revision and passed on retry. Successful runs can also log stale revisions and superseded seeks. Distinguish expected supersession from timing that causes assertions to fail.
- [ ] **Style dropped-edit notices.** The harness reports a dropped edit in the status line. Give the notice level a matching style.

## Deferred tools

The current PoC work lives in the [gate list](../research/video-editor/poc-gates.md).

- [ ] **Report asset usage before pruning.** Scan the asset registry, master, and referenced detail files. For each asset, show where it is used, including uses found only in disabled placements or saved alternatives. List assets with no references as cleanup candidates. If a definition could not be inspected, flag the gap in the report so the creator can review it before pruning.
- [ ] **Print alternate text views of the timeline.** Let the creator or agent inspect the whole edit or one named sequence. Offer chronological order across tracks (X), grouping by track with its placements in time order (Y), and an outline grouped by nested sequence. Print frame ranges and placement names from the same authored master. Switching views leaves the file untouched.

## Live project reload and damage tracking

The deferred customer demo uses the shared Signal Atlas survey and a one-frame camera cut. Its recording and regression replay exercise the same edits. [Demo, timeline highlights and damage-tracking plan](../research/video-editor/live-edit-demo.md)

- [x] **Reload the open project at the parked frame.** The engine observes authored inputs and validates a candidate with its parked picture. The SDL harness consumes the signal in process. The headless client and Electron receive it over the native host protocol. A failed candidate keeps the accepted inspection and parked picture. [Run the headless or viewer trial](../../hosts/electron/README.md#live-project-reload)
- [ ] **Recover an editable Electron session after its sidecar exits.** The packaged smoke test reaches **Reload** after killing the sidecar, but an editable film sends an editor reload command that needs a running session. Use the existing reopen path to recover, then verify the parked picture with Signal Atlas. [Packaged smoke test](../../hosts/electron/test/packaged.mjs)
- [x] **Show which timeline occurrences an external edit affected.** Report affected occurrence intervals and isolated thumbnail damage from Rust. Keep the unchanged gap, sibling tracks and warm tiles visible. [Signal Atlas regression and scope](../research/video-editor/live-edit-demo.md)
- [x] **Reuse clean preview frames and the prepared mix after a save.** The headless Signal Atlas regression checks two uses of the same grade, a reprise-only gain edit and a one-frame camera cut against cold opens. Run `just test-invalidation` for real reuse counters. Measure save-to-presentation latency separately when qualifying the editor experience. [Selective reload](../research/video-editor/live-edit-demo.md)
- [ ] **Watch resolved OpenUSD dependencies.** A change to a nested layer or texture currently needs manual reload. Observe the dependencies of each loaded stage and prove that editing a texture alone refreshes the affected placements. [Current behavior](../research/video-editor/live-edit-demo.md#what-the-engine-reports)
- [ ] **[Keep linked video available to the accepted revision #205](https://github.com/gridaco/nothing/issues/205).** After a [rejected overwrite](../sdk-harness/producer-handoff.md#after-a-rejected-reload), cached frame 12 survived but frame 371 failed once the decoder closed. Keeping the original movie intact preserved both. Make the [cold seek](../../../sdk/python/experiments/producer_handoff/cold_seek.py) match the accepted pixels without weakening the changed-file check. Keep the fresh-open and repair controls. [Current behavior](../../hosts/electron/README.md#live-project-reload)
