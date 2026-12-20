# Brushing a stroke

A stroke may own one `brush`. The brush names a file of artwork with `href` and lays it along the contour in place of the stroke's band, caps and joins. The stroke keeps the rest of its meaning. Its `trim` selects the pieces of contour to draw, its `stroke-width` sets how far the artwork reaches across them, and its paint stack colors the result. Its position among the stroke's `trim` and `paint` children has no meaning.
[Stroke trimming](contour-trim.md) · [Cases](../conformance/brush-strokes/) · [Guide entry](../llms.txt) · [Decision record](../rfcs/artistic-strokes/README.md)

The required `type` determines what a moving trim does. A held key can switch between types while the trim's own keys keep running.

| `type` | What happens as the trim end advances | First level |
| --- | --- | --- |
| [`stretch`](#fitting-the-artwork) | Fit the complete artwork to each visible piece. Its tip follows the cut. | Level 1 |
| [`stretch-progressive`](#progressive-reveal) | Fit the artwork to each complete contour and reveal the selected interval. Its grain stays in place. | Level 2 |
| [`scatter`](#scattered-copies) | Reveal whole copies when the cut reaches their centers. | Level 2 |

**Status.** Level 1 includes `stretch` with opaque ink. Each point of the artwork is either inked or clear. The format owner approved them on 2026-12-12 from the [rendered examples](../examples/brush-strokes/README.md), with the names `brush`, `type`, `stretch` and `href` as written. Two readers implement them and the shared cases hold them.

[Tonal artwork](#tonal-artwork), read from a PNG image by its alpha, a [width profile](#width-along-a-piece), [protected ends](#protected-ends) and a brushed span that [closes a loop](#closing-a-loop) are part of Level 2. The format owner approved them on 2026-12-12 from four more rendered examples, with the names `stroke-profile-widths`, `stroke-profile-positions` and `slice` as written.

On 2026-12-14 the owner approved `stretch-progressive` and `scatter` for Level 2, including [measured boundaries](#measured-boundaries), [overlap](#overlap-of-scattered-copies) and [seeded variation](#seeded-variation). See [reader and metadata compatibility](README.md#brush-compatibility) before exchanging scenes. [Review of 2026-12-11](../rfcs/artistic-strokes/README.md#the-review-of-2026-12-11) · [Level 2](README.md#level-2)

## A taper that grows

```xml
<scene width="360" height="80" frame-rate="24">
  <shape>
    <line x1="20" y1="40" x2="220" y2="40"/>
    <stroke stroke-width="40">
      <trim start="0" end="0.5">
        <animate attributeName="end" fill="freeze">
          <key frame="0" value="0.5" ease="linear"/>
          <key frame="10" value="1"/>
        </animate>
      </trim>
      <brush type="stretch" href="./assets/taper.svg"/>
      <paint><solid color="#14120FFF"/></paint>
    </stroke>
  </shape>
</scene>
```

The artwork is a triangle in a box 100 long and 20 high.

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
  <path d="M0 0L100 10L0 20Z"/>
</svg>
```

The stroke is 40 wide, so the artwork's height of 20 covers 40 across the line. Its length of 100 covers whatever piece the trim keeps. A fraction `f` of the way along that piece, the mark reaches 20 × (1 − f) to either side of the line.

At frame 0 the trim keeps x 20 to 120 and the whole taper lies on it. At x = 110 the mark is 2 to a side. At frame 5 the piece ends at x = 170, and at x = 110 the mark is 8 to a side. At frame 10 the taper spans the line and is 11 to a side there. The point of the taper sits on the end of the piece at every frame. At Level 2, changing the type to `stretch-progressive` keeps the mark at x = 110 at its finished width throughout these frames. [Runnable case](../conformance/brush-strokes/01-refit.nothing)

| Change or sample | Expected result |
| --- | --- |
| Lengthen the line to `x2="320"`. | Every fraction now measures 300 units. Frame 0 keeps x 20 to 170 and draws the taper that frame 5 drew before. One value changes in the source. |
| Set `stroke-width="20"`. | The mark reaches 10 × (1 − f) to either side. Its length is unchanged. |
| Point `href` at artwork that inks its whole box. | The mark is a band 40 wide with square-cut ends over the same piece. |
| Remove the `brush`. | The stroke paints its ordinary band over the same piece, with its own caps and joins. |
| Add a second `stroke` with no trim and no brush. | It draws the whole line. The two strokes share the geometry and nothing else. |

**Uncovering a finished mark with a mask.** To reveal a mark without refitting it, leave the brushed stroke untrimmed and move the trim to a plain stroke inside an alpha [mask](graphics.md#mask-on-a-shape) on the same shape. Give the mask's stroke the same contour and at least the width of the mark. At frame 0 of that arrangement the mark at x = 110 is already 11 to a side, and nothing shows past x = 120. [Masked taper](../conformance/brush-strokes/masked/taper-matte.nothing)

## Pieces

For `stretch`, fit a separate copy to each piece. A piece is an open run of contour with a start and an end, in the [direction a trim measures](contour-trim.md#directed-contour-and-distance).

- With no trim, each contour of the geometry is one piece. A path gives one piece for each subpath.
- With a trim, the pieces are the parts of each contour inside the selected interval. Each contour gives at most one piece. [Compound trim](contour-trim.md#paths-with-several-subpaths)
- A closed contour kept whole is one lap. It begins and ends at the contour's own start. On a single closed contour whose trim spans one lap, it begins at the fractional part of `start`, so `start="0.25" end="1.25"` begins a quarter of the way round. At Level 2 a longer span [runs on past its start](#closing-a-loop).
- A shorter interval that crosses the seam of a closed contour is one piece. The seam is a corner inside it.
- The two ends of a piece are never joined. A lap's two ends share a point and remain two ends.
- A piece of zero length marks nothing.

Only the trim interval divides a contour. A corner does not end a piece. The Level 2 types `stretch-progressive` and `scatter` use the same contour distances but keep the original fit or centers across cuts.

For example, the path `M20 30H120M20 90H220` has contours of 100 and 200 units. With `<trim start="0.25" end="0.75"/>` the interval runs from 75 to 225 of the total. It keeps the last 25 units of the first contour and the first 125 of the second. Each of the two pieces carries its own whole copy of the artwork. [Pieces case](../conformance/brush-strokes/06-pieces.nothing)

## Fitting the artwork

`type="stretch"` maps the whole artwork onto each piece. Let the artwork box be `w` long and `h` high, the piece `L` long, and the stroke's sampled width `W`.

```text
artwork (x, y)  →  P(s) + (y − h/2) × (W/h) × N(s)      with s = L × x/w
```

`P(s)` is the point at distance `s` from the start of the piece, measured by arc length. `N(s)` is the unit normal there: the direction of travel turned a quarter turn clockwise on the canvas, from +x toward +y. It points to the right of travel.

- The artwork's left edge lands on the start of the piece and its right edge on the end.
- Its top edge lies `W/2` to the left of travel and its bottom edge `W/2` to the right. Its middle line `y = h/2` lies on the contour.
- The scale along the piece is `L/w` and the scale across it is `W/h`. They are independent. A long piece stretches the artwork without thickening it.
- On a straight piece along +x with `L = w` and `W = h`, the mark is the artwork.

**Coverage is the image of the [ink](#the-artwork).** A point is covered when some inked point of the artwork maps to it. Coverage is a set. Where the map lands two parts of the artwork on one place, that place is covered once.

**Tight bends.** Where the contour bends with a radius smaller than `W/2`, artwork on the inside of the bend maps past the center of the bend and lands on its far side. It counts like any other part of the image. On a circle of radius 20 under a stroke 100 wide, artwork that inks its whole box covers the whole disc of radius 70. A rail that maps 25 to 50 toward the center lands 5 to 30 beyond it, as a ring. [Fold case](../conformance/brush-strokes/03-fold.nothing)

**Corners.** At a corner the direction of travel jumps. The column of artwork at that distance, the artwork points that map onto the normal there, turns about the vertex from the arriving normal to the leaving normal, through the smaller turn, and covers everything it passes over. A corner is the limit of a round bend, so a corner radius that animates to zero leaves no jump in the mark. Where the contour doubles straight back, the two normals are opposite. The column then makes a half turn clockwise: the artwork's right side passes behind the vertex and its left side ahead of it. [Corner case](../conformance/brush-strokes/02-corner.nothing) · [Reversal case](../conformance/brush-strokes/10-reversal.nothing)

**A full box is a plain band.** Artwork that inks its whole box marks exactly what a straight segment `W` long sweeps as its midpoint travels the piece, held square to the direction of travel and turned about each corner. That is the stroke of the piece with square-cut ends and round outer corners, filled through every tight bend. Derive it from the sweep. A renderer's own stroker can leave the inside of a tight bend open.

### Progressive reveal

**Level 2, ratified on 2026-12-14.** For `type="stretch-progressive"` fit the artwork, its [slices](#protected-ends) and the [width profile](#width-along-a-piece) to each complete contour. Trim selects distances in that fit. Changes to the route, width, profile or slices still change the fit. To refit the whole artwork to each visible piece, keep `type="stretch"`. [#185, item 2](https://github.com/gridaco/nothing/issues/185) · [Reader compatibility](README.md#brush-compatibility)

```xml
<stroke stroke-width="60">
  <trim start="0" end="0.6"/>
  <brush type="stretch-progressive" href="./assets/bristles.svg" slice="0 20"/>
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

Animate `end` to draw on. Increase `start` to erase the beginning with a straight cut. The surviving grain keeps its place. The front follows the authored direction even when playing backwards. A short selection clips the reveal. Every sample is independent. A complete contour gives the ordinary untrimmed painting.

- **Straight cut.** Without a positive end slice, stop at the selected end. This includes a protected start alone, such as `slice="10 0"`.
- **Bristle reveal.** With a positive end slice, the ink in that slice determines how far each row reaches. A bristle ending three units short of the artwork's edge trails the cut by three units at the fitted end scale. It can uncover ink already in the finished strip. Paper gaps stay clear, even when the original tip was solid there. A single `slice` value protects both ends.
- **Which pass.** Select along the route before combining coverage. A later pass through a [crossing](../conformance/brush-strokes/19-progressive-crossing.nothing) cannot show through a gap in the first pass until the trim reaches it. A mask applied to the combined mark can admit both.
- **Which contour.** For a [compound path](../conformance/brush-strokes/18-progressive-paths.nothing) measure trim over the total drawn length and intersect it with each contour. A pen lift starts a new fit. A closed contour retains its authored start. A positive interval on a single closed contour must satisfy `0 ≤ start < end ≤ 1`. For a shifted seam or [extra laps](#closing-a-loop), use `type="stretch"`. An empty interval stays empty.

**SVG.** In the [resolved ink](#the-svg-profile) let `w` be the artwork width, `b` the protected end length and `s` its fitted scale along the full contour, including any compression. For each row take the rightmost ink coordinate `x` within that end. Use `w − b` if that part of the row is empty. With local end distance `E`, retain only ink whose fitted distance lies between the local start and `E − (w − x) × s`. The trailing distance is at most `b × s`. A [cut that meets a corner](../conformance/brush-strokes/22-progressive-corners.nothing) uses the side inside the interval. A corner strictly inside it retains its sweep.

**PNG.** Apply the same limits at each opacity level. For each row form the running maximum of original alpha from right to left. At a texel center with fitted distance `d`, let `r = E − d`. Keep the original alpha when `r ≥ b × s`. Otherwise cap it by the running maximum at `w − r/s`, interpolated linearly between pixel centers, clamped at the edges and rounded to the nearest byte (ties up). Use the smaller alpha so a half-opaque tip can reveal half-opaque ink at its full strength. Sample the limited texture with the usual [tonal rules](#tonal-artwork) and clip its sweep to the exact interval. A later visit cannot add tone before its turn. [Soft end](../conformance/brush-strokes/tonal/10-progressive.nothing) · [Tonal crossing](../conformance/brush-strokes/tonal/11-progressive-crossing.nothing)

In the [editable comparison](../examples/brush-strokes/progressive/progressive.nothing) only `trim.end` changes. At frame 46 the first row squeezes the gap toward the start. The lower two rows keep it in the same place as at frame 100. The last row also shows the bristles at the moving end.

## Scattered copies

**Level 2, ratified on 2026-12-14.** Use `type="scatter"` with positive `spacing` to place copies of one artwork file. On 2026-12-13 the format owner chose fixed local spacing, a separate animatable phase, two ways of combining translucent copies and variation that travels with each copy. Automatic end fitting remains deferred. [#184](https://github.com/gridaco/nothing/issues/184)

The original contour determines where each whole copy sits and which way it faces. Trim selects the visible centers. A surviving mark stays in place as either cut moves, even at a corner. After applying the [boundary tolerance](#measured-boundaries), a center outside the interval contributes nothing, even if part of its artwork would cross the cut. An empty interval has no copies.

In the [willow example](../examples/brush-strokes/scatter/willow.nothing) the trail grows for 48 frames. The first leaves then disappear while the others stay still. At frame 96 both cuts stop. The surviving leaves start moving along the route.

```xml
<brush type="scatter" href="./leaf.svg" spacing="96" orient="auto" phase="0">
  <animate attributeName="phase" fill="freeze">
    <key frame="96" value="0" ease="linear"/>
    <key frame="144" value="96"/>
  </animate>
</brush>
```

### Placement and orientation

- Sample the finite signed scalar `phase`, default 0, on the stroke's clock. Positive values move in the authored direction. Use the ordinary scalar interpolation rules before reducing phase modulo the positive spacing. A linear key from 0 to 96 therefore travels one complete spacing. It has displaced the row by 48 at frame 120.
- `spacing` is a positive distance between centers in the original contour's local units. Author `spacing` on the brush whenever its base or sampled type is `scatter`. A width change scales the artwork about each center without changing their positions or count. An author can key spacing independently, or key both together to preserve their ratio. [Width and spacing](../conformance/brush-strokes/14-scatter-spacing.nothing)
- With local spacing `s` and sampled phase `p`, the candidate centers have arc lengths `p + k × s` for integer `k` on the original contour. Each subpath has its own zero. A compound trim counts total drawn length across the pen lifts, then selects centers on each subpath. [Phase](../conformance/brush-strokes/12-phase.nothing) · [Compound route](../conformance/brush-strokes/13-scatter-pieces.nothing)
- At a turn, `orient="auto"` follows the original outgoing tangent. At the physical end of an open contour it uses the incoming tangent. A closed seam has only one center. Moving a full-lap window does not rotate the row. A wrapped window keeps the union of its two ranges. [Facing](../conformance/brush-strokes/09-facing.nothing) · [Lap](../conformance/brush-strokes/10-scatter-lap.nothing)
- Keep whole marks whose centers land on either boundary. Keep the selected spacing even if the last center falls short of the end. Do not redistribute the centers to fill the remaining gap. [End fitting decision](../rfcs/artistic-strokes/README.md#automatic-end-fitting). Use the [measured boundary rules](#measured-boundaries) below. Nothing and the standalone preview limit a contour to 65,536 selected copies. [Placement calculation](../shared/scatter.rs)
- Center each artwork box at its selected position. Scale both dimensions by the stroke width divided by the artwork height. Keep the box upright for `orient="none"` (the default) or rotate it about its center for `auto`. Ignore `slice` on scattered copies. A width profile still requires a stretch brush.

### Measured boundaries

Compare measured distances in local units. Use the same
original path at every magnification. A copy exactly on a corner follows
the outgoing tangent. A [rounding error in a coordinate](../conformance/brush-strokes/21-scatter-coordinates.nothing) must not turn it
onto another leg. [Checks](../conformance/brush-strokes/20-scatter-boundaries.nothing)

- For positive contour length `L` and spacing `s`, let `e = 0.00001 × min(L, s)`.
  A center within `e` of either cut counts as on that cut. Leave its position
  and facing on the original route. A center just beyond an open physical
  end by at most `e` sits at that end. Empty selections stay empty.
- On a closed contour, measure nearness across the seam in both directions.
  Expand a nonempty interval by `e` at each end before splitting it at the
  seam. If the expanded span covers a lap, keep the whole row. Count each
  slot at most once, including when multiple laps visit it. The tolerance
  selects centers without moving them.
- A compound cut within `e` of an internal pen lift does not by itself
  expose a new contour. Measure the tolerance on the contour whose
  overlap is in question. For a complete trim each contour remains whole.
- A closed contour owns its start and excludes its far end. When the
  measured perimeter is within `e` of a positive whole number of spacings,
  keep exactly that many consecutive slots starting at the first nonnegative
  center, before selecting by trim. If the last slot runs slightly beyond the
  measured perimeter, place it at the seam with its own signed index.
  For example, four equally spaced marks on a ring remain four
  even just before the first mark reaches the seam. Otherwise discard a
  candidate at or within `e` of the far end from below, or beyond it.
  This rule never rescales spacing. The arithmetic tolerance for a sampled
  [phase period](#seeded-variation) is separate.

For example, with length 1,000,000 and spacing 10, the tolerance is 0.0001
local units. Using the total length alone would allow a whole extra step.
On a 200-unit line with spacing 100, a cut at 99.9994 retains the center
at 100. A cut at 99.998 leaves it out.

On a 400-unit ring with spacing 100, `e` is 0.001. The interval from
300 to 399.9994 selects the centers at 300 and 0. With phase −0.0001,
the interval from 0 to 1 selects the center at 399.9999. In both examples
the tolerance reaches across the seam. [Seam cases](../conformance/brush-strokes/20-scatter-boundaries.expect)

### Overlap of scattered copies

A scattered copy supplies a coverage between 0 and 1. Filled SVG ink contributes 1 inside the ink and 0 outside it. A PNG supplies its [interpolated alpha](#tonal-artwork) at the point in the copy's box. Its RGB channels do not contribute. Start with zero coverage at each point. For each distinct selected copy, combine its coverage `b` with the coverage `a` already there.

| `overlap` on the brush | New coverage | Two half-opaque copies | Three |
| --- | --- | ---: | ---: |
| `accumulate` (default) | `a + (1 − a) × b` | 75% | 87.5% |
| `max` | `max(a, b)` | 50% | 50% |

Count each selected center once even where a trim revisits it. Distinct centers on different subpaths can land on the same point. Both count. With binary coverage the two rules agree. Combine coverage before rounding to output pixels. No earlier frame contributes.

Apply the assembled stroke paint once through the result. With two half-opaque copies and half-opaque paint the resulting alpha is 37.5% for `accumulate` and 25% for `max`. Shape opacity still applies to the finished appearance. [Edit the two rows](../examples/brush-strokes/scatter/overlap.nothing) · [Overlap cases](../conformance/brush-strokes/tonal/08-overlap.nothing)

An `overlap` key holds its value. When the type samples to `scatter`, diagnose an unknown sampled value at the brush, including on SVG artwork. With either stretch type, `overlap` has no effect. A stretched mark keeps the largest tone where it folds or crosses itself.

### Seeded variation

In the [willow study](../examples/brush-strokes/scatter/seeded.nothing), follow one leaf as it moves past the next leaf's starting point. Its size and angle travel with it. The other rows show a trim, a deliberate change of seed and the two amounts animated separately.

```xml
<brush type="scatter" href="./leaf.svg" spacing="96"
       seed="1701" size-variation="0.35" angle-variation="66"/>
```

- `seed` takes one or more ASCII decimal digits representing 0 through 4294967295. Use held keys to switch arrangements.
- `size-variation` takes a fraction from 0 to 1. At 0.35 each copy scales uniformly about its center by up to 35% either way. A copy of zero size contributes no ink.
- `angle-variation` takes a nonnegative number of degrees. At 66 each copy turns by up to 66° either way about its center, relative to the facing set by `orient`. Positive angles turn clockwise.

All three default to zero. Both amounts take scalar keys. With both at zero, every seed gives the same uniform row. The amounts have independent draws. Neither affects placement, selection, overlap policy or stroke paint. These settings accept the same values on either stretch type and have no effect there.

**Copy identity.** Use the signed integer `k` in `distance = phase + k × spacing` before reducing phase by whole periods. Number positive-length subpaths from zero in drawing order before applying trim. A hidden subpath still counts. Changing the order or collapsing a subpath to zero length can change later draws. The frame number, trim, length, stroke width and number of visible copies never enter the draw.

With spacing 96, copy 6 moves from 576 to 672 as phase goes from 0 to 96. Copy −1 enters at zero. The positions repeat after one period, but the picture can change. A closed seam uses the copy at zero when a copy also lands at the far end. It does not recycle the outgoing copy's variation. For an exact return, restore the original phase, spacing and other inputs. [Signed travel](../conformance/brush-strokes/15-seeded-travel.nothing) · [Independent controls](../conformance/brush-strokes/16-seed-controls.nothing) · [PNG copies](../conformance/brush-strokes/tonal/09-seeded.nothing)

**Draws.** The following generator, input order and channel numbers are part of the Level 2 contract. A reader must reproduce the same draws when reopening or seeking a scene. For each copy start with a 32-bit word of zero. Feed the seed, subpath number, low 32 bits of `k` and high 32 bits of `k` to `mix` in that order. Use the 64-bit two's complement representation of `k`. The result is `key`. All additions and multiplications in `mix` wrap modulo 2³². Shifts fill with zero.

```text
mix(state, word)
    x = (state XOR word) + 0x9e3779b9
    x = (x XOR (x >> 16)) × 0x85ebca6b
    x = (x XOR (x >> 13)) × 0xc2b2ae35
    return x XOR (x >> 16)

draw(channel) = mix(key, channel) / 2147483648 − 1
rotation = angle-variation × draw(0)
scale = 1 + size-variation × draw(1)
```

Read each result of `mix` as unsigned. Each draw lies in [−1, 1). The rotation is in degrees, modulo a full turn. For seed 1701, subpath 0 and copy 6, the example turns the leaf about 61.22° and scales it by about 1.12. Use these [test vectors](../shared/scatter.rs) to check the two channel words before conversion.

| Seed | Subpath | Signed copy `k` | Angle word `mix(key, 0)` | Size word `mix(key, 1)` |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 0 | 2175549128 | 2579251332 |
| 1701 | 0 | −1 | 1138572965 | 3966688248 |
| 1701 | 0 | 0 | 4213638128 | 1420230709 |
| 1701 | 0 | 6 | 4139517408 | 2891547278 |
| 1701 | 0 | 4294967296 | 667388800 | 1348794039 |
| 1701 | 1 | 0 | 3258427559 | 3381279673 |

With either amount nonzero require `abs(phase / spacing) < 2⁵¹` to recover a reliable signed index. Uniform rows do not need this quotient. For all copies treat a sampled phase within `min(10⁻¹² × max(abs(phase), spacing), 10⁻⁹ × spacing)` of a whole period as landing on that period. This guards against losing a copy to interpolation error at the start of the contour.

## Width along a piece

**Level 2, ratified on 2026-12-12.** Nothing and the standalone preview pass the [cases](../conformance/brush-strokes/profile/). [The bamboo](../examples/brush-strokes/bamboo.nothing)

A width profile varies the width along each fitted piece. Use the trimmed piece for `stretch` and the complete contour for `stretch-progressive`. `stroke-profile-widths` lists widths as multiples of the sampled `stroke-width`. `stroke-profile-positions` gives the fraction of the piece's length at which each width applies.

```xml
<stroke stroke-width="40" stroke-profile-widths="0 1 0.5">
  <brush type="stretch" href="./assets/box.svg"/>
  <paint><solid color="#14120FFF"/></paint>
</stroke>
```

On a line from (20, 40) to (220, 40), with artwork that inks its whole box, the three widths sit at 0, 0.5 and 1 of the piece. The mark is 0 wide at x = 20, 40 wide at x = 120 and 20 wide at x = 220, and it changes linearly between them. [Taper case](../conformance/brush-strokes/profile/01-taper.nothing)

The profile is a function `p` of the fraction `f` of the piece, and the fit uses it at each distance.

```text
artwork (x, y)  →  P(s) + (y − h/2) × (W × p(s/L) / h) × N(s)      with s = L × x/w
```

- `p` is linear between positions. Before the first position it is the first width and after the last it is the last. Where two positions are equal, `p` steps there from the earlier width to the later one.
- Without positions the widths are spaced evenly from 0 to 1. A single width holds along the whole piece.
- The scale along the piece does not change. Only the reach across it does.
- The profile is fitted to each piece, as the artwork is. Each contour starts a new profile. With `stretch` a trim refits the profile to the piece it keeps, so its taper follows the end of a growing mark. With `stretch-progressive` the taper stays at the authored end.
- At a corner the artwork column turns about the vertex at the width there. Artwork folds where the contour bends with a radius smaller than half the width there. [Corner case](../conformance/brush-strokes/profile/02-corner.nothing)
- A width of 0 marks nothing. Tonal artwork keeps its tones, and the profile changes only where they land. [Tone case](../conformance/brush-strokes/profile/03-tone.nothing)

Widths are one or more nonnegative numbers, and positions are numbers from 0 to 1 in order, one for each width. Both are lists separated by whitespace and take held keys. [Held profile case](../conformance/brush-strokes/profile/04-held.nothing)

Diagnose a profile on a stroke without a brush or with a sampled type of `scatter`. A band whose width varies needs rules for its caps and joins. [Profile diagnostics](../conformance/brush-strokes/profile/05-diagnostics.nothing)

## Protected ends

**Level 2, ratified on 2026-12-12.** Nothing and the standalone preview pass the [cases](../conformance/brush-strokes/slice/). [The bars](../examples/brush-strokes/bars.nothing)

A brush mark often has a head and a tail whose shape matters, such as the blunt start of a flat brush or the point of an arrow, and a middle that can stretch. `slice` on the brush names the two ends as lengths of artwork, measured in from the start and the end of the box.

```xml
<brush type="stretch" href="./assets/ends.svg" slice="10 10"/>
```

This artwork is 100 × 20: a head 10 long that fills the box, a rail 4 high, and a tail 10 long and 12 high. Under a stroke 40 wide on a line from (20, 40) to (320, 40), the head covers x 20 to 40 at full height and the tail covers x 300 to 320, 12 to a side. The rail stretches over the 260 units between them. Without the slices the head would cover 30. [Ends case](../conformance/brush-strokes/slice/01-ends.nothing)

- The head is the artwork from x = 0 to the first slice, and the tail runs from `w` less the second slice to `w`. One value slices both ends alike, and 0 protects nothing.
- Each end keeps the artwork's proportions at the stroke width: one unit of artwork spans `W/h` along the piece, as it does across it. A width profile changes only the reach across, so the length of an end follows `stroke-width`. [Profile case](../conformance/brush-strokes/slice/05-profile.nothing)
- The middle stretches to fill what is left.
- Where a piece is shorter than both ends together, both shrink by one factor until they meet, and the middle has no length. The reach across does not change. [Short piece case](../conformance/brush-strokes/slice/02-short.nothing)

With slices `a` and `b` the map along the piece becomes:

```text
k = min(W/h, L/(a + b))
s = k × x                                              for x ≤ a
s = k × a + (x − a) × (L − k × (a + b)) / (w − a − b)    for a ≤ x ≤ w − b
s = L − k × (w − x)                                    for x ≥ w − b
```

With both slices 0 it is the plain map, `s = L × x/w`. The rules for pieces, corners, folds and tones read this map in place of the plain one. With `stretch` a trim refits it, so the ends keep their length on a mark that grows. With `stretch-progressive` use the entire contour length and apply [the reveal](#progressive-reveal) in that fit. Scatter ignores slices. Slices of tonal artwork are counted in pixels. [Trim case](../conformance/brush-strokes/slice/03-trim.nothing) · [Tone case](../conformance/brush-strokes/slice/04-tone.nothing)

`slice` lists one or two nonnegative numbers in the artwork's units, separated by whitespace, and takes held keys. Diagnose a malformed list at its source. For either stretch type, diagnose slices that leave no artwork between them, since something has to stretch. [Slice diagnostics](../conformance/brush-strokes/slice/06-diagnostics.nothing)

## Closing a loop

**Level 2, ratified on 2026-12-12.** Nothing and the standalone preview pass the [cases](../conformance/brush-strokes/loop/). It adds no name. It narrowed a Level 1 rule, under which a brushed span of more than one lap drew one lap. [The circled spot](../examples/brush-strokes/circled.nothing)

This section applies to `type="stretch"`. [Progressive reveal](#progressive-reveal) stays within the authored lap. [Scattered copies](#scattered-copies) keep one mark per selected center.

A hand that paints a ring seldom lifts the brush where it landed. It runs on past its start, and the tail lies over the head. A trim that spans more than one lap already says how far the brush runs.

```xml
<shape translate-x="100" translate-y="100">
  <circle r="50"/>
  <stroke stroke-width="20">
    <trim start="0" end="1.25"/>
    <brush type="stretch" href="./assets/rise.svg"/>
    <paint><solid color="#14120FFF"/></paint>
  </stroke>
</shape>
```

`rise.svg` is 100 × 20 and rises from a point at its start to its full height at its end, so f of the way along a piece the mark reaches 10 f to either side. The circle has radius 50 about (100, 100), and its contour starts at (150, 100) and runs clockwise. The piece goes once round and on for a quarter lap, to (100, 150). 45 degrees round, the head is a tenth of the way along and reaches 1 to either side, and the tail passes over it nine tenths along and reaches 9. With `end="1"` the mark there reaches 1.25 alone. [Overlap case](../conformance/brush-strokes/loop/01-overlap.nothing)

Only a single closed contour takes trim positions outside 0 to 1, so only it can span more than one lap. For `stretch` such a trim gives one piece.

- The piece begins at the fractional part of `start` and runs on for `end − start` laps. The artwork is fitted to its whole length, as on any piece.
- Where the piece passes the contour's own start it runs on through it. A corner there is a corner inside the piece, and the artwork column turns about it. [Seam case](../conformance/brush-strokes/loop/02-seam.nothing)
- Its passes are parts of one mark. Ink where they overlap is laid once, and tonal artwork there takes the largest tone. [Tone case](../conformance/brush-strokes/loop/03-tone.nothing)
- A trim that grows past one lap refits the artwork at each sample, so the tail runs on over the head as the ring closes. [Growing case](../conformance/brush-strokes/loop/04-grow.nothing)

A span of exactly one lap is the lap of [Pieces](#pieces), with its two ends side by side. A plain stroke still paints its closed band once for a span of one lap or more, as [stroke trimming](contour-trim.md#coverage) says. A reader may limit the laps of one piece and reports a span beyond its limit at the trim. Nothing and the standalone preview each allow 64.

## The artwork

Artwork is a box and its ink. The box is a rectangle `w` long and `h` high, with (0, 0) at its top left, x along its length and y across it. The ink is a set of points of the box: the points that mark. Every rule in this chapter reads the box and the ink and nothing else. Two artworks with the same box and the same ink draw the same mark, whatever files they came from.

The ink has no color. It says where the mark is, and the stroke's paint says what color it is. [The arrow](../examples/brush-strokes/arrow.nothing) shows one file as a picture in its own color and as a brush in the stroke's.

`href` names the artwork file relative to the document that declares the brush. It is a resource reference and stays static. [Property types](animation.md#property-types-and-exceptions)

A file type is accepted by a rule that says how a file of that type gives a box and an ink. Level 1 accepts one type, an SVG document in a narrow profile. Level 2 accepts a second, a [PNG image read by its alpha](#tonal-artwork). A wider SVG profile and artwork authored in the scene remain [open item 6](#outside-this-chapter). Accepting a type adds a reading rule here and changes no other rule.

### The SVG profile

The profile is chosen so that the ink is exact at every scale and is the silhouette an SVG viewer shows for opaque fills.

- The root is `svg` in the SVG namespace. Its `width` and `height` are positive numbers without units. They give the artwork box, with (0, 0) at its top left. A `viewBox`, when present, equals `0 0 width height`.
- The ink is the union of the filled interiors of the file's `path` elements. A path sits directly in the root or inside `g` groups, to any depth. There is no depth limit in the file grammar. Report a reader work limit at the brush instead of dropping a subtree.
- Each path fills under its `fill-rule`, `nonzero` by default, with open subpaths closed. [Path interiors](graphics.md#path-data)
- `fill`, `fill-rule` and `stroke` are read as attributes, on the path or inherited from its groups and the root. `fill="none"` gives a path no ink. Any other fill is ink.
- Ink outside the box is not used.
- `title`, `desc` and `metadata` elements are skipped with their contents.

Diagnose artwork outside the profile at the brush. Each of these would make a viewer show something other than the plain filled paths.

- A document that is not well-formed XML, or that carries a DTD or a processing instruction
- A missing `width` or `height`, a value with a unit, or a `viewBox` that scales or moves the box
- Any other element, including `defs`, `rect`, `circle`, `use`, `text`, `image`, `style`, a nested `svg` and elements of other namespaces
- `transform`, `style`, `clip-path`, `mask`, `filter`, `display` or `visibility` on any element
- `opacity` or `fill-opacity` whose value is anything but a number of 1 or more
- A `fill` that names a paint server with `url(…)`, or a `fill-rule` other than `nonzero` and `evenodd`
- A path whose `stroke` is anything but `none`, whether or not the path is filled
- A filled path with no `d`, or with path data that does not parse

Artwork that fills nothing inside its box is valid and marks nothing. Also diagnose a file that is missing, that cannot be read or that is of any other type.

The profile reads no color, so gray ink marks as black ink does. [Artwork case](../conformance/brush-strokes/07-artwork.nothing) A fill that names a fully transparent color still inks, though a viewer shows nothing there.

### Tonal artwork

**Level 2, ratified on 2026-12-12.** Nothing and the standalone preview pass the [cases](../conformance/brush-strokes/tonal/). [The wash](../examples/brush-strokes/wash.nothing)

Tonal ink marks each point of the box by a value from 0 to 1, its tone. A tone of 1 marks fully and 0 not at all. Opaque ink is tonal ink whose every tone is 0 or 1, and on it the rules below are the rules above.

A file that begins with the [PNG signature](https://www.w3.org/TR/png-3/#3PNGsignature) is a PNG image, and a brush reads it as tonal ink.

- The box is the pixel grid of its [static image](https://www.w3.org/TR/png-3/#x4-1-static-and-animated-images): `w` is the width in pixels and `h` the height. Pixel (i, j) covers the square from (i, j) to (i + 1, j + 1).
- The tone of a pixel is its alpha as a fraction of the largest sample value. PNG defines alpha as a linear fraction of full opacity that is not multiplied into the color. An alpha that a `tRNS` chunk gives counts. An image without alpha has a tone of 1 at every pixel. [Alpha representation](https://www.w3.org/TR/png-3/#x6-2-alpha-representation) · [Color spaces](https://www.w3.org/TR/png-3/#4Concepts.ColourSpaces)
- The color is not read, the way an alpha mask reads only alpha. [Mask mode](https://www.w3.org/TR/css-masking-1/#the-mask-mode)
- Between pixel centers the tone is interpolated linearly from the four nearest centers. Within half a pixel of the box edge it takes the value of the nearest edge pixel, and outside the box there is none. Where the map squeezes several pixels into one pixel of output, a reader may average them, as image scaling does.

For both stretch types the same rules for fitting and corners apply to tones. Apply the [progressive limits](#progressive-reveal) before combining coverage. [Scattered copies](#overlap-of-scattered-copies) have their own overlap rule.

- **Where parts meet, the largest tone counts.** Where the map lands several points of the artwork on one place, the place takes the largest of their tones and is laid once at that tone. This covers a fold in a tight bend, the inside of a corner, a piece that crosses itself and two pieces of one stroke that cross. On opaque ink it is the rule that a place is covered once. [Fold case](../conformance/brush-strokes/tonal/02-fold.nothing) · [Crossing case](../conformance/brush-strokes/tonal/03-crossing.nothing)
- **The tone is the coverage.** Assemble the stroke's paint stack and apply the tone to it once as coverage, as a [paint stack](graphics.md#paint) applies the coverage of a plain stroke. An opaque paint over a tone of 0.5 lays alpha 0.5, and a paint of alpha 0.5 lays 0.25. [Paint case](../conformance/brush-strokes/tonal/04-paint.nothing)
- **The mark ends at the fitted box.** Its ends are cut square and its corners turn about the vertex, as a full box does, so a picture opaque in every pixel draws the plain band. A soft edge is a tone that falls to 0 inside the box. [Tone case](../conformance/brush-strokes/tonal/01-tone.nothing) · [Full picture case](../conformance/brush-strokes/tonal/05-full.nothing)

Diagnose a PNG image that does not decode, at the brush. [Tonal diagnostics](../conformance/brush-strokes/tonal/06-diagnostics.nothing)

## Paint, caps and alignment

- The brush supplies coverage and the stroke's paint stack colors it. Lay the stack once through the whole mark in the shape's coordinates, as for a plain stroke. A gradient or an image paint keeps its place on the shape and does not travel along the brush. Where artwork folds, crosses or overlaps, combine the coverage first. The paint applies once even where many copies meet. [Paint stacks](graphics.md#paint)
- `stroke-width` is the reach of the artwork box across the contour. It samples like any stroke width. Zero gives no coverage. A [width profile](#width-along-a-piece) scales it along each piece.
- `stroke-linecap`, `stroke-linejoin` and `stroke-miterlimit` have no effect on a brushed stroke. The ends of the mark are the ends of the artwork, and its corners follow the rule above. The attributes stay valid, so removing the brush restores the plain stroke they describe.
- A brushed stroke is centered on its contour. Diagnose a sampled `stroke-align` of `inside` or `outside` on a brushed stroke. This includes an open contour, where a plain stroke would use center.
- Diagnose a brush on a stroke of `text` or `boolean` geometry. Their generated contours have no authored direction, which is also why they take no [trim](contour-trim.md#paths-with-several-subpaths).
- A brush changes one stroke. The shape's fill, its other strokes, its mask, boolean operands and attached drawables use the geometry as before.

## Animation

| Value | Keys |
| --- | --- |
| `type` | Held keys. Level 1 has `stretch`. Level 2 adds `stretch-progressive` and `scatter`. |
| `spacing`, `phase`, `size-variation`, `angle-variation` | Level 2. Scalar keys |
| `orient`, `overlap`, `seed` | Level 2. Held keys |
| `href` | None. A resource reference is static. |
| `stroke-profile-widths`, `stroke-profile-positions` | Level 2. Held keys |
| `slice` | Level 2. Held keys |

A mark has no state. Each sample uses only the inputs at that instant, so seeking to a frame gives the same picture as playing to it. A single held `type` track selects the fit or placement. The stroke retains independent `trim.start` and `trim.end` tracks. [Changing type](../conformance/brush-strokes/11-held-type.nothing) · [Switching fit](../conformance/brush-strokes/18-progressive-paths.nothing)

The next table describes `stretch`. For [progressive reveal](#progressive-reveal), trim changes visibility within the complete fit. For scatter, trim changes visibility, width scales each whole copy, and [phase moves its center](#scattered-copies).

| The artist keys | What changes | What stays |
| --- | --- | --- |
| The stroke's `trim` | Which pieces exist. The artwork is refitted to them. | The geometry, the width and every sibling stroke |
| The stroke's `stroke-width` | How far the artwork reaches across the contour | Its extent along the contour |
| The geometry | The route of every stroke on the shape | Each stroke's trim values and its brush |

A drawing that is redrawn from pose to pose keeps one brush. Hold a key on the geometry for each pose. Every stroke of a pose is a piece, and every piece takes its own whole copy of the same artwork. [The chalk bulb](../examples/brush-strokes/chalk.nothing) redraws 14 strokes at each of four poses from one file.

## What is reported

Report each condition at its source. Validate the spelling and domain of each literal, including inactive keys. The `overlap` choice is checked only when sampled on `scatter`. For a malformed key value, report the `key` itself. Check combinations such as the number of sampled positions and the length left between two slices at the owning stroke or brush. A strict reader refuses the affected sample. A best-effort reader gives the affected stroke no coverage and draws the rest of the shape. Test the sampled conditions at each instant, since a held key can change a type or an alignment.

| Condition | Reported at |
| --- | --- |
| A `brush` under any owner but a `stroke`, or a second `brush` in one stroke | The brush, or the stroke |
| A missing `type` or `href` | The brush |
| Unknown `type` or brush `orient` | The brush for a static value, the key for a keyed value |
| An animation that targets `href`, or a `type`, `orient`, `overlap` or `seed` segment that is not held | The track |
| Level 2. A positive `stretch-progressive` span outside the authored lap on a single closed contour | The trim |
| Level 2. Missing spacing or an unknown sampled overlap while scattering | The brush |
| Level 2. Nonpositive spacing or nonfinite spacing or phase | The brush for a static value, the key for a keyed value |
| Level 2. A seed or variation amount outside its domain | The brush for a static value, the key for a keyed value |
| Level 2. Phase exceeds the precision limit for an active variation | The brush |
| A sampled `stroke-align` other than `center` on a brushed stroke | The stroke |
| A brush on a stroke of `text` or `boolean` geometry | The brush |
| Artwork that is missing, unreadable or outside the profile, including a PNG image that does not decode | The brush |
| A width profile without `stretch` or `stretch-progressive` | The stroke |
| Profile widths that are not one or more nonnegative numbers, or positions outside 0 to 1 or out of order | The stroke for a static value, the key for a keyed value |
| Positions without widths or different sampled counts of positions and widths | The stroke |
| A profile segment that is not held | The track |
| A malformed `slice` list | The brush for a static value, the key for a keyed value |
| Slices that leave no artwork between them with either stretch type | The brush |
| A `slice` segment that is not held | The track |
| A `stretch` span of more laps than the reader allows on one piece | The trim |
| A brushed stroke that needs more work than the reader allows | The brush |

A reader of Level 1 alone reports `stretch-progressive` and `scatter` at the brush or the key that names the type. It also reports scatter controls, PNG artwork and `slice` at the brush, a width profile at the stroke and a brushed span of more than one lap at the trim. [Brush diagnostics](../conformance/brush-strokes/08-diagnostics.nothing) · [Profile](../conformance/brush-strokes/profile/05-diagnostics.nothing) · [Slices](../conformance/brush-strokes/slice/06-diagnostics.nothing) · [Tone](../conformance/brush-strokes/tonal/06-diagnostics.nothing) · [Progressive trim](../conformance/brush-strokes/19-progressive-crossing.nothing) · [Held type](../conformance/brush-strokes/11-held-type.nothing)

## Evaluating

1. Sample the geometry, stroke width, profile, alignment, trim, brush type and all applicable brush settings at the owner's time.
2. Measure the sampled contours in local coordinates. Select the trim interval by drawn distance across contours.
3. Find coverage according to the sampled type.
   - `stretch` fits one copy of the artwork and its profile to each [visible piece](#pieces). Take the greatest tone reaching each point.
   - `stretch-progressive` fits one copy and its profile to each complete contour. [Clip each pass](#progressive-reveal) before taking the greatest remaining tone.
   - `scatter` selects [whole copies](#scattered-copies) by their centers on the original contours. Apply [variation](#seeded-variation) to each copy and combine their coverage by [`overlap`](#overlap-of-scattered-copies).
4. Lay the stroke's paint stack through that coverage, in the stroke's place in the shape's paint order.
5. Continue with the shape's filter, mask, opacity and transform as for any stroke. [Evaluating a shape](graphics.md#evaluating-a-shape)

Each brush evaluates independently of sibling strokes and earlier samples.

A reader may limit the work of one brushed stroke and reports a stroke beyond its limit at the brush. The current readers build at most 16,777,216 points for one stroke.

## Editing

| Gesture | Source patch |
| --- | --- |
| Draw the mark on, or wipe it off | Keys on the stroke's `trim` |
| Keep the grain fixed as the mark grows | Level 2. `type="stretch-progressive"` on the brush and keys on the trim end |
| Reveal a trail of leaves | Level 2. `type="scatter"`, positive `spacing` and keys on the trim end |
| Move the leaves with their variations | Level 2. Keys on `phase` with a fixed `seed` |
| Make the mark wider | `stroke-width` on the stroke, or its keys |
| Swell or taper the mark along its length | Level 2. `stroke-profile-widths` and `stroke-profile-positions` on the stroke |
| Keep the head and tail of the artwork while the middle stretches | Level 2. `slice` on the brush |
| Close a ring with the tail over the head | Level 2. `type="stretch"` with `end` more than one lap past `start` on the stroke's `trim` |
| Send the mark along another route | The geometry's own values. The stroke is not rewritten. |
| Swap the artwork | The `href` value on the brush |
| Change the ink | The stroke's paint |
| Take the brush off | Remove the `brush` element. The stroke's caps and joins take effect again. |
| Add a plain line on the same route | A sibling `stroke` in the same shape |

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `stroke` | `brush` | | Draw this stroke with artwork laid along each piece of contour it keeps. At most one. |
| attribute | `brush` | `type` | `stretch`, `stretch-progressive`, `scatter` | Required. Refit each piece, reveal a full fit or place whole copies at intervals. The last two values require Level 2. |
| attribute | `brush` | `spacing`, `phase` | | Level 2. Local distance between centers and signed displacement along the contour. |
| attribute | `brush` | `orient` | `none`, `auto` | Level 2. Keep the copy upright or face along the contour. |
| attribute | `brush` | `overlap` | `accumulate`, `max` | Level 2. Combine scattered copies before applying the stroke paint. |
| attribute | `brush` | `seed` | | Level 2. Choose a repeatable arrangement of sizes and angles. |
| attribute | `brush` | `size-variation`, `angle-variation` | | Level 2. Vary size by a fraction and rotation by a number of degrees. |
| attribute | `brush` | `href` | | The artwork file, relative to the declaring document. Required. An SVG document in the profile, or at Level 2 a PNG image read by its alpha. |
| attribute | `stroke` | `stroke-profile-widths` | | Level 2. Widths along the fitted length for either stretch type, as multiples of `stroke-width`. |
| attribute | `stroke` | `stroke-profile-positions` | | Level 2. The fraction of the fitted length at each profile width. |
| attribute | `brush` | `slice` | | Level 2. Lengths of artwork at its start and its end that keep their proportions while the middle stretches. |

`type` and `href` gain `brush` as an owner. Level 2 adds two attributes on `stroke` for the width profile, named as in the SVG working group's [proposal](https://www.w3.org/Graphics/SVG/WG/wiki/Proposals/Variable_width_stroke) of 2014, and `slice` on `brush` for protected ends, after CSS's [`border-image-slice`](https://www.w3.org/TR/css-backgrounds-3/#border-image-slice). The scatter fields above also belong to the core vocabulary. See [brush compatibility](README.md#brush-compatibility) for the six newly reserved names and migration of host metadata. [Host attributes](README.md#source-and-names)

## SVG interchange

SVG has no brushed stroke. An exporter writes the mark at each sample as a filled path under the stroke's paint and reports that the contour, the artwork reference and the trim are lost. A tonal mark is not a path, so an exporter writes the stroke's paint under an alpha mask that holds an image of the tones.

An importer has no SVG construct to read as a brush. A converter from a tool with art brushes can write the route as the shape's geometry and the brush artwork as a file in the [profile](#the-artwork). It reports each brush option it cannot carry. Both [progressive reveal](#progressive-reveal) and [scattered copies](#scattered-copies) require Level 2.

## Outside this chapter

These were considered and left out. Each is a real need and none is blocked by the rules above.

1. **Ends anchored inside the artwork.** Ends that keep their proportions about a point inside the artwork rather than at a slice. [Slices](#protected-ends) are part of Level 2.
2. **Tiled and patterned artwork.** A tile repeated along the piece, with separate corner and end tiles.
3. **Width beyond the brush profile.** A plain stroke of varying width, two widths for the two sides, smooth interpolation, positions by distance and a repeating profile. A profile on a brushed stroke is [part of Level 2](#width-along-a-piece).
4. **Artwork with its own color.** Full-color strips and buildup within a stretched strip. [Scatter overlap](#overlap-of-scattered-copies) combines only alpha. Alpha alone, as tonal artwork, is [part of Level 2](#tonal-artwork).
5. **Further scatter controls.** [Whole copies at fixed spacing](#scattered-copies) are part of Level 2. The remaining [#191 proposals](https://github.com/gridaco/nothing/issues/191), including automatic end fitting, are deferred.
6. **Other artwork sources.** Image types other than PNG, other readings of an image, a wider SVG profile and artwork authored inside the scene. A PNG image read by its alpha is [part of Level 2](#tonal-artwork).
7. **Aligned brushes.** A brushed stroke inside or outside a closed contour.
8. **Contours without an authored direction.** Text outlines and boolean results.
9. **Artwork that changes over time.** A keyed or animated artwork reference.

Published standards define five more things along a line. They were added on 2026-12-11. [What the sources define](../rfcs/artistic-strokes/precedents.md#what-the-sources-define-and-the-chapter-does-not)

10. **A starting offset for tiles.** A distance from the start of the piece to where repeated artwork begins. For scattered copies Level 2 already defines [`phase`](#placement-and-orientation).
11. **Whole copies fitted to the ends.** How the count or the spacing gives way so that a piece ends on a whole copy, and what a piece shorter than one copy shows.
12. **A general seed.** Level 2 defines [repeatable size and angle](#seeded-variation) for scatter. A common rule for other random effects remains open.
13. **A tint.** One color laid over artwork that has its own color. Tonal artwork takes the stroke's paint at its own tones, which is what Illustrator's tints method gives artwork drawn in black. Tints over artwork with several colors wait on item 4.
14. **A shaped tip.** A tip outline swept along the piece, in place of artwork in a box.

None of the five changes a stretch rule. A stretched copy fills its piece from end to end: the trim's `start` already says where it begins, there is no count to fit and nothing is random. A tint waits on item 4. A shaped tip is another kind of brush.

## Design evidence

**Precedents.** Drawing tools separate the route of a stroke from the artwork drawn along it. Illustrator's art brush stretches one piece of artwork along a path, and its scatter brush places copies along one. Figma's file schema carries a brush reference on the stroke with `STRETCH` and `SCATTER` types, and Figma Draw offers both. Inkscape's Pattern Along Path bends a pattern along a skeleton path. After Effects uncovers a finished title through a trimmed matte and keeps a Paint stroke as editable brush marks. Level 1 chose stretch and left simple reveals to a matte. Level 2 uses the same stroke ownership for progressive reveal and scattered copies. Only the brush knows which pass through a crossing or which whole copy to reveal. [Level 2 decisions of 2026-12-14](../rfcs/artistic-strokes/README.md#level-2-decisions-of-2026-12-14)

**Published standards.** The rules were then read against published standards, formats and papers. Stretch is the skeletal stroke model published in 1993, and it agrees with OGC's line graphic, SVG's stretched text on a path and the first fit of a CSS border image. Paint standards paint areas, so a brush cannot be written as a paint. No standard defines artwork stretched along an arbitrary stroke, so the cases here carry the rules no source speaks to. [Standards and precedents](../rfcs/artistic-strokes/precedents.md)

**Decisions.** Each was a choice between written alternatives.

| Decision | Alternative | Why this one |
| --- | --- | --- |
| The brush is a child of the stroke. | A separate stroke element for each kind. Flat `brush-` attributes on the stroke. | Eleven scenes drew identically under all three spellings, and ten edits cost 49, 51 and 49 source tokens, so neither settled it. A stroke that gains or loses a brush keeps its identity, its trim, its paints and its keys. `trim` is already a child for the same reason: a group of coupled values with its own tracks. Separate elements made every rule about strokes name three elements. Attributes outside the vocabulary are host metadata, so a reader without brushes draws the flat spelling as a plain band and reports nothing. It reports an unknown `brush` element. |
| `stretch` refits each trimmed piece. | Fit artwork to the whole contour and reveal an interval of it. | Refit keeps the two ends on the growing mark. Level 2 gives the fixed fit a separate value so existing artwork keeps its behavior. |
| The artwork supplies coverage and the stroke's paint colors it. | Artwork that brings its own color and alpha. | One paint model. Gradients, images, blend modes and stack order work unchanged, and changing the ink is one edit. |
| Coverage is the image of the ink, as a set. | Clip folded artwork away. Fill the mapped outline under a winding rule. | A set does not depend on how a reader builds the mark, and a translucent paint lays once. Even-odd would cut holes where a mark crosses itself. |
| A corner turns the artwork column about the vertex. | Miter or bevel the artwork. Follow `stroke-linejoin`. Cut the artwork at each corner. | It is the limit of rounding the corner, so the mark stays continuous as a radius reaches zero, and it needs no parameter. |
| A piece is an open run, including a whole lap. | Join the two ends of a lap. | Artwork has two ends. Joining them needs artwork made to tile. |
| A `stretch` lap begins at the fractional part of `start`. | Always at the contour's own start. | The trim's unwrapped positions already say where a closed stripe begins. Adding the same amount to both values turns the mark round the loop. |
| Artwork is a box and its ink. | Define artwork as an SVG document. | Every rule reads only the box and the ink, so a definition in those terms states what the rules already rely on. A second file type then adds a reading rule and changes nothing else. Every published standard that names line artwork takes a picture. |
| Level 1 accepts one file type, a narrow SVG profile read as filled paths. | Render any SVG and trace it. A native artwork element in the scene. A picture read by its alpha. | Its ink is exact at any scale and the same in every reader, and SVG tools can write and preview the file. A picture needs rules for soft edges and for scale, which are open items 4 and 6. Those rules are now [part of Level 2](#tonal-artwork). |
| Caps and joins are inert and stay valid. | Diagnose them on a brushed stroke. | Adding or removing a brush is one element, and the plain stroke returns as authored. |
| A brushed stroke is centered, and other alignment is diagnosed. | Treat other alignment as center. | The spelling stays free for aligned brushes. Silent centering would change pictures when they arrive. |

**Choices among published answers.** For some of the rules above the published sources give more than one answer, and the chapter takes one. Each was recorded on 2026-12-11 with an example, and no rule changed. [The sources](../rfcs/artistic-strokes/precedents.md#three-choices-among-published-alternatives)

| Question | Published answers | This chapter | Why it stays | Example |
| --- | --- | --- | --- | --- |
| The artwork at a corner | Miter, bevel and round joints for the picture, in the skeletal stroke paper of 1993. A separate corner tile, in CSS border images and Illustrator's pattern brush. | The round joint. The artwork column turns about the vertex. | It is the limit of rounding the corner, so a corner radius can reach zero with no jump in the mark. It takes no parameter, where a miter takes a limit and a corner tile takes artwork made for it. | [The check](../examples/brush-strokes/check.nothing) |
| Artwork in a bend tighter than half the width | Keep the plain map and its fold. Compress the inside of the bend, or spread the deformation between segments. These three are in the 1993 paper. Adjust the skeleton before mapping, in Asente's paper. Adjust joins and folds by an option, in Illustrator. | The plain map. The fold counts, and a place is covered once. | The image of a set has one answer in every reader and takes no parameter. The published corrections do not remove every fold, and the 1993 paper keeps the overlap where a path crosses itself. | [The curl](../examples/brush-strokes/curl.nothing) |
| Artwork on a line that is being drawn on | Refit it to the length that exists. Keep its scale and let it slide at the ends. Fit it to the whole line and uncover part. | Refit in Level 1. Level 2 adds a progressive fit. | A brush draws the stroke that is there, which was the format owner's ruling on the first renders. The artwork deforms as the piece grows. An artist who wants grain to stay still can choose `stretch-progressive`. | [The write-on](../examples/brush-strokes/write-on.nothing) |

**Tonal artwork.** The format owner approved these rules for Level 2 on 2026-12-12 from [the wash](../examples/brush-strokes/wash.nothing). [Sources](../rfcs/artistic-strokes/precedents.md#tonal-artwork)

| Rule | Published alternative | Why this one |
| --- | --- | --- |
| A PNG image is read by its alpha. | Read its luminance, as a luminance mask does. Keep its colors, as an art brush can. | PNG defines alpha as a linear fraction of opacity, kept apart from the color, and an alpha mask reads it alone. One channel then says how much a point marks, and the stroke's paint keeps the color. Luminance needs a convention for which end is ink, and the published ones disagree: white shows through a luminance mask, and black is the ink of a drawing on paper. Colors are open item 4. |
| Where parts meet, the largest tone counts. | Lay each part over the others, as Google Ink's accumulating overlap does. | It is the opaque rule at two values, and it does not depend on how many parts a reader lays or in what order. Laying parts over each other darkens the inside of every corner, where the legs overlap. SVG paints a stroke as one area, so a stroke that crosses itself lays its paint once, and Google Ink's discarding overlap does the same. |
| The tone is interpolated between pixel centers and the box edge is hard. | Repeat or mirror the picture past its edge. Fade the mark at the edge of the box. | The box keeps its meaning for opaque ink, so a picture opaque in every pixel draws exactly a full box. A soft edge is the picture's own, drawn inside the box. |

**Width along a piece.** The format owner approved these rules for Level 2 on 2026-12-12 from [the bamboo](../examples/brush-strokes/bamboo.nothing). [Sources](../rfcs/artistic-strokes/precedents.md#width-along-a-piece)

| Rule | Published alternative | Why this one |
| --- | --- | --- |
| Two attributes on the stroke, `stroke-profile-widths` and `stroke-profile-positions`. | One child element for each width. One attribute of pairs, as in the SVG proposal's shorthand. | They are the names of the SVG working group's proposal, the only published spelling, and they read as stroke attributes. Two lists take held keys like any attribute. |
| Widths are multiples of `stroke-width`, and positions are fractions of the piece. | Percentages and lengths, as in the SVG proposal. | A plain number is a multiple of a border's width in a CSS border image, and a trim already gives fractions. A multiple follows a keyed `stroke-width`. A fraction follows the artwork, which is fitted to the piece, where a length would hold a swell still while the artwork is refitted. |
| Linear between positions, held beyond the first and the last, a step where two are equal, and evenly spaced without positions. | Smooth interpolation, as drawing tools offer. | CSS and SVG gradients color a line by these rules, and the SVG proposal holds the last width too. Smooth interpolation can come later as a value of its own. |
| The profile follows the artwork. | A separate fit for the profile. | With `stretch` a growing mark keeps its taper at its end. With `stretch-progressive` the taper and grain stay fixed together. |
| A malformed list is diagnosed. | Raise positions and clamp widths, as gradient stops and the SVG proposal do. | A diagnosis can give way to the published fixup without changing a valid file. The reverse would change pictures. |
| Only a brushed stroke takes a profile. | Vary the width of a plain band. | A band of varying width needs caps and joins for it, which the SVG proposal leaves open. A brushed stroke has neither. |

**Protected ends.** The format owner approved these rules for Level 2 on 2026-12-12 from [the bars](../examples/brush-strokes/bars.nothing). [Sources](../rfcs/artistic-strokes/precedents.md#protected-ends)

| Rule | Published alternative | Why this one |
| --- | --- | --- |
| `slice` on the brush gives the ends in the artwork's own units. | Guides drawn on the artwork, as Illustrator places them. Anchors and reference points in the artwork, as in the 1993 paper. | CSS border images slice a picture by offsets in its own pixels or coordinates, the one published spelling. A guide is a slice drawn on the picture, and the SVG profile has no way to carry an anchor. |
| Each end keeps the artwork's proportions at the stroke width. | Scale each end along and across independently, as CSS scales a corner to its region. | A head that keeps its proportions looks the same on every piece, which is what protecting it is for. |
| A piece too short for both ends shrinks them by one factor. | Cut the ends off, or let them overlap. | CSS reduces opposite border widths by one factor until they no longer overlap. The mark keeps both of its ends. |
| Slices that leave no artwork between them are diagnosed. | Leave the middle empty, as CSS does. | A stretched mark with an empty middle has a gap in it. A diagnosis can give way later without changing a valid file. |
| The length of an end follows `stroke-width`, not the width profile. | Read the profile at each end. | The profile is read at a distance along the piece, and where an end reaches depends on its length, so the end would depend on itself. |

**Closing a loop.** The format owner approved these rules for Level 2 on 2026-12-12 from [the circled spot](../examples/brush-strokes/circled.nothing). [Sources](../rfcs/artistic-strokes/precedents.md#closing-a-loop)

| Rule | Published alternative | Why this one |
| --- | --- | --- |
| A `stretch` span of more than one lap runs on past its start. | Clamp the span to one lap, as Lottie's trim path does. Give the overlap a value of its own on the brush. | GSAP slices a path past its end and back over its start, and a hand closes a ring the same way. The trim already holds the span, so one track draws the ring on and past its start, and no spelling changes. |
| A span of exactly one lap stays a lap with two ends. | Join the two ends. | Artwork has two ends, as on any lap. Running past the start is how the mark closes. |
| A plain stroke is unchanged. | Paint the plain band past its start as well. | Stroke trimming paints a closed band once for a span of one lap or more, and a plain band has no head or tail to overlap. |
| A reader may limit the laps of one piece. | No limit. | Each lap lengthens the piece the artwork is fitted to, so the work of one piece grows with its laps. |

**Traps found in review.** The author trials and the review of the rules turned up these.

- **A write-on starts as a sliver.** With `end` rising from 0, the first frames squeeze the whole artwork into a short piece at its full height. Artwork that tapers at its start softens it. Keying the width up from 0 hides it. So does landing the trim on a first value above 0 with a held key, as [the write-on](../examples/brush-strokes/write-on.nothing) does.
- **Short detail does not survive a squeeze.** A write-on squeezes the artwork along its length, so grain shorter than the squeeze turns to speckle. Keep the artwork's detail long.
- **Features move while the trim moves.** A knot halfway along the artwork is always halfway along the piece. [Progressive reveal](#progressive-reveal) pins features to the contour. A mask can do this on a simple route.
- **Stretching changes proportions.** A longer contour stretches the artwork along it and leaves its width alone.
- **The box sets the scale.** Artwork that inks half of its box height draws a mark half the stroke width.
- **Paint stays on the shape.** A linear gradient runs across the shape and does not follow the mark.
- **Caps and joins go quiet.** A brushed stroke ignores them without a report.
- **Streaks cross inside a sharp corner.** Each leg's artwork runs straight to the corner, so inside the corner the two legs overlap, and at an acute corner the inner half of one leg reaches across the other. Solid artwork hides it. Streaked artwork shows crossing streaks there.
- **Grain smears round a sharp corner.** The outside of a corner is one column of artwork swept about the vertex, so texture there is drawn out into arcs. Turn the route on a short curve to keep the grain.
- **A fold closes up texture.** Where the artwork lies over itself, one layer covers the gaps of another, so streaks fill toward solid ink. The middle of a curl is covered only from the last stretch of the route, so artwork with a dry end leaves it bare.
- **Color is not read.** Any SVG fill other than `none` inks, whatever its color, and a PNG image marks by its alpha alone.
- **A picture without alpha marks its whole box.** A PNG saved without transparency draws a plain band, whatever its pixels show.
- **Tones that reach the box edge are cut square.** Leave a clear margin round a soft-edged picture.
- **Stretch crossings keep the strongest tone.** The two stretch types take the larger tone. Distinct scattered copies build up by default.
- **A picture has a resolution.** Its pixels stretch with the box, so a piece many times longer than the picture draws each pixel out along the route.
- **A profile moves with its fit.** Positions are fractions, so a swell follows a changing route. Only `stretch` also moves the swell as trim changes. Widths are multiples, so a short piece swells as wide as a long one.
- **A profile multiplies the artwork's own shape.** Artwork that tapers still tapers inside a profile. Artwork that fills its box shows the profile alone.
- **A slice protects artwork, not a shape.** A slice that reaches past the head's detail protects part of the middle as well, and one that stops short of it lets the detail stretch. Put each slice just past the detail of its end.
- **A short piece squeezes both ends.** Below the length of the two ends together, the head and tail shrink along the piece and keep their height. Start a write-on at the length of the ends.
- **A stretched lap leaves its seam open.** A trim that stops at exactly one lap draws the head and the tail side by side. For `stretch` run the end past one lap to close the ring.
- **The tail covers what it crosses.** Past the start the tail lies over the head, and opaque ink shows only the two together, so where both are solid the overlap is one band. A head that lands thin and a tail that dries into streaks show the crossing.

**Verification.** The shared [brush suite](../conformance/README.md#brushed-strokes) covers 828 observations in 53 scenes. The earlier stretch review covered 369 observations in 33 scenes. The current suite adds progressive reveal, scatter, measured boundaries and diagnostic checks. Each ink or clear observation holds over a disc of radius 1.5. Both runners also check where a reader reports a diagnostic. Both readers also compare a full box against a brute-force sweep of the segment over six contours, among them an S-curve, a hairpin, a reversal and a tight bend that runs into a corner. A public-domain ensō was mirrored three ways. As a brushed stroke it is a 1,174-byte scene beside a 24,548-byte strip, and its last frame matches the same reader's drawing of the reference outline with an overlap over union of 0.99849. The same animation without the primitive takes 899,610 bytes of keyed path data. Six authors each read a one-page guide to one of the three spellings and nothing else. Their twelve scenes ran at the first attempt, and all 24 of their answers to reading questions were correct. The [decision record](../rfcs/artistic-strokes/README.md) gives each result and the commands.

## Checks for implementation and review

| Change or sample | Expected result |
| --- | --- |
| Sample (110, 34) of the taper scene at frames 0, 5 and 10. | Clear at frame 0, where the mark is 2 to a side. Covered at frames 5 and 10. |
| Run a polyline from (40, 60) through (160, 60) to (160, 180) under a stroke 40 wide with full-box artwork, square caps and a miter join. | The ends are cut square at x = 40 and y = 180. The outside of the corner is a disc of radius 20 about the vertex: (172, 48) is covered and (176, 44) is clear. |
| On that polyline, use a rail along the artwork's lower quarter. | It lies 10 to 20 to the right of travel: y 70 to 80, then x 140 to 150. At the corner it covers (151.5, 68.5), which lies outside both straight rails, and leaves (156, 64) clear. |
| Stroke a circle of radius 20 at (100, 100) 100 wide with full-box artwork and the paint `#14120F80`. | The disc of radius 70 is covered. The center and (130, 130) both carry alpha `80`, laid once. |
| Run `M40 100H160H80` under a stroke 40 wide with the same rail. | The rail is below the line on the way out and above it on the way back. (145, 100) is covered and (175, 100) is clear. |
| Stroke a 200 × 100 rectangle with its corner at (50, 50) 20 wide, trimmed from 0 to 1, with the taper. | One taper spans the lap from (50, 50). It is 9.5 to a side 30 along the top edge and 0.5 to a side 30 short of the start. (43, 43) is clear: the lap's ends are not joined. |
| Change that trim to `start="0.25" end="1.25"`. | The lap begins at (200, 50). (210, 44) is covered and (80, 44) is clear. |
| Replace the rectangle with a circle of radius 30 about (50, 50), trimmed from 0 to 1. | The lap begins at (80, 50) and runs downward first. The mark is 7.5 to a side at the bottom and 2.5 at the top: (50, 85) is covered and (50, 15) is clear. |
| On the rectangle, use `start="0.875" end="1.125"`, a width of 40 and full-box artwork. | One piece runs 75 up the left edge and 75 along the top. The outside of the seam is a disc of radius 20: (38, 38) is covered and (33, 33) is clear. |
| Trim `M20 20H80V60H20ZM120 20H180V60H120Z` from 0 to 1, then remove the trim. | Both samples give each closed contour its own lap from its own start. |
| Give a stroke two paints and stretch the taper along it. | The top paint covers the lower one over the whole mark. Removing the lower paint changes nothing visible. |
| Use artwork with `transform`, a stroked path, `opacity="0.5"`, a `rect`, a `style` attribute, a scaling `viewBox`, no `width`, or `width="100mm"`. | Each is diagnosed at the brush. |
| Set `stroke-align="inside"` on a brushed line, or put a brush on a stroke of text or of a boolean. | Each is diagnosed. |
| Brush a line from (20, 40) to (220, 40) 40 wide under an opaque paint, with a PNG 100 × 20 whose alpha is 255, 192, 128 and 64 over four quarters of its length. | The mark's alpha is `FF`, `C0`, `80` and `40` over the four quarters of the line. Its color is the paint's. |
| Stroke the circle of radius 20 at (100, 100) 100 wide under an opaque paint, with a PNG whose alpha is 128 everywhere. | The disc of radius 70 carries alpha `80`, at the center too, where two parts of the artwork land. |
| Brush a line from (20, 40) to (220, 40) 40 wide with full-box artwork and `stroke-profile-widths="0 1 0.5"`. | The mark is 0 wide at x = 20, 40 wide at x = 120 and 20 wide at x = 220. (70, 48) is covered and (70, 52) is clear. |
| Give the polyline from (40, 60) through (160, 60) to (160, 180) a stroke 40 wide with full-box artwork and `stroke-profile-widths="1 2 1"`. | The mark is 80 wide at the corner, half way along. The outside of the corner is a disc of radius 40: (184, 36) is covered and (192, 28) is clear. |
| Put `stroke-profile-widths` on a stroke with no brush. | It is diagnosed at the stroke. |
| Brush a line from (20, 40) to (320, 40) 40 wide with artwork 100 × 20 whose head fills its first 10 units, and `slice="10 10"`. | The head covers x 20 to 40 at full height, whatever the length of the line. Without the slices it covers x 20 to 50. |
| End that line at x = 50. | The two ends would need 40 units of a piece 30 long, so each covers 15 and the middle has no length. The mark still reaches 20 to a side in the head. |
| Stroke a circle of radius 50 about (100, 100) 20 wide with artwork that rises from a point to its full height, trimmed from 0 to 1.25. | The piece runs once round and on to (100, 150), so its tail lies over its head. 45 degrees round the mark reaches 9 to either side, and (140, 140) is covered. Trimmed from 0 to 1, (140, 140) is clear. |
| Stroke a 200 × 100 rectangle with its corner at (50, 50) 20 wide with the same artwork, trimmed from 0 to 1.1. | The piece runs through the seam corner and covers its outside: (46, 46) is covered. Trimmed from 0 to 1, (46, 46) is clear. |
