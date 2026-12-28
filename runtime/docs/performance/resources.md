# Resources and raster targets

For each retained result, document its owner, dependencies, validity test,
capacity, eviction and release. Specify what survives a new sample, edit,
target change, input replacement or device loss. Distinguish the resource
being shared from the result presented to a caller. For example, a decoded
image may still be useful after a resize that invalidates a composed picture.

Inspect [composed pictures](../../engine/src/transport/frame_cache.rs)
and [snapshot evaluation](../../engine/src/render_snapshot.rs). Exercise
two sessions with equal revision numbers and different sources. Alternate
native, fitted and native targets, including an odd width, and race a resize
against old completions. Check dimensions and actual sampling, including
fractional viewports. Compare fresh and reused diagnostics as well as pixels.

Measure peak and settled use over repeated play, scrub, eviction and
reopen. Include in-flight surfaces, decoder caches, thumbnails, staging
buffers and GPU allocations where observable. Record the limits of each
counter. Test a miss under pressure and check that cleanup restores capacity.

State the unit and scope of each bound. A per-painter accounting limit
can coexist with several painters and in-flight batches. Measure a single
owner and overlapping owners when claiming a process bound. Keep process
peak footprint, maximum resident size and device allocation samples
separate. Sample after opening, first use, changing inputs, returns, idle
and close. Record elapsed time after close and whether the device remains
alive. A sampled maximum can miss transients. A fixed wait alone proves
neither settlement nor a leak. Report unavailable counters as unknown.

## What the painter keeps

The painter keeps four things between pictures. Nothing else has to let go of
them, and a lost device drops them all.

- **Textures that it paints on.** A texture goes back to the
  [pool](../../engine/paint/wgpu/src/pool.rs) as soon as nothing in the picture
  reads it any more. So a hundred groups in each other take no more than three
  do. What the last two pictures used stays. Other textures wait for 30
  pictures, or until all together take more than 512 MiB. Their sizes depend
  only on the picture, so what was painted before never changes a pixel.
- **Images and video frames.** An [upload](../../engine/paint/wgpu/src/textures.rs)
  of an image stays as long as the engine holds the decoded pixels. If all
  uploads take more than 512 MiB, the ones that nobody showed for the longest go,
  except for those of the last picture. They are uploaded again when they are
  shown again. A movie frame goes as soon as a picture doesn't show it.
  A sampled picture also keeps a texture here, keyed by its owner, size
  and quality. A cache miss reserves that grid and its dependencies before
  the window takes room for working textures.
- **[Outlines cut into triangles](../../engine/paint/wgpu/src/cut/kept.rs).** An
  outline is cut anew for every size that is twice the last one. What the last
  picture showed stays as long as the engine holds the outline. Everything else
  takes no more than 32 MiB, so a zoom doesn't leave all its sizes behind.
- **Room for lists and movie frames.** The corners, triangles and lines of a
  crowded picture and of its brush marks take tens of megabytes. So does a frame
  of a large movie. Getting new memory for them takes longer than filling it. So
  one picture after another uses the same
  [buffers](../../engine/paint/wgpu/src/carrier.rs), and the same
  [lists](../../engine/paint/wgpu/src/fill.rs) to fill them from. Those that 30
  pictures didn't need go. So does whatever goes past 256 MiB of buffers or
  64 MiB of lists.

[Independent artwork](../../engine/paint/wgpu/src/paint/strip.rs) can share a
strip of working textures. Its pool lasts only while supplying the window.
Each strip takes at most 32 rows of sources up to 256 pixels on a side,
1 MiB of draw lists and 16 MiB of color textures including pool rounding.
Allow for both sizes at a change of strip. With less than 32 MiB to spare,
paint sources individually. The same applies when a picture needs multiple
windows, turns or stages. Only matching sheet and clear orders share a pass.
Each finished grid has its own texture so edits, eviction and edge sampling
stay independent. [Check reuse, pressure and retries](../../engine/paint/wgpu/src/paint/tests/strips.rs).

The buffer that a picture comes back in stays for the next one of the same size,
unless it takes more than 64 MiB.
[Reading back](../../engine/src/render/gpu/readback.rs)

Large groups, blurs and glass take the most. Measure the peak of a passage
with `frame_cost --gpu-memory`, over frames from different scenes.

## Measure fitted rendering

From `runtime/`, run the release probe with Metal access. It opens Route Card and
Night Glass as compositions and as standalone covers. For each source it
measures first picture at native, half size and 320 × 180, then rotates
through the sizes with 100 warm samples apiece. The trace checks target and
readback dimensions and reports row pitch, RGBA bytes, composition time,
and the portion spent submitting and reading back the GPU work.
[Probe source](../../engine/examples/render_runtime_probe.rs)

```sh
cargo run --locked --release -p nothing-engine --example render_runtime_probe -- sizes
```

The historical measurements below compare release sidecars on the same Apple M2 Pro
with Metal and GPU Skia on macOS 27.0. Each entry gives p50 / p95 in
milliseconds, taking the median of three runs per build. Cover timing starts
at a frame request and includes receipt of the last RGBA byte in the host.
Route Card and Night Glass used 100 moving-frame requests per size per run.
The original revisions and physical machine ID are unverified. Establish a
[fresh comparison](../../../performance/README.md#compare-a-series) before
using the measurements to judge a change.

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
