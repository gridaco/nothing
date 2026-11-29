# Video editor milestones and tooling backlog

## Editor milestone

1. **Live project reload — complete.** A save is validated by the open session. The windowless client and viewer consume the same accepted revision and damage report. [Reload contract](../../../host/README.md#live-project-reload)
2. **Editor session.** A user selects an authored object in the picture, issues an edit and can reopen the result from disk. Rust owns interaction state, HUD geometry, history and writeback. Electron and MCP are development harnesses for the same editor contract. [Editor session RFC](../../../rfcs/0008-editor-session.md)
3. **Editing what is in the film — the first two of nine milestones are built.** A user changes a property, a key or a text, adds and removes things, and drops media in, beside an agent that writes the same files. [Editing milestones](#editing-milestones)

### Editor session tasks

- [x] **Pick and inspect native 2D layers headlessly.** Rust exposes selection and sampled geometry at a given document revision and project frame. The test checks a masked overlap against rendered pixels and distinguishes two uses of shared artwork. [Geometry and HUD](../../../rfcs/0008-editor-session.md#geometry-and-hud)
- [x] **Pick images and video by their display bounds.** Apply transforms and masks to media layers. A click on exposed implicit shot footage selects its timeline placement. [Geometry and HUD](../../../rfcs/0008-editor-session.md#geometry-and-hud)
- [x] **Prove the first persisted edit.** Root V2 visibility is a typed intent against a split master. The CLI exercises undo, redo, save and reopen, preserves comments, and rejects a conflicting external write. The [headless test](../../../engine/tests/editor_tracks.rs) checks root-track visibility, picture damage and persistence across reopen. [First headless proof](../../../rfcs/0008-editor-session.md#first-headless-proof)
- [x] **Wire the Electron harness to the core session.** Picture and timeline selection use the same native editor state. Rust rasterizes the preview outline. Signal Atlas exercises the track switch, undo, redo and save. [Try the editor](../../../host/README.md#try-the-editor)
- [x] **Slide an overlay or sound on the timeline.** Dragging a V2 or A1 clip rewrites one master row through a typed intent. The timeline moves the clip under the pointer at once, the picture follows as the engine installs each step, and the whole gesture is one undo step. The [headless test](../../../engine/tests/editor_placements.rs) compares the result with a fresh open and the [Electron test](../../../host/test/electron-slide.cjs) drives the real pointer. [History and writeback](../../../rfcs/0008-editor-session.md#history-and-writeback)
- [x] **Reorder shots on the timeline.** Dragging a V1 clip lifts it. The other shots close up and leave room where it would land, and it drops into the nearest gap. Overlays and sound at that level stay in film time. [Headless test](../../../engine/tests/editor_placements.rs) · [Precedent](design-precedents.md#moving-clips-in-final-cut-pro-and-blender)
- [ ] **Let attached clips follow their shot when shots are reordered.** A ripple already carries an overlay or a sound with the shot under its first frame, and a reorder leaves them in film time. Users of a magnetic editor expect a title to travel with its shot: Final Cut Pro moves connected clips when storyline clips are rearranged, and its grave accent key holds them in place. Users of a track editor expect only the dragged clip to move. Make this a fourth field of the kit's editing model, on for `magneticEditing` and off for `trackEditing`, with the alternate key giving the other. The engine takes it as a parameter of the reorder, as it takes the trim mode. A music bed that starts under the first shot then moves with it in the magnetic model, which is Final Cut Pro's behavior and the reason for the key. [Precedent](design-precedents.md#trimming-a-shot) · [Editing models](../../../host/kit/src/timeline/index.ts)
- [ ] **Store a connection where the first frame is not the right one.** Attachment is read from the rows: a clip belongs to the shot under its first frame. Final Cut Pro lets the author move the connection point. A stored connection would need a place in the row grammar and a rule for a clip that starts before its shot or runs past its end.
- [x] **Trim the end of an overlay or a sound.** The end of a V2 or A1 clip is a handle. The edge follows the pointer, the playhead and picture park on the last frame the clip keeps, and only the tail is damaged. [Headless test](../../../engine/tests/editor_placements.rs) · [History and writeback](../../../rfcs/0008-editor-session.md#history-and-writeback)
- [x] **Let the end of a placement cut its artwork.** A layer timed past the end of its placement is cut there, through groups that have no span of their own. `n4 validate` reports each one as a warning, so an author still learns that a shorter use shows less. [Span rule](sequence-xml.md#read-a-frame)
- [x] **Stop a sound's edge at the end of its source.** The prepared mix keeps how many samples each source supplies, and the trim range ends there.
- [ ] **Cut a `<video>` layer at the end of its placement.** It must still fit, so an overlay or shot holding one cannot be trimmed shorter than that layer.
- [ ] **Finish the edits that change one row.** Roll a camera cut, point a placement at another detail and mute a sound track. Each reuses the row rewrite and the gesture history of the slide.
- [x] **Give a placement an in-point.** A row may end with `in <frames>`, as in `[128,192) A1 score in 128`. The placement's clock reads that frame at its first frame, for artwork, footage and sound. Camera cut rows stay in placement frames. Every established format stores this on the use. [Format](../../../../docs/project-format.md) · [Precedent](design-precedents.md#where-a-clips-in-point-lives) · [Render comparisons](../../../engine/tests/placement_inpoint.rs)
- [x] **Let a nested edit show a window of itself.** A composition has its own length and a row shows `in` to `in` plus its length of it. [Compositions](../../../rfcs/0011-compositions.md)
- [x] **Trim, ripple and roll by hand.** Either end of a clip is a handle. The edge of a shot takes a plain trim, a ripple or a roll as the request names it, and the kit's editing model maps the pointer to one of them. A trimmed start writes `in` and leaves what remains on its film frames. [History and writeback](../../../rfcs/0008-editor-session.md#history-and-writeback) · [Headless test](../../../engine/tests/editor_placements.rs) · [Electron test](../../../host/test/electron-slide.cjs)
- [x] **Allow gaps and numbered tracks.** V1 may have gaps, which are black. `V2` and up are overlays and `A1` and up are sound. A slide onto a taken track lands on the nearest free one. [Format](../../../../docs/project-format.md) · [Precedent](design-precedents.md#tracks-gaps-and-overlaps)
- [ ] **Slip a clip and split at the playhead.** A slip changes `in` and keeps the interval. A split writes two rows from one.
- [ ] **Mirror the ripple of Premiere and Resolve in the track model.** Their manuals could not be read, so `trackEditing` ripples with Final Cut Pro's rule for connected clips. Find what they do with a clip on another track that spans the rippled edge.
- [ ] **Drag inside a use that shows a window of its composition.** The timeline lists only the rows in the window. Show the whole composition with the part outside the window shaded, as Final Cut Pro does for a compound clip.
- [ ] **Let a drag make the film longer.** An end stops at the current end of the film. A command can go past it.
- [ ] **Draw in-points in the SDL inspector.** Its reported frames account for an in-point. Its drawn layer bars and keys do not yet.
- [x] **Place the Signal Atlas reprise with an in-point.** Both sound rows name `assets/pings.wav`, and the reprise reads it from frame 128. The two one-line details are gone.
- [x] **Switch any overlay or sound track.** `track V3 off` and `track A1 off` are lines of the index, one for each track. The switch is authored: it is saved and the export follows it, as a track's eye and mute are in Premiere and Resolve. The timeline shows a switch on each such lane. [Format](../../../../docs/project-format.md) · [Headless test](../../../engine/tests/editor_tracks.rs)
- [x] **Show each sound's waveform on its clip.** The mix writer keeps the peaks of each clip, and the timeline draws them on the clip in place of the single mix row. [Host](../../../host/README.md)
- [x] **Select with a marquee in the timeline, and start one anywhere in the preview.** The host draws both rectangles under the pointer. The engine selects layers from the preview's area, and takes the clips a timeline rectangle covers as a list of targets. [Electron test](../../../host/test/electron-editor.cjs)
- [x] **Draw an outline that shows what a layer is, and forgive a near miss.** The editor core describes each layer's outline: the part of its box that its ancestors' masks leave showing, baselines for text and the contour of a path or a rounded rectangle. Each kind is a rule in an ordered list and a layer without one keeps its box. A pointer picks a slender layer from three screen pixels away, and the edge of a large shape stays exact. The host only reports the size of its screen pixel. [What the outline shows](../../../rfcs/0008-editor-session.md#what-the-outline-shows) · [Headless test](../../../engine/tests/editor_outline.rs)
- [x] **Zoom the preview and draw the outline at the size of the screen.** The host kit owns zoom and pan: fit, true size at one screen pixel for each picture pixel, zoom about the pointer, and a pan that stops at the pane's edge. It reports the view with each outline request. The engine draws the outline in the pixels of that view, with line widths in points, so a line is as wide and as sharp at every zoom. The session keeps no view. Handles for direct manipulation can be drawn for the same view. [The view an outline is drawn for](../../../rfcs/0008-editor-session.md#the-view-an-outline-is-drawn-for) · [Zoom model](../../../host/kit/src/view/viewport.ts) · [Headless test](../../../engine/tests/editor_outline.rs)

Open decisions. Each needs a policy first and then a regression test at the headless engine level, beside the tests named.

- [ ] **Decide how far the preview pans and which keys zoom it.** The picture stops at the pane's edge and is centered when it fits, as a video viewer does. Figma lets the canvas move freely, which leaves room beside a zoomed picture to start a marquee. Space plays, so there is no Space-drag hand. The middle button and the wheel pan. Command with plus, minus and zero belongs to Electron's page zoom in the default menu, so stepping in and out has no key yet. Test: the limits in [viewport.test.ts](../../../host/kit/test/viewport.test.ts).
- [ ] **Bound the cost of an outline tile.** A tile covers the selection's box inside the pane, in screen pixels. A layer that fills a large pane on a dense display is tens of megabytes of mostly empty pixels for each change of hover, selection or view. The host moves the last tile with the view until the next one arrives, so a zoom does not wait. Decide between strips along the edges, a mask with two levels, and a limit on the tile. Test: the bytes of a tile for a full-pane box, in [hud.rs](../../../engine/src/editor/hud.rs).
- [ ] **Follow the shape of a mask, an SVG and an image.** The outline is cut by the bounds of a mask, so a rounded mask cuts square. An imported SVG, an image with transparent padding and a 3D object are outlined by their boxes. Each needs a contour from its source. Test: `outline` of a child under a rounded mask, in [editor_outline.rs](../../../engine/tests/editor_outline.rs).
- [ ] **Reach a layer that lies under another.** The frontmost layer under the pointer is picked. A second click in the same place does not go deeper, and a group is never picked from the picture. Figma picks the top group first and goes into it on a double-click. Decide the order, then test repeated `selectAt` at one point.
- [ ] **Act on several selected clips.** A marquee can select several clips, and every edit still takes one. Decide what a move does with clips on different tracks, and what a ripple does when it meets a clip outside the selection. Deleting needs the delete edit itself, and shift-click should extend a selection. Test: one `movePlacement` over several occurrences compared with a fresh open, in [editor_placements.rs](../../../engine/tests/editor_placements.rs).
- [ ] **Switch V1 and add a solo.** A shot has no switched-off state in the painter, so V1 has no switch. Decide whether a switched-off V1 is black or shows the tracks beneath, and whether its sound and camera cuts stay. A solo is a monitor state of the live session and is not saved. Test: picture and mix with V1 off, in [editor_tracks.rs](../../../engine/tests/editor_tracks.rs).
- [ ] **Decide the size the preview renders at.** The preview renders the film's size and the window scales it, which is what Premiere, Resolve and Final Cut Pro do with a sequence. Zoomed in, the film shows the pixels it has. Vector and text artwork could instead be rendered at the size of the viewer on a dense display, as a design tool does. That makes the preview differ from the export in antialiasing and in any effect measured in pixels. Test: a frame rendered at twice the size against the export frame scaled up.
- [ ] **Let a person keep working when the files change under unsaved edits.** A change on disk to any input while the draft is dirty raises a conflict, and the only way on is to discard the draft with `reload` and `discardChanges`. The harness has no button for it. A clean reload also clears the undo history. With an agent writing the files most of the time, decide between replaying the draft's edits on the new files, keeping the conflict only for the indexes the draft touched, and offering the two versions side by side. Test: an outside edit to a detail during a dirty timeline draft, in [editor_cli.rs](../../../engine/tests/editor_cli.rs).

- [ ] **Build direct manipulation on those commands.** Follow selection and the first persisted toggle with moving a selected 2D layer in the preview. Convert from screen through the evaluated parent transform at the chosen frame, distinguish editing a base value from setting a key, preview the gesture and commit one undo step. Drive the same sequence of intents in a windowless test before binding handles in the app.
- [ ] **Identify the changed property or key inside an occurrence.** Use an authored identity that remains meaningful across a revision and can serve editor commands. [Review walkthrough](live-edit-demo.md)
- [ ] **Pick through transparent image pixels.** Add an alpha-aware image hit area over the accepted asset. Prove that transparent padding and holes can pass a click to the layer beneath.
- [ ] **Resolve picking through effects.** Keep an authored layer pickable for coverage-preserving effects such as RGB grade. Define how blur, shadows, erasure, and custom shaders contribute to the hit area or obscure targets underneath.
- [ ] **Select backdrop adjustments.** Expose the authored adjustment region for editing and define how its preview hit competes with the picture underneath.
- [ ] **Edit masks and spatial elements directly.** Give an attached mask an edit target under its owner. Add depth-aware picking for 3D meshes and planes and explicit editor targets for cameras and lights.

### Editing milestones

Every edit so far rewrites one existing line of an index: a timeline row or a track switch. No edit yet writes inside a detail file, creates a thing or removes one. A review found that the model underneath is not ready for that, and [the authoring model under the editor](../../../rfcs/0012-authoring-model.md) records the decisions.

Each milestone below ends in something a person can do in the editor that they could not do before. The engineering it needs is listed under it and is built for that milestone and no further. In each, the editor core decides what an action means, and the host draws it and reports input. They are in the order they build on each other.

| | A person can | The model work it carries |
| --- | --- | --- |
| E1 — built | Move, turn and scale a layer in the picture | The transform, and writing one value back into a detail |
| E2 — built | Bring media in by browsing and dropping | Media placed by a row, one unit of time, and adding a row and an artwork file |
| E3 — a first slice is built | See and change any value of a layer | One property type, one vocabulary, a version in every file |
| E4 | Animate a value and shape its easing | One kind of key |
| E5 — delete is built | Delete, duplicate, copy and add | Identity, and the film kept as a tree |
| E6 | Give a clip its own look and level | Properties of a use |
| E7 | Use a composition like any clip, and open it | A composition on any track |
| E8 | Work beside an agent without losing work | A draft that survives outside changes and a crash |
| E9 | Edit a long film | Measured cost of every step above at scale |

Bringing media in came second. It builds on E1 and needs nothing from the properties pane or from keys. It did need the first edits that create something, a row and an artwork file, so those were built there and are reused when E5 adds the rest.

**First slices, from E3 on.** Decided November 30, 2026. The format of a film is going to change, more than once, and a proposal for the first change is written and is to be read after these slices. So each milestone from E3 is built first as a slice: the whole path from a gesture to the file, for a few properties, on the format as it is today. A slice shows the pattern and how it grows. What a milestone would change in the format waits for the format change, so no film is converted twice.

- **Built in full in each slice:** the part that outlasts a format. The model says what a film is made of, the format module alone knows how a file spells it, and the editor and the host speak only in the model's terms. [The layers](../../../rfcs/0012-authoring-model.md#layers-that-outlast-a-format)
- **Kept narrow:** how many properties, kinds and examples a slice covers.
- **Left for the format change:** every change to what a file says, the converters, the replacement of the painter's reader, and the names the Python SDK exposes.

| | The first slice | What it needs of the format |
| --- | --- | --- |
| E3 — built | An inspector with one property of each value type and the transform | Nothing new |
| E4 | Keys on a number and a pair in today's `<animate>`: add, move and delete a key, and choose an easing from a list | Nothing new |
| E8 | A draft saved beside the film and offered back after a crash | Nothing |
| E5 | Duplicate a clip and add a rectangle, with ids held in the session | A layer added to a file. No id is written. |
| E7 | A composition on V2, drawn in place, with no properties of its own | A composition row above V1 |
| E6 | One property of a use, such as a sound's level | A new syntax under a row |

- [ ] **Decide the order of the slices.** Proposed: E4, then E8, then the format proposal, then E5, E7 and E6. E3, E4 and E8 rest on a property, a value, a key and a draft, which any format of layers with named values keeps. E5, E6 and E7 are about identity, rows and what a clip holds, which is where a new format is most likely to differ, and E6 cannot be built without inventing syntax under a row. Open question for the owner of the proposal: does it change the index and how files divide a film, or only how artwork is written? If only artwork, all six can be sliced now.

#### E1 · Move, turn and scale a layer in the picture — built

- **A person can** select a layer in the preview, drag it, turn it from just outside a corner, scale it by its sides and corners, and flip it by pulling a handle through. The cursor shows what a press would hold. The outline follows the pointer at once and the picture follows it. Shift constrains each gesture and Escape puts the layer back. One gesture is one undo step. Save writes the artwork file, which changes by the one or two values that moved. [Gestures](../../../rfcs/0008-editor-session.md#moving-turning-and-scaling-a-layer)
- **In the file** a layer has `position`, `pivot`, `rotation`, `skew` and `scale`. A position may be a fraction and a scale may be negative. `scale` is one factor or two, and the `scale-x` and `scale-y` attributes are gone. [XML](sequence-xml.md#layer-and-group-transforms) · [Converter](../../../../scripts/convert-transforms.py)
- **Underneath:**
  - The five values, the matrix made from them and the reading back. [Code and tests](../../../engine/src/editor/transform.rs)
  - A layer found in its XML by the indexes of a layer reference, and its attributes rewritten in place. [Code and tests](../../../engine/src/project/xml/site.rs)
  - Details are part of the draft, with undo, save and the conflict check.
  - Gesture intents in the core, and a square on each corner in the outline tile. [Code](../../../engine/src/editor/handles.rs)
  - The painter takes a skew, a mirrored scale and a position that is not on whole pixels.
- **Done:**
  - A headless edit on a turned child of an unevenly scaled group lands on the matrix asked for, and the bytes outside the changed element are the same. [Headless tests](../../../engine/tests/editor_transform.rs)
  - The Electron test drags a layer, turns it, scales it, cancels a drag and undoes each, with real pointer input. [Electron test](../../../host/test/electron-transform.cjs)
  - One step of a drag takes 14 ms on Signal Atlas and 25 ms on a generated film of an hour with 2,160 rows over 40 files, in an optimized headless build on the development Mac. Each step still rereads the whole film. [Measurement](../../../engine/tests/measure_transform_drag.py)
- **Short of the plan:**
  - [ ] **Allow a scale of zero.** The reader refuses it and a handle stops a thousandth short. The painter's bounds divide by a scale. It matters once a scale is keyed from nothing, in E4.
  - [ ] **Hold several layers at once.** Handles appear for one selected layer. Scaling several together is what needs `skew`.
  - [ ] **Reach a handle outside the pane.** A layer turned or moved past the edge of the picture has corners the fitted pane does not show. This joins "Decide how far the preview pans and which keys zoom it".
  - [ ] **Move the pivot by hand.** A turn goes about the pivot the file states, which is the layer's origin unless written. The intent that moves a pivot and keeps the picture is not built.
  - [ ] **Carry a position as one number in the model.** The reader splits a position into whole pixels and a remainder for the painter. E3 rebuilds the model on properties.
  - [ ] **Measure a drag in Electron with an optimized sidecar.** The harness runs a debug sidecar, where the engine drew 7 of 30 pointer steps in 0.7 seconds. The headless numbers above are the optimized ones.
- **Not yet:** a layer whose transform is keyed shows its outline without handles, until E4. Every handle changes `scale`; a rectangle and a text get handles for their own box in E3. A pivot is in pixels until E3.

#### E2 · Bring media in by browsing and dropping — built

- **A person can** see the compositions, the artwork and the media of a film in a pane, with the length and size of each, and drag one onto the timeline. Where it would land is drawn as it is dragged. Over V1 it goes in at the nearest cut and the film after it moves later, or with Option it overwrites what is there. Over another track it lands on the nearest free one. A movie or an image dragged onto the picture becomes a layer about the pointer, selected, with the handles of E1. A movie brings its sound. A file dragged in from the Finder is copied into the film and placed. One drop is one undo step. [What a drop means](../../../rfcs/0008-editor-session.md#bringing-media-in)
- **In the file** a row names a movie or a sound as it is on disk, with its extension, and says where it starts with `in <frames>`. A path with a space is in double quotes. [Format](../../../../docs/project-format.md#media-in-a-row) · [Converter](../../../../scripts/convert-media-rows.py)
- **Underneath:**
  - Rows that name media, read into the same shot and sound the one-line details gave. [Reader](../../../engine/src/project/composition.rs)
  - One edit that adds rows to an index: an insert that ripples, an overwrite that trims, removes and splits the shots under it, and a landing on a free track. The writer that removes a row is here, because an overwrite needs it. [Row edits](../../../engine/src/project/rows.rs)
  - A file the working edit creates. It is part of the draft, is written by save and leaves with undo.
  - The list, the measuring of a file as the engine will read it, the rules for each kind, and import. [Code](../../../engine/src/editor/media.rs) · [Probe](../../../engine/src/media/probe.rs)
  - In the kit: the pane, a drag by pointer, ghosts on the timeline and the picture, and the drop from the Finder. The ghost is drawn from what the kit knows and redrawn when the engine has said where the drop lands. [Pane](../../../host/kit/src/view/media-pane.ts) · [Ghosts](../../../host/kit/src/view/media-drop.ts)
- **Done:**
  - Each kind of drop is compared byte for byte with the film written by hand, and the saved film equals a fresh open. [Headless tests](../../../engine/tests/editor_media.rs)
  - The Electron test drags a movie onto the timeline, plays through it, drags an image onto the picture and holds it, and brings a sound in from outside, with real pointer input. [Electron test](../../../host/test/electron-media.cjs)
  - Signal Atlas and Field Unit name their sound in the row.
  - On Signal Atlas, in a debug build on the development Mac: the first list of its eight entries takes 84 ms and the next is answered from what was measured. The first landing of a sound takes 41 ms, which is the decode that counts it. Placing that sound takes 186 ms and placing an image on the picture 94 ms, each with the reread of the film an edit has today.
- **The look, after E2.** The window now follows Final Cut Pro, with the person's reference as a second cue: a toolbar, the browser beside the viewer and the timeline under both, parted by hairlines that resize the browser and the timeline and are remembered. Clips are coloured by what they place, a selection is outlined in yellow, the playhead is white and the skimmer red, and a track's switch is an eye or a speaker. No feature was added for the look. [Host guide](../../../host/README.md)
  - **Skim an entry in the browser.** Each entry shows a poster. Moving over it skims it in the entry and over the film in the viewer, as a browser clip does in Final Cut Pro. The engine draws the entry from an index of its own made in memory, so looking changes nothing. A `media` request, beside `hud`. [Session](../../../rfcs/0008-editor-session.md) · [Headless test](../../../engine/tests/editor_media.rs)
- **Decided while building.** Each follows the editors named, and can be reopened.
  - A drop onto the picture adds a clip at the playhead on a free track above V1, as a drop onto the viewer does in Premiere, Resolve and Final Cut Pro. It does not add a layer to the artwork of the shot under the pointer, which would change every use of that artwork.
  - A drag onto V1 goes in at the nearest cut. Final Cut Pro splits a clip only for an insert at the playhead, which waits for the split in E5.
  - A picture that a row cannot place yet becomes the one layer of an artwork file of its own, at its own size, as Premiere places a clip. A movie row on V1 fills the frame, as a footage shot always has.
  - An import copies into `assets/`, as Final Cut Pro copies into its library by default. Linking is a flag of the command.
  - A still lasts five seconds, as in Premiere and Resolve.
- **Short of the plan:**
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

- **A person can** select a layer in the picture and read its values in an inspector beside the viewer: its name, position, pivot, rotation, skew, scale and blend, the fill of a rectangle or a text, and the copy of a text. They type a number or drag it sideways, pick or type a colour, edit the copy and choose a blend. A value the file leaves out shows its default. A keyed value says it is keyed. A wrong value is refused with the reason. Each change is one undo step, and a whole drag is one. Save writes the artwork file, which changes by those values. [Requests](../../../rfcs/0008-editor-session.md#reading-and-setting-a-value)
- **In the file** nothing is new. Each value is in the attribute or the element that already held it.
- **Underneath:**
  - The model: kinds of layer, five value types, a table of nine properties, what a file states of each, addresses and edits. [Code and tests](../../../engine/src/model.rs)
  - The format module: it reads an artwork file as the model sees it, applies edits to the text and writes a new file. Nothing else spells an element or an attribute. [Code and tests](../../../engine/src/project/xml/authored.rs)
  - The gestures of E1, the removal of a layer and the file a drop creates now go through the format module, and write the bytes they wrote before.
  - `properties` and `setProperty`, with a run of changes that is one history entry. [Code](../../../engine/src/editor/properties.rs)
  - In the kit: a pane that draws one field for each value type and knows no kind of layer, and the logic of a field apart from the page. [Pane](../../../host/kit/src/view/properties-pane.ts) · [Fields](../../../host/kit/src/view/property-fields.ts)
- **Done:**
  - A headless test lists the properties of a text, sets three, and matches the list of the same film written by hand through undo, redo, save and reopen. It asks through the requests and opens films that are files. [Headless tests](../../../engine/tests/editor_properties.rs) · [Films](../../../engine/tests/films/README.md)
  - A wrong value is refused with a code and a reason, and the revision stays.
  - The Electron test selects a rectangle and a text, types a colour and reads it in the preview, drags a rotation as one step, cancels a drag with Escape, and compares the saved file with the original changed by those values only. [Electron test](../../../host/test/electron-properties.cjs)
  - The new reader and the painter's give the same value for every property both read, in every artwork file of the examples. [Test](../../../engine/src/project/xml/authored.rs)
  - A check reads the engine's source and fails when the editor spells a property or an element, or when anything but the format module parses artwork. [Check](../../../engine/tests/format_seam.rs)
- **Decided while building.** Each follows the editors named, and can be reopened.
  - A number is dragged on the number itself and clicked to type, as in Premiere, Resolve and Final Cut Pro. Figma drags the label beside it.
  - A drag takes a pixel or a degree for each pixel of travel and a hundredth for a factor. Shift goes ten times as far and Option a tenth, as in Premiere and Figma.
  - The inspector stands at the right of the viewer, as in Final Cut Pro, Resolve and Figma.
  - Values are listed under a heading for each group: Layer, Transform, Compositing, Fill and Text. The table names each property's group, so the kit still knows no kind of layer. Compositing is Final Cut Pro's word for the blend mode's section. Premiere calls it Opacity and Resolve Composite.
  - Each value sits in a box of its own, with its axis letter or its unit inside. A single number takes half the width, so it lines up with the first number of a pair, as in Final Cut Pro and Figma.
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
  - [ ] **Put a value back to its default.** An edit sets a value and none clears it, so `rotation="0"` stays written. Open decision: a clear on a double click, as in Resolve, or in a menu.
  - [ ] **Give a shape without a fill one.** `fill="none"` is held, and the inspector cannot set it.
  - [ ] **Set alpha by hand.** The colour well keeps the alpha a colour has. A new alpha is typed as `#rrggbbaa`.
  - [ ] **Show a keyed value at the playhead.** It says "Keyed" and shows no number, until E4.
  - [ ] **Show the values of a clip.** With a clip selected the inspector is empty, until E6.
  - [ ] **Hold the index to the same rule.** The editor writes rows and an index header as text when it brings media in, and names the extension of an artwork file. The row grammar and the ripple rules share one file.
  - [ ] **Drive the colour picker in a test.** The Electron test types a colour. The system picker is not driven.
  - [ ] **Measure a step of a dragged number.** Each step rereads the film, as a step of a handle does. This joins E9.
- **The full milestone,** for when the format has changed: a person reads every value a layer has. `opacity` is an attribute, every colour may carry alpha and every file states a version. The reader goes from the file to the model through the table, and the inspector lists every row of it. [Decision 2](../../../rfcs/0012-authoring-model.md#decision-2--values-and-properties) · [Decision 6](../../../rfcs/0012-authoring-model.md#decision-6--the-source-text)

#### E4 · Animate a value and shape its easing

- **A person can** switch keys on for a value, move the playhead and change the value in the pane or by a handle, which sets a key there. Keys show as marks under the clip. A key is dragged in time and deleted. The easing between two keys is chosen as linear, hold or steps, or shaped as a curve in a graph.
- **In the file** every keyed value is written one way, under the name of the value it belongs to.
- **Underneath:**
  - One key type and one easing type. The nine key mechanisms of today become this one, and a converter rewrites existing films. [Decision 2](../../../rfcs/0012-authoring-model.md#decision-2--values-and-properties)
  - One rule for every clock: a layer reads the clock of its parent, a `<video>` included. [Decision 6](../../../rfcs/0012-authoring-model.md#decision-6--the-source-text)
  - A pair keyed whole or split. A gesture on a keyed value takes a key at the playhead.
  - A request that samples a value's curve, for the graph.
  - The name that replaces `<animate attributeName>`, which is still open.
- **Not yet:** a bounce or an elastic as one easing, repeating, and a position that follows a drawn path.
- **Done when:**
  - Every frame of every example is the same before and after its conversion.
  - A headless test adds a key, moves it and changes its easing, and compares sampled values with a fresh open.
  - The Electron test keys a move across two frames and plays it.

#### E5 · Delete, duplicate, copy and add — delete is built

- **A person can** delete a clip with or without closing the gap, split a clip at the playhead, slip it, and duplicate, copy and paste a clip or a layer. They add a title and a rectangle, and delete a layer. An edit acts on every selected clip. The selection stays on the same thing through each of these.
- **In the file** a row or a layer the editor has touched carries an `id`.
- **Built ahead of the rest: delete.** A drop could not be taken back except by undo, so removing came first.
  - Delete or Backspace removes the selected clips and layers as one undo step, wherever the focus is. With `magneticEditing` a shot's gap closes and what starts under it goes too, and Shift keeps the gap and keeps them. With `trackEditing` it leaves a gap, and Shift or Option closes it. An overlay or a sound goes alone. [Rules](../../../rfcs/0008-editor-session.md#removing-clips-and-layers)
  - A layer leaves its artwork in every use. The one layer of a dropped picture takes its clip with it.
  - Backspace no longer steps out of a scope. Escape does.
  - Each case is compared byte for byte with the film written by hand, through undo, save and reopen. [Headless tests](../../../engine/tests/editor_remove.rs) · [Electron test](../../../host/test/electron-remove.cjs)
  - [ ] **Remove an emptied group.** A group whose last child is deleted stays, empty. Figma removes it.
  - [ ] **Remove the last row of an index.** The reader does not open an empty film, so the last row is refused.
  - [ ] **Remove a camera cut.** A cut is selected on the timeline and Delete refuses it.
  - [ ] **Say why a layer cannot go.** A layer another one refers to is refused with the reader's message, which names the reference and not the delete.
  - [ ] **Close a gap as Premiere and Resolve do.** The film after the shot moves by the ripple rule of Final Cut Pro, as "Mirror the ripple of Premiere and Resolve in the track model" records.
  - [ ] **Delete from the media pane.** An entry has no delete. Final Cut Pro moves a clip to the Trash from its browser.
- **Underneath:**
  - Ids, written on first edit and used by selection, undo and references. [Decision 5](../../../rfcs/0012-authoring-model.md#decision-5--identity)
  - The model keeps the film as a tree, with what the files say apart from what is resolved. [Decision 3](../../../rfcs/0012-authoring-model.md#decision-3--the-structure-of-a-film)
  - A writer that adds a layer to an artwork file. Adding a row is E2's, and removing a row and a layer came with delete.
- **Not yet:** a transition between two shots.
- **Done when:** each edit matches the same film written by hand, and a selection held across a slide, a reorder, a delete of its neighbour and an outside edit still names the same thing.

#### E6 · Give a clip its own look and level

- **A person can** select a clip on the timeline and set its opacity, its sound level, and its place and size in the picture, by the pane or by handles on the clip. They key any of them, so a clip fades in and a sound fades out. Two uses of one sound play at two levels.
- **In the file** a row has a block of properties beneath it. A sound's level leaves its detail.
- **Underneath:**
  - Properties of a use, in the same names and values as a layer's. [Decision 4](../../../rfcs/0012-authoring-model.md#decision-4--properties-of-a-use)
  - A clip with a transform, an opacity or an effect is drawn apart from the rest. The mix reads a keyed level.
- **Not yet:** speed, and a transition as its own thing.
- **Done when:** the picture and the mix of a faded clip match a film that fades the same layers by hand, and the Electron test fades a clip from the timeline.

#### E7 · Use a composition like any clip, and open it

- **A person can** place a composition on any picture track, fade and scale it as one clip, step into it from the picture or the timeline, edit it in place and step back out. Where a composition is used twice they choose whether an edit changes every use or makes this use its own.
- **Underneath:**
  - V1 becomes a track like the others. A composition is drawn apart when it has properties of its own. [Decision 3](../../../rfcs/0012-authoring-model.md#decision-3--the-structure-of-a-film)
  - Picking that goes into a group and a composition on a second click.
- **Done when:** an edit inside the second use of a shared composition shows or does not show in the first, as chosen, and a composition on V2 at half size matches the same layers scaled by hand.

#### E8 · Work beside an agent without losing work

- **A person can** keep working when an agent changes the files under an unsaved edit. They see what the agent changed, and accept or reject it. The editor gives the agent the selection and the playhead. After a crash the unsaved edit is offered back.
- **Underneath:**
  - A conflict kept to the things both sides touched, found by id.
  - A review of an outside change, built on the damage report.
  - A draft saved beside the film, and history that survives a reload.
- **Done when:** an outside edit to another layer during a dirty draft leaves the draft open, a rejected outside edit restores the files, and a draft is recovered after the sidecar is ended.

#### E9 · Edit a long film

- **A person can** open a film of an hour with thousands of rows and do everything above without waiting.
- **Underneath:** the cost of opening, the timeline, filmstrips, waveforms, outline tiles and each edit, measured and bounded. "Decide the size the preview renders at" belongs here.
- **Done when:** a generated long film passes the headless session inside stated times.

## Deferred tools

The current PoC work lives in the [gate list](poc-gates.md).

- [ ] **Report asset usage before pruning.** Scan the asset registry, master, and referenced detail files. For each asset, show where it is used, including uses found only in disabled placements or saved alternatives. List assets with no references as cleanup candidates. If a definition could not be inspected, flag the gap in the report so the creator can review it before pruning.
- [ ] **Print alternate text views of the timeline.** Let the creator or agent inspect the whole edit or one named sequence. Offer chronological order across tracks (X), grouping by track with its placements in time order (Y), and an outline grouped by nested sequence. Print frame ranges and placement names from the same authored master. Switching views leaves the file untouched.

## Live project reload and damage tracking

The deferred customer demo uses the shared Signal Atlas survey and a one-frame camera cut. Its recording and regression replay exercise the same edits. [Demo, timeline highlights and damage-tracking plan](live-edit-demo.md)

- [x] **Reload the open project at the parked frame.** The engine observes authored inputs and validates a candidate with its parked picture. The SDL harness consumes the signal in process. The headless client and Electron receive it over the native host protocol. A failed candidate keeps the accepted inspection and parked picture. [Run the headless or viewer trial](../../../host/README.md#live-project-reload)
- [x] **Show which timeline occurrences an external edit affected.** Report affected occurrence intervals and isolated thumbnail damage from Rust. Keep the unchanged gap, sibling tracks and warm tiles visible. [Signal Atlas regression and scope](live-edit-demo.md)
- [x] **Reuse clean preview frames and the prepared mix after a save.** The headless Signal Atlas regression checks two uses of the same grade, a reprise-only gain edit and a one-frame camera cut against cold opens. Run `just test-invalidation` for real reuse counters. Measure save-to-presentation latency separately when qualifying the editor experience. [Selective reload](live-edit-demo.md)
- [ ] **Watch resolved OpenUSD dependencies.** A change to a nested layer or texture currently needs manual reload. Observe the dependencies of each loaded stage and prove that editing a texture alone refreshes the affected placements. [Current behavior](live-edit-demo.md#what-the-engine-reports)
- [ ] **Keep linked video available to the accepted revision.** A decoder may reopen a video by path for an uncached frame. If the file was overwritten or deleted and reload was rejected, that seek can change or fail. Prove that a cold seek still returns the previous pixels after a rejected replacement. [Current behavior](../../../host/README.md#live-project-reload)

## Motion typography

- [ ] **Keep shaped text addressable for animation.** N4 currently keeps the editable string and paints the wrapped paragraph to one RGBA image. Retain positioned glyph runs, font identities and source-text clusters when an edit needs access to those results. Enlarge and rotate an outlined glyph, then change a word containing a ligature or combining mark. Compare edge quality, shaping, scrub response and preview/export agreement before changing rasterizers. [Current text renderer](../../../engine/src/render/text.rs) · [Kinetic headline exercise](production-recipes.md#a-kinetic-headline) · [egui text layout](https://github.com/emilk/egui/blob/master/crates/epaint/src/text/text_layout.rs)
