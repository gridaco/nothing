# Native host protocol

A host opens one project per `n4-host` process. It can request playback and inspection, or pass `--editor` to enable the shared editor session. Electron and windowless clients use the same protocol. [Sidecar](../hosts/sidecar/src/main.rs) · [Typed client](../web/editor-kit/src/client/index.ts) · [Editor commands](editor-session.md)

`n4-host --init <directory>` is a one-shot command for the desktop create flow. It writes the same bundled starter as `n4 init`, then exits. It needs no frame pipe and refuses to overwrite existing files. The host can open the new directory in a normal editor session after initialization succeeds.

## Control and pictures

Send one JSON object per line on stdin with an unsigned integer `id` and an `op`. Each stdout reply echoes the ID and reports `ok`. A failure includes an `error` string and can include a structured `editorError`. Notifications can arrive between replies. Inspect with `{"id":1,"op":"inspect"}`. The reply includes `protocol: 6`, `sessionId` and `revision`. Revision numbers are scoped to a session.

Each editable and read-only inspection includes `snapshot.fontReport.missingFamilies`,
an array grouped by authored family. It is empty when every family resolves.
Replace the report with each accepted revision’s inspection, including unsaved
edits, marker-only commits, undo, and reload. A rejected edit or reload leaves
the last accepted report available. The report covers the whole project at any
playhead position. The editor’s `inspect` command includes the same
`fontReport` in its result.
[Font report fields and source locations](../format/spec/project-format.md#inspect-missing-font-families)

A picture reply identifies its frame, revision, generation, dimensions, and byte count. Read the corresponding tightly packed RGBA8 bytes from inherited file descriptor 3 in reply order. A newer seek can supersede a pending one. Clients use transport generations to reject stale work. During playback, the client requests `next`, submits a returned picture, and acknowledges its frame and generation with `presented` before the next picture can leave the engine. [Client contract tests](../web/editor-kit/test/client.test.ts) · [Sidecar and CLI pixel comparison](../web/editor-kit/test/native-contract.mjs)

An `editor` interaction can return `result.feedback` with the resulting state and `change: null`. A rejection has `kind: "rejection"`, a stable `code`, and a display-ready `message`. Read feedback from the originating reply. The host owns presentation and dismissal. Command failures continue to use `editorError`. [Editor contract](editor-session.md)

`export` starts from the accepted document and validates the requested revision when supplied. `exportstatus` and `cancelexport` address the session's export job independently of the document revision, including when a marker commit advances it. Native export regression (`b95c2ded:n4/web/editor-kit/test/native-watch.mjs`)

### Artwork previews

In protocol 6, `updateTransform` and viewport transform moves acknowledge the tentative state on the starting revision. A changed `finishTransform` or viewport release returns the normal accepted transition. Hosts can request `editorpreview` with `revision`, `frame`, `gesture`, and `after`, the last tentative sequence already shown (zero to start). Keep one pull outstanding. The sidecar responds with a newer completed picture and its `sessionId`, `revision`, `frame`, `gesture`, and `sequence`. Consume the RGBA bytes even if the visible gesture has since ended. A superseded or inactive pull returns `empty: true` without picture bytes.

Present only a newer completion for the active session, revision, frame, and gesture. A completed picture can be shown while a newer input awaits rendering. Keep the last tentative picture until the commit transition arrives. Cancel or a failed commit restores the cached accepted picture. Tentative picture replies leave inspection, playback generation, export and thumbnail caches on the accepted revision. [Transform preview tests](../web/editor-kit/test/transform-preview.test.ts)

The `hud` operation renders independently of the picture pull. During a
held transform, its reply includes `transform` with the `gesture`,
`sequence` and picture-space affine `matrix` that the tile actually samples.
The HUD version advances for new poses and guides. A client may retain the
last crisp tile while a native resize raster is pending. Tile pixels, stroke
widths, grips, guides and labels come from the HUD painter at its requested
view scale. Reject a tile from an older gesture after cancel or release.

NCF canvas text editing uses the same `editorpreview` request with `textEdit.session` as `gesture`. The first text sequence is 1. Match the text chrome to the pictured sequence. Changes to the caret or selection can reuse the current sequence without a new picture. A failed text commit leaves the draft active for correction. [Plain text commands](editor-session.md#editing-plain-text)

For profiling, `measure: true` adds setup, composition, and GPU submission and readback durations to the preview reply. These are elapsed times on the native process clock. Composition includes GPU submission and readback. [Electron replay](../hosts/electron/test/electron-transform-latency.cjs) · [Headless replay](../engine/tests/measure_transform_drag.py)

## Live project reload

The sidecar sends an `inputsChanged` event for possible changes to project inputs, including files observed during a rejected load. The TypeScript client exposes it through `session.onProjectChange(listener)`. The hint leaves the accepted revision unchanged. The watcher polls every 250 ms and waits a quiet interval after a change. An active export defers the notice. For USD, the watcher observes the root asset path. Reload manually after changing only a nested USD dependency. [Watcher](../engine/src/project_watch.rs) · Native watch test (`b95c2ded:n4/web/editor-kit/test/native-watch.mjs`)

Use `reopen` for a read-only session and the editor's `reload` command for an editable session. A successful transition returns the new inspection, the accepted parked picture, and the change together. A rejected reload keeps the previously accepted inspection and parked picture. Uncached frames from replaced footage can still depend on the original media bytes. [Native reopen regression](../web/editor-kit/test/native-contract.mjs)

The transition reports picture and audio damage independently. Each is an object with a `kind` of `none`, `all` or `ranges`. The `ranges` kind includes a `ranges` array of sorted, disjoint, half-open `[start,end]` intervals in project frames. Accepted editor edits use the same report.

Marker-only editor commits return `metadataOnly: true`, `bytes: 0`, the new inspection, editor state and revision change. The client retains its current picture and waveforms. Picture and audio damage are empty, as are the timeline's affected occurrence and thumbnail lists. Seeks and playback keep their generation across this transition. A frame already in flight remains valid across consecutive metadata revisions until a picture-producing transition replaces its render revision.

A `known` timeline change associates `occurrences` and `thumbnails` with current placement paths and frame ranges. Moving a placement can damage ancestor samples at both its old and new positions. Reordering shots identifies each moved shot and its nested placements. A V1 thumbnail includes nested artwork. A sibling V2 thumbnail samples that placement alone. Retain a cached tile only when its placement still exists and its sampled frame stays clean. An `unknown` timeline change calls for conservative refresh. A new native session starts a new cache lifetime, even when its revision numbers repeat. [Thumbnail cache tests](../web/editor-kit/test/thumbnail-cache.test.ts)
