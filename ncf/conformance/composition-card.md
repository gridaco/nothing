# Edit a moving card

Open [the card](../examples/composition-card.nothing) and seek to frame 24.
Both panels place [the same animated picture](../examples/card-picture.nothing).
Each window shows a moving stripe. The right picture has its own in-point
and pan. A centered caption and a two-stroke progress line sit below the
panels. The entire card scales and fades around (160, 100).

Both files use 24 fps. The source picture has a native extent of 180 × 72.
For text, bind PT Serif weights 400 and 700 to the [regular](../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf)
and [bold](../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf) faces. Coordinates
below refer to the 320 × 200 parent canvas unless marked local.

| Try this                                                                                                                    | Observe                                                                                                                                                                                                                                                                                                                             |
| --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Seek to frame 24 and sample the panel interiors away from the stripes. Change the final background key in the picture source to its starting color. | The left panel samples source frame 24 and shows RGB (84, 64, 72). The right samples frame 48 and shows (148, 88, 88). After the edit both show (20, 40, 56), with the same stripes, caption, and masks. |
| Seek to frames 12, 24, then 12 again.                                                                                       | At 12 the copy reads “Status READY.” The word's color is (64, 144, 176, 255) in byte units. The narrow stripe on the progress line ends at (76, 174), halfway along the 120-unit polyline. At 24 the copy reads “Status WAIT.” and both strokes reach (96, 134). Returning to 12 restores the earlier state.                        |
| At frame 24, slip just the right picture six frames. Change its `source-start` from `1s` to `1.25s`.                        | Its source time changes from 2 to 2.25 seconds. Its stripe's left edge moves from x = 272 to 278. The left stripe stays at x = 100. The right pan still contributes 4 units, the caption still reads “Status WAIT.”, and the aperture still spans x = 176 to 304. The edit changes one attribute in the parent file.                |
| Starting from the original, pan the right picture farther left. Change the final translation key from 4 to −4 (write `-4`). | At frame 24 its stripe moves from 272 to 264 while showing the same source frame. To reframe the panel instead, change the width of its mask rectangle from 128 to 88. The right edge of its window becomes x = 264 and hides the original stripe. Both operations work with a movie at the same native display extent.             |
| Replace the caption's frame-24 `WAIT` key with `HOLD`. Separately try setting the text's `inline-size` to 90.               | The first edit changes one word at that key. Its color track, bold face, and centered line anchor keep their owners. With the narrower width and the original copy, “Status” and “WAIT.” occupy separate lines at baselines 128 and 158. Both lines center at x = 160. The period still uses the surrounding fill and regular face. |
| Shorten the second stroke's final trim key from 1 to 0.5.                                                                   | At frame 24 its stripe ends at (76, 174). The 10-unit casing still covers the full bend. Editing the bend instead changes both strokes through their single polyline.                                                                                                                                                               |
| Seek to frames 0, 12, and 24. Set the final top-left radius key in the left mask to zero. | The top-left radius grows from 0 to 18 to 36 local units. The other three corners hold at 8. Editing the key keeps that corner square, with the same left-hand footage, pan, and right-hand window. |
| Seek to frames 24, 36, and 48. Then change the final `skew-x` key from −45 to 0. | The completed progress line leans right around y = 174. Its tip at y = 134 moves from x = 96 to about 112.57 and then 136. The bend stays at (96, 174). Editing that key leaves the tip at x = 96 throughout, with the same polyline and two strokes. |
| Seek to frame 60.                                                                                                           | The completed card has opacity 0.5 and scale (0.9, 0.9). Its pivot (160, 100) stays fixed. The top-left of the left window's bounding box moves from (16, 16) to (30.4, 24.4). A fully opaque stripe over its opaque panel contributes alpha 0.5 on the transparent canvas, including where they overlap.                                        |
| Widen the parent canvas to 400, then restore it and replace the source with a 360 × 72 picture.                             | Changing the canvas reveals additional space on the right. The authored windows, caption anchor and pivot keep their coordinates. A wider picture keeps its native scale and the windows keep their own extents. Automatic fitting on source replacement would require an additional layout rule.                                   |

To derive the slip sample, the stripe starts at source x = 60 and advances
24 units per second. At parent frame 24 the left edge is
`16 + 60 + 24 × 1 = 100`. On the right it is
`160 + 4 + 60 + 24 × 2 = 272`. A source slip changes only the time in
that last term. The [fixture check](check_composition.py) reads the authored
XML and checks sampled arithmetic and in-memory edits. Glyph shaping,
coverage, playback and an editor's actual patch on save have separate
expectations above.

The same placement rule applies to decoded footage. Slipping a movie
placement slips its soundtrack together with its picture. To keep an
independent sound bed fixed, an editor can place an audio source separately
and mute the picture placement's mix with `gain="0"`. The editor chooses
how it obtains the sound and caption timing. The format records their
sources and the authored timing. [Sequence semantics](../spec/sequences.md)
