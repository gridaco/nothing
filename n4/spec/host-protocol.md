# Native host protocol

A host opens one project per `n4-host` process. It can request playback and inspection, or pass `--editor` to enable the shared editor session. Electron and windowless clients use the same protocol. [Sidecar](../hosts/sidecar/src/main.rs) · [Typed client](../web/editor-kit/src/client/index.ts) · [Editor commands](editor-session.md)

## Control and pictures

Send one JSON object per line on stdin with an unsigned integer `id` and an `op`. Each stdout reply echoes the ID and reports `ok`. A failure includes an `error` string and can include a structured `editorError`. Notifications can arrive between replies. Inspect with `{"id":1,"op":"inspect"}`. The reply includes `protocol: 5`, `sessionId` and `revision`. Revision numbers are scoped to a session.

A picture reply identifies its frame, revision, generation, dimensions, and byte count. Read the corresponding tightly packed RGBA8 bytes from inherited file descriptor 3 in reply order. A newer seek can supersede a pending one. Clients use transport generations to reject stale work. During playback, the client requests `next`, submits a returned picture, and acknowledges its frame and generation with `presented` before the next picture can leave the engine. [Client contract tests](../web/editor-kit/test/client.test.ts) · [Sidecar and CLI pixel comparison](../web/editor-kit/test/native-contract.mjs)

## Live project reload

The sidecar sends an `inputsChanged` event for possible changes to project inputs, including files observed during a rejected load. The TypeScript client exposes it through `session.onProjectChange(listener)`. The hint leaves the accepted revision unchanged. The watcher polls every 250 ms and waits a quiet interval after a change. An active export defers the notice. For USD, the watcher observes the root asset path. Reload manually after changing only a nested USD dependency. [Watcher](../engine/src/project_watch.rs) · [Native watch test](../web/editor-kit/test/native-watch.mjs)

Use `reopen` for a read-only session and the editor's `reload` command for an editable session. A successful transition returns the new inspection, the accepted parked picture, and the change together. A rejected reload keeps the previously accepted inspection and parked picture. Uncached frames from replaced footage can still depend on the original media bytes. [Reload regression](../web/editor-kit/test/live-reload.mjs)

The transition reports picture and audio damage independently. Each is an object with a `kind` of `none`, `all` or `ranges`. The `ranges` kind includes a `ranges` array of sorted, disjoint, half-open `[start,end]` intervals in project frames. Accepted editor edits use the same report.

A `known` timeline change associates `occurrences` and `thumbnails` with current placement paths and frame ranges. Moving a placement can damage ancestor samples at both its old and new positions. Reordering shots identifies each moved shot and its nested placements. A V1 thumbnail includes nested artwork. A sibling V2 thumbnail samples that placement alone. Retain a cached tile only when its placement still exists and its sampled frame stays clean. An `unknown` timeline change calls for conservative refresh. A new native session starts a new cache lifetime, even when its revision numbers repeat. [Selective invalidation regression](../web/editor-kit/test/selective-invalidation.mjs)
