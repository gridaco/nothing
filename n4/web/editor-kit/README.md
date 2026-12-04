# N4 web editor kit

`@n4/host-kit` is a source package in the pnpm workspace. It provides the native-session client, Electron bindings, timeline, preview, media browser and properties pane. The [Electron harness](../../hosts/electron/README.md) supplies windows, shortcuts, dialogs and styling.

## Use the kit in a parent

Bind each window to one project, one local renderer URL and the path to the native `n4-host` executable. Enable `editor` for a composition project.

```ts
// Main process
import { bindViewer } from '@n4/host-kit/electron-main';

const disposeBinding = bindViewer(window.webContents, {
  executable, project, rendererURL, editor: true,
});
```

```ts
// Isolated, sandboxed preload
import { exposeViewer } from '@n4/host-kit/electron-preload';

exposeViewer('film');
```

```ts
// Renderer
import { Editor } from '@n4/host-kit/viewer';
import '@n4/host-kit/timeline.css';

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

Read `editor.state` and call session commands after mounting a preview.
`subscribeState` reports changes to the playhead, playback, and undo/redo
availability, including history changes within a single document revision.
`seek(frame)` schedules the exact picture and `pause()` stops playback at the
parked frame. `play()` resolves when that playback ends or is interrupted.
`undo()`, `redo()`, and `save()` await the shared edit queue and reject for
read-only films. These commands use the preview even while the timeline is absent.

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

To offer export, pass a `chooseExportPath` save-dialog callback to `bindViewer`. Main can then call `startExport(revision)`, `exportStatus()` and `cancelExport()` on the returned binding. [Export window](../../hosts/electron/src/main/export-window.ts)

Editable previews expose `preview.inspect` for read-only document state, a snapshot of the accepted preview and its coordinate mapping, and preview or timeline hit testing. A host can retain the preview snapshot across a gesture and use `isCurrent()` to check its document revision later. The media pane's `itemAt()` reports the item and source frame shown at a client position. The Electron host uses these reads to assemble its own comment attachments. [Electron capture](../../hosts/electron/src/renderer/editor-comment-capture.ts)

## Timeline gestures

The timeline view captures the pointer and forwards its samples and release time to the [timeline controller](src/timeline/index.ts). The controller enters a clip on the second completed click on the same occurrence. The releases must be within 350 ms and less than four CSS pixels apart. Moving four CSS pixels from the press point or canceling the pointer clears the click sequence. Route clip entry through the controller so the browser's `dblclick` event cannot open a clip after a drag.

## Canvas text input

The [text input relay](src/view/text-edit.ts) mounts a focused transparent textarea for the OS input method and places it at the projected caret. Forward printable text through browser input events and handle text navigation as engine commands. Let Chromium own composition keys and the textarea contents during composition. Route its terminal event once, even when a companion input event reports the same text.

The viewer counts completed taps in CSS pixels and clears the count when a drag crosses the threshold. The engine selects the caret, word, visual line or full copy from the normalized count. Escape and click-away use the same commit path, with candidate keys staying with the IME during composition.

The engine supplies picture-space caret, selection and composition geometry. The presenter keeps the latest matching text picture and marks while a newer draft is being drawn. Resize and zoom project the same marks and candidate anchor into the current view. Text navigation, selection changes and caret blink use existing geometry and leave the picture alone. [Editor session](../../spec/editor-session.md)

Canvas editing uses the optional `ViewerBridge.editorPreview` method. On a bridge without it, plain copy remains available in the inspector. [Bridge type](src/client/types.ts)

## Windowless client

An editor command can return `result.feedback` with a `kind`, stable `code`, and user-facing `message`. For example, the engine uses `unsupportedCanvasText` when it recognizes a text edit on the canvas and the copy has named spans. The viewer forwards each response through the optional `onEditorFeedback` callback after applying its state. Hosts decide where to display the message, how long it stays, and how assistive technology announces it. [Feedback type](src/client/types.ts) · [Viewer options](src/view/viewer.ts)

Import `NativeSession` from `@n4/host-kit/client`. Open with `await NativeSession.open(executable, project)`. Its `document.snapshot` contains the placements and shared definitions. Use increasing transport generations for overlapping seeks. Await the exact release frame and acknowledge playback pictures with `presented`. The viewer's presenter handles acknowledgments when embedding the UI. Call `await session.close()` when finished. [Client](src/client/index.ts) · [Host protocol](../../spec/host-protocol.md)

### Standalone scene pictures

Use the Node-only client to sample an explicit standalone NCF scene. The
client starts one worker when it opens its first scene. Each open captures
a read-only snapshot with its own clock. Hosts supply an exact zero-based
frame and fit bounds in pixels. The picture reports actual dimensions and
caller-owned, tightly packed RGBA8.

```ts
import { SceneRenderClient, findProjectCover } from '@n4/host-kit/client';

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
standalone `.nothing` path directly to `openScene` for other uses. The caller
chooses paths, timing and presentation. Pass an `AbortSignal` to
`renderFrame` to cancel that request. Close one scene to release its
snapshot while other open scenes remain usable. Reopen the file to pick up
changes. [Optional cover convention](../../format/spec/project-format.md#optional-project-cover) · [Render requests](../../spec/render-requests.md)
