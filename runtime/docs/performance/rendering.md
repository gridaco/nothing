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

Compare the sharp source, full blur, and moving focus band at matching
scale. Measure first render, warm reuse, a new decoded frame, and a
reverse visit. Backdrop blur also depends on the layers already painted
behind its mask. [Source blur](../../engine/src/native_tests/source_blur.rs)
· [Backdrop regressions](../../engine/tests/ncf_cutover.rs)

## Text outlines

For a single run with one fill, describing a scene can reuse the exact
union of positioned glyphs, for the graphics card and for the processor.
It still resolves fonts, shapes the paragraph, checks line positions,
reports substitutions and samples the current paint. Compare the ordered glyph IDs, exact origins and scales, blank
clusters and immutable face identities. Temporary copy edits, missing
glyphs, separate span fills and layout queries use fresh outlines.

Keep the original union order on misses. Reordering even disjoint paths
can change raster coverage. A single saved outline also misses when
several labels alternate. Each renderer [bounds entries, glyphs and
estimated storage](../../engine/src/render/ncf/text/outlines.rs).
Weak references let the fonts go. The entries and the fitted brush
strokes belong to [describing](../../engine/src/render/ncf.rs), so a
failed recording on the device leaves them alone. A cold request or a
new device drops them.

Compare the same paragraph after a color change, a new font binding,
a size or position change, an edit and a return seek. Check diagnostics
and rendered pixels against fresh draws. Check the actual shaped IDs
for a miss test. Different source letters can resolve to the same glyph.
Reassess retention when shaping or outline formation changes.
[Outline tests](../../engine/src/render/ncf/text/outlines.rs)

## Tonal brush strokes

Use the [tonal brush guide](rendering/tonal-brushes.md) to separate the
costs of fitting, mask generation, upload and composition. Check the
[plane consumer](spatial.md#plane-textures-and-projection) separately.
It pays for readback before the raster painter can use a mask.

## Invisible groups

A zero-opacity rig branch is still described, also inside referenced
scenes. Its sampled properties, work limits and mistakes count as if it
showed. It stays in the picture at opacity 0, and the painter skips
everything in it. Check a referenced stroke on both sides of a visibility
change.

For a pass-through group the painter still opens the replacement layer.
That layer ends a pass on the device, and edges that meet blend
differently across two passes. Leaving it out changed pixels where a
hidden group stood between shapes that touch.
Run [the nested reference regression](../../engine/src/render/ncf/brush/cases.rs)
`hidden_group_preserves_device_checks_through_nested_references` when
changing how a hidden group is painted or adding a new work limit.
