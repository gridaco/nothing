# Engine performance

Check the rendered picture as well as the timing. Compare the same project, frame targets, quality settings, and device. Capture both the pictures shown during a gesture and the exact picture reached on release.

## L0 performance correctness

Use L0 as the default for N4. Start with a violated invariant that explains
the work. For example, a single normal stroke can use the existing
source-over draw, and an isolated opacity group needs a conservative bound
around its painted area. A guard belongs at L0 when the rendering semantics
establish why it is safe for every input it accepts.

Preserve the requested sample, revision, fidelity, and compositing behavior,
including during editing. Check the rendered result against the applicable
contract and report any pixel differences. Where practical, make a small
repo-owned regression case assert both the result and the work invariant,
such as the extent of a temporary layer. Use timings to measure the impact.

For a direct movie picture requested through the editor, the validated video
index supplies both the source extent and the render sample. Picture requests
skip soundtrack decoding. An unchanged source keeps its index across draft
edits and can supply its measured extent to placement in the same session.
Measure the first picture separately from later samples of the same movie,
including when the requested output size changes.

## L1+ performance optimization

Treat a new execution strategy as a separate design decision. Before trying
a heuristic that could affect the picture or edit state, establish a
reviewed golden test on the existing path so unintended changes are visible.

Compare alternatives against a measured L0 baseline before committing to
specialized hot paths, a persistent benchmark harness, or new memory or disk caches.
Evaluate reuse and invalidation across edits and seeks even when the cache
produces exact pictures.

For an editing shortcut that changes pixels or displayed state, define
which requests permit the approximation, how long it can be visible, and
when the picture and edit state must be exact again. Verify the HUD and
picture during the gesture, the committed result on release, and the
restored state on cancellation.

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

### Measure a rig

Build the native renderer on a Mac with Metal. These commands run from `n4/`.
The [small head](../../ncf/rfcs/rig-primitives/README.md) uses original
CC0 pieces. The host and physics scenes take recorded inputs.

```sh
cargo build --release --locked -p n4-engine --no-default-features --features skia-gpu --bin n4 --example rig_frame
rig=../ncf/rfcs/rig-primitives
target/release/examples/rig_frame "$rig/draw-order.nothing" --frames 0,24,60 --png |
  ffmpeg -f image2pipe -vcodec png -i - -vf tile=3x1 -frames:v 1 /tmp/turn.png
target/release/examples/rig_frame "$rig/physics.nothing" $(cat "$rig/host.args") --frames 0,21,22,23,24,25,60,24 --repeat 2
```

The [probe](../engine/examples/rig_frame.rs) opens one project and submits
exact requests to one native session. Use `--fit 200x200` to change the
paint and readback size, or `--painter cpu` to use CPU Skia with the same
Metal compositor. The probe checks the actual painter, artwork extent and
readback dimensions. An unbounded host performance extends the review
window in memory. The source stays untouched.

