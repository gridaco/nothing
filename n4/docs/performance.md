# Engine performance

Check the rendered picture as well as the timing. Compare the same project, frame targets, quality settings, and device. Capture both the pictures shown during a gesture and the exact picture reached on release.

## Choose a workload

| Question | Workload |
| --- | --- |
| Does a small edit preserve the warm frame and independent thumbnails? | `just test-invalidation` runs the NCF placement and marker cases. |
| Does the picture follow the playhead in SDL and Electron? | [Paired scrub runner](../tools/compare-scrub.py) on Route Card. |
| Do the HUD and picture follow a held resize in Electron? | [60 Hz transform replay](../hosts/electron/test/electron-transform-latency.cjs) on Signal Atlas. |
| Does a reverse seek land on the correct timestamp around a keyframe? | [VFR recording and proxy](../fixtures/video/screen-capture/README.md) with an independent source-frame barcode. |
| Does playback keep up under thumbnail, waveform, and proxy load? | [Generated long-GOP workload](../engine/fixtures/playback/README.md). |

## Measure the interaction

Record the project revision, build profile, OS, device, render size, source codec, timeline rate, display refresh, quality, and background jobs. Name the timing endpoints. Frame readback, window submission, and physical display are different events.

- When **opening**, time the first picture and usable transport. List unfinished indexing, waveform, or thumbnail work.
- When **scrubbing**, use one monotonic clock for input, playhead, and presented frame. Record distinct pictures, frame lag, longest hold, and exact-release latency. Include a slow drag, a fast sweep, and reversal.
- During **playback**, record missed deadlines, audio starvation, drift, and longest picture hold. Exercise a cut after a slow frame.
- For **seeks**, measure first visits and revisits separately. Include distant jumps, a reverse step around a keyframe, and requests beyond cache capacity. Compare frame IDs with an independent decode.
- For **memory**, record peak and settled use across repeated play, scrub, and reopen. Include in-flight surfaces, decoder caches, thumbnails, and GPU allocations where measurable.

### Measure a transform

Run from `n4/` on a macOS desktop with FFmpeg and the shared fonts available. The replay generates a temporary copy of Signal Atlas and sends real pointer input at 60 Hz. It resizes the masked survey plate or moves the Edition caption. It reports input-to-HUD and input-to-picture submission separately, then compares the released frame with a fresh CLI render of the saved project. The commands below use an optimized sidecar and a 1920×1080 composition. [Fixture setup](../fixtures/README.md#prepare-fixtures)

```sh
pnpm run build
LIBRARY_PATH="$(sdl2-config --prefix)/lib" \
  cargo build --locked --release -p n4-engine --features host-audio,native-decode --bin n4 --bin n4-host
N4_HOST_BIN="$PWD/target/release/n4-host" N4_CLI="$PWD/target/release/n4" \
  N4_BUILD_PROFILE=release N4_TRANSFORM_SIZE=1920x1080 N4_TRANSFORM_MODE=resize \
  pnpm exec electron hosts/electron/test/electron-transform-latency.cjs
```

Set `N4_TRANSFORM_MODE=move` for a move or `N4_TRANSFORM_SIZE=960x540` for the authored composition size. Set `N4_ELECTRON_REPORT` to save the JSON trace.

## Diagnose the expensive stage

### Decode and presentation

Time decoding, conversion, upload, composition, readback, and presentation separately. Compare a long-GOP source with an all-intra copy using the same frames and resolution. For multiple sources, track independent trims and cursor memory. For GIF and WebP, measure a cold reverse seek separately from a warm repeat because a miss can replay earlier disposal patches. [Native decoder](../engine/src/media/native.rs) · [Animation reverse-read measurement](../engine/src/media/tests.rs) · [Frame delivery contract](../spec/host-protocol.md)

### A small edit that redraws a scene

Compare a reopened revision with a fresh open. In Signal Atlas, sample both affected V1 intervals, a warm frame between them, and the independent V2 badge. Check that an audio-only edit preserves picture caches. For text and vector edits, distinguish reshaping or repainting from moving an existing raster. [Thumbnail cache tests](../web/editor-kit/test/thumbnail-cache.test.ts) · [Text layout](../engine/src/graphics/text_layout.rs) · [Transform tests](../engine/src/native_tests/transform_group.rs)

Use `n4 render` with matching output dimensions and frame addresses. Compare `compose_us` and the submission and readback portion of the native receipt. For still or partly animated scenes, check raster hits across distinct frame addresses. [NCF cache regressions](../engine/tests/ncf_cutover.rs)

### Source blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching scale. Measure first render, warm reuse, a new decoded frame, and a reverse visit. Backdrop blur also depends on the layers already painted behind its mask. [Source blur](../engine/src/native_tests/source_blur.rs) · Backdrop (`b95c2ded:n4/engine/tests/backdrop.rs`)

### Temporal effects and spatial shots

For history effects, check cold and out-of-order seeks and verify that history clears at cuts. For spatial scenes, separate import, material preparation, GPU passes, and composition. Alternate two cameras with the same model, then remove an object matte to compare coverage passes and scratch memory. [Spatial coverage](../engine/spatial/README.md)

## Qualifying a change

Keep the command, fixture, cold-start conditions, and raw trace with the result. Compare an ordinary interaction and the suspected worst case. Report a median, a tail or individual slow cases, and a correctness check. Repeat on the same machine. [Regression tests](tests.md)
