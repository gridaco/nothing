# Regression tests

Test behavior at the boundary that owns it. Use Rust or the CLI for engine behavior, the host kit for protocol and interaction logic, and a real window for input and presentation. Run commands from `runtime/` unless a guide says otherwise. [Build prerequisites](../engine/README.md#build-and-run) · [Public contracts](../spec/README.md)

Contributor CI builds the portable Rust crates and Electron harness and smoke-tests the format index and host transport on Linux x64, Windows x64, and macOS arm64. The macOS runner also builds the CLI, sidecar, and SDL player, checks the examples and CLI-backed timeline, and paints on Metal. Ubuntu runs the broader format, HUD, SDK-free USD, editor-kit, and engine suites, and paints on a graphics device in software. The painter's own tests take about an hour of processor time in software, so they have jobs to themselves, one on Ubuntu and one on Windows. Started by hand with `windows_native`, the workflow checks instead what a pull request leaves out. On Windows that is the native sidecar in Electron and the engine's own tests on Direct3D 12 in software. And it paints every scene and film of the repository on macOS, Windows and Linux, and fails if they don't look the same. With `painter_arguments` it runs only the painter's tests, on Ubuntu or with `windows_native` on Windows, and hands these arguments on, so that one of them can be tried alone, or with `--release`. Issue #4 tracks Direct3D 12 and Vulkan rendering, the Windows sidecar, and packaged desktop smoke tests. [Workflow](../../.github/workflows/n4-ci.yml) · [Native port issue](https://github.com/gridaco/n4/issues/4)

Contributor CI and the npm release build share the FFmpeg version and source
checksum. Contributor CI enables `libx264` for fixture generation and MP4
export tests. The npm release workflow installs the candidate packages into a
fresh project and tests playback with the bundled LGPL tools and MP4 export with
the separate bundled FFmpeg+x264 helper. The Electron harness checks the first
frame, scrubbing, export progress, replacement, and cancellation. The
post-publish jobs install from npm
and check package integrity and the exported streams on each platform.
[FFmpeg pin](../tools/ffmpeg.json) · [Release workflow](../../.github/workflows/release.yml) · [Runtime redistribution](runtime-redistribution.md)

## Character and rig motion

The [Level 1 rig chapters](../../ncf/spec/README.md) are available in
every build. `NcfDocument::validate()`, project loading and rendering share
[one reader](../format/src/ncf/rig.rs). A rig element, a group ID or a
track on `order` activates motion for that document. Test that an older
file with just an unqualified `order` still paints in document order. A
placed file makes its own choice. [Reader tests](../format/tests/rig_readers.rs)

The [native checks](../tools/check-rigs.py) use the same cases as the
standalone preview. The two readers share [pose calculations](../../ncf/shared/motion/README.md).
Hand-derived points, angles and refusals check those calculations. Pixel
probes check the separate native painter through the whole renderer.
Install the [native build dependencies](../engine/README.md#build-and-run),
including libwebp even with default features off. Pictures need a graphics
device. Without a graphics card, one in software works too, such as the
Vulkan driver of Mesa on Linux. Start in the repository root to prepare the
shared fonts.

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
cd runtime
cargo test --locked -p nothing-format
cargo build --locked -p nothing-engine --no-default-features --example rig_cases
python3 tools/check-rigs.py
```

The runner covers the twelve Level 1 rig chapters and the
[still-image cases](#still-images). It prints totals for the selected suites.
Run `python3 tools/check-rigs.py painted-meshes` for texture,
warp, alpha and color probes. The [Arcade qualification](arcade-webp.md)
compares the original 30 painted layers across all 96 frames. The
[gallery film](../examples/arcade/README.md) uses the 51-layer V3 portrait.
Run `python3 tools/check-rigs.py performances` for the
[four performance cases](../../ncf/conformance/README.md#performances)
and their 109 expectations. The [snapshot tests](../engine/tests/rig_drafts.rs)
also check the inferred end frame and edits to play times and saved inputs.

For the engine tests below, follow [Prepare fixtures](../fixtures/README.md#prepare-fixtures)
from `runtime/` first. The soundtrack check runs FFmpeg on
`fixtures/video/numbered-vfr.generated.mp4`, which `just fixtures` generates.

```sh
cargo test --locked -p nothing-engine --no-default-features --lib -- render::ncf::mesh::tests rig_ a_movies_soundtrack_requires_an_explicit_unanimated_mute
```

The native tests also check text layout, span sizing and the audio profile.
The [PCM tests](../engine/src/project/ncf_audio.rs) compare both channels
and peak envelopes for gain tracks on nested WAV placements. Nothing reports
a gain morph target on the clip or any ancestor that would change the mix.
A movie with a soundtrack requires a static mute. A zero basis with a gain
target or keys cannot establish that mute.

Exercise edits, retained snapshots, host tracks and placements with

```sh
cargo test --locked -p nothing-engine --no-default-features --test rig_drafts
```

A mesh reads its texture at the middle of each pixel, and its edges cover
their share of a pixel. Thin silhouettes can differ a little from the
preview, which counts 4 × 4 points. On a [clipped pass-through
shape or group](../../ncf/conformance/clips/03-pass-through.expect),
Multiply and Screen still read the original backdrop. Clip coverage,
mask and opacity gate the result together. Blur can sample outside the
clip. The [glass tests](../engine/src/render/ncf/filter.rs) move a
stripe past the clip and check the replacement at half coverage,
directly and through a pass-through group.

The [cutover tests](../engine/tests/ncf_cutover.rs) render gradients with
many stops in a process of their own. Compare ordered colors, straight
alpha, sweep direction and the sampled diamond radii. A separate test compares
the solved arm tip with a cold seek and playback across a cut.

Run the focused checks from `runtime/` on macOS with Metal and SDL2.

```sh
export LIBRARY_PATH="$(sdl2-config --prefix)/lib"
cargo test --locked -p nothing-engine --no-default-features --features host-audio,native-decode \
  --lib -- render::ncf:: project::ncf_audio film_tests::sound
cargo test --locked -p nothing-engine --no-default-features --features host-audio,native-decode \
  --test ncf_cutover
```

The [compound stroke trial](../engine/src/render/ncf/stroke.rs) takes
the twice-width band on selected curves and intersects it with the full
sampled interior for inside alignment, or subtracts that interior for
outside alignment. This preserves authored trim lengths. Same-winding
nested contours under nonzero fill keep both sides of the inner band
inside. Even-odd fill gives a hole. Wholly open subpaths stay centered
and mixed open and closed subpaths require center alignment. This is
a Nothing trial pending a [format decision](../../ncf/spec/graphics.md#paint).

These tests cover rendering and recorded input tracks. Rig-aware picking and interactive
rig authoring remain open. See
[measuring a turn](performance.md#measure-a-rig) for the release build
and frame capture.

## Still images

The [still-image cases](../../ncf/conformance/still-images/README.md) put
the same asset through an image paint, a crop and a deforming mesh. They
cover PNG, JPEG, static WebP, single-image GIF and static SVG, including
a nonzero `viewBox` origin. A [placed SVG fill](../../ncf/conformance/still-images/04-placed.nothing)
keeps its sharp detail through two nested magnifications. The same SVG
on a mesh keeps its original texture grid. At frame 1 of the
[line test](../../ncf/conformance/still-images/05-lines.nothing), the mesh,
mesh clip and SVG fills with Normal and Multiply should all be two pixels
wide on the left and four on the right. Compare the interior pixels with
the authored expectations. Check that each invalid resource identifies
its own element.

From `runtime/`, run the [shared decoder tests](../../ncf/shared/image/src/lib.rs),
the standalone preview and the native renderer. Use the same native
dependencies as for [character motion](#character-and-rig-motion).

```sh
cargo test --locked --manifest-path ../ncf/Cargo.toml -p ncf-image
cargo build --locked --manifest-path ../ncf/Cargo.toml -p ncf-preview
python3 ../ncf/conformance/still-images/check.py ../ncf/target/debug/ncf-preview
cargo build --locked -p nothing-engine --no-default-features --example rig_cases
python3 tools/check-rigs.py still-images
```

For native media imports, also check the [separate playback contract](../spec/image-formats.md#playback-contract).

## Running the current suites

Run `just fixtures` before calling engine or Python tests that use shared media. The focused NCF editor tests carry or generate their own inputs. [Fixture setup](../fixtures/README.md#prepare-fixtures)

| Change | Check |
| --- | --- |
| Authored syntax, validation, or source-preserving writes | `cargo test --locked -p nothing-format`. Runs without a graphics or audio device. |
| What a described picture can hold | `cargo test --locked -p nothing-picture`. Uses only the Rust toolchain. [How scenes become pixels](../engine/paint/README.md) |
| How a described picture is painted | `cargo test --locked -p nothing-paint-wgpu`. Paints without opening a window, and compares every pixel with the rules of the description. Contributor CI runs it on Metal, on Mesa's software driver and on the one that Windows brings. A driver in software may mix in whole bytes, as Mesa's does, so a few tests let it be off by one more of 255. Windows' driver gets up to four more in four of them. |
| Whether another system, graphics card or build paints the same | `python3 tools/scene-pictures.py` paints every scene and film of the repository into a folder, and compares two of them. Started by hand with `windows_native`, contributor CI does so on macOS, Windows and Linux, and keeps the pictures for three days. It fails where two systems have the same fonts and don't show the same. It also fails where one of them refuses to paint what it could open, unless the script says why. |
| How movies are read, and their colors | With the FFmpeg tools: `cargo test --locked -p nothing-engine --no-default-features --lib media::`. With the decoder that is built into releases: `LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p nothing-engine --features host-audio,native-decode --lib -- media::`. Contributor CI runs the first on Linux and the second on macOS. |
| Which installed font answers a question | `cargo test --locked -p nothing-installed-fonts`. Asks a Mac and Windows for fonts that they come with. Linux needs `libfontconfig-dev` and gets fonts of our own. [Installed fonts](../engine/installed-fonts/README.md) |
| Editor commands, geometry, selection, or history | `just editor-test`. Uses Metal without opening a window. Run the affected Rust test separately if it is outside this recipe. |
| What the editor draws around a selection | `LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p nothing-engine --features host-audio,native-decode --lib -- render::interface:: editor::hud::`. Paints without opening a window. |
| HUD control layout and pointer routing | `cargo test --locked -p nothing-editor-hud`. Uses only the Rust toolchain. [HUD design](../engine/hud/README.md) |
| Wire protocol, reload, timeline, or kit behavior | `just host-test`. Uses the native sidecar and Node. Run `just electron-editor-test` for the windowed transform and HUD regressions. |
| The native player's strip, inspector and reopen | `LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p nothing-engine --features device-probe,native-decode --bin nothing-player`. Uses Metal without opening a window. [SDL playback exercise](../hosts/native/README.md) |
| Cache reuse and selective reload | `just test-invalidation`. Compares frames, thumbnails, and waveforms with a fresh session. |
| Scripted authoring | Build with `just host-native`, then run `PYTHONPATH=../sdk/python/src NOTHING_BIN="$PWD/target/debug/nothing" python3 -B -m unittest discover -s ../sdk/python/parity -p test_authoring.py`. |
| Cross-language authoring | [Run the same edits through both writers](../../sdk/parity/README.md). |
| Python authoring | [Install libnothing and run its examples](../../sdk/python/examples/README.md). The package and recipe tests run without Nothing. The native handoff tests use the CLI and Metal. |
| SDK consumer revisions | With the wheel installed, run [`python -IB ../sdk/python/harness/check.py`](../../sdk/python/harness/README.md). Add `--motion` for the Rust evaluator, `--pictures` with `NOTHING_BIN` on Metal or `--preview` with `NCF_PREVIEW_BIN` for standalone NCF samples. |
| USD import or spatial rendering | Run the CPU reader tests with the OpenUSD SDK and the spatial renderer tests on Metal. [OpenUSD setup and checks](../adapters/openusd/PROFILE.md#local-sdk-and-tests) · [Spatial coverage](../engine/spatial/README.md) |
| Path-traced Final | Run the [Nothing integration checks](../adapters/cycles/README.md#qualify-the-integration) and [standalone bridge checks](../../libs/cycles-rs/README.md#build-and-render) with the optional bundle. The original project integration witness (`b95c2ded:n4/engine/tests/path_trace.rs`) records the 3D authoring case. |

To run one engine integration test that needs SDL audio support and native decoding:

```sh
LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p nothing-engine \
  --features host-audio,native-decode --test ncf_cutover
```

For host test selection and window commands, use the [Electron test guide](../hosts/electron/README.md#what-to-run-when-changing-the-host).

## The public examples

Run `just host-native` and `just examples-check` to validate the NCF examples. After a rendering change, compare the affected example at its documented review frames. Make edits in a temporary copy or under `.local/`. The [OpenUSD qualification](../adapters/openusd/PROFILE.md#local-sdk-and-tests) covers the spatial reader separately. [Example catalog](../examples/README.md) · [Shared fixtures](../fixtures/README.md)

## Correctness suite

Choose a small case and compare against independent evidence such as an authored key, cue sheet, source-frame barcode, or known pixel value. When checking an edit, include its first affected frame, both sides of any cut, and a frame that should stay the same. Compare live reload with a fresh open and verify that rejection preserves the accepted revision and picture.

| Behavior | Evidence |
| --- | --- |
| Standalone scenes in films | Sample the same `.nothing` file directly and as an isolated scene from the film. Match scene-local time, viewport, and resources. Compare RGBA before checking the placed picture with the film's background and layers. [Render sources and samples](../spec/render-requests.md#sources-and-samples) · [Native picture tests](../engine/src/render_snapshot.rs) |
| Composition reuse, trims, and cameras | Compare the same scene at different placements. Check in-points, cut boundaries, and which file receives the edit. [NCF timeline](../engine/tests/ncf_timeline.rs) · [Authored cameras](../engine/tests/ncf_cutover.rs) |
| Editor gestures and writeback | Compare the result with the authored edit and exercise undo, redo, and reopen. For a canceled gesture or a rejected edit, check whether the document and picture changed. [Placements](../engine/tests/editor_placements.rs) · [NCF kernel](../engine/tests/ncf_cutover.rs) · [Electron](../hosts/electron/test/electron-ncf.cjs) |
| Picking and masks | Compare hits with rendered witness pixels. Include transparent holes, transformed layers, and two uses of a shared scene. [Editor geometry](../engine/src/editor/geometry.rs) |
| Property and key edits | Sample exact and intermediate keys at their film and local times. Check that toggling a track preserves the current picture, then edit the keys and verify source and undo. [NCF format tests](../format/tests/ncf.rs) · [Native property tests](../engine/tests/ncf_properties.rs) · [Electron inspector diamond](../hosts/electron/test/electron-keys.cjs) |
| Canvas text editing | Compare the shaped draft picture with the committed picture for a wrapped label. Exercise selection, IME, cancel, shared placements and source-preserving undo. [Native text test](../engine/tests/ncf_text_edit.rs) · [Electron canvas text](../hosts/electron/test/electron-text-edit.cjs) |
| Still and animated image decoding | Use independent pixel controls. Check alpha and ICC conversion, GIF/WebP disposal, backwards seeks, and the pixels sent to export. Image motion (`b95c2ded:n4/engine/tests/image_motion.rs`) · [Stills](../engine/src/render/ncf/paint/image.rs) · [Animations in scenes](../engine/src/render/ncf/media.rs) |
| Video timing and proxies | Check source-frame IDs across VFR onsets, reverse seeks, and the final hold. Compare draft proxy timing with the original and export with originals. [Numbered sources](../fixtures/video/numbered.md) · [Proxy tests](../engine/src/film_tests/proxy.rs) |
| Compositing and effects | Check pixels inside and outside masks and across overlaps. Put a mistake on a known line of a shader and look for its place in the error. [Scenes](../engine/src/render/ncf/describe/walk.rs) · [Filters](../engine/src/render/ncf/filter.rs) · [Layers of a film](../engine/src/render/gpu/compose.rs) · [Mistakes in shaders](../engine/paint/wgpu/src/look/read.rs) |
| Inspection and export | Compare inspection frames with encoder-input hashes. Decode the movie independently and check frame IDs, timestamps, audio sync, and duration. [A/V cut](../fixtures/video/av-cut/README.md) · [Audio export](../engine/src/film_tests/sound.rs) |
| Reload and invalidation | Use real writes, including atomic replacement, a broken dependency, and repair. Check selective invalidation against a fresh open and require change notices without a polling request. [Project watcher](../engine/src/project_watch.rs) · [Shaders of an open project](../engine/tests/editor_shaders.rs) · [Native host contract](../web/editor-kit/test/native-contract.mjs) |

## Interaction and performance regressions

Run SDL trials for native input, display, and audio. Run Electron trials for the window, pointer interaction, and presentation lifecycle. Preserve the fixture and raw trace, and verify the exact release frame as well as the latency. See the [performance guide](performance.md) for workloads and measurement boundaries.
