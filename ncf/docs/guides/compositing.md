---
title: Choose a paint scope, mask, or filter
description: Control which pixels an operation reads and where its result can appear.
referenceExample: source-and-backdrop
---

Read siblings in drawing order, with later drawables painting over earlier ones. A group collects its children so a single transform, mask or opacity can affect their combined picture. A shape assembles its own fill and strokes with any attached drawables. Use a mask for coverage, a source filter for the drawable’s picture, and a backdrop filter for earlier painting behind it. [Compositing and coverage](../../spec/spatial.md#compositing-and-coverage)

| To control… | Put this on the drawable |
| --- | --- |
| The silhouette of a window | A `mask type="geometry"` with one source shape. The source’s geometry defines coverage, including holes. |
| A soft or brightness-dependent matte | An `alpha` mask for the source picture’s alpha, or a `luminance` mask for its alpha-weighted brightness. An opaque black source gives full coverage in an alpha mask and zero in a luminance mask. |
| The pixels made by the drawable itself | A `filter`. Its operations read in order, so a blur after a drop shadow sees the source and the shadow. |
| The picture already painted behind the drawable | A `backdrop-filter` containing one `blur`. A shape supplies its geometry as the effect’s aperture. A group or sequence needs an explicit mask. |

To keep a window fixed while its picture pans, mask the enclosing group and translate the child sequence. A mask refers to its owner regardless of its position among the owner’s children. Moving a drawable into the masked group changes its membership, so that drawable now passes through the same window. The [moving-card walkthrough](../../conformance/composition-card.md) shows the exact pixels that change when the progress line joins the masked group. [Mask source rules](../../spec/graphics.md#mask-on-a-shape)

## Blur the background and cast a separate shadow

In the [frosted panel](../../conformance/backdrop/panel.nothing), the vertical white stripe is painted first. The panel’s backdrop blur spreads light from that stripe under the panel, including into the formerly black pixel at (25, 14). The source drop shadow extends beyond the panel to (51, 16). The yellow stripe at (28, 14) stays sharp because it paints after the panel.

Set only the backdrop `sigma` from 3 to 0. The stripe edge under the tint becomes sharp and the red shadow at (51, 16) keeps the same value. Edit only the shadow’s `dx` to move it while the backdrop blur stays in place. [Backdrop replacement rule](../../spec/filters.md#backdrop-blur) · [Layer effect observations](../../conformance/README.md#layer-effects)

## Find the backdrop for a blend

A normal shape assembles its own source on transparency. An unfiltered pass-through group can expose the enclosing backdrop to its children, so Multiply can see earlier layers. A nonempty source filter creates an isolated source, even when its `blur` has sigma zero. The [source-filter case](../../conformance/blending/source-filter.nothing) puts a yellow Multiply mark over a blue plate in both scopes. On frame 0 the passing mark turns black at (20, 4), while the isolated mark is still yellow at (20, 20). Removing the isolated group’s blur operation gives it access to the enclosing plate again. [Drawable blending observations](../../conformance/README.md#drawable-blending)

<!-- ncf-example -->

![A sharp white stripe diffuses under the tinted panel. A thin red shadow extends to the panel’s right, and a yellow stripe paints sharply above the result.](../media/source-and-backdrop/0.webp)

**Frame 0 · Frosted panel**

[Complete .nothing scene](../../conformance/backdrop/panel.nothing)

<!-- /ncf-example -->
