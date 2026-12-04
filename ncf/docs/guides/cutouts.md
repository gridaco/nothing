---
title: Cut geometry with booleans
description: Keep subtraction operands and text editable while cutting holes in a filled shape.
referenceExample: editable-cutout
---

Use `boolean type="subtraction"` as a shape’s geometry. Put the base region first and each cutter after it. The enclosing shape supplies the paint for the resulting region. The operands contribute their transformed closed geometry, so edits to their positions or contours update the hole. [Boolean operands and evaluation](../../spec/graphics.md#boolean-geometry)

In the [cutout scene](../../conformance/cutout.nothing), the left block subtracts a circle from a blue rectangle. Pixel (48, 32) is empty and pixel (8, 32) is blue. Edit the cutter’s `offset-x` from 48 to 64 to move the hole. Alternatively, swap the original operands. The result becomes empty because the rectangle removes the entire circle.

The right block uses the shaped outlines of `BOOK` as its cutter. The O counters stay blue while their strokes leave transparent holes. Change the text operand’s copy to `INK` to move the holes with the new outlines. In the supplied PT Serif Bold environment, (148, 30) changes from transparent to blue. The white horizontal rule at (148, 36) remains visible because it paints as a later shape. [Glyph geometry](../../spec/text.md#glyph-geometry) · [Cutout observations](../../conformance/README.md#reorder-or-reparent)

Use a [geometry mask](./compositing.md) when the same outline should control the visibility of a drawable’s complete picture, including multiple children, strokes or filters.

<!-- ncf-example -->

![A blue block has a circular hole. An adjacent blue card has holes in the shape of BOOK, crossed by a white rule painted later.](../media/editable-cutout/0.webp)

**Still · Circle and letter cutouts**

[Complete .nothing scene](../../conformance/cutout.nothing)

<!-- /ncf-example -->
