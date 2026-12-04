---
title: What stays fixed when I rotate or resize?
description: Rotate a drawable or change its dimensions around a chosen point.
referenceExample: centered-rectangle
---

Set [`rotate` on the shape](../reference/transform.md#rotate) to turn its picture about the drawable’s pivot. Set [`width` on the rectangle](../reference/rect.md#width) to change its local geometry about the registration point. Both points start at the shape’s local origin in the [sampled rectangle scene](../../conformance/boxed-geometry/centered-rectangle.nothing).

## Keep the center fixed

The first shape’s translation places its local origin at (32, 24). Its rectangle uses the default center registration. The shape owns the rotation track and the rectangle owns a separate width track.

| Frame | Shape rotation | Local rectangle size | Painted footprint in scene coordinates |
| --- | --- | --- | --- |
| 0 | 0° | 12 × 8 | 12 × 8 |
| 4 | 90° clockwise | 12 × 8 | 8 × 12 |
| 8 | 90° clockwise | 20 × 8 | 8 × 20 |

The footprint stays centered at (32, 24). At frame 8 the 20-unit local X dimension appears vertical because the shape’s rotation applies after computing its local geometry.

## Keep the left edge mounted

Set [`anchor-u="0"`](../reference/registration.md#anchor-u) on the first rectangle and leave `anchor-v` at its default of 0.5. Its local left-edge midpoint now sits at the shape pivot, (32, 24) in the scene. At frame 8 the rotated rectangle extends downward from y = 24 to 44.

Set a [geometry offset](../reference/registration.md#offset-x) to move the registration point within the drawable. Set a [drawable pivot](../reference/transform.md#pivot-x) to move the rotation point. Use a group to transform several drawables together, or a locator to [keep a child mounted on the geometry](./attach-geometry.md). [Registration and offset](../../spec/boxed-geometry.md#size-registration-and-offset) · [Local-to-parent transforms](../../spec/spatial.md#local-to-parent)

<!-- ncf-example -->

![The rectangle turns 90° clockwise. Its painted extent is 8 × 12 and its center stays at (32, 24).](../media/centered-rectangle/4.webp)

**Frame 4 · Quarter turn**

[Complete .nothing scene](../../conformance/boxed-geometry/centered-rectangle.nothing)

<!-- /ncf-example -->
