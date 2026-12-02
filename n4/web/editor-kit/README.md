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
const unsubscribe = editor.subscribe(showDocument);
const viewer = await editor.mountViewer({
  preview: previewCanvas, hud: overlayCanvas, timeline: timelineContainer,
  frame: 42, onError: showDiagnostic,
});
viewer.seek(76);

// Replacing the UI keeps the project, history and parked frame.
await editor.unmountViewer();
// Later, when the host closes the document:
unsubscribe();
await editor.close();
```

Use one Editor per project grant. Opening an Editor inspects the film without a
canvas or a timeline. Subscriptions report accepted documents. File-change hints
received without a mounted view are reconciled on the next mount. A remount
uses the parked frame unless it supplies an explicit frame. Await unmount before
reusing its surfaces. Closing an Editor also releases a worker when its bridge
supports close. The Main binding still owns admission and is responsible for
revoking the grant on navigation or window close. The existing standalone
`mountViewer(bridge, options)` API continues to dispose only its view.

Size and position the preview canvas's parent and set `overflow: hidden`. The optional HUD canvas covers the same pane. Give the timeline container a height. Use `viewer.zoom.fit()`, `viewer.zoom.to(1)`, `viewer.play()` and `viewer.pause()` for the surrounding controls. Await `editor.unmountViewer()` before reusing the view's surfaces and `disposeBinding()` when replacing the project grant. [Parent integration test](test/parent-consumer.mjs) · [Harness renderer](../../hosts/electron/src/renderer/index.ts)

To offer export, pass a `chooseExportPath` save-dialog callback to `bindViewer`. Main can then call `startExport(revision)`, `exportStatus()` and `cancelExport()` on the returned binding. [Export window](../../hosts/electron/src/main/export-window.ts)

Editable viewers expose `viewer.inspect` for read-only document state, a snapshot of the accepted preview and its coordinate mapping, and preview or timeline hit testing. A host can retain the preview snapshot across a gesture and use `isCurrent()` to check its document revision later. The media pane's `itemAt()` reports the item and source frame shown at a client position. The Electron host uses these reads to assemble its own comment attachments. [Electron capture](../../hosts/electron/src/renderer/editor-comment-capture.ts)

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
