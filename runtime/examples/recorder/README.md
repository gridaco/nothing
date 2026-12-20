# Recorder

A five-second camera move crosses the front of the Field Unit recorder. The [shot](studio/main.nothing) supplies the camera, three area lights and the Cycles sample count. It imports the existing [CC0 OpenUSD recorder fixture](../../fixtures/usd/recorder-display.md) through a relative symlink. The USD asset owns the model and materials.

From `runtime/` on a Metal-capable Mac with the [OpenUSD SDK](../../adapters/openusd/PROFILE.md#local-sdk-and-tests) and [Cycles bundle](../../../libs/cycles-rs/README.md#build-and-render) installed, open the native viewer with a fresh Final cache.

```sh
OPENUSD_DIR="$PWD/target/openusd-sdk" NOTHING_CYCLES=1 \
  NOTHING_FINAL_STORE="$(mktemp -d)" just inspect examples/recorder/studio/main.nothing
```

Click the picture to focus the player. Use Space to play and pause, or use the left and right arrows to step. On an uncached frame the viewer shows **Draft · tracing Final**, then **Cycles · refining** as samples arrive. Step during refinement and the preview follows the new frame. Leave the playhead parked to see **Final**, then revisit that frame to see the cached result. Playback uses cached Finals where available and Drafts elsewhere.

Render selected Finals directly through Nothing. Use a fresh output directory.

```sh
OPENUSD_DIR="$PWD/target/openusd-sdk" cargo build --locked -p nothing-engine --features cycles --bin nothing
mkdir -p .local/recorder
target/debug/nothing render examples/recorder/studio/main.nothing \
  --frames 0,59,119 --final --out .local/recorder/finals
```

The shot has 120 frames at 24 fps. Try moving a camera position key and compare the bevel highlights on the two adjacent frames. The animated camera uses the [Nothing spatial trial](../../spec/spatial-trial.md).
