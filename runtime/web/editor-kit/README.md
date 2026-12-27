# Nothing web editor kit

`@nothing/host-kit` is a source package in the pnpm workspace. It provides the native-session client, Electron bindings, timeline, preview, media browser and properties pane. The [Electron harness](../../hosts/electron/README.md) supplies windows, shortcuts, dialogs and styling.

## Use the kit in a parent

Bind each window to one project, one local renderer URL and the path to the native `nothing-host` executable. Enable `editor` for a composition project.

```ts
// Main process
import { bindViewer } from '@nothing/host-kit/electron-main';

const disposeBinding = bindViewer(window.webContents, {
  executable, project, rendererURL, editor: true,
});
```

```ts
// Isolated, sandboxed preload
import { exposeViewer } from '@nothing/host-kit/electron-preload';

exposeViewer('film');
```

```ts
// Renderer
import { Editor } from '@nothing/host-kit/viewer';
import '@nothing/host-kit/timeline.css';

const editor = await Editor.open(window.film);
showDocument(editor.document);
const unsubscribeDocument = editor.subscribe(showDocument);
const preview = await editor.mountPreview({
  preview: previewCanvas, hud: overlayCanvas, frame: 42, onError: showDiagnostic,
});
await editor.mountTimeline({ timeline: timelineContainer });
showControls(editor.state);
const unsubscribeState = editor.subscribeState(showControls);
editor.seek(76);

// The preview and session stay active without a timeline.
await editor.unmountTimeline();
preview.zoom.fit();
await editor.mountTimeline({ timeline: timelineContainer });

// When the host closes the document:
unsubscribeState();
unsubscribeDocument();
await editor.close();
```

Use one Editor per project grant. Opening an Editor inspects the film without a
canvas or a timeline. `subscribe` reports accepted document revisions. File
changes received without a mounted preview are reconciled on the next mount.
The Main binding owns admission and revokes the grant on navigation or window
close. Closing an Editor releases its worker when its bridge supports close.

An editor host that can display a picture during startup may call the optional
`bridge.openingPicture(request)` before starting `Editor.open(bridge)`. The
two requests share one native open. The Electron binding checks whether the
configured sidecar supports staged opening and uses ordinary inspection when
it does not. Display the returned picture only while its frame and target
still apply. A null result leaves presentation to the mounted editor.
Keep editing and playback gated on the accepted editor and discard the opening
picture if acceptance fails or the grant closes. Close or reopen the grant
before retrying a failed staged open.

`mountPreview` can use `onFirstPictureError` for a failed initial picture
request and `onError` for other viewer failures.

