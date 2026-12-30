# Render requests

The native Rust engine accepts bounded asynchronous picture requests. An
instance can serve several project sessions, and several instances can run in
one process. The instance selects the graphics backend, which is Metal on
macOS. One painter draws every scene there. The environment variable
`NOTHING_SKIA_GPU` used to choose between two painters, and setting it is an
error now. [Design and acceptance cases](../wg/rfcs/0014-render-requests.md) · [Rust API](../engine/src/render_runtime.rs)

## Sources and samples

Snapshot identity includes the session, revision label and source identity.
A direct source follows its own clock. An enclosing composition follows its
clock and applies each placement's time mapping.

| Capture method | Source selection |
| --- | --- |
| `open_snapshot` | Opens an authored project and can sample the project, a scene, or a composition in that context. A scene absent from the timeline can use the project's font bindings and the inputs available at open. |
| `snapshot_project` | Captures an accepted native host revision in a build with `host-audio`. It can select the project, a placed or referenced scene, or a composition in that revision. It reuses accepted inputs and refuses dependencies outside that revision. |
| `snapshot` | Captures the supplied in-memory `Project` as a whole. Named source selection requires the authored project context. |

Submit a frame boundary on the selected source's frame grid or an exact
rational time in seconds. Fractional-frame samples with authored exposure
are currently unsupported. Request native canvas pixels with
`RenderSize::Native` or supply output bounds between 1 and 8192 pixels per
axis. Bounded output fits the authored viewport and preserves its aspect
ratio to the nearest pixel. Fractional viewports in the spatial studio
trial require native output. The completion reports the actual pixel size.

