# Fixed-viewport rectangle exchange

Pair the existing [64 × 64 SVG input](../../fixtures/web-first/svg-group-blend-root-normal.svg)
with the [editable NCF counterpart](rectangle.nothing). The source SVG has one
rectangle and an explicit opaque fill. This case covers both directions of
conversion at the same viewport. [Document contract](../spec/README.md) ·
[SVG crosswalk](../docs/svg-crosswalk.md#first-milestone-a-filled-rectangle)

| Operation                                        | Observable result                                                                                                                                                                                                                                 |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Import the SVG                                   | The scene extent is 64 × 64. The rectangle has explicit top-left registration, upper-left corner (8, 8), width 40, height 40, and one solid fill with RGBA bytes CD 68 43 FF.                                                                                                                |
| Export the native counterpart                    | The SVG resolves to the same viewport, geometry and color, with no visible stroke. A fresh import gives the same editable rectangle. Attribute order, whitespace, and hexadecimal letter case may differ across formats.                          |
| Sample either at unit scale                      | Point (12, 12) is opaque copper. Points (4, 4) and (50, 20) are transparent. All probes are away from edges.                                                                                                                                      |
| Open and save the native counterpart             | The complete byte sequence matches the input, including the comment, single quotes, and final newline.                                                                                                                                            |
| Drag only the right edge four units to the right | Replace the two digits inside `width='40'` with `44`. Keep the scene dimensions, the nearby `height="40"`, the identical digits in the comment, and every other byte. After reopening, (50, 20) is copper. After export it is also copper in SVG. |
| Omit the scene's width alone                     | Diagnose the unpaired scene dimensions at the root. With both omitted, rendering the same picture requires a 64 × 64 viewport from the caller.                                                                                                    |

The SVG and NCF describe the same authored geometry. Across formats this
case checks semantics. Byte preservation applies to opening, editing, and
saving the NCF file in its own format.
