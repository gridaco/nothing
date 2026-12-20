# Editor interaction

The [editor session](../../spec/editor-session.md) owns the edit.
The [HUD](../../engine/hud/README.md) resolves controls from sampled
geometry. A presenter can give immediate feedback while a picture is
pending. Treat input processing, control feedback, tentative rendering
and acceptance as separate operations.

## Hold and release

Trace a press through threshold crossing, a reversal, a move back to
the start, and release. Repeat with cancellation and a failed commit.
Measure hit testing, input to HUD, input to picture, age of the displayed
pose and release to accepted picture separately. Identify the observation
point in the host. A canvas submission can precede display.

- Test the element's actual capabilities. An outline does not imply
  that every axis can be dragged. Check the projected inverse before
  offering a control on a plane.
- Preserve ordered angle and resize samples where the path affects the
  pose. Coalescing pending pictures is a separate decision. Check
  [viewer input](../../web/editor-kit/src/view/viewer.ts) and
  [native preview](../../engine/src/editor/preview.rs) together.
- Correlate HUD, inspector values and pictures with the gesture and
  sequence they represent. Check stale completions after a second press,
  a target change or a reload. Verify the terminal sample, one history
  entry for a changed transform, undo and redo. Cancellation or failure
  restores the accepted picture and leaves accepted data intact.
- Apply the same reasoning to [held text](../../engine/src/editor/README.md#held-text).
  Measure caret response separately from shaping and repaint. Preserve
  composition and local undo across intermediate input.

## Skim, scrub and restore

Use one monotonic clock for input, playhead and presentation. Replay a
slow drag, fast sweep, reversal and stop. Count distinct pictures, frame
lag, longest hold and exact release latency. Compare the [paired SDL and
Electron replay](../../tools/compare-scrub.py) with the [Electron hover
and restore cases](../../hosts/electron/test/electron-skim.cjs).

[Timeline hover](../../spec/host-protocol.md#timeline-hover) leaves the
playhead parked. Clear must retire the correct generation and restore
the parked view. A scrub that commits a seek instead owes the selected
sample. Exercise both with a late reply still in flight.

## Evaluating adaptive feedback

This is a qualification procedure for a proposed policy. The
[current viewer target](../../spec/host-protocol.md#main-viewer-picture-size)
persists across operations. A fitted request or latest-only stream gives
no permission to silently lower that target or change sample time.

If a consumer approves adaptive resolution, specify the eligible interaction,
minimum quality, time budget, feedback signal, limits on switching and
required recovery. Keep the intended target independent of the transient
raster. Respect native-only documents and pixel inspection. Test a case
where smaller targets save time and one where they do little. Record the
actual target over time, age of feedback, wasted work and time to refinement.
On exit, check the applicable settled or restored picture, a concurrent
export and the next interaction. A result for a temporary target must
never satisfy the original target by accident.

## Measure a transform

Run from `runtime/` on a macOS desktop with FFmpeg and Arial installed. The replay generates a temporary copy of Signal Atlas and sends real pointer input at 60 Hz. It resizes the masked survey plate or moves the Edition caption. It reports input-to-HUD and input-to-picture submission separately, then compares the released frame with a fresh CLI render of the saved project. The commands below use an optimized sidecar and a 1920×1080 composition. [Fixture setup](../../fixtures/README.md#prepare-fixtures)

```sh
pnpm run build
LIBRARY_PATH="$(sdl2-config --prefix)/lib" \
  cargo build --locked --release -p nothing-engine --features host-audio,native-decode --bin nothing --bin nothing-host
NOTHING_HOST_BIN="$PWD/target/release/nothing-host" NOTHING_BIN="$PWD/target/release/nothing" \
  NOTHING_BUILD_PROFILE=release NOTHING_TRANSFORM_SIZE=1920x1080 NOTHING_TRANSFORM_MODE=resize \
  pnpm exec electron hosts/electron/test/electron-transform-latency.cjs
```

Set `NOTHING_TRANSFORM_MODE=move` for a move or `NOTHING_TRANSFORM_SIZE=960x540` for the authored composition size. Set `NOTHING_ELECTRON_REPORT` to save the JSON trace.