The picture uses the captured inputs. Authored scene data, prepared raster
artwork, and resolved fonts keep their accepted content across edits. An
uncached movie sample can fail after the original file is replaced. The
engine can refuse a capture or fail an accepted request when it cannot use a
pinned dependency. Spatial snapshots retain prepared OpenUSD meshes. Input
observation during import covers the root USD asset. Reload the project
after editing a nested USD layer or reference.
A caller can retain the returned RGBA bytes after taking a completion and
across later requests. [Live reload](host-protocol.md#live-project-reload)

## Render policy and diagnostics

Best effort is the default. Engine preparation and picture evaluation use
the same recovery policy for direct and scheduled callers. A recognized
recoverable device loss can retry on a fresh device with the same selection.
There is at most one recovery attempt per picture, including preparation,
and it uses the same accepted inputs, sample, dimensions, and fidelity.
Cancellation takes precedence over retry when the request is no longer
wanted. A picture that the painter can't draw, or that needs something the
graphics card refuses, fails with the code `gpu_artwork_failed` and its
reason. If a scene has too much on it for the painter, the reason names its
file. The next picture is tried as usual.

A picture is handed out only if the graphics card finished all work for it.
macOS lets the card give up on a single pass and go on without a word, so
the engine asks how each pass ended. If one failed, the device counts as lost.
On Windows and Linux the system reports a card that gave up as a lost
device. The diagnostic says why. On macOS it also names the pass, with the
scene file that it paints.
[How the card is asked](../engine/src/render/gpu/card.rs)

A scene can link [shaders](../../ncf/spec/filters.md#shaders) that somebody
wrote. A shader is a program, so the engine runs those of a project only if
its caller says that they may. The CLI, the sidecar and the native player say
so with `--allow-shaders`, `RenderSession::open_snapshot` with its last input.
Without that, a picture that needs one fails with the code `shader_refused`,
and every other picture is as usual. `Project::check_shaders` gives the same
answer at once, for a caller that doesn't want to come to that picture first.
Reading, checking and inspecting a project run nothing and need no consent.
A session that is open can get consent for its next revision.
[Consent in the host protocol](host-protocol.md#shaders-need-consent)

A mistake that shows only while a shader runs fails the picture with the code
`shader_failed`. A distance below zero is one, and so is a loop that never
ends. The graphics card isn't to blame, so nothing is tried on a fresh
device. For both codes the source location is the shader's file, with the line
and column if the mistake has them. The message also names the scene and the
element that links the file.

If the graphics card gives up on a shader, in a picture and in its second
try, the shader has had its chance. Until its file changes, every picture
that needs it fails with `shader_failed`, in all sessions of the process.
Each further try would cost every open program its graphics. If the system
doesn't say which pass it was, that goes for each shader of the picture. A
second try that nobody waited for is the next picture.

A successful picture carries its painter, fidelity, and any sampled
diagnostics. The painter is always `gpu`. A diagnostic has a stable code and
phase, a message, an optional source location, and the recovery when
applicable. Cached artwork and pictures retain applicable diagnostics.
Admission refusals and cancellations keep their existing semantics. Failures
expose a diagnostic with the operation that failed. An unknown evaluator
fault, unavailable pinned input, or unsupported authored feature fails the
requested sample.

Strict mode refuses a sampled missing-family substitution or missing-glyph
mark. It permits ordinary
font coverage fallback and matching a weight within a family. It permits
rebuilding the device with the same rendering selection. Strictness belongs
to the requested operation and does not change document validity. The
whole-document font report remains available for preflight. A request that
permits Draft can receive a labeled Draft in either mode. A required Final
that cannot be completed fails in either mode. Device recovery covers picture
composition and its readback. An error binding a drawing for N3 or reading
it back for Cycles fails the requested Final.
[Recovery contract](../wg/rfcs/0014-render-requests.md#recovery-and-strict-rendering) · [Native diagnostic transport](host-protocol.md#render-diagnostics)

## Drafts and finished pictures

A picture is finished unless its request permits a draft. A draft paints
scenes in half as many passes. Edges are a little coarser, and everything
else is the same. The picture says which one it is: its fidelity is `draft`
or `raster`. A request that permits a draft can still get a finished
picture, because one was kept or because the frame shows no scene.

A host permits drafts while something moves, and asks once more for the
picture that stays. `RenderStream::submit_draft` permits one. Everything
that `RenderSession::submit` returns is finished, and so is everything that
is written to a file: `nothing render`, thumbnails and exports. Drafts of
path-traced scenes are a matter of their own. They come without being asked
for, and a Final follows them.
[Passes](../docs/performance/rendering.md#passes) · [Drafts in the host protocol](host-protocol.md#drafts-while-something-moves)

## Output resolution and current support

`RenderSize::Fit([width, height])` expresses bounds in output pixels. It can
enlarge or reduce the picture. Use `Native` to request the established native
sampling, including for a fractional authored viewport. A host measuring a
view in CSS pixels converts its displayed picture extent to device pixels
before submitting bounds. The engine owns aspect fitting and reports the
dimensions it produced.

The resolved size is the final composition target and GPU readback extent.
NCF paints into a raster at the requested scale while text layout, geometry
and camera framing use the authored viewport. The real-time spatial pass
uses the fitted grid and the authored camera aspect. Decoded media and
native path-traced Finals can have their own source dimensions.
Readback can have padded rows internally. Delivered
RGBA pictures contain exactly four bytes per output pixel.
The editor and home covers use this contract. A render trace exposes
`final_target_size`, `readback_size` and `readback_row_pitch` in its
`graphics` record for checking the actual work on a cache miss.
[RFC 0014 output resolution](../wg/rfcs/0014-render-requests.md#output-resolution)

## Admission and completion

Every accepted request has an ID and one terminal outcome: picture, failure,
or cancellation. The completion identifies the request and source snapshot.
An invalid request, a closed scope, and a full instance have distinct
admission errors. The capacity includes queued and running work and
completions still held for the caller. A cancellation can settle a running
request before its evaluator releases capacity.

Exact requests are independent. An accepted latest-only replacement cancels
unsettled work in its own stream. A refused replacement leaves earlier work
eligible. Completion and cancellation race to settle the request once.
Closing a stream, session, or instance ends admission in that scope and
cancels its unsettled work. A sibling session continues independently.
The current worker alternates between interactive and exact work when both
have queued requests. A render already running can delay the next dispatch.
[Admission, cancellation and lifetime tests](../engine/src/render_runtime.rs)

## Request pictures from two projects

Submit both requests before waiting. Each completion exposes its request ID,
snapshot identity, and `RenderOutcome`. The snapshots below both use
revision zero and belong to different sessions.

```rust
use nothing_engine::render_runtime::{
    RenderBackend, RenderCompletion, RenderInstance, RenderSource, SampleTime,
};
use std::path::Path;

fn render_pair(first: &Path, second: &Path) -> anyhow::Result<[RenderCompletion; 2]> {
    let instance = RenderInstance::new(RenderBackend::Auto, 2)?;
    let a = instance.open_session()?;
    let b = instance.open_session()?;
    let a_snapshot = a.open_snapshot(first, 0, RenderSource::Project, false)?;
    let b_snapshot = b.open_snapshot(second, 0, RenderSource::Project, false)?;
    let a_request = a.submit(&a_snapshot, SampleTime::Frame(0), [640, 360])?;
    let b_request = b.submit(&b_snapshot, SampleTime::Frame(0), [640, 360])?;
    Ok([a_request.wait(), b_request.wait()])
}
```

## Native consumers

The CLI `nothing render` submits exact samples and writes its PNGs and receipt
in the requested order, including repeated frame numbers. The output directory
is published after every frame succeeds. Ordinary 2D scenes use finished
quality. A [studio](spatial-trial.md) can give a labeled Draft. Use
`--final` to require its finished picture. Apple silicon packages use
[N3](../adapters/n3/README.md) for both. [CLI](../cli/README.md) · [Path-traced Final](../wg/rfcs/0009-path-traced-final.md)

The CLI `render`, `thumbnail`, and `export` commands accept `--strict`.
Warnings go to stderr and successful receipts carry structured diagnostics.
PNG batches and MP4 jobs publish atomically. A lost device is replaced once
in the middle of a job, and the frame it was lost in is painted again. Movie
delivery requires Final for path-traced scenes. The Electron export dialog can select strict rendering
for that job independently of the viewer.
The MP4 export report's `rgba_sha256` hashes the RGBA bytes of all delivered
frames in order, before color conversion and encoding.

The native sidecar uses a latest-only stream for timeline hover cache misses.
Ordinary parked seeks, sequential playback, tentative canvas edits and movie
export use their existing transport. Preview replies carry the same generation,
accepted revision, dimensions, and binary framing as other sidecar picture
replies. [Host protocol](host-protocol.md) · [CLI and sidecar pixel comparison](../web/editor-kit/test/native-contract.mjs) · [Electron hover and restore](../hosts/electron/test/electron-skim.cjs)

The Electron welcome window uses the same API to open and sample each
project's optional cover as a standalone source. Cover discovery and hover
playback are host policy. [Project cover convention](../format/spec/project-format.md#optional-project-cover) · [Electron behavior](../hosts/electron/README.md#recent-project-covers)
