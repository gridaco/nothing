---
title: Draw with paints and strokes
description: Choose geometry, paint its interior and contour, then reveal a stroke by distance.
referenceExample: signature-trim
---

A `shape` holds one geometry. Its contour can give a filled region, a stroke centerline, or both. Start with a rectangle, circle, or ellipse for a boxed primitive, a polyline for an open series of edges, or a `path` for SVG path commands and multiple subpaths. Use a `polygon` to close a point list. Put editable operand shapes inside `boolean` when the result should follow a union, intersection, subtraction, or exclusion. [Shapes and path data](../../spec/graphics.md#shapes) · [Boolean geometry](../../spec/graphics.md#boolean-geometry)

## Paint the interior or the edge

- Give the shape one `fill` with paints in the order you want them applied. Each `paint` contains one value, such as a solid color or a gradient. Put an opaque base first and translucent paint after it. A paint’s blend mode combines it with the existing paint stack or enclosing scope as applicable.
- Give the shape sibling `stroke` elements to trace the same contour at different widths. A wide stroke before a narrow stroke makes a casing with a center stripe. Set caps for the ends and joins for corners. Use centered alignment for open contours.
- Use a local image as a rectangle’s paint for still artwork. For example, `preserveAspectRatio="xMidYMid slice"` centers and covers the rectangle. Resolve `href` relative to the scene that declares it. [Paint and stroke rules](../../spec/graphics.md#paint) · [Runnable linked-artwork scene](../../examples/linked-artwork/scene.nothing)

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

For a still, [build a solid paint stack or gradient](./paint-stacks.md). To remove a region while keeping its source geometry editable, [cut a hole with a boolean](./cutouts.md).

<!-- ncf-example -->

![The lettering is complete. A separate ink stroke grows from left to right beneath it.](../media/signature-trim/84.webp)

**Frame 84 · Underline in progress**

[Complete .nothing scene](../../conformance/signature-write-on.nothing)

<!-- /ncf-example -->
