# Tonal brushes

A [stretch](../../../../ncf/spec/brush-strokes.md#tonal-artwork) has
three stages. Path and brush geometry determine the local fit. Fit,
pixel grid and artwork determine the tone. Current paints determine
composition. Measure each separately. Compare tones before another layer
can hide a difference.

## Geometry and fitting

Share measured contour runs between the footprint and the
[columns of tone](../../../engine/src/render/ncf/brush/strips.rs). Sample
each section boundary once, keeping stations in contour distance even when
a protected slice collapses. A plain stretch can keep its footprint and
finished columns between frames. Match the path after trim, fit scale,
width, profile, protected ends and artwork dimensions exactly.
[Layout limits](../../../engine/src/render/ncf/brush/layout.rs) bound entry
count and estimated CPU storage. A bounds query can read a matching
footprint at local fit precision. A miss follows the ordinary outline
path without displacing drawing entries.

The columns alone tell how many triangles they make and how far they
reach. Both are checked when a stroke is fitted, after the outline work
has been charged. A stroke that is refused isn't kept.
Scatter also needs the visible area to check its sample count. Evaluate
each required paint and blend mode in order, even for a mark that never
shows.

## Tone

The painter lays the tone of every mark on an image of its own before it
paints anything that shows it. There is one value for each pixel, read
once at the middle of the pixel. Reading artwork several times for a pixel
makes grain soft, so the passes that smooth edges never do it.

- [Strips](../../../engine/paint/wgpu/src/mark/strips.rs) of triangles
  carry stretched artwork. They share a row of corners across the stroke
  where they meet. Where parts of a mark cross, a blend keeps the
  strongest tone. Artwork goes on a little past its box, so that the
  footprint can cut it cleanly. A depth test lets that margin count only
  where no part of the mark itself lies.
- Scattered copies are [combined](../../../engine/paint/wgpu/src/mark.rs)
  at four points of each pixel. Copies that accumulate add up how dense
  they are, in whole steps that a 16-bit float always holds. A sum of
  small coverages loses light on cards that cut off instead of rounding.

The tone costs one image as large as what is seen of the mark, and the
triangles or copies on it. A mark on a tilted plane is laid once for each
[image of the plane](../spatial.md#planes-and-the-lens). Long marks with
many columns spend their time in fitting and in sending the triangles.
Many small copies spend it in the pixels that lie on top of each other.

## Composition

The footprint of a stretch is an outline like any other. It is cut into
triangles, and its edge is smoothed together with all other edges. A copy
ends at its own edge, so nothing cuts it once more. The inks read the tone
as their coverage and are piled up before the footprint cuts them.

## Verification

Run the [fits](../../../engine/src/render/ncf/brush/stretch.rs), the
[drawn scenes](../../../engine/src/render/ncf/brush/cases.rs) and the
painter's [own checks](../../../engine/paint/wgpu/src/paint/tests/marks.rs).
Compare strict renders at the same addresses, including first frame,
cuts and return seeks.

| Exercise | What must hold |
| --- | --- |
| Translate, scale, change profile or conic weight, replace PNG at equal size | Compare with fresh fits. Only geometry may survive a change of tone samples. |
| Zoom until a pixel is shorter than a unit, or evict the layout | Compare with fresh fits. The limits count again. |
| Crossings, corners, folds and partial reveals | `the_strongest_tone_stays_where_a_mark_crosses_itself`, `artwork_sweeps_around_a_corner_of_the_stroke` and the shared brush cases |
| Hundreds of faint copies | `many_faint_copies_add_up` compares every pixel with a plain product. |
| Several marks in one picture, at different places and sizes | `every_mark_keeps_its_own_tone` |
