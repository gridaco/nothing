# Tonal brushes

A [stretch](../../../../ncf/spec/brush-strokes.md#tonal-artwork) has
three stages. Path and brush geometry determine the local fit. Fit,
device grid and artwork determine coverage. Current paints determine
composition. Measure each separately, then include submission and completed
readback for [raster planes](../spatial.md#plane-textures-and-projection).
Compare intermediate masks before another layer can hide a difference.

## Geometry and fitting

Share measured contour runs between the footprint and mesh. Sample each
section boundary once, keeping stations in contour distance even when a
protected slice collapses. For a plain stretch the Graphite painter can
retain the footprint, corners and stations. Match the path after trim,
fit scale, width, profile, protected ends and artwork dimensions exactly.
[Layout limits](../../../engine/src/render/ncf/brush/layout.rs) bound entry
count and estimated CPU storage. A bounds query can read a matching
footprint at local fit precision. A miss follows the ordinary outline
path without displacing drawing entries.

Only a successful mesh check at the same fit and exact pixel margin can
stand in for a second validation. Progressive strokes, scatter and failed
checks give no such proof. A discarded stretch still needs its footprint
to decide whether to sample paints. Evaluate each required paint and blend
mode in order before skipping the paint and coverage layers. Scatter
still needs the device clip inside those layers to check its sample count.

An unfiltered Graphite draw can defer triangle expansion until a mask
miss. On a miss or CPU fallback, build from the same stations and current
image even after eviction. Charge the original outline work before
checking mesh limits. No triangles survive the draw.

## Coverage and fallback

Skia fits the contour and antialiases the footprint on the CPU. Direct
Alpha8 rasterization changed edge rounding. Preserve the N32 alpha bytes
until an alternative matches on antialiased edges. On Apple silicon the
[compute pass](../../../engine/src/render/ncf/brush/gpu.rs) bins triangles
into tiles and resolves sampled tone per device pixel. Perspective,
extreme coordinates, shifted layer bounds and work beyond compute limits
take the original CPU coverage path for the whole mark.

- Check [rounded, clipped spans](../../../engine/src/render/ncf/brush/edges.rs).
  A thin diagonal can cross columns without owning a pixel on a row.
  Empty tiles have neither body nor fringe candidates. If every triangle
  was checked and none survived, a source-over solid adds nothing. A
  failed check still requires fallback. A zero body sample beats a fringe.
- Count triangles reaching [affine mapping](../../../engine/src/render/ncf/brush/affine.rs)
  and pixels in occupied tiles. The CPU computes six coefficients per
  surviving triangle. Compare their bits against Skia's intermediate
  rounding. A failed position inverse skips one triangle. A collapsed
  texture edge can still supply a fringe sample. A nonfinite final map
  requires CPU coverage for the mark.

## Coverage reuse

Each finished mark has its own Alpha8 texture. Reuse a plain stretch's
coverage only for the same live fit, tone samples, pixel margin, affine
transform relative to the clipped mask and dimensions. Integer motion
can preserve coverage if the mask origin moves by exactly the same amount.
Raster planes and Graphite draws have distinct entries. Reapply current
paint and composition. If sampling becomes selectable, include the choice
in the key or bypass reuse.

The [per-painter pool](../../../engine/src/render/ncf/brush/gpu/masks.rs)
shares its queue and follows the image cache through resets and failed
recordings. Evict least recently used masks by count and estimated bytes,
including row and page padding. A smaller pool can evict a dense frame's
own working set on every visit. Compare repeated masks with continuously
moving ones, measure settled allocation and check release under pressure.
Reassess retention if the general painter can supply the same coverage.

## Upload and submission

When changing N32 alpha packing, inspect the Apple arm64 release code.
The byte iterator can vectorize wide occupied spans. A fixed-size array
gather can compile to scalar byte transfers. Check packed bytes, including
empty runs, tails and padding, and compare the cost on wide and sparse
spans before keeping a replacement.

Charge a hit the original scratch cost so later strokes keep the same
fallback. Triangle lists, source bytes and coverage buffers share one
[drawing budget](../../../engine/src/render/ncf/brush/gpu.rs). On dense
drawings submit groups early to overlap coverage with later preparation.
Only the pending dispatch list drains. Preserve source bindings, budget
and recording across groups, including failure. The queue orders uploads
and copies before Graphite samples the texture.

[Grouped writes](../../../engine/src/render/ncf/brush/gpu/uploads.rs)
spend unused hit reservations on alignment and page tails. Charge a page
in full when opened. Separate writable coverage from inputs, bind the
payload size, initialize padding and finish writes before submission.
Small groups, individual plane readbacks and insufficient padding space
use individual buffers. Recheck grouping against individual writes when
device alignment, submission cost or reuse changes.

On drawing failure, dropping open page views schedules writes on the
device queue. The [painter](../../../engine/src/render/skia_gpu.rs) drops
the abandoned batch and submits an empty command list to drain those
writes without dispatching pending masks. Exercise repeated failures
before and after early submission with
`aborted_upload_pages_release_without_a_later_drawing` in isolation.
Wait for submitted work without issuing another submission during the
allocation check. Verify a subsequent retry against fresh CPU coverage.

## Composition

Direct tinting changed translucent edges. For a single source-over solid
on premultiplied RGBA8 sRGB, the [solid shader](../../../engine/src/render/ncf/brush/gpu/solid.rs)
first rounds the premultiplied paint bytes, then rounds their product
with coverage before blending. Require exact eight-bit components, a
rectangular clip and unchanged layer rounding. Interpolated colors near
half-byte boundaries can round differently on the device.

For an isolated paint layer, Graphite can apply the computed mask with
`DstIn` only when the uncut mask fills the rectangular layer. Otherwise
pixels outside the image would keep their paint. Source filters may
change grid or precision and keep the separate coverage layer. If
compute declines the mask, fall back without a second batch reservation.

## Verification

Run the brush tests on Metal: the [fits](../../../engine/src/render/ncf/brush.rs)
and the [drawn scenes](../../../engine/src/render/ncf/brush/cases.rs).
Compare strict renders at the same addresses, including first frame,
cuts and return seeks. Check path counts as well as bytes.

| Exercise | What must hold |
| --- | --- |
| Translate, scale, change profile or conic weight, replace PNG at equal size | Compare with fresh fits. Only geometry may survive a change of tone samples. |
| Change pixel margin, evict the layout and force CPU fallback | Compare with fresh coverage and run `a_verified_mesh_is_only_built_for_a_miss_or_fallback`. |
| Crossings, rotations, partial reveals, clips and a viewport inside a contour gap | `compute_matches_stretch_mask_at_every_pixel` and `a_gap_between_contours_needs_no_solid_or_mask` |
| Fractional motion, clipping, failed recording and retry | Verify hits and misses against fresh coverage. Check original limits and page offsets across submissions. |
| Alpha ramp and partial layer coverage | `shader_matches_both_byte_roundings_through_an_alpha_ramp` and `only_a_full_device_mask_can_replace_the_coverage_layer` compare paths and layer counts. |