Read `editor.state` and call session commands after mounting a preview.
`subscribeState` reports changes to the playhead, playback, and undo/redo
availability, including history changes within a single document revision.
`seek(frame)` schedules the exact picture and `pause()` stops playback at the
parked frame. `play()` resolves when that playback ends or is interrupted.
The preview takes drafts during playback, while the pointer moves over the
timeline and while it drags a layer. The finished picture follows once
nothing has moved for 150 ms. A bridge has to pass on the `draft` argument of
`seek`, `play` and `editorPreview`. Without it, every picture is finished.
[Drafts](../../spec/host-protocol.md#drafts-while-something-moves)
`undo()`, `redo()`, and `save()` await the shared edit queue and reject for
read-only films. These commands use the preview even while the timeline is absent.

Call `await editor.setLoopPlayback(true)` to repeat the whole film. The setter
is available after `Editor.open()`, including before mounting a preview and
while playing. Read the confirmed setting through `editor.state.loopPlayback`
and `subscribeState` with a mounted preview. A supported session starts with
`false`. A bridge or runtime without loop playback reports `undefined` and
rejects the setter.

Each wrap returns to frame zero with playback still active and the original
`play()` promise pending. Pass `false` to stop at the end of the active pass.
`pause()` and other playback interruptions still stop the run. The setting
belongs to the open session and survives preview or timeline remounts, edits,
and reloads within that session.

Size and position the preview canvas's parent and set `overflow: hidden`.
The preview requests a whole-picture raster at the displayed device-pixel
size when the bridge supports picture targets. At 100% zoom and above it uses
the native raster. Canvas backing dimensions can change independently of the
document's authored size. The optional HUD canvas covers the same pane and
picking uses authored coordinates. Give the timeline container a
height. Mount one timeline at a time. Await `unmountTimeline()` before
replacing its container or mounting again. An unfinished timeline drag
cancels, a scrub parks the last requested frame, and a released edit settles
normally. Playback and accepted changes continue to update the session while
the timeline is absent. The replacement timeline reads the current session
state when it attaches.

Use `editor.mountViewer(options)` to mount both surfaces together.
`editor.unmountViewer()` disposes both surfaces while keeping the session and
its parked frame. A new preview uses that frame unless it supplies one.
The standalone `mountViewer(bridge, options)` API disposes its own surfaces.
Call `disposeBinding()` when replacing the project grant.
[Parent integration test](test/parent-consumer.mjs) · [Harness renderer](../../hosts/electron/src/renderer/index.ts)

To offer export, pass a `chooseExportDestination` save-dialog callback to `bindViewer`. Return `null` for cancellation or `{ path }` for an absolute destination. Include `replaceExisting: true` only when the host has authorized replacement of the exact path in its save dialog. The SDK preserves the existing file until export succeeds and ignores replacement permission for paths where it appends `.mp4`. The legacy `chooseExportPath` callback remains available for exports that require a new filename. Main can call `startExport(revision)`, `exportStatus()` and `cancelExport()` on the returned binding. [Export window](../../hosts/electron/src/main/export-window.ts)

A project can link [shaders](../../../ncf/spec/filters.md#shaders), which are programs. None runs unless you pass `shaders` to `bindViewer`: `allowed` says what is known without asking, and `ask(files)` asks the person who opened the project. The binding reads `allowed` as the project opens. It asks at most once each time, before the window gets the project or when the first shader is linked later. Your host decides how long to keep an answer. Call `allowShaders()` on the returned binding if the person says yes without being asked. The window gets a change notice and reloads like after any edit. To take consent back, reload the window. `document.shaders` lists the files and says whether they may run. [Question of the harness](../../hosts/electron/src/main/shader-consents.ts) · [Host protocol](../../spec/host-protocol.md#shaders-need-consent)

The native npm runtime supplies the FFmpeg executable for H.264/AAC MP4 export. If your installer includes the runtime, carry forward its third-party notices and corresponding source. [Runtime redistribution](../../docs/runtime-redistribution.md)

Editable previews expose `preview.inspect` for read-only document state, a snapshot of the accepted preview and its coordinate mapping, and preview or timeline hit testing. A host can retain the preview snapshot across a gesture and use `isCurrent()` to check its document revision later. The media pane's `itemAt()` reports the item and source frame shown at a client position. The Electron host uses these reads to assemble its own comment attachments. [Electron capture](../../hosts/electron/src/renderer/editor-comment-capture.ts)

Use `editor.setHover(layer)` or `preview.setHover(layer)` to outline a layer
on the displayed picture while keeping the current selection and playhead.
Pass the layer's `occurrence` and `layers` address from the current document,
such as a layer row's target. Pass `null` when the pointer leaves the row or
the row disappears. The SDK manages the frame, revision and preview pointer
handoff. Addressed hover is available when the document advertises
`supportsAddressedHover`.

## Timeline gestures

### Ownership and layout

`mountTimeline()` mounts the plot with its ruler, clips, markers, keys, playhead,
and interaction overlays. Put the row headers, navigation, time fields, and
settings in the surrounding host UI. The plot fills its mount by default.
`timelineGutterWidth` can reserve an empty leading inset in CSS pixels. The
kit routes gestures and presents feedback. The native editor validates edit
destinations and owns revisions, writeback, and history.

Set `timelineHeights` on `mountTimeline()` or `mountViewer()` to override the
vertical layout. Each field accepts a finite height of at least 1 CSS pixel.
Omitted fields use 26 for the ruler, 56 for video and audio track lanes, and 28
for expanded layer and property rows.

```ts
await editor.mountTimeline({
  timeline: timelineContainer,
  timelineHeights: { ruler: 32, track: 48, row: 24 },
});
```

After `mountPreview()`, read `editor.timeline` for the controller shared with
the plot. The controller lives across plot mount and unmount. A custom surface
can also use its own `TimelineController` and call `setHeights()`.

`rowLayout()` provides the ordered rows in the active scope, including offscreen
rows. Use `scope` and the opaque `row.id` together as view keys. `parentId` links
each child to its row in the same projection. Collapsed rows advertise whether
they can expand. The projection tracks selections and expanded keyframe
properties, and reports clip ranges and keys in film frames before horizontal
clipping. During a key drag, `key.at` is the displayed frame and `key.frame`
identifies the original key. A row's content-relative `top` becomes
`rulerHeight + row.top - scrollTop` in mounted plot coordinates. The same
snapshot provides total `contentHeight` and the visible `viewportHeight` below
the ruler.

Subscribe with `timeline.subscribe()` and re-read `rowLayout()` when the
controller publishes. Drive vertical scroll with `setScrollTop()` or
`scrollRows()`, selection with `selectTarget()`, disclosure with
`setRowExpanded()`, and track visibility or audibility with `setTrackEnabled()`.
`scopeNavigation` supplies the scope ancestry and a one-based `currentUse`
when there are multiple occurrences. `navigate()` handles fit, zoom, and scope
navigation. `layout()` supplies the visible, pixel-positioned rows for a plot.

At ordinary zoom levels the ruler draws
labeled ticks and lighter subticks. Labels move with their ticks and clip
progressively at the 4 CSS pixel side insets. At 84 CSS pixels per frame and
above, the ruler labels each frame and drops the subticks. `layout().source`
is the source extent and `layout().scope` is the used range, both in project
frames. Nested timelines fit the source, stripe the unused portion, and draw
vertical rules at the trim boundaries. Clips and keyframes show through the
stripes. The unused portion remains available while panning and zooming.
Skim or park the playhead anywhere in the source to preview its picture.
Playback and timeline edits use the used range. Panning
can show up to half a viewport of darker, empty space beyond the source end. Edits
keep the current time scale when they change the duration.

The timeline defaults to elapsed time (`milliseconds`). Call
`timeline.setTimeUnit('frames')` to show source-relative frame numbers and draw
ticks at frame boundaries. Use `timeline.timeUnit` and `timeline.subscribe()`
to keep a host's unit selector and timer in sync with the ruler. Pass the same
unit to `formatTimelineTime()` and `parseTimelineTime()` for an editable time
field. Custom rulers can pass it as the last argument to `timelineTicks()`.

After applying an app appearance change that updates the `--nothing-timeline-*` CSS
colors, call `editor.refreshTimelinePalette()`. The mounted canvas reads the
new colors and repaints on the next animation frame. Playback, selection,
cached thumbnails, and the film preview are preserved. The call is a no-op
while the timeline is unmounted. A viewer returned by `mountViewer()` also
exposes `refreshTimelinePalette()`. With the standalone `timeline-view` entry,
call `refreshPalette()` on the mounted view.

### Transport and markers

While paused, the free skimmer follows the pointer continuously and samples the
preview at whole frames. From 84 CSS pixels per frame it tints the sampled
frame across the plot. Over the empty tail, the line holds at the end
boundary and the preview shows the final frame. Leaving the plot restores the
parked picture. Unused source frames use the editor's picture-only media preview.
When the bridge has no source sampler, the preview keeps the parked picture.
For standalone timeline consumers, a seek to unused source time supplies a
`source` sample alongside the parked project frame. Skim callbacks supply the
`source` sample as a second argument and `null` for the project frame.

When a runtime reports natural playback completion, the playhead shows the
playback range's end boundary and the preview holds its last frame. `editor.state.frame`
still reports that frame. Left from the end boundary returns to the start of
the last frame. Pausing on a frame parks the playhead at that frame's start.

When a host opens a pointer-driven overlay, it can pass `timelineSkimHold` to
`mountTimeline()` or `mountViewer()`. The `SkimHold` type is exported from
`@nothing/host-kit/viewer`. Set `held` when the overlay takes the pointer and notify
subscribed listeners after each change. The kit retains the last skim during
the hold and clears it immediately if the window loses focus. Release from the
overlay's pointer handler so the kit can observe the event as it reaches the
window. A release over the plot keeps the skim until the next pointer move.
A release outside the plot, or without a known pointer position, restores the
parked picture. The kit removes its subscription when the timeline unmounts.
Call `editor.setTimelineSkim([clientX, clientY])` to move the skim when the
host accepts a new target, including during the hold. A point outside the
plot or `null` restores the parked picture. The playhead stays in place.
The viewer returned by `mountViewer()` also exposes this method.

The free skimmer and the playing playhead are solid red (`#ff0000`). The
parked playhead uses the theme. A snap turns the skimmer amber (`#d99e00`).
The playhead and its handle turn amber when scrubbing snaps or the skimmer
snaps to them. Hosts can theme the free skimmer and parked playhead with
`--nothing-timeline-skimmer` and
`--nothing-timeline-playhead`.

Skimming and scrubbing use a 16 CSS pixel snap radius at every zoom and display
density. Their targets come from the same projection as the visible clip
edges, markers, and keyframe diamonds. This also supplies the targets for clip
trims, slides, and keyframe drags. Diamonds outside the used range have no snap
target. A dragged key can align to other properties without snapping onto an
occupied frame of its own property. The skimmer can also snap to the parked
playhead and prefers it when targets are equally close. Clicking the ruler, a
clip body, or an empty lane lands on the nearest frame start, with the shown
snap taking priority. A click seeks while paused and jumps while playing.

Snapping defaults to on for skimming, playhead drags, and keyframe drags. Hold
Command on macOS or Ctrl on Windows and Linux to invert it until release. The
mounted timeline updates the gesture even while the pointer stays still.
Hosts can read `timeline.skimSnapEnabled` and call
`timeline.setSkimSnapEnabled(false)` to make free movement the baseline for
these gestures. Holding the modifier then enables snapping.
Custom input surfaces can call `timeline.setSkimSnapInverted(held)` on key
press and release, and pass `false` when they lose focus.

With timeline focus, Left and Right step one frame, or ten with Shift. The
first step starts from the active skim, then the playhead takes over. Command
or Ctrl with Left or Right jumps to the previous or next clip edge, marker, or
keyframe in the current scope, including targets outside the viewport.

On a bridge reporting `editor.document.supportsAudioSkim`, paused hover also
auditions the accepted mix by default. Call `preview.setAudioSkimming(false)`
to silence the current cue and disable audition. Pass `true` to enable it
again.

On an editable timeline, press M or call `timeline.addMarkerAtSkim()` to place
a point at the active skim and move the playhead there. Hosts can read
`canEditMarkers` and `addingMarker` for their own controls. With no skim, the
action uses the parked frame. The frame determines the target across all
tracks in the current scope, regardless of pointer row. A selected clip that
covers the frame takes priority, followed by the topmost enabled clip at that
frame. If no eligible clip covers it, the marker goes on the ruler. Clip
markers sit above the clip, with their names available on hover. Click a
marker to jump to its start. Drag an editable marker to move it, or drag its
range end to resize it. Option/Alt-drag
a point to extend it into a range. Double-click opens the marker's label and
timing editor. For a projected marker, double-click opens its owning timeline.

A host can build its own finder or command palette from `timeline.markers`.
Call `editor.openMarkerDetails({ file, id })` for
a direct marker in that scope. The owner file and ID come from the marker.
The action returns `true` when it hands the marker to the presenter and
`false` when the presenter or editable marker is unavailable. Opening
leaves the playhead and selection in place. Saving uses the shared edit
queue, selects the edited marker, and rejects a draft if the marker changed
since it opened.

The action works with a mounted preview, including when the timeline is
absent. Pass `mountMarkerDetails` when mounting a preview or timeline to
present the fields in your own UI. The presenter receives a surface lifetime
signal and a `save` action. A timeline
presenter takes precedence while that timeline is mounted. Views returned by
`mountPreview()`, `mountViewer()`, and the standalone `timeline-view` entry
also expose `openMarkerDetails`.

### Placement editing

The default is `magneticEditing`. Pass `trackEditing` or an `EditingModel` to
the `editing` option of `mountPreview()` or `mountViewer()`. Both built-in
presets roll a cut when grabbed between two touching V1 shots. The preset also
sets how the editor places media on V1 and removes selected shots.

| Gesture | `magneticEditing` | `trackEditing` |
| --- | --- | --- |
| Drag a V1 edge | Ripple | Trim |
| Option/Alt-drag a V1 edge | Trim | Ripple |
| Drop media onto V1 | Insert | Overwrite |
| Option/Alt-drop media onto V1 | Overwrite | Insert |
| Delete or Backspace | Close the gap and remove attached clips | Leave a gap |
| Shift or Option/Alt with Delete or Backspace | Leave a gap | Close the gap and keep attached clips |

| Edit | What it does |
| --- | --- |
| Slide | Drag an overlay or audio clip to move it at the same duration. Drag onto an existing compatible lane to change tracks. When moving along its own lane, the clip can land on the nearest free lane of its kind. An occupied or incompatible explicit destination blocks the drop. |
| Reorder | Drag a V1 shot to another slot in the primary lane. Authored gaps keep their place in the sequence. |
| Trim | Move one edge. Overlays and audio use plain trims. A plain V1 trim can leave a gap. |
| Ripple | Move a V1 edge and shift the following material by the corresponding time change. |
| Roll | Move a shared cut between two touching V1 shots. One shot gets longer and the other shorter. |

Slide and edge edits snap within 16 CSS pixels to eligible visible clip and
marker boundaries, the parked playhead, and the original placement. A snap
shows an amber guide. A held trim shows a yellow bracket (`#ffd400`) on its
active edge. The playhead stays parked during the edit. A video move previews
the clip alone at the parked frame or its nearest edge. A trim previews the
edited edge. Release or cancellation restores the film preview.

A changed release creates one undo step. Escape, pointer cancellation, or
returning to the original placement or edge cancels the drag. A second gesture
can start while the first reply is pending. It uses the first edit's accepted
placement and keeps its own undo step. Await `unmountTimeline()` to settle
released edits and cancel an unfinished drag.

A placed scene or composition opens on the second completed click on the
same occurrence within 350 ms and less than 4 CSS pixels. Raw media clips
can be selected and trimmed in their enclosing timeline. Moving 4 CSS pixels
from the press point or canceling the pointer clears the click sequence.
Route clip entry through the timeline controller to preserve that distinction.

Expanded layers in an entered scene show the keyed properties available
through the editor, even with an empty selection. The diamonds show the
keys within that use's visible time range. Drag across empty space in the
layer or property rows to select the diamonds inside the marquee without
moving the playhead. Escape clears the keyframe selection.

[Timeline tests](test/timeline.test.ts) · [Ruler tests](test/timeline-time.test.ts) · [Parent integration test](test/parent-consumer.mjs) · [Electron timeline replay](../../hosts/electron/test/electron-skim.cjs) · [Native edit contract](../../spec/editor-session.md#history-and-writeback)

## Canvas text input

The [text input relay](src/view/text-edit.ts) mounts a focused transparent textarea for the OS input method and places it at the projected caret. Forward printable text through browser input events and handle text navigation as engine commands. Let Chromium own composition keys and the textarea contents during composition. Route its terminal event once, even when a companion input event reports the same text.

The viewer counts completed taps in CSS pixels and clears the count when a drag crosses the threshold. The engine selects the caret, word, visual line or full copy from the normalized count. Escape and click-away use the same commit path, with candidate keys staying with the IME during composition.

The engine supplies picture-space caret, selection and composition geometry. The presenter keeps the latest matching text picture and marks while a newer draft is being drawn. Resize and zoom project the same marks and candidate anchor into the current view. Text navigation, selection changes and caret blink use existing geometry and leave the picture alone. [Editor session](../../spec/editor-session.md)

Canvas editing uses the optional `ViewerBridge.editorPreview` method. On a bridge without it, plain copy remains available in the inspector. [Bridge type](src/client/types.ts)

## Windowless client

An editor command can return `result.feedback` with a `kind`, stable `code`, and user-facing `message`. For example, the engine uses `unsupportedCanvasText` when it recognizes a text edit on the canvas and the copy has named spans. The viewer forwards each response through the optional `onEditorFeedback` callback after applying its state. Hosts decide where to display the message, how long it stays, and how assistive technology announces it. [Feedback type](src/client/types.ts) · [Viewer options](src/view/viewer.ts)

Import `NativeSession` from `@nothing/host-kit/client`. Open with `await NativeSession.open(executable, project)`. Its `document.snapshot` contains the placements and shared definitions. Use increasing transport generations for overlapping seeks. Await the exact release frame and acknowledge playback pictures with `presented`. The viewer's presenter handles acknowledgments when embedding the UI. Call `await session.close()` when finished. [Client](src/client/index.ts) · [Host protocol](../../spec/host-protocol.md)

`NativeSession.beginOpening(executable, project, request)` starts an editable
open and returns a handle with `picture`, `ready`, and `close()`. Observe both
promises on the current handle. `picture` can supply a preview or resolve to
`null`. Use `ready` to obtain the accepted session or report the opening error.
Discard a candidate picture when its attempt fails or is superseded.
Use `NativeSession.open()` with executables that lack the staged-opening
capability.

Both ways to open take `allowShaders: true` for a project that somebody
trusts. Without it `refusedShaders` resolves as soon as the project has shaders
that may not run, and `allowShaders()` gives consent to the open session.

To abandon an attempt, mark it cancelled or superseded in the client and
await its `close()` for worker cleanup. Treat an unexpected disconnect before
`ready` fulfills as an opening failure. An optional `AbortSignal` controls the
worker lifetime, including after `ready` fulfills.

### Standalone scene pictures

Use the Node-only client to sample an explicit standalone NCF scene. The
client starts one worker when it opens its first scene. Each open captures
a read-only snapshot with its own clock. Hosts supply an exact zero-based
frame and fit bounds in pixels. The picture reports actual dimensions and
caller-owned, tightly packed RGBA8.

```ts
import { SceneRenderClient, findProjectCover } from '@nothing/host-kit/client';

const renderer = new SceneRenderClient(executable);
try {
  const coverPath = await findProjectCover(projectPath);
  if (coverPath) {
    const scene = await renderer.openScene(coverPath);
    try {
      const picture = await scene.renderFrame(0, [320, 180]);
      showPicture(picture);
    } finally {
      await scene.close();
    }
  }
} finally {
  await renderer.close();
}
```

The lookup helper returns `null` when the optional cover is absent. Pass any
standalone `.nothing` path directly to `openScene` for other uses. With
`{ allowShaders: true }` the shaders of that scene may run. The caller
chooses paths, timing and presentation. Pass an `AbortSignal` to
`renderFrame` to cancel that request. Close one scene to release its
snapshot while other open scenes remain usable. Reopen the file to pick up
changes. [Optional cover convention](../../format/spec/project-format.md#optional-project-cover) · [Render requests](../../spec/render-requests.md)
