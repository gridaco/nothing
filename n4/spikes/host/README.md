# Embedding the N4 viewer

The host kit opens an N4 project in a parent-owned Electron window. Rust delivers the composed picture, timeline inspection, waveform and thumbnails. For a composition folder, the harness also uses the Rust editor session for picking, selection, HUD pixels and edits. TypeScript presents the picture and timeline and forwards input.

## Run the harness

The native renderer currently targets Apple Silicon macOS. Install its [build prerequisites](../engine/README.md#build-and-run) and the standard Node.js 24 runtime. From the repository root, install the package manager pinned by the workspace and open the example.

```sh
npm install --global "$(node -p 'require("./spikes/host/package.json").packageManager')"
just viewer spikes/examples/signal-atlas --frame=42
```

Drag the ruler or the playhead handle to scrub. Press Space to play or pause. Space does that wherever the keyboard focus is, including on a button, and only types a space in a text field. Double-click a placement to enter it. Use the sidebar buttons to expand a layer, then click a key to see its picture. Escape returns to the enclosing timeline. The sidebar shows the requested project time and the badge over the preview shows the time of the submitted picture. The ruler starts at local zero in each nested timeline. [Native setup](../engine/README.md)

Each sound clip shows its own waveform, at the level its gain gives it. The wave stands on the clip's bottom edge under its name, and its height follows loudness in decibels over the 48 dB a peak byte can carry, so a quiet sound still shows. [Scale](kit/src/timeline/wave.ts) Each video clip has a filmstrip anchored to its start. Panning reveals or crops tiles at the viewport edges. Zoom changes the sampling interval in steps. When the interval changes, a cached picture covering the same part of the clip can stay visible until the exact sample arrives. The viewer requests one visible sample at a time and pauses new requests during playback, dragging, and active preview seeks. Thumbnails continue loading once a hovered frame is ready.

Move the pointer across the paused timeline to skim the picture. A blue line marks the skimmed frame. Panning and zooming preserve that frame until the pointer moves again. Modifier-wheel zoom uses the exact timeline position under the pointer. Press Space while skimming to start playback there. Move outside the ruler or lanes to restore the parked picture and play from that position.

The menu at the right of the transport bar zooms the preview. **Fit** keeps the whole picture in the pane and follows the pane's size. **100%** is true size: one screen pixel for each picture pixel, so a 960 pixel film is 480 points wide on a dense display. Pinch over the preview, or turn the wheel with Control or Command, to zoom about the pointer. The wheel alone, or a drag with the middle button, moves a picture that is larger than the pane, and the picture stops at the pane's edge. Shift+1 or Shift+Z fits and Shift+0 shows true size. From 200% the film shows the pixels it has without smoothing. The outline over it is drawn for the zoom and stays as thin and as sharp.

In an editable film a layer is moved, turned and scaled in the preview. Press on a layer to select it and drag to move it. Its box then has a square on each corner. Drag a corner to scale both axes and a side to scale one, about the opposite corner or side. Drag from just outside a corner to turn the layer about its pivot. The cursor shows which of these a press would do. Hold Shift to keep a move to one axis, to stop a turn on every fifteenth degree, or to keep the shape of the box. Escape puts the layer back. One drag is one step of undo, and Save writes the values that changed into the artwork file. Hold Command or Control to draw a selection rectangle from over a layer. The outline goes with the pointer at once, and the picture follows when the engine has drawn it. A layer whose place is keyed is selected and has no handles yet. [Gestures](../rfcs/0008-editor-session.md#moving-turning-and-scaling-a-layer)

The window follows Final Cut Pro: a toolbar, the media browser and the inspector either side of the viewer, and the timeline under all three, parted by hairlines. It follows the system between light and dark, with no setting of its own. A scheme is a few greys: the panes share one background, the picture sits in a slightly deeper one, and controls and hairlines take one more each. Neither scheme is pure black or pure white. The host colours the picture's surround, so the engine draws only the picture. The timeline's canvas reads its colours again when the scheme changes, and the window behind the page follows it too, so neither flashes the other scheme. Picture clips are blue, compositions teal, overlays purple and sounds green, and a selected clip is outlined in yellow. The playhead is white and the skimmer red. The harness sets these colours as `--n4-timeline-*`, `--n4-media-*` and `--n4-properties-*` custom properties, and the kit draws with whatever a host sets. A track's switch is an eye for a picture track and a speaker for a sound track.

An editable film has a media browser beside the picture. It shows the film's compositions and artwork and the movies, images and sounds in its folder, each with a poster, its length and its size. A sound has no picture. Move the pointer across an entry to skim it: a red line follows the pointer, and the frame under it shows in the entry and over the film in the viewer, which names it. Leave the entry and the viewer shows the film again. An overlay is shown over grey squares, so dark and light artwork both read. Looking changes nothing in the film. Drag an entry onto the timeline: its name goes with the pointer, and the timeline shows where it would land. Over V1 a shot goes in at the nearest cut and the film after it moves later, as an insert does in Final Cut Pro. Hold Option to overwrite what is there, as Premiere and Resolve do by default. Start the harness with `--editing=tracks` to make overwrite the default and Option the insert. Over another track it lands on the nearest free one. Drag a movie or an image onto the picture: its outline goes with the pointer at its own size, and it becomes a layer there that can be moved, turned and scaled at once. Drag a file from the Finder onto the timeline or the picture to copy it into the film's `assets` folder and place it. Escape ends a drag. A drop is one step of undo. The kit owns the list, the drag and the ghosts, in `mountMediaPane` and `viewer.media`, and the harness only gives the pane room. [What a drop means](../rfcs/0008-editor-session.md#bringing-media-in)

Delete or Backspace removes the selected clips and layers, wherever the focus is. On a shot it closes the film up and takes the overlays and sounds that start under it, as Final Cut Pro does, and Shift-Delete leaves a gap and keeps them. With `--editing=tracks` Delete leaves a gap, as in Premiere and Resolve, and Shift or Option closes it. A layer selected in the picture leaves its artwork, and a picture that was dropped on the viewer leaves with its clip. One press is one step of undo. Backspace no longer steps out of a scope; Escape does. A host can call `viewer.editor.remove()` from a menu. [What is removed](../rfcs/0008-editor-session.md#removing-clips-and-layers)

An editable film has an inspector at the other side of the picture. Select a layer and it lists the layer's values under a heading for each group the engine names (Layer, Transform, Compositing, Fill and Text): its name, position, pivot, rotation, skew, scale and blend, the fill of a rectangle or a text, and the copy of a text. Click a number to type it, or drag it sideways to change it as the pointer moves: a pixel or a degree for each pixel of travel, a hundredth for a factor, ten times as far with Shift and a tenth with Option. The arrow keys step it. Pick a colour or type it as `#rrggbb`, edit a copy and finish with Command-Return, and choose a blend from its list. A value the file leaves out shows its default, drawn quieter, and setting it writes it. A position and a rotation have a key button beside their name, which shows when the row is pointed at. Click it to give the value a key at the playhead. From then on the inspector shows the value at the playhead, and typing or dragging it sets a key there. The button is filled on a key and hollow off one: a click adds a key or takes away the one under the playhead, and Option-click takes every key away and leaves the value shown. Between two keys a list under the value chooses the easing of that stretch: linear, hold, ease in, ease out, or ease in and out. The timeline draws a row for each keyed value under the clip of the selected layer, with a mark for each key. Press a mark to park the playhead on it, drag it to another frame, or press Delete to take it away. A layer whose position or rotation is keyed keeps its handles in the picture, and a drag sets a key at the playhead. A wrong value is refused with the reason and the field shows what the layer has. Each change is one step of undo and a whole drag is one. Escape puts a dragged number back. The inspector knows no kind of layer: the engine says what a layer has, and the kit draws one field for each type of value, in `mountPropertiesPane` and `viewer.properties`. [The requests](../rfcs/0008-editor-session.md#reading-and-setting-a-value)

Drag the hairline above the timeline to resize it, and the one beside the browser to widen or narrow it. With a hairline focused, the arrow keys move it 16 pixels and Home and End reach either limit. The window remembers both sizes.

Click **Export** in the viewer to open the **Export Video** window. It shows the project’s resolution, frame rate and duration. Choose a new filename there to save the accepted revision as an H.264/AAC MP4. Playback pauses while the native engine renders. The export window shows progress, lets you cancel and reports the saved file when the encoder finishes.

## Try the editor

Copy the public motion example before editing:

```sh
trial=$(mktemp -d)
cp -R spikes/examples/signal-atlas "$trial/film"
echo "$trial/film"
just viewer "$trial/film" --frame=42
```

At frame 42, hover or click the orange status light at the upper left. The native HUD shows its outline and the timeline selects the Video 2 occurrence. Hovered text shows its baselines and a hovered curve its line. A selected layer shows its box as well, cut where a mask hides it. A thin rule can be picked from a few pixels away. Drag across the art to select multiple layers. The drag may start in the black beside the picture. In the timeline, drag over the empty part of the lanes to select the clips the rectangle touches, and click there to move the playhead. Every overlay and sound track has an **On** button. Use the one next to Video 2, then **Undo** and **Redo**. Each edit is written to its file as it is made, so there is nothing to save: the button beside Redo reads **Saved**. It reads **Not saved** when a write did not happen, says why when pointed at, and tries again when pressed. Reopening the project restores the track state. Change a file of the film in another program while the harness is open and the change shows at once. A number being dragged then goes on from the changed film, an undo takes back your edit and leaves the other change, and where both changed one value the later one stands.

Video tracks are listed from the top one down, with Video 1 beneath the overlays and the sound tracks last.

- **Slide.** Drag an overlay or a sound along its lane. It goes anywhere in the film. Where its own track is taken, it lands on the nearest free track, and a new lane appears if none is free.
- **Reorder.** Drag a Video 1 clip. The lifted shot follows the pointer, the others close up and leave room where it would land, and it drops into the nearest gap on release. Overlays and sound stay at their film time.
- **Trim an overlay or a sound.** Drag the last or the first few pixels of the clip. The playhead and the picture ride the frame at the edge. A trimmed start leaves what remains on its film frames. The edge stops at the next clip on its lane.
- **Ripple a shot.** Drag the edge of a Video 1 clip. The film after it closes up or moves away, and the overlays and sound that start after it come along.
- **Trim a shot.** Hold Option or Alt and drag the same edge. It moves alone. A shorter shot leaves a gap, which is black.
- **Roll a cut.** Where two shots touch, the two pixels on the cut itself are the cut. Drag it and one shot gets longer while the other gets shorter.

That is the magnetic editing model, in the manner of Final Cut Pro. Start the harness with `--editing=tracks` for the other school, in the manner of Premiere and Resolve: the edge of a shot trims, and Option or Alt ripples. An embedding host passes `editing: trackEditing` to `mountViewer`, or assigns it to the timeline controller at any time. The engine has every edit either way. [Editing models](kit/src/timeline/index.ts)

Escape puts a clip back. One **Undo** returns the whole drag. Letting go rewrites the affected rows of `composition.n4`.

Double-click a composition to enter it. A drag inside it rewrites that composition's own `composition.n4`, so every other use of it changes too. Inside a use that shows only a window of its composition, clips do not drag yet: the engine moves such a row by command, and the timeline first needs to show the whole composition around the window. [Compositions](../rfcs/0011-compositions.md) · [Sidecar check](test/native-compositions.mjs)

The timeline draws the dragged clip under the pointer itself and does not wait for the engine. The engine installs the latest position behind it, one at a time, and each accepted step updates the picture at the parked frame. On release the clip holds its place until the engine has the final position. The clip carries its filmstrip to each new address, the other filmstrips stay, and the change marks for a save are not shown for the viewer's own drag. [Editor contract](../rfcs/0008-editor-session.md) · [Headless transport check](test/native-editor.mjs)

## Live project reload

In the scratch copy, open `survey.xml`, change the background from `#eeebde` to `#dedccd` and save. The parked picture updates. Both placements of the shared survey light up and the middle shot stays clear. Saving only whitespace leaves the thumbnails untouched. A malformed save produces a diagnostic and the last accepted revision stays available until you repair the file.

To see the same transitions as JSON, run `just watch-project <scratch-directory> 42` in another terminal. The first `ready` record is followed by an event each time the engine accepts or rejects an edit. **Reload** in Electron requests another candidate explicitly.

The Rust engine owns file observation. A background worker samples the loader’s inputs every 250 ms and waits one quiet interval after a change. It covers every index, the details they place, directly referenced media, fonts, SVGs and shaders, and paths consulted during a rejected load. Imported USD stages are watched at the root asset path. The SDL player and inspector consume the hint in process. For Node and Electron, the native sidecar sends an unsolicited `inputsChanged` record on the control pipe. The client can request a reopen at its parked frame. An active export defers the notice. [Engine watcher](../engine/src/project_watch.rs) · [Native service](../engine/src/bin/n4-host.rs)

Changes only to a nested USD dependency, such as a texture, need a manual reload. Animated GIF and WebP clips pin compressed bytes and their frame index in the accepted snapshot. Movie decoders can reopen linked files by path for uncached frames. Replacing a video at the same path can affect a later seek even if the reload was rejected. The accepted revision keeps its parked picture and prepared artwork. [Video decode](../engine/src/media/native.rs)

To compare the native window with Electron, run `just play <printed-project-directory>` or `just inspect <printed-project-directory>` and park on the same edit. Each open project has its own engine session.

For a windowless consumer, `session.onProjectChange(listener)` signals a possible disk change. A successful `session.reopen(frame)` returns the new inspection, the validated parked picture and a revision transition. The viewer delivers that transition through `onRefresh(document, change)`. The protocol reports potential damage to picture and audio independently. Each is `{kind:"none"}`, `{kind:"all"}` or `{kind:"ranges",ranges:[[start,end],...]}` in project frames. The intervals are sorted, disjoint and half-open. A consumer can use this report for any accepted edit regardless of the host. The watcher hint alone does not advance a revision.

A V2 or A1 placement that only changed its start is a `known` change. It names the placement at its new address, and for a nested overlay the ancestor samples where it was and where it is. Reordered shots are a `known` change too. It names each shot that changed place and everything nested in it. The same transition carries `change.timeline`. In a `known` report, `occurrences` identifies the changed placements and `thumbnails` identifies the isolated clip samples that can have different pixels. Each entry contains a current placement path and half-open project-frame ranges. The viewer briefly outlines and tints each affected visible range. After about a second the clip returns to its ordinary appearance. It does this for a change that came from disk. An edit made in this viewer, including an undo or a redo, is installed without the cue. Click and double-click keep their usual timeline actions throughout. A formatting-only save gives no cue. For an `unknown` report, the viewer indicates the affected time on the ruler when damage ranges are available.

A V1 thumbnail includes its nested artwork. A sibling V2 thumbnail samples that sibling alone. Retain an existing tile when its placement still exists and its sampled frame stays clean. An `unknown` report requests conservative refresh. Every inspection includes a native `sessionId`. A process restart begins a new cache lifetime even when the revision numbers happen to match.

Run `just test-invalidation` for the headless proof. It edits a private copy of Signal Atlas and checks both survey placements against a fresh session. The test also covers independent audio gain, a one-frame camera cut and a formatting-only save. [Regression](test/selective-invalidation.mjs)

The first open needs a valid project. After that, a rejected save keeps the accepted inspection and parked picture. Seeking an uncached frame of deleted or overwritten footage can still require the original media bytes.

## Develop the host

The pnpm workspace in this directory contains the embeddable `kit` and its reference `harness`. TypeScript 7 checks the sources. esbuild bundles Electron main, the isolated preload and the renderer separately. Tailwind CSS compiles the harness stylesheet locally, and the vanilla Lucide package supplies its controls. A parent app can mount the kit with its own chrome and styles.

```sh
cd spikes/host
pnpm install --frozen-lockfile
pnpm run build
pnpm test
```

Use `pnpm run typecheck` for a compiler-only pass. For UI work, leave `pnpm run watch` running and launch `pnpm start ../examples/signal-atlas` in another terminal from this directory. The watcher rebuilds the bundles, stylesheet and HTML when the kit or harness changes. Reload the window after a renderer change and relaunch Electron after changing main or preload.

## Use the kit in a parent

The parent grants one project and one local renderer URL per binding. Supply the path to the packaged native executable. For export, the binding exposes `startExport(revision)`, `exportStatus()` and `cancelExport()` in main. The parent provides a `chooseExportPath` callback that grants a destination from its save dialog. The harness uses this API from a separate window with its own preload. [Export window](harness/src/main/export-window.ts)

```ts
// Main process
import { bindViewer } from '@n4/host-kit/electron-main';

const disposeBinding = bindViewer(window.webContents, { executable, project, rendererURL });
```

```ts
// Sandboxed preload
import { exposeViewer } from '@n4/host-kit/electron-preload';

exposeViewer('film');
```

```ts
// Renderer
import { mountViewer } from '@n4/host-kit/viewer';

const viewer = await mountViewer(window.film, {
  preview: previewCanvas,
  timeline: timelineContainer,
  frame: 42,
  onError: showDiagnostic,
});
viewer.seek(76);
```

Supply a preview canvas and a sized HTML container for the timeline. The parent element of the canvas is the pane the picture is zoomed and panned in: give it a size, a position and `overflow: hidden`. The viewer places the canvas inside it. For an editable project, pass a second canvas as `hud` that covers the same pane, and the outline is drawn on it in screen pixels. `viewer.zoom` has `fit()`, `to(level)` and `step(direction)`, where a level of one is true size, and `onZoom` reports each change. Import `@n4/host-kit/timeline.css` in the parent’s CSS build or link the resolved file as a stylesheet. The kit mounts its sidebar, playhead and content canvas inside the container. The parent owns shortcuts outside the timeline and decides where to show diagnostics. Use `viewer.play()`, `viewer.pause()` and `await viewer.reopen()` for transport controls. Call `viewer.dispose()` when unmounting the view. Call `disposeBinding()` in main when revoking a grant or replacing the bound project. Destroying the window also releases its service. [Minimal independent consumer test](test/parent-consumer.mjs) · [Harness renderer](harness/src/renderer/index.ts)

Use `@n4/host-kit/client` from Node for a windowless session. `NativeSession.open(executable, project)` accepts a project directory or entry file. `session.document.snapshot` describes placements and shared definitions. For concurrent requests use increasing transport generations. Intermediate seeks can be superseded. Await the exact release target and call `await session.close()` when the document closes. The lower-level playback API requires the consumer to acknowledge submitted pictures. The supplied presenter does this automatically. [Client](kit/src/client/index.ts) · [Transport interface](kit/src/client/types.ts)

## What to run when changing the host

| Change | Check |
|---|---|
| Interaction or transport | `just host-test` runs controller tests in Node, canonical project inspection and byte-for-byte frame comparison with the native CLI. With the optional SDK, `N4_TEST_OPENUSD=1 just host-test` also checks Field Unit. |
| Live project reload | `just host-test` verifies native save notices, rejected edits, repair and selective thumbnail invalidation through the headless client. |
| Embedding | `node spikes/host/test/parent-consumer.mjs` mounts, disposes and remounts from a fresh parent using the kit exports. |
| Timeline input | `just host-test` covers selection, hit testing and navigation. If changing Chromium focus handling, `pnpm exec electron test/electron-inspector.cjs` from `spikes/host` checks that Space still controls playback after grabbing the playhead. |
| Editor input | After `pnpm run build`, `pnpm exec electron test/electron-editor.cjs` from `spikes/host` checks the switch on every overlay and sound lane, Space from a focused button, a near miss on a hairline, zoom about the pointer with an outline that keeps its width, true size on whole screen pixels, the marquee in the preview and in the timeline, and that only a change from disk is pointed out. |
| Layer handles | After `pnpm run build`, `pnpm exec electron test/electron-transform.cjs` from `spikes/host` drags a layer, turns it, scales it and cancels a drag with real pointer input. It checks that the outline goes with the pointer before the engine answers, that the cursor names what a press would hold, and that a save changes only the values that moved. `python3 spikes/engine/tests/measure_transform_drag.py` times one step of a drag on Signal Atlas and on a generated film of an hour, after an optimized build. |
| Media pane | After `pnpm run build`, `pnpm exec electron test/electron-media.cjs` from `spikes/host` drags a generated movie from the pane onto the timeline with real pointer input, checks the ghost at the cut it would go in at, plays through it, drags an image onto the picture and holds the layer it became, brings a sound in from outside the film, cancels a drag with Escape, and saves and undoes all three. It also checks the posters, skims the movie in the viewer and leaves it, and resizes the browser and the timeline by pointer and by key. The drag of a file from the Finder itself is not driven. Its import is called through the bridge. |
| Keys | After `pnpm run build`, `pnpm exec electron test/electron-keys.cjs` from `spikes/host` gives a rectangle's position a key with the key button, types a second one twelve frames on and reads the rule there in the preview, reads the value half way, holds and eases the stretch from the list, drags the second key six frames later on the timeline and checks its mark goes with the pointer, deletes it and undoes, plays the move and watches the number, keys a text and moves it by its handles, and compares the saved artwork with the original changed by those keys only. |
| Light and dark | After `pnpm run build`, `pnpm exec electron test/electron-theme.cjs` from `spikes/host` switches Electron's appearance as the system would, and checks that the panes, the picture's surround, the timeline's canvas and the window behind the page take each scheme's colours. `N4_THEME_SHOTS=<folder>` also saves a picture of the window in each. |
| Beside another writer | After `pnpm run build`, `pnpm exec electron test/electron-autosave.cjs` from `spikes/host` checks that the harness says the film is saved, types a position and reads it in the file with no Save, rewrites the artwork from outside and reads the new colour in the preview, rewrites it again while a rotation is being dragged and checks that the drag goes on and both changes are in the file, undoes the drag and checks the outside change stays, and writes one value from both sides and checks the later one stands. |
| Inspector | After `pnpm run build`, `pnpm exec electron test/electron-properties.cjs` from `spikes/host` selects a rectangle and a text with real clicks. It types a colour and reads it in the preview, types a wrong skew and reads the reason, drags a rotation as one undo step and cancels another with Escape, types one number of a position, a copy and a blend, and compares the saved artwork with the original changed by those values only. It also checks the headings and which rows each holds. |
| Delete | After `pnpm run build`, `pnpm exec electron test/electron-remove.cjs` from `spikes/host` selects clips with real clicks and presses real keys. Delete removes an overlay alone and closes the film up behind a shot, Shift-Delete leaves a gap, and Backspace removes a picture dropped on the viewer with its clip. It checks that nothing is selected afterwards, that the keys do nothing with nothing selected, and that each press is one undo. |
| Timeline edit gestures | `just host-test` covers the drag in the controller and the commands through the sidecar. When changing pointer capture or the edit queue, run `pnpm exec electron test/electron-slide.cjs` from `spikes/host` after `pnpm run build`. It slides an overlay, reorders a shot and trims an end in a copy of Signal Atlas, measures how soon the clips follow the pointer, and saves each edit. |
| Electron export integration | When changing the native save dialog or export window lifecycle, run `pnpm exec electron test/electron-export.cjs` from `spikes/host`. |
| Preview delivery | Build `n4-player` with the native viewer prerequisites. Run `python3 -B spikes/host/test/compare-scrub.py /tmp/n4-scrub-review` with a **new** output directory. The runner opens foreground test windows serially and saves each raw trace. |
| Runtime packaging | In this directory run `pnpm run build`, then `pnpm run package "/tmp/N4 Viewer.app"` with a new output path. From the repo root run `node spikes/host/harness/test/packaged.mjs "/tmp/N4 Viewer.app" spikes/examples/signal-atlas 42`. This tests a local ad-hoc signed macOS bundle with its media tools and native libraries. |

The current presenter copies bounded RGBA8 frames through a binary pipe and into a canvas. Use the native and Node tests for engine and timeline changes. Use an Electron check when the behavior depends on the host, such as preload isolation, keyboard focus, presentation pacing or packaged runtime discovery. [Host RFC](../rfcs/0007-electron-host-kit.md) · [Performance guide](../../docs/performance.md)
