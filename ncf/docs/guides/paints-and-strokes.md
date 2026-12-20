---
title: Draw with paints and strokes
description: Fill a shape with a still image, reuse its alpha as a mask, and reveal a stroke by distance.
referenceExample: signature-trim
---

A `shape` holds one geometry. Its contour can give a filled region, a stroke centerline, or both. Start with a rectangle, circle, or ellipse for a boxed primitive, a polyline for an open series of edges, or a `path` for SVG path commands and multiple subpaths. Use a `polygon` to close a point list. Put editable operand shapes inside `boolean` when the result should follow a union, intersection, subtraction, or exclusion. [Shapes and path data](../../spec/graphics.md#shapes) · [Boolean geometry](../../spec/graphics.md#boolean-geometry)

## Paint the interior or the edge

- Give the shape one `fill` with paints in the order you want them applied. Each `paint` contains one value, such as a solid color or a gradient. Put an opaque base first and translucent paint after it. A paint’s blend mode combines it with the existing paint stack or enclosing scope as applicable.
- Give the shape sibling `stroke` elements to trace the same contour at different widths. A wide stroke before a narrow stroke makes a casing with a center stripe. Set caps for the ends and joins for corners. Use centered alignment for open contours.

## Use an image as paint or as a mask

Open the [linked artwork scene](../../examples/linked-artwork/scene.nothing)
with [mark.svg](../../examples/linked-artwork/mark.svg) beside it. The same
paint appears twice.

```xml
<fill><paint><image href="./mark.svg"/></paint></fill>
```

At frame 0 the first rectangle shows the two circles in color. The second
uses the drawing's alpha to reveal two purple circles. The right edge
of the square clips the smaller one. At frame 12 the colored pair has
moved down 12 units and the purple pair stays in place. In a copy of the
SVG, change the small circle's `fill-opacity` from `.5` to `1`. Its
visible interior becomes opaque in both shapes.

The default `preserveAspectRatio="xMidYMid slice"` centers and crops the
image to cover the shape. Resolve `href` relative to the scene. Choose a
PNG, JPEG, static WebP, single-image GIF or self-contained static SVG.
To bend the artwork, give a [mesh](../reference/mesh.md) the same file
and keep its texture grid fixed. An SVG texture needs a `viewBox` or
explicit dimensions. [Paint rules](../../spec/graphics.md#paint) · [Compare a crop and a mesh](../../spec/still-images.md#use-the-same-artwork-twice)

## Reveal a signature across a pen lift

The [signature scene](../../conformance/signature-write-on.nothing) is a hand-authored Bézier path. One subpath forms the lettering and a second forms its underline. The stroke has round tips and turns. With its `trim` end animated from 0 to 1 over 96 frames at 24 fps, the path writes on over four seconds. Around frame 74 the first subpath is complete. The pen lifts to the underline’s start and the next visible ink appears there. Shorten the reveal by changing the last key’s frame from 96 to 48. The shape and traversal order stay the same.

### Predict the distance across disconnected subpaths

The [compound trim fixture](../../conformance/compound-trim.nothing) starts with a path `M8 10h48 M72 10h16`. The two drawn pieces measure 48 and 16 units, totaling 64. Each `M` positions the pen, with zero drawn distance. An animated `trim` on the stroke reveals a fraction of the total, using just the length of the drawn segments.

| Sample at 24 fps | Stroke end fraction | What paints |
| --- | --- | --- |
| Frame 4 | 0.5 | The first 32 units. The top stroke centerline reaches x = 40, before its round cap. |
| Frame 6 | 0.75 | All 48 units of the first line. The second line is still clear. On the middle row, the closing command finishes the fourth edge of the square. |
| Frame 8 | 1 | Both lines. The second line reaches x = 88, before its round cap. |

The bottom stroke uses a fixed trim window from 0.625 to 0.875. It paints eight units on either side of the pen lift as two separate pieces. To add a guide behind the reveal, add a wide untrimmed stroke before the animated stroke. Both keep reading the same path when you edit a segment. [Contour trim and distance](../../spec/contour-trim.md#directed-contour-and-distance) · [Conformance observations](../../conformance/README.md)

## Draw a stroke with a brush

Give a `stroke` one `brush` child to draw its contour with artwork from an SVG file or, at Level 2, the alpha of a PNG image. `type="stretch"` fits the whole artwork to the piece of contour the stroke's `trim` keeps, from the start of that piece to its end. The stroke's width sets how far the artwork reaches across the contour and the stroke's paint colors it. Caps and joins have no effect while the brush is there.

The [taper scene](../../conformance/brush-strokes/01-refit.nothing) stretches a triangle 100 long and 20 high along a line from x = 20 to x = 220, under a stroke 40 wide. Its trim end runs from 0.5 to 1 over ten frames.

| Sample at 24 fps | Piece the trim keeps | The mark at x = 110 |
| --- | --- | --- |
| Frame 0 | x 20 to 120 | 2 to either side of the line |
| Frame 5 | x 20 to 170 | 8 to either side |
| Frame 10 | x 20 to 220 | 11 to either side |

The point of the taper stays on the end of the piece at every frame. To uncover the finished taper instead, change only the brush type to `stretch-progressive`. At frame 0 the ink at x = 110 now extends 11 units on either side, just as at frame 10. A separate reveal shape is also possible in Nothing. The [masked taper](../../conformance/brush-strokes/masked/taper-matte.nothing) puts the moving trim on a plain stroke inside an alpha mask.

### Keep the grain still while the brush advances

In the [progressive comparison](../../examples/brush-strokes/progressive/progressive.nothing), the bottom row protects 168 units at the end of the artwork.

```xml
<brush type="stretch-progressive" href="./bristles.svg" slice="0 168"/>
```

At frame 46 the advancing edge follows the tips of the bristles. Remove `slice` to get the straight edge in the middle row. In both rows the dry gap stays at its frame 100 position. Change the type to `stretch` to refit the artwork as in the top row. [Progressive reveal](../../spec/brush-strokes.md#progressive-reveal)

### Place leaves along a path

The [willow trail](../../examples/brush-strokes/scatter/willow.nothing) uses `type="scatter"` with `spacing="96"` and `orient="auto"`. Each leaf follows the direction of the path. From frame 48 to 96 the trim start advances and the remaining leaves stay put. From frame 96 to 144 the brush's `phase` moves them forward by one spacing. Double the stroke width to grow each leaf in place. [Scattered copies](../../spec/brush-strokes.md#scattered-copies) · [Level 2 reader compatibility](../../spec/README.md#brush-compatibility)

### Prepare the artwork

For opaque ink, draw the artwork as filled `path` elements in an SVG file whose root has a `width` and `height` without units. The brush reads the region the paths fill and ignores their colors. A file that uses a transform, a stroked path, a shape element or a style is reported at the brush. [Artwork profile](../../spec/brush-strokes.md#the-artwork)

For soft ink, supply a PNG. The stroke paints the alpha of the image in its own colors. Compare the two rows of [overlapping tips](../../examples/brush-strokes/scatter/overlap.nothing) at frame 44. The top row uses `overlap="max"` to keep the strongest tone where copies meet. In the bottom row, overlapping copies build up by default.

Send the mark along another route by editing the geometry. Swap the artwork by changing `href`. Remove the `brush` element to get the plain stroke back with its caps and joins. [Brush strokes](../../spec/brush-strokes.md) · [Brush reference](../reference/brush.md) · [Brushed stroke observations](../../conformance/README.md#brushed-strokes)

For a still, [build a solid paint stack or gradient](./paint-stacks.md). To remove a region while keeping its source geometry editable, [cut a hole with a boolean](./cutouts.md).

<!-- ncf-example -->

![The lettering is complete. A separate ink stroke grows from left to right beneath it.](../media/signature-trim/84.webp)

**Frame 84 · Underline in progress**

[Complete .nothing scene](../../conformance/signature-write-on.nothing)

<!-- /ncf-example -->
