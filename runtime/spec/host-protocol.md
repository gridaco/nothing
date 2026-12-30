# Native host protocol

The playback and editing protocol opens one project per `nothing-host` process. A host can request playback and inspection, or pass `--editor` to enable the shared editor session. Electron and windowless clients use the same protocol. [Sidecar](../hosts/sidecar/src/main.rs) · [Typed client](../web/editor-kit/src/client/index.ts) · [Editor commands](editor-session.md)

`nothing-host --init <directory>` is a one-shot command for the desktop create flow. It writes the same bundled starter as `nothing init`, then exits. It needs no frame pipe and refuses to overwrite existing files. The host can open the new directory in a normal editor session after initialization succeeds.

## Control and pictures

Send one JSON object per line on stdin with an unsigned integer `id` and an `op`. Each stdout reply echoes the ID and reports `ok`. Only a line feed ends a line. A text in a reply can hold U+2028 or U+2029 as they are, and Node's `readline` would cut the reply in two there. A failure includes an `error` string and can include a structured `editorError`. Notifications can arrive between replies. Inspect with `{"id":1,"op":"inspect"}`. The reply includes `protocol: 6`, `sessionId` and `revision`. Revision numbers are scoped to a session.

Each editable and read-only inspection includes `snapshot.fontReport.missingFamilies`,
an array grouped by authored family. It is empty when every family resolves.
Replace the report with each accepted revision’s inspection, including unsaved
edits, marker-only commits, undo, and reload. A rejected edit or reload leaves
the last accepted report available. The report covers the whole project at any
playhead position. The editor’s `inspect` command includes the same
`fontReport` in its result.
[Font report fields and source locations](../format/spec/project-format.md#inspect-missing-font-families)

A picture reply identifies its frame, revision, generation, dimensions, and byte count. Read the corresponding tightly packed RGBA8 bytes from inherited file descriptor 3 in reply order. A newer seek can supersede a pending one. Clients use transport generations to reject stale work. During playback, the client requests `next`, submits a returned picture, and acknowledges its frame and generation with `presented` before the next picture can leave the engine. [Client contract tests](../web/editor-kit/test/client.test.ts) · [Sidecar and CLI pixel comparison](../web/editor-kit/test/native-contract.mjs)

On Windows, the launcher passes the picture pipe in the child C runtime's
descriptor slot 3. The sidecar keeps the write end private to its process so
media subprocesses cannot extend the lifetime of the picture pipe.

### Playback range

When inspection reports `supportsPlaybackRange: true`, a `play` request may
include `range: [start, end]` in project frames. The range is half-open, must
fit within the film, and must contain the request's `frame`. It limits both
picture and audio for that playback run. Omit the range to play the whole film.

The inspection's scene definitions can include `sourceDuration`, the scene's
standalone timed preview extent on the project frame grid. A scene without a
timed preview extent omits this field. Composition definitions continue to
report `duration` and their authored `rows`.

### Loop playback

When inspection reports `supportsLoopPlayback: true`, send `setloopplayback`
with a boolean `enabled`. Omit revision and generation. The reply reports the
accepted `loopPlayback` and `bytes: 0`. The setting is available in editable
and read-only sessions. It starts disabled in a new session and survives
edits, reloads, and stops in that session.

The controller decides whether to repeat after the final picture is
acknowledged and the audio clock reaches the playback range's end. With looping
enabled, `next` continues to report `playing: true` and delivers the range's
first frame in the same generation. Playback audio for the new pass starts
after `presented` acknowledges that picture. A setting accepted after the
controller has committed a wrap applies at the new pass's end. A paused or
interrupted run still requires a new `play`.

### Natural completion

When a `next` pull finishes playback at the range's exclusive end, its reply
includes `ended: true` alongside `playing: false`, `bytes: 0`, and the current
generation. The last acknowledged picture remains the final playable frame.
A later pull from the parked transport reports the ordinary stopped state.
Clients can use `ended: true` to show the end boundary while retaining the
last picture.

### Render diagnostics

Render diagnostics belong to the reply for the operation. The optional
`diagnostics` array contains records with `code`, `phase`, `message`, and
optional `source` and `recovery`. A source location identifies the authored
file and any available line and column. A picture can report `render` with
its effective `painter` and `fidelity`. Direct media decoding may omit the
painter. Clients associate diagnostics with the same identity, generation,
revision and gesture as the picture. They drain any promised bytes before
discarding a stale picture and its diagnostics. A failed reply has
`ok: false`, carries applicable diagnostics, and sends zero picture bytes.
Cancellation and a superseded pull keep their distinct outcomes. A regular
open reports an authored load failure on its first request. Process launch
and broken framing are transport errors.

The viewer and standalone scene service default to best effort. Pass
`--strict` before the project argument or after `--home-preview` to select
strict mode for that process. `inspect` and standalone `open` acknowledge
the selection as `renderPolicy` with `bestEffort` or `strict`. A client
checks this acknowledgement before using a strict result.

On the viewer connection, `inspect` reports `supportsStrictRender: true`
when the host supports strict export. Check this capability before sending
an `export` with `renderPolicy: "strict"`, then check the acknowledgement
on the export reply. Export mode is scoped to the job. Export reports can
aggregate diagnostics with affected half-open frame ranges. Hosts own the
presentation of notices and can deduplicate them across successive
pictures. [Render policy](render-requests.md#render-policy-and-diagnostics)

### Shaders need consent

A project can link [shaders](../../ncf/spec/filters.md#shaders). They are
programs, so the sidecar runs them only if the host says that they may. Pass
`--allow-shaders` before the project argument when the person who opened the
project trusts it.

`inspect` reports `shaders` for a project that links any: its `files`, as
absolute paths, and whether they are `allowed`. Without consent the project
opens as usual. Only a picture that needs a shader fails, with the code
`shader_refused` and the shader's file as its source location. The first
shader can also come into a project that is open. A host that asks a person
can take either of the two as the reason. An export without consent stops
with the same message and leaves no file.

`allowshaders` gives consent to the project that is open. It takes no revision.
The reply is empty, and an `inputsChanged` event follows. Reload as after a
change on disk. The next revision runs the shaders, and the steps to undo and
unsaved edits stay. To take consent back, open the project again without it.

The standalone scene service takes `allowShaders: true` with `open`. It counts
for that scene alone.

### Opening picture

`nothing-host --capabilities` writes a JSON object and exits without opening a
project or requiring a frame pipe. An `openingPicture` field with value
`true` advertises staged editor opening. Use the regular editor launch
when the command or field is unavailable.

An editor launched with `--editor --opening-picture` accepts one
`openingpicture` request as its first command. Send an initial `frame`,
transport `generation`, and optionally `pictureTarget` and
`pictureTargetGeneration`. The defaults are native size and target
generation zero. `inspect` can be queued behind this request.

The reply echoes the request ID as `openingId`, the frame, and both
generations. The identity is scoped to the connection. A picture includes
width, height, byte count, applicable diagnostics and the regular RGBA
payload on descriptor 3. The picture belongs to the opening attempt and
carries no accepted revision. Drain the payload before discarding a
superseded view's picture. If the opening path cannot provide the requested
picture, the reply has `empty: true` and `bytes: 0`. Either reply can precede
acceptance or failure. Once accepted, the viewer can use an ordinary `seek`.

The requested frame uses its exact picture dependencies. An opening
picture can use a verified movie sample while validation of later frames
in that movie continues. Full media and audio preparation continue on the
same candidate before `inspect` returns an accepted revision or the
ordinary opening error. A host can display the picture while `inspect`
is pending and discards it if the opening fails. Picking, editing,
playback, and export require an accepted session. The opening request
leaves the accepted viewer's initial playhead and target to its regular
commands.

To cancel or supersede a pending open, revoke the attempt locally and
send `close`. Its reply acknowledges the request. Wait for process exit
to confirm cleanup. End of input abandons a pending open without a reply.
Treat an unexpected disconnect before `inspect` completes as an opening
failure. Process exit status alone does not establish the outcome of the
attempt.

### Main viewer picture size

Protocol 6 starts with native sampling at picture target generation zero.
Pass `pictureTarget` on the first `seek` or `play` to select the initial
raster. The target persists for parked pictures, skim, playback, tentative
previews and pictures attached to edit or reload transitions. To change it
at the current time, send `picturetarget` with either form below.

```json
{"id":3,"op":"picturetarget","pictureTarget":{"kind":"fit","width":320,"height":240},"pictureTargetGeneration":1}
{"id":4,"op":"picturetarget","pictureTarget":{"kind":"native"},"pictureTargetGeneration":2}
```

A changed target takes a higher `pictureTargetGeneration`. Repeating the
current target can reuse its generation. If omitted, the host process
assigns the generation. The target is scoped to the host process and
`picturetarget` may omit the document revision. Main picture replies and
inspection report the target generation independently of transport generation
and document revision. The `size` field in inspection remains the native
canvas extent. The reply's `width` and `height` describe the delivered pixels.

A changed target while parked requests a replacement for the current
picture. During playback `picturetarget` replies with `bytes: 0` and the new
target applies to subsequent delivery. An unchanged target also replies with
`bytes: 0`. Picture size changes preserve the playhead, audio clock and
document revision. A client drains obsolete bytes and acknowledges an
outstanding playback picture even when it discards that picture. If it
includes `pictureTargetGeneration` in `presented`, it uses the generation
of the acknowledged picture.

The editor measures the displayed **whole picture** in device pixels,
excluding letterboxing. For its pixel-inspection zoom, the editor requests
native sampling at true size and above, and magnifies that raster on screen.
Panning at constant zoom reuses the same whole picture. HUD rendering and
pointer mapping continue to use the authored picture and measured view.
Export selects its own resolution. [Render sizing contract](render-requests.md#output-resolution-and-current-support)

A document with `nativePictureOnly: true` requires native sampling. This
applies to the fractional-viewport spatial studio trial. A viewer can
display it at any zoom by scaling the delivered native raster.

### Drafts while something moves

`seek`, `play` and `editorpreview` accept `draft: true`. It permits a
picture whose scenes are painted in fewer passes, which suits a pointer that
moves, a hover and playback. `render.fidelity` is `draft` if the picture is
one. The host returns a finished picture instead if it has kept one.

Without the field, pictures are finished. So a client that doesn't know it
sees no drafts, and an older host that ignores it sends finished pictures.

Ask for the picture that stays without `draft`, once the pointer rests or
lets go. The editor kit waits until nothing has moved for 150 ms. For a
tentative picture, repeat the request with an `after` that is one less than
the sequence shown. When playback stops, seek to the parked frame. After a
`picturetarget` update, a parked or hovered picture is finished, and a
playback goes on as it began. For a path-traced scene the worker holds a
parked transport seek's single response until Final when a tracer is
available. A newer request can still supersede it. The parked picture
accepted on reload follows the same quality rule. While the candidate
paints, inspection sees the accepted revision. A new committed seek can
interrupt the reload. The pending request then fails with `reload superseded`
and leaves that revision intact. If the files changed, the worker sends
another `inputsChanged` hint. An approval granted while the replacement
paints also gets a hint if that revision still has shaders disabled.
Closing the worker interrupts the trace.
Independent hovers, seeks during export and builds without a tracer can
still answer with
`draft`, so repeat only what was permitted to be a draft.
[Drafts and finished pictures](render-requests.md#drafts-and-finished-pictures)

### Timeline hover

A `seek` with `previewOnly: true` samples the accepted project for timeline
hover and leaves the editor playhead in place. Hover shares the accepted
composed-picture cache with parked seeks and submits cache misses through a
latest-only stream. Uncached footage can fail if its accepted source was
replaced.
The reply carries the same frame, generation and RGBA framing as a regular
seek. If admission fails, an earlier seek remains eligible to complete. A
metadata-only commit can advance the reply revision while keeping the same
picture inputs. An accepted picture-producing transition invalidates the
pending hover. [Render requests](render-requests.md)

Send `clearskim` with the last requested transport `generation` when the
viewer leaves hover. It cancels the active hover if its generation is at
least as recent, without producing pixels or moving the playhead. The viewer
can immediately present its cached parked picture. Later target changes
resample the parked frame. A clear older than the active hover leaves it alone.

#### Timeline audio audition

When inspection reports `supportsAudioSkim: true`, send `audition` with a
project `frame`, the accepted `revision`, and a monotonically increasing
`sequence` for the connection. Each new frame replaces the prior cue with a
short, faded snippet of the accepted timeline mix starting at that exact frame
boundary. Picture requests and audition have independent ordering. Clients can
send a cue while a picture is pending and continue draining the picture pipe.

Send `audition` with `frame: null` and the next sequence to stop. A stop is
revision-independent. Older or repeated sequences reply with
`status: "superseded"`. A cue against an invalid frame or
stale audio revision returns an error and leaves the prior cue eligible to
finish. Marker-only revisions can retain the same accepted audio.

Valid requests echo `sequence` and report `status: "scheduled"` when queued,
`"silent"` for a stop, a project without a mix, or a cue during playback or
export, and `"unavailable"` if the audio output fails. These replies send no
picture bytes and leave the playhead and picture generation alone. A committed
seek, playback, pause, export, project replacement or close stops the cue.
Cancel the client's pending cue when leaving the skimmer or before sending a
transport change.

### Master audio meter

When inspection reports `supportsAudioLevels: true`, send `audiolevels` to
read and clear the accumulated stereo `peaks` as `[left, right]`. Each value
is the maximum absolute sample amplitude delivered to the audio device since
the previous pull or a transport reset, in linear units where 1 is full scale
before monitor gain. The reading includes the audition fades and the short fade
after stopping an audition. A completed audition remains available until it is
read. A committed seek, normal playback start or pause, or project replacement
clears the prior reading. Empty intervals return `[0, 0]`.

The request is independent of revision and picture generation. It leaves the
playhead alone, opens no audio device, and replies with `bytes: 0`. The
presenter owns peak hold and decay.

### Editor interactions and export

Editable inspections and accepted document transitions report
`supportsAddressedHover: true` when `editor` supports `setHover` by layer
address. Clients send `setHover` only when the capability is true. Pointer
hover and `clearHover` follow the editor session contract.
[Editor hover commands](editor-session.md#control-api)

An `editor` interaction can return `result.feedback` with the resulting state and `change: null`. A rejection has `kind: "rejection"`, a stable `code`, and a display-ready `message`. Read feedback from the originating reply. The host owns presentation and dismissal. Command failures continue to use `editorError`. [Editor contract](editor-session.md)

`export` starts from the accepted document and validates the requested revision when supplied. `exportstatus` and `cancelexport` address the session's export job independently of the document revision, including when a marker commit advances it. Native export regression (`39af076a:web/editor-kit/test/native-watch.mjs`)

An export ends playback: `next` replies `playing: false`. A picture that was
already sent can still be acknowledged. `seek` works while an export runs, so
the finished picture of the frame where playback stopped comes as usual. So
does one that was asked for right before the export. `play`, `reopen`,
another `export` and edits fail with `export in progress` until it has ended.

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

The sidecar sends an `inputsChanged` event for possible changes to project inputs, including files observed during a rejected load. The TypeScript client exposes it through `session.onProjectChange(listener)`. The hint leaves the accepted revision unchanged. The watcher polls every 250 ms and waits a quiet interval after a change. An active export defers the notice. For USD, the watcher observes the root asset path. Reload manually after changing only a nested USD dependency. [Watcher](../engine/src/project_watch.rs) · Native watch test (`39af076a:web/editor-kit/test/native-watch.mjs`)

Use `reopen` for a read-only session and the editor's `reload` command for an editable session. A successful transition returns the new inspection, the accepted parked picture, and the change together. A rejected reload keeps the previously accepted inspection and parked picture. A candidate is rejected if a file can't be read, or if the parked frame can't be painted. Without consent that also goes for an edit at a frame that needs a shader. Mending any file of a rejected candidate gives the next `inputsChanged`. Uncached frames from replaced footage can still depend on the original media bytes. [Native reopen regression](../web/editor-kit/test/native-contract.mjs)

The transition reports picture and audio damage independently. Each is an object with a `kind` of `none`, `all` or `ranges`. The `ranges` kind includes a `ranges` array of sorted, disjoint, half-open `[start,end]` intervals in project frames. None of them is empty. Accepted editor edits use the same report.

Marker-only editor commits return `metadataOnly: true`, `bytes: 0`, the new inspection, editor state and revision change. The client retains its current picture and waveforms. Picture and audio damage are empty, as are the timeline's affected occurrence and thumbnail lists. Seeks and playback keep their generation across this transition. A frame already in flight remains valid across consecutive metadata revisions until a picture-producing transition replaces its render revision.

A `known` timeline change associates `occurrences` and `thumbnails` with current placement paths and frame ranges. Moving a placement can damage ancestor samples at both its old and new positions. Reordering shots identifies each moved shot and its nested placements. A V1 thumbnail includes nested artwork. A sibling V2 thumbnail samples that placement alone. Retain a cached tile only when its placement still exists and its sampled frame stays clean. An `unknown` timeline change calls for conservative refresh. A new native session starts a new cache lifetime, even when its revision numbers repeat. [Thumbnail cache tests](../web/editor-kit/test/thumbnail-cache.test.ts)
