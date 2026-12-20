# Brushed strokes

One scene for each point that the [review of 2026-12-11](../../rfcs/artistic-strokes/README.md#the-review-of-2026-12-11) settled about [brushed strokes](../../spec/brush-strokes.md). Each is a complete scene beside one artwork file, written to be as short as its picture allows. The format owner approved the stretch rules for Level 1 by looking at these renders, on 2026-12-12.

| Scene | The point | Where to look |
| --- | --- | --- |
| [arrow.nothing](arrow.nothing) | Artwork is a box and its ink. | The small specimen at the top left shows [arrow.svg](assets/arrow.svg) as a picture, in the file's own blue, inside a hairline drawn on its box. The large arrow is the same file laid along a route by a brush, in the stroke's vermilion. The mark has the picture's silhouette and none of its color. |
| [chalk.nothing](chalk.nothing) | One brush serves a drawing that is redrawn at every pose. | Play frames 0 to 95. The bulb is redrawn on threes: four poses of 14 strokes, written as held keys on one path. All 56 marks come from [one file](assets/chalk.svg) that the scene names once. Every stroke, short or long, begins heavy and ends dry. |
| [check.nothing](check.nothing) | The corner rule. The artwork turns about the vertex. | The red hairline is a plain stroke on the same path, so it is the route, and it comes to a point. The outside of the ink at the corner is an arc about that point. The ink's round head and fine tail are [the strip's](assets/pointed-brush.svg) own ends: caps and joins do nothing here. |
| [curl.nothing](curl.nothing) | The fold rule. Folded artwork counts, and a place is covered once. | The route winds in to a radius of 2.2 under a stroke 84 wide, so in the head [the strip](assets/bristle-brush.svg) lies over itself six to eight deep. The head has no hole, and the disc behind it shows through the 70 percent ink in one even tone. |
| [write-on.nothing](write-on.nothing) | A trim refits the artwork. | Play frames 0 to 59 and stop on any frame from 4 to 32. The mark is whole, with [the strip's](assets/dry-brush.svg) wet head at its start and its dry tail at the moving tip. Nothing is uncovered, so there is never a flat cut. The [uncovered twin](../../rfcs/artistic-strokes/write-on-uncover.nothing) shows the other answer. |

## Level 2

These scenes show the first four rules of [Level 2](../../spec/README.md#level-2). The format owner approved them by looking at these renders, on 2026-12-12. Nothing and the standalone preview draw all four. For the two brush types approved on 2026-12-14, see [scattered copies](#scattered-copies) and [progressive reveal](#progressive-reveal).

| Scene | The rule | Where to look |
| --- | --- | --- |
| [wash.nothing](wash.nothing) | [Tonal artwork](../../spec/brush-strokes.md#tonal-artwork). A PNG image's alpha is a tone, and the stroke's paint colors it. | The specimen at the top left shows [wash.png](assets/wash.png) as a picture, in its own sepia. The mark is the stroke's indigo. It lands wet and dark at the lower left and dries into broken streaks at the right. Over the red disc the route crosses itself, and the two passes show the tone of one. At the top of the loop the route turns tighter than half its width, and the wash folds into a small knot. |
| [bamboo.nothing](bamboo.nothing) | [Width along a piece](../../spec/brush-strokes.md#width-along-a-piece). The stroke says how wide the mark is along each piece. | The specimen at the top left shows [streak-brush.svg](assets/streak-brush.svg) as a picture: a straight band of streaks with no taper of its own. The eleven leaves are one path under one stroke whose profile rises to full width three tenths along and falls to a point, so every leaf, long or short, takes the same shape at its own length. The gray culm takes the same file under a profile that flares at both ends of each segment, and the twigs and node marks take profiles of their own. |
| [bars.nothing](bars.nothing) | [Protected ends](../../spec/brush-strokes.md#protected-ends). The head and the tail of the artwork keep their proportions while its middle stretches. | Play frames 0 to 71. The specimen at the top left shows [flat-brush.svg](assets/flat-brush.svg) as a picture, with two vermilion hairlines at its slices, 70 units in from the start and 150 in from the end. The five bars run 900 to 200 long on one file with `slice="70 150"`, so every one lands on the same wet, blunt, slanted head by the axis and lifts on the same dry, broken tail with its few flicked hairs. Only the streaked middle stretches. At frame 0 each bar is a stub of its two ends alone, 132 long, and as each grows its tail rides at the moving end at full size. |
| [circled.nothing](circled.nothing) | [Closing a loop](../../spec/brush-strokes.md#closing-a-loop). A brushed trim that spans more than one lap runs on past its start, and its tail lies over its head. | Play frames 0 to 83. A vermilion ring circles a pin on a quiet map, drawn with [marker-ring.svg](assets/marker-ring.svg), a brush-pen strip that lands thin and dries into streaks. The trim starts at the upper left and its end sweeps to 1.15 laps. The ring closes at frame 26, and from there the dry tail runs on over the thin head, so the ring has no seam. Where it passes the path's own start, at the right, nothing marks the place. |

## Render one

Run these from the repository root. Nothing writes PNG frames, and the standalone preview writes one frame as SVG. To compare the Level 2 scenes, use frame 0 of `wash` and `bamboo`, frame 71 of `bars` and frame 83 of `circled`.

```sh
(cd runtime && just host-native)
runtime/target/debug/nothing render ncf/examples/brush-strokes/arrow.nothing --frames 0 --out /tmp/arrow
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/brush-strokes/arrow.nothing --frame 0 -o /tmp/arrow.svg
```

Nothing paints on the GPU by default, and `NOTHING_SKIA_GPU=0` before the command selects its CPU painter, which drew the pictures in the record. On these scenes the two differ at the edges of the ink, and by one level in the curl's translucent ink and in the wash's swatch. The GPU painter breaks streaks thinner than a pixel into dots, where the CPU painter fades them.

For a scene that moves, render its frames and encode them.

```sh
runtime/target/debug/nothing render ncf/examples/brush-strokes/chalk.nothing --frames "$(seq 0 95 | paste -sd, -)" --out /tmp/chalk
ffmpeg -framerate 24 -pattern_type glob -i '/tmp/chalk/*.png' -c:v libx264 -pix_fmt yuv420p /tmp/chalk.mp4
```

## The artwork

Every file under [assets/](assets/) is original work made for these examples and dedicated to the public domain under CC0-1.0. None derives from a film, a photograph or another artist's brush. `arrow.svg` is path data written by hand. Each other file is written by a script with a fixed seed, kept under the [record's tools](../../rfcs/artistic-strokes/tools/artwork/), that reproduces it byte for byte. The curl's route is written by a script too, and the last line below prints 1 when the scene carries it.

```sh
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/pointed_brush.py | cmp - ncf/examples/brush-strokes/assets/pointed-brush.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/chalk.py | cmp - ncf/examples/brush-strokes/assets/chalk.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/chalk_scene.py | cmp - ncf/examples/brush-strokes/chalk.nothing
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/dry_brush.py | cmp - ncf/examples/brush-strokes/assets/dry-brush.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/bristle_brush.py | cmp - ncf/examples/brush-strokes/assets/bristle-brush.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/wash.py | cmp - ncf/examples/brush-strokes/assets/wash.png
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/streak_brush.py | cmp - ncf/examples/brush-strokes/assets/streak-brush.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/flat_brush.py | cmp - ncf/examples/brush-strokes/assets/flat-brush.svg
python3 -I ncf/rfcs/artistic-strokes/tools/artwork/marker_ring.py | cmp - ncf/examples/brush-strokes/assets/marker-ring.svg
grep -c -F "$(python3 -I ncf/rfcs/artistic-strokes/tools/artwork/curl_route.py)" ncf/examples/brush-strokes/curl.nothing
```

## Scattered copies

[Willow](scatter/willow.nothing) uses one original CC0 [leaf](scatter/leaf.svg).
The end grows until frame 48. The start then advances to frame 96. Pick a leaf
near the right edge and watch it stay put until phase moves the whole row.
Change the last phase from 96 to −96 to reverse the motion. The brush uses
[`type="scatter"`](../../spec/brush-strokes.md#scattered-copies).

[Overlap](scatter/overlap.nothing) uses an original CC0-1.0 [textured tip](scatter/dab.png).
Its alpha is 128 at the center and fades to zero at the rim. Its red and blue
checks are ignored. Both rows use a single stroke with six fixed centers.
Between frames 8 and 44 width grows from 48 to 200. Compare one, two and
three copies from left to right. At frame 44 the top row keeps the largest
tone. The bottom row uses the default buildup. Change the first brush to
`overlap="accumulate"` to match the second. At frame 78 the group fades to
half opacity without changing how the marks overlap. [Rule](../../spec/brush-strokes.md#overlap-of-scattered-copies)

[Seeded variation](scatter/seeded.nothing) is an original CC0-1.0 study
using the same [willow leaf](scatter/leaf.svg) in three rows. Follow the
leftmost leaf in the top row as phase moves it 216 units, more than two
steps. It keeps its size and angle even as spacing grows from 96 to 120.
In the middle row, trimming hides leaves and brings them back unchanged.
At frame 112 the seed switches from 1701 to 1702, changing the pattern in
place. Frame 136 restores it. The bottom row adds size variation first,
then angle variation. At frame 140 all three rows match.

## Progressive reveal

[Progressive](progressive/progressive.nothing) uses the same original
CC0-1.0 [bristles](progressive/bristles.svg) on three lines. Only the
trim end moves. Pause at frame 46. The top row refits by default.
The other two use `type="stretch-progressive"`.
The middle row has a straight cut. The bottom row protects the last
168 units of artwork. Each bristle uncovers the part of the painting
it reaches. Compare the large dry gap with frame 100, where all three
lines match. [How the front advances](../../spec/brush-strokes.md#progressive-reveal)
