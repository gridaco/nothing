# Spatial rendering

Separate projected NCF artwork from imported geometry. A camera move can
preserve an asset while changing visibility, sampling density and material
inputs. Compare a fixed view, a moving camera and a return to the original
view at the same time. Inspect intermediate textures before projection.
For an editable projected shape, also check that its visible controls still
map to the intended local coordinates.

## Scene preparation and refinement

For history effects, check cold and out-of-order seeks and verify that history clears at cuts. For spatial scenes, separate import, material preparation, GPU passes, and composition. Alternate two cameras with the same model, then remove an object matte to compare coverage passes and scratch memory. [Spatial coverage](../../engine/spatial/README.md)

For imported geometry, verify the [scene and renderer boundaries](../../engine/spatial/README.md)
before changing import, GPU residency or live texture sampling. Vary
geometry, lighting and the clock of a live surface independently. Check
depth, coverage and material bindings, then compare a restored scene
with a fresh render.

Where a [spatial trial](../../spec/spatial-trial.md) permits a Draft,
time the first useful view and convergence to the required Final separately.
Interrupt a trace, move to another sample and return. A completed picture
must match the current inputs and recipe before reuse. Verify a required
Final succeeds or reports its failure when the adapter is unavailable.
Review [the spatial pass](../../engine/src/render/gpu/spatial.rs) and
[trace cancellation](../../engine/src/render/path_trace.rs).

## Plane textures and projection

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

On a premultiplied sRGB RGBA8 raster layer an exact byte color can fill the
fresh transparent layer without reading it. With a full Alpha8 readback,
apply both byte roundings in a 256-entry palette and write the layer once.
Keep the layer restore for clipping, opacity and ordered blending. Check
all coverage bytes and different row strides against the two Skia draws.

Measure submission and readback together with mask generation. The
[plane cutoff](../../engine/src/render/ncf/brush/gpu.rs) keeps small
dispatches on the CPU when a device round trip costs more than drawing
the mesh. Remeasure both paths across sizes after changing transfers or
[coverage reuse](rendering/tonal-brushes.md#coverage-reuse).
When the nested mask would use the same grid, the raster
painter can resolve gray coverage into the clear layer and apply the
palette in place. On Apple silicon, run
`raster_plane_matches_before_projection_and_keeps_outer_batch` and
`large_plane_mask_preserves_every_projected_pixel` to compare texture
and projected pixels, including fallback and overlapping planes.

For plane bounds, measure scratch dimensions as finite artwork moves offscreen.
Include glyph outlines and check that trimming preserves the original texture
origin and the pixels produced by nested transforms.

The CPU perspective resolver validates planes with a zero texture dimension,
then skips them before tracing rays because they cannot contribute a hit.

### Alternatives for multiple planes

Moving a complete plane to a GPU canvas changed raster coverage. Recording
and replaying the plane also encountered operations that require the actual
destination. Reconsider either route when those operations support it.
Compare every unprojected texture before comparing the projected picture.

Independent workers improved a moving plane but regressed a control with
repeated large masks. A fresh worker lost coverage retained by the painter.
Revisit parallel preparation when it preserves that reuse, the shared work
limit, diagnostic order and cleanup. Pair independent moving artwork with
a stationary plane containing repeated eligible masks. Verify the worker
actually ran and count hits, submissions and readbacks on both. Empty
worker counts once gave exact pixels by exercising only the serial path.
