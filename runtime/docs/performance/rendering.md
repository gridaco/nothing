# Painting and composition

Measure the same requested address, target and fidelity. Separate layout,
fitting, cutting outlines, images that groups and effects need, device
transfers and final composition. Check ordered blending and edge coverage
before removing an intermediate. Compare raw masks or layers as well as the
finished picture. An opaque layer above a defect can hide it.

For perspective artwork, distinguish [painting planes and following rays](spatial.md#planes-and-the-lens).
When changing the painter, exercise [render policy and diagnostics](../../spec/render-requests.md#render-policy-and-diagnostics)
including unsupported inputs.

## Passes

The painter draws a scene several times, moved by less than a pixel each
time, and averages the results. Every shape gets the same smooth edge that
way, whatever stands on what. A finished frame takes 16 passes of 4 samples,
a draft takes 8. Colors, gradients and images are read at the middle of the
pixel in every pass, so only edges change with the passes. A pixel without an
edge in it is painted once, and all other passes leave it alone. Hosts show
drafts while something moves, and the finished frame when it stops.
[Drafts](../../spec/render-requests.md#drafts-and-finished-pictures)
[Which pixels have an edge](../../engine/paint/wgpu/src/split.rs)

Costs that grow with the passes are the pixels that edges run through and the
images that groups need for themselves. In a bent image, each side of each
triangle counts as an edge. A group needs an image only for a soft weight, or
where things overlap in it that opacity or a blend must treat as one.
Everything else is done once for a frame: cutting outlines into
triangles, laying brush marks, blurs, shadows and what is behind glass.
Blurs that are wide read an image that was painted in a quarter of the
passes. [How a frame is planned](../../engine/paint/wgpu/src/plan.rs)

The graphics card gives up on a pass that keeps it busy for too long, and
every open program feels it. On an M4 Pro, one spot of the picture that took
about a tenth of a second was enough. So every loop in a shader has a firm
limit, and what still takes long is divided into several passes. A shader that
an author wrote [counts its steps](../../engine/paint/README.md#looks), and a
pixel can take only so many. On macOS
`longest_pass_us` in the graphics timings shows the longest pass of a
frame, without the time in which it waited for others. Compare it before and
after changing a shader, and leave room for a slower card.

Without a graphics card, a driver runs the same passes in software. The
pictures are the same, but a frame takes far longer. With Mesa's driver and
four processors, emulated on an M4 Pro, a frame of
[Route Card](../../examples/route-card/README.md) took 0.08 seconds, one of
[Wren](../../examples/wren/README.md) 0.6 and one of
[Koi Pond](../../examples/koi-pond/README.md) 4.6. The first frame takes a few
seconds more, because the driver compiles the shaders. The engine waits ten
minutes for a frame there, and half a minute for one of a
[graphics card](../../engine/src/render/gpu/card.rs).

Engines [take turns](../../engine/src/render/gpu/turns.rs) in software. Each
frame uses all processors already, and Mesa's driver breaks if two devices work
at the same time. So a preview waits until an export has finished its current
frame.

## Source blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching
scale. Measure first render, warm reuse, a new decoded frame, and a
reverse visit. Backdrop blur also depends on the layers already painted
behind its mask. [Source blur](../../engine/src/native_tests/source_blur.rs)
· [Backdrop regressions](../../engine/tests/ncf_cutover.rs)

## Text outlines

For a single run with one fill, describing a scene can reuse the exact
union of positioned glyphs. It still resolves fonts, shapes the paragraph, checks line positions,
reports substitutions and samples the current paint. Compare the ordered glyph IDs, exact origins and scales, blank
clusters and immutable face identities. Temporary copy edits, missing
glyphs, separate span fills and layout queries use fresh outlines.

Keep the original union order on misses. Reordering even disjoint paths
can change edges. A single saved outline also misses when
several labels alternate. Each renderer [bounds entries, glyphs and
estimated storage](../../engine/src/render/ncf/text/outlines.rs).
Weak references let the fonts go. The entries and the fitted brush
strokes belong to [describing](../../engine/src/render/ncf.rs), so
painting never touches them. A cold request, a new device or something
that the graphics card refused drops them.

Compare the same paragraph after a color change, a new font binding,
a size or position change, an edit and a return seek. Check diagnostics
and rendered pixels against fresh draws. Check the actual shaped IDs
for a miss test. Different source letters can resolve to the same glyph.
Reassess retention when shaping or outline formation changes.
[Outline tests](../../engine/src/render/ncf/text/outlines.rs)

## Tonal brush strokes

Use the [tonal brush guide](rendering/tonal-brushes.md) to separate the
costs of fitting, laying the tone and composition. Check marks on
[planes](spatial.md#planes-and-the-lens) separately, because each image of
a plane lays them again.

## Invisible groups

A zero-opacity rig branch is still described, also inside referenced
scenes. Its sampled properties, work limits and mistakes count as if it
showed. Nothing of it is in the picture. Check a referenced stroke on
both sides of a visibility change.
Run [the nested reference regression](../../engine/src/render/ncf/brush/cases.rs)
`hidden_group_preserves_device_checks_through_nested_references` when
adding a new work limit.
