# Regression tests

Test behavior at the boundary that owns it. Use Rust or the CLI for engine behavior, the host kit for protocol and interaction logic, and a real window for input and presentation. Run commands from the repository root unless a guide says otherwise. [Build prerequisites](../engine/README.md#build-and-run) · [Public contracts](../spec/README.md)

Contributor CI builds the portable Rust crates and Electron harness and smoke-tests the format index and host transport on Linux x64, Windows x64, and macOS arm64. The macOS runner also builds the CLI, sidecar, and SDL player and checks the examples and CLI-backed timeline. Ubuntu runs the broader format, HUD, SDK-free USD, editor-kit, and CPU engine suites. Issue #4 tracks Direct3D 12 and Vulkan rendering, the Windows sidecar, and packaged desktop smoke tests. [Workflow](../.github/workflows/ci.yml) · [Native port issue](https://github.com/gridaco/n4/issues/4)

## Running the current suites

Run `just fixtures` before calling engine or Python tests directly when they use shared media. `just editor-test` prepares missing inputs automatically. [Fixture setup](../fixtures/README.md#prepare-fixtures)

| Change | Check |
| --- | --- |
| Authored syntax, validation, or source-preserving writes | `cargo test --locked -p n4-format`. Runs without a graphics or audio device. |
| Editor commands, geometry, selection, or history | `just editor-test`. Uses Metal without opening a window. Run the affected Rust test separately if it is outside this recipe. |
| HUD control layout and pointer routing | `cargo test --locked -p n4-editor-hud`. Uses only the Rust toolchain. [HUD design](../engine/hud/README.md) |
| Wire protocol, reload, timeline, or kit behavior | `just host-test`. Uses the native sidecar and Node. Run the relevant Electron test for window input, focus, or presentation. |
| Cache reuse and selective reload | `just test-invalidation`. Compares frames, thumbnails, and waveforms with a fresh session. |
| Scripted authoring | Build with `just host-native`, then run `PYTHONPATH=python python3 -B -m unittest discover -s python/tests`. |
| USD import or spatial rendering | Run the CPU reader tests with the OpenUSD SDK and the spatial renderer tests on Metal. [OpenUSD setup and checks](../adapters/openusd/PROFILE.md#local-sdk-and-tests) · [Spatial coverage](../engine/spatial/README.md) |
| Path-traced Final | Run the [Cycles qualification](../adapters/cycles/README.md) with the optional bundle and the [engine integration test](../engine/tests/path_trace.rs). |

To run one engine integration test that needs SDL audio support and native decoding:

```sh
LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p n4-engine \
  --features host-audio,native-decode --test editor_transform
```

For host test selection and window commands, use the [Electron test guide](../hosts/electron/README.md#what-to-run-when-changing-the-host).

## The public examples

Run `just host-native` and `just examples-check sdk-free`. Run `just examples-check` with an OpenUSD build to include Field Unit. After a rendering change, compare the affected example at its documented review frames. Make edits in a temporary copy or under `.local/`. [Example catalog](../examples/README.md) · [Shared fixtures](../fixtures/README.md)

## Correctness suite

Choose a small case and compare against independent evidence such as an authored key, cue sheet, source-frame barcode, or known pixel value. When checking an edit, include its first affected frame, both sides of any cut, and a frame that should stay the same. Compare live reload with a fresh open and verify that rejection preserves the accepted revision and picture.

| Behavior | Evidence |
| --- | --- |
| Composition reuse, trims, and cameras | Compare the same detail at different placements. Check in-points, cut boundaries, and which file receives the edit. [Compositions](../engine/tests/compositions.rs) · [Placement in-points](../engine/tests/placement_inpoint.rs) · [Cameras](../engine/tests/camera.rs) |
| Editor gestures and writeback | Compare the result with the authored edit and exercise undo, redo, and reopen. For a canceled gesture or a rejected edit, check whether the document and picture changed. [Placements](../engine/tests/editor_placements.rs) · [Transforms](../engine/tests/editor_transform.rs) · [Autosave](../engine/tests/editor_autosave.rs) |
| Picking, masks, and outlines | Compare hits with rendered witness pixels. Include transparent holes, transformed layers, and two uses of a shared detail. [Geometry](../engine/tests/editor_geometry.rs) · [SVG picking](../engine/tests/editor_svg.rs) · [Outlines](../engine/tests/editor_outline.rs) |
| Property and key edits | Sample exact and intermediate keys at their film and local times. Check that writes preserve neighboring values and keys. [Properties](../engine/tests/editor_properties.rs) · [Keys](../engine/tests/editor_keys.rs) |
| Still and animated image decoding | Use independent pixel controls. Check alpha and ICC conversion, GIF/WebP disposal, backwards seeks, and the pixels sent to export. [Image motion](../engine/tests/image_motion.rs) · [Animated images](../engine/tests/animated_images.rs) |
| Video timing and proxies | Check source-frame IDs across VFR onsets, reverse seeks, and the final hold. Compare draft proxy timing with the original and export with originals. [Numbered sources](../fixtures/video/numbered.md) · [Proxy tests](../engine/tests/proxy.rs) |
| Compositing and effects | Check pixels inside and outside masks and across overlaps. Sample temporal effects out of order. Test both the default painter and the CPU reference with `N4_SKIA_GPU=0` when changing path, rectangle, or text painting. [Paths](../engine/tests/path.rs) · [Backdrop](../engine/tests/backdrop.rs) · [Source blur](../engine/tests/source_blur.rs) |
| Inspection and export | Compare inspection frames with encoder-input hashes. Decode the movie independently and check frame IDs, timestamps, audio sync, and duration. [A/V cut](../fixtures/video/av-cut/README.md) · [Audio export](../engine/tests/export_audio.rs) |
| Reload and invalidation | Use real writes, including atomic replacement, a broken dependency, and repair. Check selective invalidation against a fresh open and require change notices without a polling request. [Native watch](../web/editor-kit/test/native-watch.mjs) · [Selective invalidation](../web/editor-kit/test/selective-invalidation.mjs) |

## Interaction and performance regressions

Run SDL trials for native input, display, and audio. Run Electron trials for the window, pointer interaction, and presentation lifecycle. Preserve the fixture and raw trace, and verify the exact release frame as well as the latency. See the [performance guide](performance.md) for workloads and measurement boundaries.
