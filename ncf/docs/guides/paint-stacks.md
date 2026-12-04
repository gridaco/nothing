---
title: Build paint stacks and gradients
description: Control a contour's color spatially with a ramp or uniformly with layered paints.
referenceExample: paint-stack
---

Use a gradient when position within a geometry should determine the color. Use ordered paints when multiple color contributions should cover the same region. A `fill` has one ordered list of `paint` elements, each containing one paint value. Sibling strokes follow the same geometry after the fill. [Paint and stroke rules](../../spec/graphics.md#paint)

In the [runnable two-swatch scene](../../conformance/gradient-paint-stack.nothing), the outlined left swatch has a linear gradient in `userSpaceOnUse` units. Its ramp runs from navy at (24, 32) to teal at (80, 32), with endpoint colors covering the rest of the shape. The middle of the ramp is at x = 52. Change `x2` to 96 to move that midpoint to x = 60. The contour and dark outline keep their positions.

The right swatch layers translucent teal (`#4ABCC080`) over solid navy (`#193661FF`). At (144, 32) the combined color is approximately `#327991FF`. Reverse those two paints and that pixel becomes the opaque navy, since the navy now covers the teal.

For a ramp tied to the geometry’s size, use bounds-relative coordinates. Use a `stop` track to animate the color or position of one point on the ramp, or key drawable opacity to fade the entire assembled swatch. The preview used for these samples supports solid stacks and a single user-space linear or radial gradient. [Gradient units and stops](../../spec/graphics.md#paint) · [Stop animation](../../spec/animation.md#decision-on-animating-a-gradient-stop) · [Preview support](../../tools/ncf-preview/README.md#preview-coverage)

<!-- ncf-example -->

![The outlined swatch at the left transitions from navy to teal. The swatch at the right uses a translucent teal paint over solid navy.](../media/paint-stack/0.webp)

**Still · Ramp and paint stack**

[Complete .nothing scene](../../conformance/gradient-paint-stack.nothing)

<!-- /ncf-example -->