Read the timings on stderr. `open_to_rgba_us` includes loading the source
and first picture. `request_us` measures each request through completed
RGBA. `submit_and_readback_us` is part of `compose_us`. The warm distribution
excludes the first request and picture cache hits. Measure contiguous frames
separately from seeks and revisits. `--png` writes the pictures to stdout
and reports encoding plus output separately. Use `--gpu-memory` on a separate
run for sampled Metal allocations. [Conformance checks](tests.md#character-and-rig-motion)

### Measure a transform

Run from `n4/` on a macOS desktop with FFmpeg and Arial installed. The replay generates a temporary copy of Signal Atlas and sends real pointer input at 60 Hz. It resizes the masked survey plate or moves the Edition caption. It reports input-to-HUD and input-to-picture submission separately, then compares the released frame with a fresh CLI render of the saved project. The commands below use an optimized sidecar and a 1920×1080 composition. [Fixture setup](../fixtures/README.md#prepare-fixtures)

```sh
pnpm run build
LIBRARY_PATH="$(sdl2-config --prefix)/lib" \
  cargo build --locked --release -p n4-engine --features host-audio,native-decode --bin n4 --bin n4-host
N4_HOST_BIN="$PWD/target/release/n4-host" N4_CLI="$PWD/target/release/n4" \
  N4_BUILD_PROFILE=release N4_TRANSFORM_SIZE=1920x1080 N4_TRANSFORM_MODE=resize \
  pnpm exec electron hosts/electron/test/electron-transform-latency.cjs
```

Set `N4_TRANSFORM_MODE=move` for a move or `N4_TRANSFORM_SIZE=960x540` for the authored composition size. Set `N4_ELECTRON_REPORT` to save the JSON trace.

### Measure render-request contention

Build the release probe from `n4/` on a Mac with Metal access. It renders
Route Card at 800×450 and UI Assembly at 1920×1080. Both use their authored
24/1 project rate. The probe issues 32 viewer seeks while maintaining a queue
of five exact requests. It also measures idle seeks, warm cross-project
switches, and eight repeated session opens through first picture and close.
The timings run through RGBA readback. The probe checks the viewer's returned
size and compares pixels across switches and reopens. [Probe source](../engine/examples/render_runtime_probe.rs)

```sh
cargo build --locked --release -p n4-engine --example render_runtime_probe
/usr/bin/time -l target/release/examples/render_runtime_probe shared
/usr/bin/time -l target/release/examples/render_runtime_probe separate
```

The shared configuration uses one worker with two warm evaluator slots. An
interactive seek can wait for an exact render already in progress. The separate
configuration gives the batch a second instance, with its own worker on the
same Metal device. The Metal counter is sampled between requests and may miss
an allocation that is created and released during a single render. macOS
reports the peak process footprint and maximum resident set size separately.

One release run on a 32 GB Apple M2 Pro MacBook Pro (Mac14,10, macOS 27.0)
produced the following timings in milliseconds.

| Workload | Shared instance p50 / p95 | Separate instances p50 / p95 |
| --- | ---: | ---: |
| Idle viewer seek | 2.7 / 6.6 | 1.8 / 6.5 |
| Viewer seek during exact batch | 103.5 / 135.9 | 7.2 / 14.9 |
| Warm batch-to-viewer round trip | 91.5 / 99.9 | 91.5 / 92.5 |
| Session open through first picture and close | 22.6 / 49.2 | 16.9 / 22.7 |

Peak process footprints were 3.40 GB shared and 3.43 GB separate, with maximum
resident set sizes of 81 MB and 88 MB. Both runs sampled 3.09 GB in Metal
allocations during the batch and 0.93 MB after closing the instances.

### Measure fitted rendering

From `n4/`, run the release probe with Metal access. It opens Route Card and
Night Glass as compositions and as standalone covers. For each source it
measures first picture at native, half size and 320 × 180, then rotates
through the sizes with 100 warm samples apiece. The trace checks target and
readback dimensions and reports row pitch, RGBA bytes, composition time,
and the portion spent submitting and reading back the GPU work.
[Probe source](../engine/examples/render_runtime_probe.rs)

```sh
cargo run --locked --release -p n4-engine --example render_runtime_probe -- sizes
```

The measurements below compare release sidecars on the same Apple M2 Pro
with Metal and GPU Skia on macOS 27.0. Each entry gives p50 / p95 in
milliseconds, taking the median of three runs per build. Cover timing starts
at a frame request and includes receipt of the last RGBA byte in the host.
Route Card and Night Glass used 100 moving-frame requests per size per run.

| Cover and requested raster | Before (native composition) | After (requested raster) |
| --- | ---: | ---: |
| Route Card, 800 × 450 | 5.54 / 6.48 | 5.69 / 8.24 |
| Route Card, 400 × 225 | 5.23 / 7.83 | 5.26 / 5.84 |
| Route Card, 320 × 180 | 5.18 / 5.69 | 5.21 / 5.49 |
| Night Glass, 960 × 540 | 10.69 / 13.16 | 10.80 / 14.43 |
| Night Glass, 480 × 270 | 10.43 / 15.32 | 7.83 / 12.96 |
| Night Glass, 320 × 180 | 10.25 / 12.86 | 7.76 / 10.86 |

UI Assembly exercises animated cameras and depth of field on a 1920 × 1080
canvas. Holding each requested size for 24 warm-up frames and 100 timed
requests isolates steady-state sampling from the first allocation at a new
size. At 320 × 180 the median fell from **55.51 to 7.77 ms** and p95 fell
from **77.43 to 10.36 ms**. At native size the result was 60.28 / 77.18 ms
before and 57.02 / 79.21 ms after. Switching from a small target to a cold
native target can still incur allocation and paint costs.

At 320 × 180 the final attachment and readback both measured 320 × 180,
with a 1,280-byte row pitch and 230,400 bytes delivered. For 400 × 225 the
GPU rows occupied 1,792 bytes each and the host received 360,000 packed
bytes. Route Card illustrates how little a smaller raster can change total
latency when little time is spent painting.

In the Night Glass Electron viewer, the same pane went from a 960 × 540
backing raster to 640 × 360. Over 30 forward single-frame steps per run,
keyboard input to canvas update went from 14.7 / 17.8 ms to 13.7 / 17.5 ms.
Backwards revisits went from 5.2 / 8.8 ms to 4.7 / 8.2 ms. Home hover to
the first moving cover frame went from 107 / 114 ms to 102 / 110 ms, including
the host's 12 Hz animation interval. Window creation to first picture took
302 → 320 ms for the editor and 248 → 266 ms for Home across three process
starts per build. Canvas update was the last observed event in these tests.

## Diagnose the expensive stage

### Decode and presentation

Time decoding, conversion, upload, composition, readback, and presentation separately. Compare a long-GOP source with an all-intra copy using the same frames and resolution. For multiple sources, track independent trims and cursor memory. For GIF and WebP, measure a cold reverse seek separately from a warm repeat because a miss can replay earlier disposal patches. [Native decoder](../engine/src/media/native.rs) · [Animation reverse-read measurement](../engine/src/media/tests.rs) · [Frame delivery contract](../spec/host-protocol.md)

### A small edit that redraws a scene

An editor revision can reuse the previous revision's movie indexes while the source files are unchanged. Direct placements also require the same sampling rate and raster size. Each revision validates the intervals it places. When measuring timeline edits, count full movie indexing calls separately from rendering and readback of the requested frame.

Compare a reopened revision with a fresh open. In Signal Atlas, sample both affected V1 intervals, a warm frame between them, and the independent V2 badge. Check that an audio-only edit preserves picture caches. For text and vector edits, distinguish reshaping or repainting from moving an existing raster. [Thumbnail cache tests](../web/editor-kit/test/thumbnail-cache.test.ts) · [Text layout](../engine/src/graphics/text_layout.rs) · [Transform tests](../engine/src/native_tests/transform_group.rs)

Use `n4 render` with matching output dimensions and frame addresses. Compare `compose_us` and the submission and readback portion of the native receipt. For still or partly animated scenes, check raster hits across distinct frame addresses. [NCF cache regressions](../engine/tests/ncf_cutover.rs)

### Source blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching scale. Measure first render, warm reuse, a new decoded frame, and a reverse visit. Backdrop blur also depends on the layers already painted behind its mask. [Source blur](../engine/src/native_tests/source_blur.rs) · Backdrop (`b95c2ded:n4/engine/tests/backdrop.rs`)

### Tonal brush strokes

Separate contour fitting from mask rasterization and upload. A stretch
footprint and its mesh share the measured runs. Sample each section boundary
once, keeping the mesh stations in contour distance even when a protected
slice collapses.

The Graphite painter can reuse a plain tonal stretch's local footprint,
corners and mesh stations across frame requests. It compares the sampled
path after trim, fit scale, width, profile, protected ends and artwork
dimensions exactly. Each painter retains up to 512 layouts with a 4 MiB
budget for estimated CPU storage. A hit still charges the outline work
limit and rebuilds the mesh with the current pixel margin and image.
Progressive and scattered marks bypass this reuse.

Compare the first fit with subsequent draws under translation, a scale
change and a return seek. Replace the PNG with another of the same size
to check that only geometry survives. Check a changed profile and a
changed conic weight against fresh renders.
[Layout tests](../engine/src/render/ncf/brush/layout.rs)

On Apple Silicon the GPU painter bins tonal stretch triangles into 8 × 8
tiles. A compute pass resolves the sampled tone at each device pixel.
Skia still fits the contour and antialiases the footprint on the CPU.
Measure setup, submission and completed readback together. The temporary
triangle lists, source bytes and coverage buffers share a 128 MiB budget
per drawing. Each finished mark has its own Alpha8 texture. Perspective,
extreme coordinates, shifted layer bounds and work beyond the compute
limits use the original CPU coverage for the whole mark.

For coverage setup, count triangles reaching texture matrix construction
and pixels in occupied tiles. A thin diagonal can cross several columns
without owning a pixel on any row. Check the rounded, clipped spans before
discarding it. An empty tile has no body or fringe candidates, so its
coverage is zero. Occupied tiles keep the N32 raster's alpha bytes.
Drawing directly into Alpha8 can change Skia's edge rounding. Queue writes
supply the full buffers, including alignment padding, before dispatch.
[Triangle bounds](../engine/src/render/ncf/brush/edges.rs) · [Coverage upload](../engine/src/render/ncf/brush/gpu.rs)

The CPU computes the six texture coefficients for each surviving triangle.
Match Skia's intermediate rounding when changing the affine math. A failed
position inverse skips one triangle, a collapsed texture edge can still
supply a fringe sample, and a nonfinite final map requires CPU coverage
for the whole mark. Compare the coefficient bits against Skia before
measuring full frames.
[Affine mapping and checks](../engine/src/render/ncf/brush/affine.rs)

Run `compute_matches_stretch_mask_at_every_pixel` on Metal to compare
the mask bytes directly. Check crossings, rotated edges, partial reveals
and clipped strokes. A body sample of zero must still beat the fringe.
Compare strict renders to the previous GPU painter at the same frame
addresses, including the first frame and cuts.

A zero-opacity rig branch still evaluates sampled properties and work
limits. Check a referenced stroke on both sides of a visibility change.
For a discarded stretch, sample each paint and blend mode in order, then
skip both the paint and coverage layers. Scatter still needs the device
clip inside those layers to check its sample count.

For one solid source-over paint, Graphite can apply a computed Alpha8
mask directly to the isolated paint layer with `DstIn`. The uncut mask
must exactly fill the rectangular layer clip. Otherwise, pixels outside
the image would keep their paint. Source filters can change the sampling
grid or precision, so they keep the separate coverage layer. If compute
declines the mask, use the original raster fallback without a second
batch reservation. Run `only_a_full_device_mask_can_replace_the_coverage_layer`
on Metal to compare both paths and check the layer count.
[Brush tests](../engine/src/render/ncf/brush.rs) · [Tonal coverage](../../ncf/spec/brush-strokes.md#tonal-artwork)

### Temporal effects and spatial shots

For history effects, check cold and out-of-order seeks and verify that history clears at cuts. For spatial scenes, separate import, material preparation, GPU passes, and composition. Alternate two cameras with the same model, then remove an object matte to compare coverage passes and scratch memory. [Spatial coverage](../engine/spatial/README.md)

For NCF perspective planes, separate painting the plane artwork from projecting
it. When a plane contains many small strokes or fades, check whether saving and
restoring offscreen layers dominates paint time. A single normal stroke can draw
directly. Check opacity over overlapping strokes and antialiased edges when
reducing the area of a layer that still needs isolation.

For multiple planes, keep path antialiasing and ordered blending on the
raster canvas. A GPU-backed drawing can use the stretch coverage kernel
for a single solid source-over paint when the whole isolated RGBA8 layer
is rectangular and the parent has zero origin. An offset parent can change
the rounding of the device transform. The plane pass reads back only Alpha8
coverage and leaves the enclosing Graphite batch pending. It has a separate
upload budget that also counts the staging buffer.

Measure submission and readback together with mask generation. Below
524,288 pixels per layer, keep the CPU path to avoid waiting on small
dispatches. On Apple silicon, run
`raster_plane_matches_before_projection_and_keeps_outer_batch` and
`large_plane_mask_preserves_every_projected_pixel` to compare texture
and projected pixels, including fallback and overlapping planes.

For plane bounds, measure scratch dimensions as finite artwork moves offscreen.
Include glyph outlines and check that trimming preserves the original texture
origin and the pixels produced by nested transforms.

The CPU perspective resolver validates planes with a zero texture dimension,
then skips them before tracing rays because they cannot contribute a hit.

## Qualifying a change

Keep the command, fixture, cold-start conditions, and raw trace with the result. Compare an ordinary interaction and the suspected worst case. Report a median, a tail or individual slow cases, and a correctness check. Repeat on the same machine. [Regression tests](tests.md)

Use external projects for local diagnosis. Isolate the behavior in a repo-owned
scene for regression coverage, and keep the supplied project and its raw trace
in local storage.
