# Engine performance

Check the rendered picture as well as the timing. Compare the same project, frame targets, quality settings, and device. Capture both the pictures shown during a gesture and the exact picture reached on release.

## Choose a workload

| Question | Workload |
| --- | --- |
| Does a small edit preserve the warm frame and independent thumbnails? | `just test-invalidation` on [Signal Atlas](../examples/signal-atlas/README.md). |
| Does moving a layer stay fast as the timeline grows? | [Headless transform replay](../engine/tests/measure_transform_drag.py) on Signal Atlas and a generated short and one-hour pair. |
| Does the picture follow the playhead in SDL and Electron? | [Paired scrub runner](../tools/compare-scrub.py) on Signal Atlas. |
| Does a reverse seek land on the correct timestamp around a keyframe? | [VFR recording and proxy](../fixtures/video/screen-capture/README.md) with an independent source-frame barcode. |
| Does playback keep up under thumbnail, waveform, and proxy load? | [Generated long-GOP workload](../engine/fixtures/playback/README.md). |
| Does a camera change reuse prepared spatial assets? | [Field Unit](../examples/field-unit/README.md) with the OpenUSD SDK. |

## Measure the interaction

Record the project revision, build profile, OS, device, render size, source codec, timeline rate, display refresh, quality, and background jobs. Name the timing endpoints. Frame readback, window submission, and physical display are different events.

- When **opening**, time the first picture and usable transport. List unfinished indexing, waveform, or thumbnail work.
- When **scrubbing**, use one monotonic clock for input, playhead, and presented frame. Record distinct pictures, frame lag, longest hold, and exact-release latency. Include a slow drag, a fast sweep, and reversal.
- During **playback**, record missed deadlines, audio starvation, drift, and longest picture hold. Exercise a cut after a slow frame.
- For **seeks**, measure first visits and revisits separately. Include distant jumps, a reverse step around a keyframe, and requests beyond cache capacity. Compare frame IDs with an independent decode.
- For **memory**, record peak and settled use across repeated play, scrub, and reopen. Include in-flight surfaces, decoder caches, thumbnails, and GPU allocations where measurable.

## Diagnose the expensive stage

### Decode and presentation

Time decoding, conversion, upload, composition, readback, and presentation separately. Compare a long-GOP source with an all-intra copy using the same frames and resolution. For multiple sources, track independent trims and cursor memory. For GIF and WebP, measure a cold reverse seek separately from a warm repeat because a miss can replay earlier disposal patches. [Native decoder](../engine/src/media/native.rs) · [Animation reverse-read measurement](../engine/src/media/tests.rs) · [Frame delivery contract](../spec/host-protocol.md)

### A small edit that redraws a scene

Compare a reopened revision with a fresh open. In Signal Atlas, sample both affected V1 intervals, a warm frame between them, and the independent V2 badge. Check that an audio-only edit preserves picture caches. For text and vector edits, distinguish reshaping or repainting from moving an existing raster. [Selective invalidation](../web/editor-kit/test/selective-invalidation.mjs) · [Text layout](../engine/src/graphics/text_layout.rs) · [Transform tests](../engine/tests/transform_group.rs)

Run the transform replay with a release build on a Metal device. The build below requires SDL2 and native decoder libraries. It omits the optional OpenUSD SDK.

```sh
LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo build --locked --release -p n4-engine \
  --no-default-features --features host-audio,native-decode,skia-gpu --bin n4 --bin n4-host
python3 -B engine/tests/measure_transform_drag.py target/release/n4 \
  --require-warm-worker --report transform.json
```

Run with an earlier binary for comparison and omit `--require-warm-worker` if it predates worker traces on edit replies. Each pair uses temporary film copies and visits frame 42 at 960×540. Both generated films have the same active artwork and exactly one occurrence of it. The one-hour film adds inactive placements and definitions. The replay compares ordinary nudge with the same poses sent as a viewport drag. It uses a small snap radius in picture coordinates so both commands reach the same poses. Release has a different pose from the last move. The runner compares sampled pixels at each pose, verifies the saved pose with a fresh editor, and checks one-step undo and redo.

The JSON report records individual request and picture-sampling latencies. A move acknowledgement can arrive before its picture. Both timings start at the request, and picture sampling includes a second CLI round trip. When the CLI exposes native traces, the report includes renderer reuse counters and splits out authored candidate preparation, frame setup, composition, and GPU submission and readback. The candidate timer includes the disk conflict checks before rendering. GPU submission and readback are part of the composition time.

Measure the real Electron input path with the normal pointer schedule and save the trace. The runner requires Electron, a visible window, and FFmpeg to compare the committed canvas against a fresh CLI render. It timestamps pointer dispatch and the return from `putImageData` on the renderer's clock. The report counts delivered moves and identifies which pictures have a matching input timestamp. The longest hold covers the interval from the first delivered move to pointer-up. [Electron latency replay](../hosts/electron/test/electron-transform-latency.cjs)

```sh
just host-build
N4_HOST_BIN="$PWD/target/release/n4-host" N4_CLI="$PWD/target/release/n4" \
  N4_BUILD_PROFILE=release N4_ELECTRON_REPORT=electron-transform.json \
  pnpm exec electron hosts/electron/test/electron-transform-latency.cjs
```

Set `N4_TRANSFORM_SIZE=1920x1080` to measure the larger canvas workload. Keep the headless and canvas timing endpoints separate. The [Electron transform regression](../hosts/electron/test/electron-transform.cjs) controls delivery order to exercise late pictures and exact release.

### Source blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching scale. Measure first render, warm reuse, a new decoded frame, and a reverse visit. Backdrop blur also depends on the layers already painted behind its mask. [Source blur](../engine/tests/source_blur.rs) · [Backdrop](../engine/tests/backdrop.rs)

### Temporal effects and spatial shots

For history effects, check cold and out-of-order seeks and verify that history clears at cuts. For spatial scenes, separate import, material preparation, GPU passes, and composition. Alternate two cameras with the same model, then remove an object matte to compare coverage passes and scratch memory. [Spatial coverage](../engine/spatial/README.md)

## Qualifying a change

Keep the command, fixture, cold-start conditions, and raw trace with the result. Compare an ordinary interaction and the suspected worst case. Report a median, a tail or individual slow cases, and a correctness check. Repeat on the same machine. [Regression tests](tests.md)
