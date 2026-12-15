# Painting and composition

Measure the same requested address, target, painter and fidelity. Separate
layout, fitting, coverage, offscreen layers, device transfers and final
composition. Check ordered blending and edge coverage before removing an
intermediate. Compare raw masks or layers as well as the finished picture.
An opaque layer above a defect can hide it.

For perspective artwork, distinguish [plane painting and projection](spatial.md).
When changing the painter, exercise [render policy and diagnostics](../../spec/render-requests.md#render-policy-and-diagnostics)
including explicit selection and unsupported inputs.

## Source blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching scale. Measure first render, warm reuse, a new decoded frame, and a reverse visit. Backdrop blur also depends on the layers already painted behind its mask. [Source blur](../../engine/src/native_tests/source_blur.rs) · [Backdrop regressions](../../engine/tests/ncf_cutover.rs)

## Text outlines

For a single run with one fill the GPU painter can reuse the exact union
of positioned glyphs. It still resolves fonts, shapes the paragraph,
checks line positions, reports substitutions and samples the current
paint. Compare the ordered glyph IDs, exact origins and scales, blank
clusters and immutable face identities. Temporary copy edits, missing
glyphs, separate span fills and layout queries use fresh outlines.

Keep the original union order on misses. Reordering even disjoint paths
can change raster coverage. A single saved outline also misses when
several labels alternate. Each painter keeps up to eight successful
unions, 1,024 glyphs per entry and 512 KiB of estimated storage in total.
Weak references let the fonts go. Clearing the painter, a failed recording
or a device change drops the entries with the brush data.

Compare the same paragraph after a color change, a new font binding,
a size or position change, an edit and a return seek. Check diagnostics
and rendered pixels against fresh draws. Reassess retention when shaping
or outline formation changes.
[Outline tests](../../engine/src/render/ncf/text/outlines.rs)

## Tonal brush strokes

Separate contour fitting from mask rasterization and upload. A stretch
footprint and its mesh share the measured runs. Sample each section boundary
once, keeping the mesh stations in contour distance even when a protected
slice collapses.

The Graphite painter can reuse a plain tonal stretch's local footprint,
corners and mesh stations across frame requests. It compares the sampled
path after trim, fit scale, width, profile, protected ends and artwork
dimensions exactly. Each painter retains up to 512 layouts with a 4 MiB
budget for estimated CPU storage. Local bounds queries can read a completed
footprint at local fit precision. Misses follow the ordinary outline path
without displacing layouts used for drawing. A mesh
build charges the original outline cost before testing its own work limit.

For the same fit and exact pixel margin, a successful mesh check can
stand in for a second validation. Discarded strokes still use the footprint
to decide whether to sample their paints. An unfiltered Graphite drawing
can wait until mask lookup to build triangles. On a miss or CPU fallback,
use the current image, fit inputs and original work limit, even after
eviction. No triangles survive the draw. Compare a hit, a changed pixel
margin and a forced fallback against fresh meshes and coverage.
Failed checks, progressive strokes and scatter cannot supply this proof.

Compare the first fit with subsequent draws under translation, a scale
change and a return seek. Replace the PNG with another of the same size
to check that only geometry survives. Check a changed profile and a
changed conic weight against fresh renders.
[Layout tests](../../engine/src/render/ncf/brush/layout.rs)

On Apple Silicon the GPU painter bins tonal stretch triangles into 8 × 8
tiles. A compute pass resolves the sampled tone at each device pixel.
Skia still fits the contour and antialiases the footprint on the CPU.
Measure setup, submission and completed readback together. The temporary
triangle lists, source bytes and coverage buffers share a 128 MiB budget
per drawing. Each finished mark has its own Alpha8 texture. Perspective,
extreme coordinates, shifted layer bounds and work beyond the compute
limits use the original CPU coverage for the whole mark.

On dense drawings submit each group of 128 masks as soon as it is ready.
This overlaps coverage with preparation of later marks. Only the pending
dispatch list drains. The queue orders each upload and copy before
Graphite samples the texture. Keep the same source bindings, byte limit
and recording for the whole drawing, including on a failed draw.

The painter may retain the completed Alpha8 coverage of a plain stretch.
A hit needs the same live fit, tone samples, pixel margin, affine transform
relative to the clipped mask and dimensions. Raster planes and Graphite
drawings use distinct entries. Integer motion can preserve a mask when
its origin moves by exactly the same amount. The current paint and
composition still run. Charge the original work against the batch so a
later stroke keeps the same fallback.

Each painter retains at most 1,024 masks and 64 MiB of estimated storage,
including row and page padding. The entries share its queue and follow
the image cache through resets and failed recordings. The oldest unused
masks leave first. A dense frame can exceed a smaller pool and evict its
own working set on every visit. If the sampling rules become selectable,
include them in the comparison or bypass reuse. Compare a hit with
fresh coverage after fractional motion, clipping, a same-size source edit
and a discarded recording. Check both memory pressure and a moving scene
with little reuse. [Mask limits](../../engine/src/render/ncf/brush/gpu/masks.rs)

A coverage hit reserves its original scratch without uploading it. On a
dense drawing, use that unused space to align small writes in 512 KiB
pages. Charge the whole page on creation, including gaps and unused tails.
Give writable coverage its own pages, keep each binding at the payload
size and finish the writes before submitting each group. Small groups,
individual plane readbacks and draws without room for padding keep their
own buffers. Check the original fallback limit and copy offsets across page
boundaries. [Upload tests](../../engine/src/render/ncf/brush/gpu/uploads.rs)

For coverage setup, count triangles reaching texture matrix construction
and pixels in occupied tiles. A thin diagonal can cross several columns
without owning a pixel on any row. Check the rounded, clipped spans before
discarding it. An empty tile has no body or fringe candidates, so its
coverage is zero. If every triangle was checked and none survived, a
source-over solid adds nothing. A failed check still requires the raster
fallback. Test a gap between contours large enough to contain the viewport.
Occupied tiles keep the N32 raster's alpha bytes.
Drawing directly into Alpha8 can change Skia's edge rounding. Queue writes
supply the full buffers, including alignment padding, before dispatch.
[Triangle bounds](../../engine/src/render/ncf/brush/edges.rs) · [Coverage upload](../../engine/src/render/ncf/brush/gpu.rs)

The CPU computes the six texture coefficients for each surviving triangle.
Match Skia's intermediate rounding when changing the affine math. A failed
position inverse skips one triangle, a collapsed texture edge can still
supply a fringe sample, and a nonfinite final map requires CPU coverage
for the whole mark. Compare the coefficient bits against Skia before
measuring full frames.
[Affine mapping and checks](../../engine/src/render/ncf/brush/affine.rs)

Run `compute_matches_stretch_mask_at_every_pixel` on Metal to compare
the mask bytes directly. Check crossings, rotated edges, partial reveals
and clipped strokes. A body sample of zero must still beat the fringe.
Compare strict renders to the previous GPU painter at the same frame
addresses, including the first frame and cuts.

A zero-opacity rig branch still evaluates sampled properties and work
limits. Check a referenced stroke on both sides of a visibility change.
For a pass-through group, establish the replacement layer before clipping
out its contents. Moving the empty clip outside that layer can change
backdrop sampling. Follow nested references when checking whether an
empty clip could suppress a diagnostic. Keep the original clip for
device-dependent work such as scattered tone, masks and filters.
Run `hidden_group_preserves_device_checks_through_nested_references`
when changing this guard or adding a new device-dependent operation.

For a discarded stretch, sample each paint and blend mode in order, then
skip both the paint and coverage layers. Scatter still needs the device
clip inside those layers to check its sample count.

For one solid source-over paint on a premultiplied RGBA8 sRGB target,
Graphite can draw a computed Alpha8 mask with a shader. Preserve both
roundings. First form the premultiplied paint bytes, then multiply by the
coverage byte and round again before blending. Tinting the mask directly
can change translucent edges. Require exact eight-bit paint components,
a rectangular clip and unchanged layer rounding. Interpolated colors near
half-byte boundaries can round differently on the device. Run
`shader_matches_both_byte_roundings_through_an_alpha_ramp` on Metal.
[Solid shader](../../engine/src/render/ncf/brush/gpu/solid.rs)

When the solid needs an isolated paint layer, Graphite can still apply
the computed Alpha8 mask directly with `DstIn`. The uncut mask
must exactly fill the rectangular layer clip. Otherwise, pixels outside
the image would keep their paint. Source filters can change the sampling
grid or precision, so they keep the separate coverage layer. If compute
declines the mask, use the original raster fallback without a second
batch reservation. Run `only_a_full_device_mask_can_replace_the_coverage_layer`
on Metal to compare all three paths and check the layer count.
[Brush tests](../../engine/src/render/ncf/brush.rs) · [Tonal coverage](../../../ncf/spec/brush-strokes.md#tonal-artwork)
