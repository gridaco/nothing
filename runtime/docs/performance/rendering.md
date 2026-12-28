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

Leave Mesa's `LP_NATIVE_VECTOR_WIDTH` unset. If it asks for another width than
the processor gets by itself, threads that compile and paint at the same time
write over each other's memory, and that ends the program now and then.

## Many sampled pictures

The [artwork probe](../../engine/paint/wgpu/src/paint/tests/cost.rs) constructs
pictures in memory. It uses no scene reader, files or fonts. Run one case per
fresh process, from `runtime/`, with access to the same GPU.

```sh
cargo test --locked --release -p nothing-paint-wgpu --lib --no-run
for case in one shared many large mixed changes
do
  ARTWORK_CASE=$case cargo test --locked --release -p nothing-paint-wgpu --lib -- \
    --ignored --exact paint::tests::cost::sampled_pictures --nocapture
done
```

All cases paint 1056 × 576. Compare one 96 × 72 source, 88 placements
of one source, 88 distinct sources and one grid of their combined area.
`mixed` adds repeated tiles, branching filters and a mesh sampling the
same picture as a fill. The first frame uses a fresh painter. The next
24 translate the placements. Set `ARTWORK_WARM=0` for first use alone.
`changes` instead replaces one source, undoes the edit, alternates grid
sizes, reduces texture room to 6 MiB and returns to the larger grids.

- `paint_us` starts after picture construction and ends when painting
  completes on the device. It includes planning, lazy pipeline creation,
  recording and other CPU work, submission, internal waits and the final
  wait. The last two can overlap GPU work. `read_us` measures a separate
  full RGBA copy to the host. Add both for delivery. Painter construction
  is printed separately.
- Compare distinct grids with their first hits and misses per frame.
  Allocation counts separate exact targets, pooled color textures and
  transient depths. Peak and retained bytes count live color textures by
  format, including idle pool and cache entries. Only peak includes the
  returned frame. These exclude driver overhead, pending GPU releases,
  transient depth and buffers. For peak process RSS, time the **test
  executable** printed by `--no-run` directly, e.g. with `/usr/bin/time
  -l` on macOS and the same arguments after `--`.
- In a separate run, set `ARTWORK_TIMESTAMPS=1` to request device
  timestamps. `gpu_us` is the union of measured pass intervals, excluding
  transfers and gaps. Compare `timed` with `passes`. Some devices omit
  clears. A dash means no usable timestamps. Submission and wait counts
  exclude the final poll, readback and the timestamp probe itself.
- Repeat with `ARTWORK_QUALITY=draft`. For exact comparisons set
  `ARTWORK_RAW` to a different existing directory per run. Compare each
  file byte for byte, including returns after edit and eviction. Keep
  file output separate from timing. Follow the [comparison
  procedure](../../../performance/README.md#compare-a-series) for paired runs.

Check the [raw mask and placement tests](../../engine/paint/wgpu/src/paint/tests/strips.rs)
alongside the timings. A change of one source should cost one miss. Undo
should reuse every input while the original sources fit. The first size
change needs new grids, the next visits should reuse them until eviction.
Under pressure an aligned placement can draw directly into the picture,
but its sampled source still needs its own grid. Compare process RSS from
cold-only runs separately from runs with a readback after every move.

## Blur and a moving focus band

Compare the sharp source, full blur, and moving focus band at matching
scale. Measure first render, warm reuse, a new decoded frame, and a
reverse visit. Backdrop blur also depends on the layers already painted
behind its mask. [Blurs](../../engine/paint/wgpu/src/paint/tests/soft.rs)
· [Backdrop regressions](../../engine/tests/ncf_cutover.rs)

## What a scene does only once

A scene is described anew for each picture, with every value as it is at that
moment. What is the same at all of them is found once for a file, and goes when
the file changes:

- The elements of the file, which its [document](../../format/src/ncf.rs) keeps
  for everybody who asks. The editor asks for each layer that it moves or snaps
  to.
- The [keys](../../format/src/ncf/sample/tracks.rs) of its animations, and the
  numbers that they give.
- [Which things](../../engine/src/render/ncf/names.rs) each element has at all.
  In a scene with thousands of elements it takes long to look for all those
  that aren't there, such as a mask or a turn.

A [shape](../../engine/src/render/ncf/describe/still.rs) in which nothing moves
is described once too, even if the groups around it move, turn or fade. That
goes for solid colors and gradients. Images and brushes are made for the pixels
that they get, so they are described each time. So is a shape that somebody
drags or that has a warning to tell, and every shape in a file with a rig, where
mistakes in hidden shapes count too. These shapes stay as texts do, up to 64 MiB
for those of the last picture.

[Everything below the first thing that moves](../../engine/src/render/ncf/describe/first.rs)
stays as one piece. While somebody drags something, that is everything below it.

If a crowded scene gets slower, look first whether something in it is described
again that hasn't changed. Count what the processor does for a frame, not the
time by the clock, so that other programs don't change the result.

## Texts

In a scene with hundreds of words, setting their lines and joining their glyphs
takes most of the time. Describing keeps both for the next picture. The
[lines](../../engine/src/render/ncf/text/lines.rs) depend on the letters, the
styles of their runs, the width, the direction and the fonts. The
[outline](../../engine/src/render/ncf/text/outlines.rs) depends on the glyphs,
the exact places where they stand and which fill covers each of them. Fonts are
still resolved, warnings reported and the current paint sampled for every
picture.

What the last picture used stays, up to a
[limit in bytes](../../engine/src/render/ncf/recent.rs). Everything else takes
no more than a MiB of lines and one of outlines, so a jump, an edit or another
film leaves little behind. A picture that needs more than the limit finds what
fits, and the rest is made anew each time. Weak references let the fonts go.
Kept texts and fitted brush strokes belong to
[describing](../../engine/src/render/ncf.rs), so painting never touches them. A
cold request, a new device or something that the graphics card refused drops
them.

A line goes on to the last place where the text can be divided and still fits.
To find it, the engine sets the text [up to one place after another](../../engine/src/render/ncf/text/shape.rs)
and stops at the first one that is too far. So the work grows with the length
of a text, and not faster. That is right only as long as no cut changes the
letters before it. Otherwise, and in text that runs from right to left, every
place is tried. The tables of a font are read once, and so are its rules for each
script. Which other font has a letter that this one lacks is found once for a
paragraph. Measure a long text in letters that its font lacks, too: people type
before they choose a font.

Keep the original union order on misses. Reordering even disjoint paths can
change edges. Compare the same paragraph after a color change, a new font
binding, a size or position change, an edit and a return seek. Check diagnostics
and rendered pixels against fresh draws. Check the actual shaped IDs for a miss
test. Different source letters can resolve to the same glyph. Reassess retention
when shaping or outline formation changes.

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
