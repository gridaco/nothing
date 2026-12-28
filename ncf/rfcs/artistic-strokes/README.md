# Brushed strokes

**Level 1 stretch and Level 2 brushes.** This directory preserves references, experiments and comparisons behind the [chapter](../../spec/brush-strokes.md). The format owner approved opaque SVG stretch for Level 1 on 2026-12-12, together with the first four Level 2 rules for tonal artwork, a width profile, protected ends and closing a loop. The original scatter trial was [withdrawn on 2026-12-13](#the-scatter-trial-withdrawn-on-2026-12-13). The owner approved revised scatter placement and progressive reveal for Level 2 on 2026-12-14. [Original issue](https://github.com/gridaco/nothing/issues/167) · [Approval](#the-approval-of-2026-12-12) · [First Level 2 rules](#the-approval-for-level-2) · [Level 2 decisions of 2026-12-14](#level-2-decisions-of-2026-12-14) · [Review of 2026-12-11](#the-review-of-2026-12-11)

The work followed the order the format owner set. Mirror a real reference. Write it in the format as it stood, with tricks or an outside script. Implement the primitive in the readers. Write the reference again the natural way. Compare candidate spellings by rendering them. Check the rules against published standards. Then ratify, which is the owner's approval of the renders. The owner reviewed the first renders as the work went and kept the original stretch brush refitting the complete artwork under trim. That review was held outside the issue, so [How the draft changed](#how-the-draft-changed) states the correction and its reason in full.

| Read | For |
| --- | --- |
| [Brush chapter](../../spec/brush-strokes.md) | The rules of Level 1 and Level 2: pieces, fitting, width, ends, loops, artwork and tone, paint, animation, reports, vocabulary and interchange |
| [candidates.md](candidates.md) | Three spellings rendered through adapters, two other models, and why the `brush` child was taken |
| [precedents.md](precedents.md) | A survey of published standards, formats, papers and tools, and the chapter read against them rule by rule |
| [cases/](../../conformance/brush-strokes/) | 53 scenes with 829 shared expectations and one additional native masked case. The counts in the dated reviews describe earlier revisions. |
| [authors/](authors/brief.md) | The page six authors read, and their [answer sheets](authors/sheets.md) |
| [tools/](tools/) | `strip.py` makes and measures strips. `respell.py` writes a scene in each spelling. The patch restores the trial adapters. |
| [The guide entry](../../llms.txt) | The rules as they are taught to an author |

## The rules

1. **A brush belongs to one stroke.** The shape's geometry is the route. Sibling strokes, the fill, masks and attachments read the same route and ignore the brush.
2. **Trim and brush type determine the fit.** A piece is an open run of contour with a start and an end. At each sample `stretch` refits the artwork to each visible piece. `stretch-progressive` reveals the painting fitted to the complete contour. `scatter` selects whole copies by their centers on that contour.
3. **Stretch maps the artwork box onto its route.** Its length runs from the start of the fitted interval to its end. Its height spans the stroke width, centered on the contour.
4. **Stretch counts the strongest coverage once.** Folded artwork counts, a crossing is covered once, and at a corner the artwork column turns about the vertex. For distinct scattered copies [overlap](#overlapping-copies) can accumulate or retain the strongest coverage.
5. **Artwork is a box and its ink.** The rules read nothing else, and never a color. Level 1 accepts one file type: an SVG file of filled paths in a narrow profile. Level 2 also [accepts](#the-tonal-proposal-of-2026-12-12) a PNG image read by its alpha, as tonal ink.
6. **The stroke's paint stack colors the mark once.**
7. **Caps and joins have no effect and stay valid.** A brushed stroke is centered. Text and boolean geometry take no brush.
8. **A mark has no state.** Seeking to a frame and playing to it give the same picture.

## One reference, written three ways

The public reference is an ensō from Wikimedia Commons, dedicated to the public domain under CC0 1.0 by Kendrick Shaw. [reference/enso-commons.svg](reference/enso-commons.svg) is the file as downloaded on 2026-12-06, with SHA-256 `b45eae2b08517b9c9d66279bdfea566850d3e3ad72bc3a4e768f15c6471c1b7f`. It is a vector sketch made on a computer and has no ink original behind it. Mirrors of a real ink painting and of passages of the reference film were also made and [stayed private](#what-stayed-private). [Source file page](https://commons.wikimedia.org/wiki/File:Enso.svg)

| Scene | How it is written | Size |
| --- | --- | --- |
| [enso-keyed.nothing](enso-keyed.nothing) | The format before the brush, with an outside script. A filled path whose data has one held key for each of 41 frames. `strip.py bake` bends the strip for every frame. | 899,610 bytes |
| [enso-matte.nothing](enso-matte.nothing) | The format before the brush, with a trick. The finished outline is drawn once and uncovered by a trimmed stroke inside an alpha mask. | 23,371 bytes |
| [enso-brush.nothing](enso-brush.nothing) | The natural way. One path, one stroke 120 wide, one pair of trim keys and a `brush` that links [the strip](assets/enso-strip.svg). | 1,174 bytes and a 24,548-byte strip |

![The brushed ensō at frames 8, 16, 24, 32 and 40](pictures/enso-write-on.webp)

The brushed scene at frames 8, 16, 24, 32 and 40. The mark carries its own head and tail at every frame. Frame 8 also shows the [sliver trap](../../spec/brush-strokes.md#design-evidence): early in a write-on the whole strip is squeezed into a short piece.

![Frame 16 as a brushed stroke, as keyed path data and as a matte](pictures/enso-three-ways.webp)

Frame 16 written the three ways, in that order. The keyed twin reproduces the brush. The matte cuts the finished mark flat across its width, which is the difference the format owner pointed at.

![The reference outline and the brushed scene's last frame](pictures/enso-reference.webp)

The reference outline on the left and the last frame of the brushed scene on the right, both drawn by Nothing.

What each version costs to change:

| Edit | Keyed path data | Matte | Brushed stroke |
| --- | --- | --- | --- |
| Retime the write-on | Run the script again | One key | One key |
| Move the route | Run the script again | Redraw the finished outline and edit the mask's path | Edit the path |
| Widen the mark | Run the script again | Redraw the finished outline and widen the mask | One value |
| Change the artwork | Run the script again | Redraw the finished outline | One `href`, or edit the strip |
| Keep a growing mark's own tail | Yes | No. The edge is a flat cut. | Yes |

## What ran

Run these from the repository root. They need Python 3.9 or later, ffmpeg for `compare`, and the two readers built. The native tests need SDL2.

```sh
(cd ncf && cargo build --locked -p ncf-preview)
python3 ncf/conformance/check_brush_strokes.py ncf/target/debug/ncf-preview        # 11 scenes, 134 expectations
(cd ncf && cargo test --locked -p ncf-preview -- brush refused_by_name)
(cd runtime && LIBRARY_PATH="$(sdl2-config --prefix)/lib" cargo test --locked -p nothing-engine --features host-audio,native-decode --lib -- brush meet_the_shared_cases)
(cd runtime && just host-native)
runtime/target/debug/nothing render ncf/rfcs/artistic-strokes/enso-brush.nothing --frames 8,16,24,32,40 --out /tmp/enso
runtime/target/debug/nothing render ncf/rfcs/artistic-strokes/reference/enso-reference.nothing --frames 0 --out /tmp/enso-reference
python3 -I ncf/rfcs/artistic-strokes/tools/strip.py compare /tmp/enso/004-f0040.png /tmp/enso-reference/000-f0000.png --paper '#F3EFE6' --ink '#14120F'
python3 -I ncf/rfcs/artistic-strokes/tools/respell.py edits ncf/rfcs/artistic-strokes/enso-brush.nothing --out /tmp/spellings
```

The strip and both older versions come from the reference by these commands, run inside this directory. Each reproduces the committed file byte for byte.

```sh
G="$(python3 -I tools/strip.py ring --center 274.8 274.84 --radius 212.19 246.25 --from 107 --sweep 360.6)"
python3 -I tools/strip.py unbend reference/enso-commons.svg --scale 4 --guide "$G" --width 120 --longest 24 \
  --credit "Straightened from reference/enso-commons.svg (Wikimedia Commons, CC0) with tools/strip.py unbend." > assets/enso-strip.svg
python3 -I tools/strip.py bake enso-brush.nothing --last 40 --longest 24 --digits 1 > enso-keyed.nothing
python3 -I tools/strip.py bake enso-brush.nothing --last 40 --longest 24 --digits 1 --as matte > enso-matte.nothing
```

`ring` prints the guide, a spiral arc through the middle of the mark. It is the path in the brushed scene. `unbend` straightens the reference along that guide into a strip 100 high, the inverse of the map a brush applies.

All figures below were measured on 2026-12-06 on an Apple M4 Pro under macOS 26.6. Overlap over union counts pixels at least half inked, on the 552 × 544 canvas.

| Evidence | Result |
| --- | --- |
| Cases | 11 scenes and 134 expectations pass in the standalone preview and in Nothing. Until 2026-12-13 the scatter trial added four scenes and 45 expectations. Nothing's tests draw with its CPU painter, which runs the same brush code as its GPU painter. Each expected value was derived by hand from the rules and holds over a disc of radius 1.5. |
| Masked reveal | One more case, 10 expectations, puts the trim on a mask's stroke to uncover a finished mark. Nothing runs it. The standalone preview does not draw a stroked mask source. |
| A full box is a band | Both readers compare artwork that inks its whole box against a brute-force sweep of the segment over six contours, among them an S-curve, a hairpin, a reversal and a tight bend that runs into a corner. |
| The mirror | The last frame of the brushed scene against Nothing's own drawing of the reference outline: overlap over union 0.99849, mean difference 0.00059 of full ink, 11 pixels differing by more than half. For scale, a second rasterizer drawing the same outline agrees with Nothing's drawing of it to 0.98806. |
| The keyed twin | Against the brushed scene on all 41 frames: 0.99736 at the last frame and at least 0.99518 from frame 4 on. Frames 1 to 3 hold under 900 pixels of ink and score 0.95238, 0.99045 and 0.98803. At most 27 pixels in a frame differ by more than half. |
| The matte | Against the brushed scene: 0.52175 at frame 8, 0.70820 at 16, 0.84388 at 24, 0.95588 at 32 and 0.99736 at 40. The two agree only once the mark is complete. |
| Spellings | 33 scene files, 11 in each of three spellings, give 64 pairs of frames that are identical byte for byte. Ten edits touch 49, 51 and 49 source tokens. [Candidates](candidates.md) |
| Authors | Six authors, twelve scenes, all accepted by Nothing at the first attempt and all drawn as briefed. All 24 reading answers are right. [The trial](#the-author-trial) |
| Private mirrors | A photographed ink ensō reaches 0.9858 inside the band of the mark. One frame of the reference film reaches 0.9808. Four passages of the film, 133 of its 2,935 frames, were then rebuilt in motion and judged by eye beside it. [What stayed private](#what-stayed-private) |

No real reference was mirrored for scatter. The three references are continuous marks. The scatter rules were checked against hand-derived cases only, which is one reason the trial was withdrawn.

## The author trial

Six authors each read [one page](authors/brief.md) and nothing else. The page taught the base format, then brushes in one of the three spellings. For each spelling one author ran on a small language model and one on a mid-size one. Each wrote a stretched write-on over a plain line, rewrote it as a scatter, and answered four reading questions.

| Measure | Result |
| --- | --- |
| Scenes accepted by the reader as written | 12 of 12 |
| Scenes that draw what the brief asked | 12 of 12 |
| Q1, where a notch lands under a trim | 6 of 6 answered 40. The refitting rule was read correctly in every spelling. |
| Q2, where scattered copies sit under a trim | 6 of 6 answered 50, 80 and 110 |
| Q3, which value spreads the copies | 6 of 6 named the spacing value on its owner |
| Q4, what ends a brushed mark has under a round cap | 6 of 6 answered the artwork's own ends |

The spelling made no difference to correctness, which matches the token count. The authors said what they had to guess:

- Whether `spacing` can be keyed. Four of the six raised it.
- Whether the order of `trim`, `brush` and `paint` matters.
- Whether a `stroke` can carry an `animate` child. This came from spelling C, where tracks for brush values sit on the stroke.
- Whether the write-on stays when the brush changes kind, and what control points make a path smooth. Both are gaps in the brief.

The guide entry then gained a sentence for each format question: the order has no meaning, `spacing` takes keys like any scalar, `type` and `orient` change with held keys, and `href` is static.

## How the draft changed

The issue's draft sketched one candidate and asked five questions. This is where the chapter landed on each point.

| The draft | The chapter | Why |
| --- | --- | --- |
| Fit the strip to the whole guide and reveal an interval of it without refitting. At a 50% reveal the artist sees the first half of the strip. | The trim selects the piece and the whole strip is fitted to it. At a 50% reveal the artist sees the whole strip on the first half of the guide. | The format owner's correction in review: clipping the strip is not how a brush works. A reveal of finished artwork is a matte, and a mask already says it. |
| The artwork supplies color and alpha. | The artwork supplies coverage. The stroke's paint stack colors it. | One paint model. Gradients, images, blend modes and stack order work unchanged. Colored artwork is an open item. |
| `art-stroke` and `stamp-stroke` elements beside `stroke`. | A `brush` child of `stroke`. | [Candidates](candidates.md) |
| Scatter admits impressions whose centers are inside the trim interval. On a 100-unit line with spacing 10 and a trim from 0.25 to 0.65 the centers are 30, 40, 50 and 60. | In the trial, copies are placed from the start of each piece: 25, 35, 45, 55 and 65. | It is the stretch rule again: the trim defines the stroke that is drawn. The draft's rule stays under review with the trial. |
| Two overlapping translucent impressions under a translucent paint give 37.5% or 43.75%. | Neither arises. Artwork has no alpha of its own, coverage is a union and the paint is laid once, so a 50% paint gives 50% throughout. | Soft tips and their build-up are an open item. |
| Should a strip fold, clip or need an authored join at a tight bend or a crossing? Which pass covers the other? | It folds and the folded part counts. A corner turns the artwork column about the vertex. Coverage is a set, so no pass covers another. | A set does not depend on how a reader builds the mark. |
| Where does a width handle attach? | Not in the chapter. The artwork carries its own taper. | A width profile is an open item for plain strokes too. |
| What should survive SVG export? | A sampled mark exports as a filled path. The route, the artwork reference and the trim are reported as lost. | SVG has no brushed stroke. |
| Compare a frame reached directly, from frame 0 and by scrubbing back. | The three agree. A mark has no state. | Each sample reads only the values sampled at that instant. |

The draft's notes on paper grain, noise and displacement concern image operations on any drawable. They are not part of a brush and were not taken up here.

## The review of 2026-12-11

The first pass of this record, on 2026-12-06, called the stretch rules ratified. The format owner had not approved them. On 2026-12-11 the owner set what approval takes.

1. The rules read against published standards, which the first pass had not done. [precedents.md](precedents.md)
2. Three corrections to what the first pass claimed.
3. The corner, fold and refit rules recorded as choices among published alternatives, and left as they are.
4. Five things the standards define added to the open list.
5. One rendered example for each change, drawn with original artwork and judged by eye.

No stretch rule changed in the review. One reader fault was found and fixed while the examples were built, and no example draws differently for it. [The fold](#the-fold) The names stay as they are and are provisional: a later review considers what other spelling could say the same rules. Scatter stays a trial and was out of scope.

### Artwork is a box and its ink

**What the first pass said.** The chapter defined the artwork as an SVG file of filled paths. That named a file type where a definition belonged.

**What it says now.** Artwork is a box and its ink: a rectangle, and the set of its points that mark. Every rule reads those two and nothing else, and never a color. A file type is accepted by a rule that says how a file of that type gives a box and an ink, and Level 1 accepts one, the SVG profile. No rule changed, because no rule ever read anything else. The map, the coverage rule and the corner rule are all written on points of the box. [The artwork](../../spec/brush-strokes.md#the-artwork)

**Why it matters.** Every published standard that names line artwork takes a picture. Of the 471 strips made in this work, public and private, 434 were traced from pictures. Tracing is already a reading of a box and an ink from a picture, done ahead of time by `strip.py trace`. A reader that takes a picture directly needs two more rules, for soft edges and for scale. They stay open items 4 and 6.

![One file shown as a picture in its box and laid along a route as a brush](pictures/arrow.webp)

[arrow.nothing](../../examples/brush-strokes/arrow.nothing) uses one 804-byte file twice. At the top left an image paint shows it as a picture, in the file's own blue, inside a hairline drawn on its 400 by 50 box. The large mark is the same file laid along a route by a brush. The route is 1,080 long and the stroke 135 wide, so the box lands 2.7 times larger each way. The mark has the picture's silhouette and none of its color: the stroke's paint gave the vermilion.

**Nearest rival.** The arrow baked as one filled outline gives the same pixels for this still. It loses the route: a change of route redraws twelve curve segments, and the mark cannot be drawn on with a trim. A plain stroke with an attached arrowhead keeps the route and a rigid head, which suits a diagram, and cannot give the inked shaft.

**What the readers showed.** Nothing reads an SVG in two places under two profiles. As brush artwork it accepts a `fill` on the root or on a group, a matching `viewBox` and a decimal `width`. As an image paint it refuses all four. It also draws a picture from a raster at the file's own size, so an enlarged picture goes soft where the brushed mark stays sharp. The example's file keeps to what both accept, and its specimen is drawn at the file's own size. The standalone preview accepts all four both ways.

### One brush for a drawing that changes

**What the first pass said.** That three of the film's four passages need artwork that changes over time, because their texture is redrawn at every pose. It named that as what the film leans on most.

**What it says now.** The film uses one brush. What is redrawn at every pose is the route of each stroke. The first rebuild had traced a strip from the film for each stroke of each pose, 411 in all, and took its own method for the film's. Drawn again with a single strip on every stroke of every pose, the two chalk passages read as the film's chalk. [The film in motion](#the-film-in-motion)

**What the format needs for it.** Nothing new. A static `href` serves, with the geometry keyed a pose at a time, and the chapter now says so beside its animation table. [Animation](../../spec/brush-strokes.md#animation)

![The chalk bulb at its four poses](pictures/chalk.webp)

[chalk.nothing](../../examples/brush-strokes/chalk.nothing) is a chalk bulb redrawn on threes, shown here at its four poses. It is one shape with one path of 14 subpaths, a track of held keys on the path's data, and one stroke with one brush. Each subpath is a piece and each piece takes its own whole copy of the artwork, so the scene draws 56 marks from one 13,262-byte file that it names once. Every mark begins heavy and ends dry, whatever its length, from 54 to 367.

**Nearest rival.** The same four poses baked to keyed filled outlines draw the same picture in 6,449,540 bytes, against 17,068 for the scene and its artwork, and no stroke in them can be moved without baking again. A strip for each stroke of each pose would be 56 files. It would give every mark its own grain, as redrawn chalk has, and one brush cannot: here the drawing boils and the texture does not.

**What the readers showed.** The outside of a sharp corner is one column of artwork swept about the vertex, so grain there is drawn out into smooth arcs. The filament turns on short curves for that reason, and the chapter lists it among its traps. Nothing ends a standalone scene where its last track ends, so the track repeats eight times to give 96 frames.

### Stamps and `spacing` stay a trial

The first pass listed `spacing` and the anchoring of copies among its accepted decisions. The trial is further from ready than that suggested.

- **No reference.** The mirrored references are continuous marks. No scattered mark was mirrored, so no scatter rule has been judged by eye.
- **The unit of `spacing`.** The trial counts it in local units. A copy scales with the stroke width and its spacing does not, so one tip on strokes of different widths needs a different value on each. In the private film study one tip on 311 strokes took 104 values. Brush formats count spacing in tip sizes. [Units](precedents.md#units)
- **What the standards state beside a spacing.** An offset before the first copy, a rule for how whole copies meet the ends, and a seed for anything random. The trial has none of the three. They are open items 10 to 12.
- **Soft tips.** How overlapping translucent copies build up waits on artwork with its own alpha, open item 4.

Stamps were out of scope for this review, so nothing about them was built or drawn. The trial's rules and cases stand as they were and are labeled as a trial wherever they appear: 45 of the 178 expectations belong to it. The chapter's design evidence now holds the four trial rules in their own table, each beside its published alternative. The trial was later [withdrawn](#the-scatter-trial-withdrawn-on-2026-12-13), and [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184) keeps that table.

### The corner

**Published answers.** The skeletal stroke paper of 1993 defines miter, bevel and round joints for the picture. CSS border images, Illustrator's pattern brush and the SVG group's sketch give a corner its own tile. OGC states nothing. [Corners, folds and crossings](precedents.md#corners-folds-and-crossings)

**The chapter's answer, unchanged.** The round joint. The column of artwork at the corner turns about the vertex and covers what it passes over.

**Why it stays.** It is the limit of rounding the corner, so a corner radius can reach zero with no jump in the mark. It takes no parameter, where a miter takes a limit and a corner tile takes artwork made for it.

![A brush check mark with its route drawn over it as a hairline](pictures/check.webp)

[check.nothing](../../examples/brush-strokes/check.nothing) is one path with one sharp corner and two strokes: a pointed-brush strip 128 wide, and a red hairline that is a plain stroke on the same path. The hairline is the route, and it comes to a point. The outer edge of the ink at the corner is an arc about that point. On 21 rays across the 108° turn it lies 61.6 to 61.8 from the vertex, and the artwork's half width at that column is 61.7. Both strokes have the default miter join and butt caps. The hairline shows them and the ink ignores them. The round head is artwork inside the route, and no cap was added beyond it.

![The same corner four ways](pictures/corner-joints.webp)

The same corner four ways. From the left: the example; a plain stroke of the same width with a miter join, which is the outline a mitered picture joint gives; the same with a bevel join; and the example's route with artwork of three bands in place of the strip.

**The cost.** The fourth panel shows it. Each leg's artwork runs straight to the corner, so inside the corner the two legs overlap, and at a corner this sharp the inner half of one leg reaches across the other. Solid artwork hides that, and streaks cross there. Both readers draw it the same way and it matches the rule worked by hand, so it is the rule and no reader fault. The published corrections for a tight bend exist to treat it, and none is taken. [The fold](#the-fold)

**Nearest rival.** A plain stroke with a round join and round caps draws the same outer corner and nearly the same head. It keeps one width to its end, so it has no taper, tail, hairs or gaps.

### The fold

**Published answers.** Three kinds. Keep the plain map along the normal, which folds the artwork back over itself where a bend is tighter than half the width. Deform the artwork in the bend: the skeletal stroke paper of 1993 gives one model that compresses the inside of the bend and one that spreads the deformation between the bisectors of each segment. Adjust the skeleton before mapping, in Asente's paper, or adjust joins and folds by an option, in Illustrator. Where a mark lies over itself, Google Ink stores whether it is covered once or builds up, SVG fills a stroke's outline once, and the 1993 paper keeps the overlap where a path crosses itself. [Corners, folds and crossings](precedents.md#corners-folds-and-crossings)

**The chapter's answer, unchanged.** The plain map. The folded artwork counts as ink, and a place the artwork reaches more than once is covered once.

**Why it stays.** The image of a set has one answer in every reader and takes no parameter. The published corrections do not remove every fold, and the 1993 paper keeps the overlap where a path crosses itself.

![A brush spiral that winds into a solid head over a red disc](pictures/curl.webp)

[curl.nothing](../../examples/brush-strokes/curl.nothing) draws one spiral, traveled inward, with one path, one stroke 84 wide and one brush, over a disc. The half width is 42. The route winds in to a radius of 2.2 and bends tighter than the half width over its last 160 units, and there the artwork box lies over itself six to eight deep. The ink is 70 percent opaque. The head has no hole. All 2,821 pixels within 30 of the pole are one color, the ink once over the disc, and no pixel of the picture is darker.

![The head four ways](pictures/curl-fold.webp)

**Nearest rivals.** The head four ways. From the left: the example; a plain stroke of the same route and width; and the artwork's bent outline filled under the nonzero rule and under the even-odd rule. The plain stroke leaves a hole in the head, in Nothing and in the system renderer that draws the preview's SVG. The bent outline is what a tool draws when it maps the outline and hands it to a fill. Where layers that run forward meet layers that are turned over, their windings cancel under the nonzero rule and the head opens. Under the even-odd rule it opens wherever the count is even. Both are right wherever the artwork does not fold, which is the whole mark outside the head. Painting each layer on its own is a third rival: the 70 percent ink would reach 91 percent under two layers and 99 percent under four, and the disc would vanish under the head.

The bent outline is drawn by the record's own tool, and the panels fill its one path under each rule.

```sh
python3 -I ncf/rfcs/artistic-strokes/tools/strip.py bend ncf/examples/brush-strokes/assets/bristle-brush.svg --guide "$(python3 -I ncf/rfcs/artistic-strokes/tools/artwork/curl_route.py)" --width 84 --canvas 1280 720
```

**The cost.** A reader cannot hand the bent outline to a fill, as the last two panels show. It has to find the set that the folded artwork covers. Both readers do, and building the example found a fault in one. Nothing stopped with an internal error on a hook tighter than the curl's, 550 units along its route. The short ramp on which Nothing's fold line leaves the artwork was smaller there than the spacing of the numbers that hold it. The fault was in Nothing's bookkeeping and not in the rule, and the standalone preview drew the same scene. It is fixed and tested. For an author the cost is texture. Where the artwork lies over itself one layer covers the gaps of another, so the strip's streaks close up toward solid ink in the head. The published corrections exist to keep artwork readable in a bend, and none is taken. A curl also takes care to draw. A point is covered only where a normal of the route passes through it, so a spiral that stops short leaves its middle open, and 12 of this route's 22 cubics lie within 6 units of the pole to close it.

### The trim

**Published answers.** Three. Refit the artwork to the length that exists: Lottie alters a curve before it styles it, the line stylization paper of 2010 calls this the stretching policy and gives its cost, and Cavalry offers it as compressing. Keep the artwork's scale and let it slide on or off the ends, which that paper calls the tiling policy. Fit the artwork to the whole line and uncover part of it: After Effects uncovers finished lettering through a trimmed matte, and Cavalry offers it as cropping. No text read applies a trim to artwork stretched along a line. [A line whose length changes](precedents.md#a-line-whose-length-changes)

**The chapter's answer, unchanged.** Refit. The trim selects the piece and the whole artwork is fitted to it. Uncovering a finished mark is written as a mask.

**Why it stays.** A brush draws the stroke that is there. That was the format owner's ruling on the first renders, which had clipped the strip. The cost is the published one: the artwork deforms as the length changes. Keeping the scale belongs to repeated artwork, open item 2.

![The write-on at six frames](pictures/write-on.webp)

[write-on.nothing](../../examples/brush-strokes/write-on.nothing) writes one dry-brush swash across the frame with one path, one stroke 180 wide, one trim with one track and one brush. Frames 4, 9, 12, 15, 19 and 32 are shown. At every frame the mark is whole, with the strip's wet head at its start and its dry tail at the moving tip. The trim waits at 0, lands at 0.2 on frame 4 as a dab a little longer than it is wide, and sweeps to 1. No frame shows the sliver that a write-on from 0 begins with.

![Refit on the left and the uncovered twin on the right, at four frames](pictures/write-on-versus.webp)

**Nearest rival.** The same finished mark uncovered: [write-on-uncover.nothing](write-on-uncover.nothing) leaves the brushed stroke untrimmed and puts the same keys on a plain stroke inside an alpha mask. Refit is on the left and the twin on the right, at frames 6, 10, 15 and 22. The twin's moving end is a flat cut through solid ink until the cut reaches the real tail. It is the right tool for revealing a finished picture whose texture must not move, since every streak stays where the finished mark has it. Refit is the right tool for a mark that is whole at every frame. Nothing draws the twin. The standalone preview does not draw a stroked mask source.

**The cost, as drawn.** The head and the streaks stretch while the mark grows, most visibly in the slow last frames, and the landing frames flatten the head. Detail shorter than about 50 along the strip did not survive the squeeze to a fifth, so the strip's grain is long. Both are now among the chapter's traps.

### Five more open items

Reading the standards turned up five things they define along a line that the chapter's open list did not name. They are now items 10 to 14 of [the list](../../spec/brush-strokes.md#outside-this-chapter).

| Item | What it is | Where it is published |
| --- | --- | --- |
| 10. A starting offset | A distance before repeated artwork or the first copy begins. Keying it slides a pattern along the line. | OGC `InitialGap`, Esri `offsetAlongLine`, SVG `startOffset`, Skia `phase`, PDF's dash phase |
| 11. Whole copies fitted to the ends | How the count or the spacing gives way so that a piece ends on a whole copy, and what a piece shorter than one copy shows. | CSS `round` and `space`, the CSS draft for justified dashes, Esri's five ending rules, AutoCAD's alignment, Apple Motion's anchoring |
| 12. A seed | A written number and a stated generator for anything random. | Esri, Wacom, Apple Motion, `feTurbulence` |
| 13. A tint | One color laid over artwork that has its own color. | Esri's tint, Illustrator's colorization |
| 14. A shaped tip | A tip outline swept along the line, in place of artwork in a box. | InkML's tip shape, Wacom's vector brush |

None changes a stretch rule, which is why stretch can be approved without them. A stretched copy fills its piece from end to end: the trim's `start` already says where it begins, there is no count to fit and nothing is random. The first three are what the texts that place copies along a line state beside a spacing, so they bear on the scatter trial and on a tiled kind. A tint waits on colored artwork. A shaped tip is another kind of brush. This change has no picture, because nothing in it can be drawn yet. [The table it came from](precedents.md#what-the-sources-define-and-the-chapter-does-not)

## The approval of 2026-12-12

The format owner approved the stretch rules for Level 1 from the five examples of the review, for opaque ink: artwork in which every point either marks or does not, read from the SVG profile. The names `brush`, `type`, `stretch` and `href` are kept as written, which closes the separate review of their spelling. Scatter stays a trial. No rule and no reader changed.

## The tonal proposal of 2026-12-12

Opaque ink marks a point or does not. The tonal proposal lets ink mark a point partly, by a tone from 0 to 1, and reads the tone from a PNG image's alpha. It answers part of open items 4, 6 and 13 and adds no attribute: `href` names the image, and the file's signature says it is one. [Tonal artwork](../../spec/brush-strokes.md#tonal-artwork)

1. **A PNG image is read by its alpha.** Its pixel grid is the box. Its colors are not read, and the stroke's paint colors the tones, as it colors opaque ink.
2. **Between pixel centers the tone is interpolated, and the box edge stays hard.** A picture opaque in every pixel draws exactly the full-box band.
3. **Where parts of the mark meet, the largest tone counts once.** This is the fold rule at every tone. A wash that crosses itself does not darken.
4. **Scattered copies take SVG ink only.** How translucent copies build up stays with the trial.

Each was chosen among the published answers in the [precedents](precedents.md#tonal-artwork), and the format owner approved them for Level 2 from [the wash](../../examples/brush-strokes/wash.nothing). Nothing draws tonal artwork, and six [cases](../../conformance/brush-strokes/tonal/) with 57 observations hold it. The standalone preview reports PNG artwork. Luminance and the picture's own colors are the alternatives the proposal sets aside, because the published readings by lightness run opposite ways and own colors are open item 4.

## The width profile proposal of 2026-12-12

Until this proposal a brushed mark was as wide as its artwork drew it, so every taper or swell had to be drawn into the file. The width profile lets the stroke say how wide the mark is along each piece, so one file of brush texture serves a leaf, a stalk and a hairline. It answers open item 3 for brushed strokes. [Width along a piece](../../spec/brush-strokes.md#width-along-a-piece)

1. **Two attributes on the stroke.** `stroke-profile-widths` lists multiples of `stroke-width`, and `stroke-profile-positions` the fraction of the piece at which each applies. The names are the SVG working group's of 2014, kept as written.
2. **The gradient rules between the positions.** Linear between them, held beyond the first and the last, a step where two are equal, and evenly spaced without positions.
3. **Fitted to each piece, as the artwork is.** A trim refits the profile with the artwork, so a growing mark keeps its taper at its end.
4. **On a stretch brush only, with held keys.** A plain band of varying width needs caps and joins for it, and scattered copies stay with the trial. A malformed list is diagnosed, not fixed up.

Each was chosen among the published answers in the [precedents](precedents.md#width-along-a-piece), and the format owner approved them for Level 2 from [the bamboo](../../examples/brush-strokes/bamboo.nothing). Nothing draws the profile, and five [cases](../../conformance/brush-strokes/profile/) with 54 observations hold it. The standalone preview reports it. Two widths for the two sides, a repeating profile, positions by length and smooth interpolation are set aside for later, each as a value of its own.

## The protected ends proposal of 2026-12-12

A brush file often draws a head and a tail that must keep their shape, such as the blunt landing of a flat brush or the point of an arrow. Under the stretch rule they stretch with the rest, so one file looks different on every length of mark. Protected ends keep them. They answer open item 1 for the two ends of the artwork. [Protected ends](../../spec/brush-strokes.md#protected-ends)

1. **One attribute on the brush.** `slice` gives the head and the tail as lengths of artwork in its own units, and one value slices both. The name follows CSS's `border-image-slice`, kept as written.
2. **Ends in proportion at the stroke width.** One unit of artwork spans as far along the piece as it does across it. The length of an end follows `stroke-width`, not the width profile.
3. **One factor for a short piece.** Below the length of the two ends, both shrink together until they meet, as CSS reduces border image widths.
4. **A middle that is never empty, and held keys.** Slices that leave no artwork between them are diagnosed. `slice` has no effect on scattered copies.

Each was chosen among the published answers in the [precedents](precedents.md#protected-ends), and the format owner approved them for Level 2 from [the bars](../../examples/brush-strokes/bars.nothing). Nothing draws protected ends, and six [cases](../../conformance/brush-strokes/slice/) with 67 observations hold them. The standalone preview reports them. Anchors inside the artwork, slices given as percentages and ends with a length of their own are set aside for later.

## The loop proposal of 2026-12-12

A ring painted by hand runs on past where it landed, and its tail lies over its head. Under the Level 1 rule a brushed trim of more than one lap drew one lap, whose two ends met at the seam, so a brush could not close a ring that way. [Closing a loop](../../spec/brush-strokes.md#closing-a-loop)

1. **The trim's span, past one lap.** On a single closed contour, a brushed span of more than one lap is one piece that begins at the fractional part of `start` and runs on past its start. No name is added, and the Level 1 rule now covers exactly one lap.
2. **One mark.** The passes are laid once, by the rules for any piece. A corner at the seam turns the artwork column, and tones take the largest.
3. **Plain strokes unchanged.** A plain stroke still paints its closed band once.
4. **A limit on laps.** A reader may limit the laps of one piece and reports a span beyond it. Nothing allows 64.

Each was chosen among the published answers in the [precedents](precedents.md#closing-a-loop), and the format owner approved them for Level 2 from [the circled spot](../../examples/brush-strokes/circled.nothing). Nothing draws it, and four [cases](../../conformance/brush-strokes/loop/) with 33 observations hold it. The standalone preview reports it. A starting offset, open item 10, stays open: the fractional part of `start` already says where a lap begins.

## The approval for Level 2

On 2026-12-12 the format owner approved the four proposals above from [the wash](../../examples/brush-strokes/wash.nothing), [the bamboo](../../examples/brush-strokes/bamboo.nothing), [the bars](../../examples/brush-strokes/bars.nothing) and [the circled spot](../../examples/brush-strokes/circled.nothing), with every rule as recommended. They are the first rules of [Level 2](../../spec/README.md#level-2), which adds to Level 1. The owner settled three questions with them.

- **The loop rule's change to Level 1 stands.** A brushed span of more than one lap, which Level 1 drew as one lap, runs on past its start at Level 2, and a reader of Level 1 alone reports it.
- **The names are kept as written.** `stroke-profile-widths`, `stroke-profile-positions` and `slice` are no longer provisional. As core names they are no longer free for a host's own metadata.
- **Nothing was the only reader at the first approval.** The standalone preview then read Level 1 and reported each of the four additions by name. A second implementation remained open work. [TODO](../../TODO.md)

The approval changed no proposed rule and no reader. The standalone preview implemented all four rules on 2026-12-13. [Current reader support](../../AGENT_READINESS.md#level-2-brushes)

## The scatter trial withdrawn on 2026-12-13

Before the chapter landed, the format owner asked that it hold only ratified rules, and that each need still open wait in an issue of its own unless adding it later would change a valid document. Every open need adds a value, an attribute or a construct that is an error today, so none would. The scatter trial was withdrawn from the chapter, both readers, the type model and the cases: `type="scatter"`, `spacing` and `orient` on a brush, the limit of 65,536 copies on one piece, and 45 of the 178 expectations, in four scenes and three lines of the diagnostics case, with one line in each of three Level 2 diagnostics cases. Three Level 2 rules that named scattered copies fell away with it, on tonal artwork, a width profile and `slice` on a scatter brush. `type` keeps one value, `stretch`, and its held keys, so a second kind adds a value. The diagnostics case gained one line for a `type` key that is not held, which the removed held-type case had checked. [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184) records the trial's rules, cases and open questions, with pictures. No stretch or Level 2 rule changed.

## Decisions

The chapter makes these. Each is in its [decision table](../../spec/brush-strokes.md#design-evidence) with its alternative. The owner approved them with the stretch rules on 2026-12-12.

1. **The trim selects pieces and the artwork is refitted to each.** It is [one published answer of several](#the-trim).
2. **The brush is a child of the stroke.**
3. **The artwork supplies coverage and the stroke's paint colors it.**
4. **Coverage is the image of the ink, as a set.** A tight bend folds the artwork and the fold counts. It is [one published answer of several](#the-fold).
5. **A corner turns the artwork column about the vertex**, through the smaller turn. An exact reversal is a clockwise half turn. It is [one published answer of several](#the-corner).
6. **A piece is an open run, including a whole lap.** A lap's two ends are not joined.
7. **A lap begins at the fractional part of `start`** on a single closed contour whose trim spans exactly one lap. It covered longer spans too until the [loop rule](#the-loop-proposal-of-2026-12-12) narrowed it, and a reader of Level 1 alone now reports a longer span.
8. **Artwork is a box and its ink, and Level 1 accepts one file type**: a narrow SVG profile read as filled paths. Anything a viewer would show differently is diagnosed.
9. **Caps and joins are inert and stay valid.**
10. **A brushed stroke is centered.** Other alignment is diagnosed, on open contours as well, which keeps the spelling free for aligned brushes.
11. **Text and boolean geometry take no brush**, for the reason they take no trim.
12. **`href` is static and `type` takes held keys.**

In the withdrawn first pass, copies were anchored to the piece, `spacing` took scalar keys in local units and `orient` took held keys. The trial temporarily reserved `spacing`. The [later decision](#scatter-animation-decision-of-2026-12-13) changed the anchor and retained both key types. [Why the trial is not ready](#stamps-and-spacing-stay-a-trial)

## What building it changed

| Finding | Change |
| --- | --- |
| The first reader fitted the strip to the whole contour and clipped it to the trim. The owner rejected that picture. | Pieces come first. The artwork is fitted to each piece. |
| A stroker leaves the inside of a tight bend open, where the swept segment covers it. | A full box is defined by the sweep. Both readers test against a brute-force sweep. |
| A contour that doubles straight back has no smaller turn. | A reversal is a clockwise half turn. Case 14 holds it. |
| A whole lap had no stated start once a trim wraps. | It begins at the fractional part of `start`. Cases 04 and 15 hold it. |
| A scattered copy meant for the exact end of a piece fell either side of it by rounding. | A copy within a 10⁻⁵ share of the length sits on the end, and a lap drops the copy that would land on its start again. |
| Artwork with `opacity`, `defs`, a stroked path or a scaling `viewBox` drew differently in a viewer than in a reader. | Each is diagnosed at the brush. The profile lists what is read. |
| Fills built from parts that only share an edge showed seams in Skia, and many parts meeting at one point lost coverage. | Both readers build a mark from parts that overlap. The Nothing notes record it. |
| The standalone preview turned an `orient="auto"` drawable to 0° when it sat a rounding step before the end of a curve. | Fixed in the preview. It affected attached drawables as well as scattered copies. |
| Nothing started the contour of a `circle` and an `ellipse` at the top. The format starts it at the rightmost point. | Fixed in Nothing. A trim on a circle now measures from the same point in both readers. Case 04 holds it, and fails with the old start. |
| Nothing could not read some traced artwork. Skia returned no union for an outline that met the artwork box, or lay inside another, and ran for more than a thousand segments without a crossing. The [film passages](#the-film-in-motion) found it. | Nothing resolves the artwork's outlines itself when Skia returns none. Its tests hold the resolver to the fill rules and to Skia's answer where Skia gives one. The standalone preview resolves artwork another way and read every strip of the film study. |

## What stayed private

Two more mirrors were made from real artwork and are not in the repository. Their licenses do not allow it.

- **An ink ensō on paper**, from a photograph published under CC BY-SA 3.0. The strip was traced from the photograph along a ring guide with `strip.py trace`. The brushed scene's last frame against the photograph, inside the band the mark occupies, has an overlap over union of 0.9858, with 0.68% of the band's pixels disagreeing.
- **The reference film** named in the issue. The film is its studio's work, and the materials the studio shares are for educational and personal use only. First a swept ribbon was traced from one frame into a strip, along a guide through eight points. That strip stretched along the guide has an overlap over union of 0.9808 against the frame. A second scene rebuilt the look of the shot from three stretched strokes on the one path: a blurred glow, the body and a bright core. Then four passages were [rebuilt in motion](#the-film-in-motion).

Both figures were re-measured with the readers as they now stand. The studies, their sources and their scripts are kept outside version control under Nothing's private study folder. So is a still that draws five published placement rules on one frame of the film. [Drawn on one frame](precedents.md#drawn-on-one-frame)

On 2026-12-11 five passages from four more of the studio's films were mirrored in motion on the same terms, to ask which tool a designer would choose for each element and what the format lacked. Their findings are in the precedents. [Five passages in motion](precedents.md#five-passages-in-motion)

On 2026-12-12 three of those passages were rebuilt on the same terms with the four proposals, to see what each fixes in motion and what it leaves. [Three passages rebuilt](precedents.md#three-passages-rebuilt)

### The film in motion

After the first pass, four passages of the film were rebuilt as scenes and played beside it. They hold 133 of the film's 2,935 frames. Three of them run on from one another and cover its first 112 frames. The format owner set the bar: a rebuild is judged by eye beside the film, without a pixel score. Each passage was written with the brush, and again without it as outlines traced from the film and keyed a pose at a time. Nothing drew every version.

| Passage | Frames | Written with the brush | What the film does |
| --- | --- | --- | --- |
| A point of light draws a thin trail | 55 | One path and three brushed strokes, one a tone, with a star attached at the end of the trail. A field of hatching shows through an alpha mask whose source is the brushed trail. | It holds each pose for three frames. The trail keeps drifting after it is drawn, so the path takes a held key a pose. |
| The trail thickens into chalk loops | 18 | Each thick stroke of each pose is a brushed stroke on its own middle line, with a strip unbent from the film. There are 100 strokes over six poses. | It redraws the chalk at every pose. |
| Three chalk rings turn about a core | 39 | The same, with 311 strokes over 13 poses. | The same. Rings that cross are found as separate pieces. |
| A ribbon sweeps through the frame | 21 | A path a pose, with a strip a pose and tone over blurred copies for the glow. | Its texture changes at every pose, its width follows perspective and the frame cuts its ends. |

By eye the brushed versions read as the film's strokes. Their shapes sit where the film's do at every pose that was looked at, and the chalk edges are the film's own. The traced versions read as a posterized film. The differences are in what a stroke does not carry. A blurred plain stroke stands in for the light around the film's chalk. Gradients and a coarse, blurred outline of its warm paint stand in for the painted sphere. Its planets are left out.

What the passages say about the format:

- **The stretch rules held.** A trim over a tapered strip is the film's write-on for as long as the trail stays where it was drawn. One fixed route with a trim window matched the newest 300 to 500 pixels of the trail and missed the older loops, which had moved. No rule changed.
- **The film uses one brush.** The first rebuild traced a strip from the film for each stroke of each pose, 411 strips in all, and took that for a texture that changes at every pose. The texture does not change. The two chalk passages were drawn again with a single strip, one clean stretch of one film stroke, on every stroke of every pose. That is the format as it stands and both readers draw it. By eye it reads as the film's chalk. What changes from pose to pose is the route of each stroke. [One brush for a drawing that changes](#one-brush-for-a-drawing-that-changes)
- **Stretching pulls the grain on long strokes.** It is the one flaw of the single strip, on the long rings. Laid end to end at its own proportions by an adapter outside the format, the same chalk has no such flaw. Repeated artwork is open item 2. The chalk began as a picture and was traced into the profile, so a picture as artwork, open item 6, would save that step.
- **One tone a stroke.** A mark with a dim tail, a body and a bright core is three strokes on one path, each with its own strip, and a trim is repeated on all three. Colored artwork would make it one.
- **The ribbon was not drawn again.** It was written with a strip a pose. A width profile and protected ends would let it keep one strip while its width follows the perspective. That is a guess until it is drawn.
- **A texture that stays still while the mark moves is a mask.** The film hatches its trail with ticks fixed to the screen. A field of lines under an alpha mask of the brushed stroke draws that today, in Nothing.
- **Most of the film is not brushwork.** Two more shots that were studied draw even hairlines with dots, which are plain strokes. Most of the rest is painted and three-dimensional imagery.

## Open

The remaining [#191 proposals](https://github.com/gridaco/nothing/issues/191) are deferred to a future cycle. The original list covered ends anchored inside the artwork, tiles, width beyond a brush profile, colored artwork, scatter, other sources, aligned brushes, contours without an authored direction and artwork that changes over time. [Five more ideas](#five-more-open-items) included a starting offset, whole copies fitted to the ends, a seed, a tint and a shaped tip. Level 2 now covers scatter, phase and a seed for size and angle. Automatic fitting and the other unresolved controls remain [outside the chapter](../../spec/brush-strokes.md#outside-this-chapter).

The [film passages](#the-film-in-motion) lean on repeated artwork and on a picture as artwork in two passages of four, on colored artwork in two, and on a width profile and protected ends in one. The first pass said three of them needed artwork that changes over time. None was shown to. Rebuilding three of the passages of 2026-12-11 showed why an artist might want an end that fits its pull, a mark uncovered as it grows and a swell that changes while it is painted. The [progressive brush](#progressive-stretch) addresses the second. The first is deferred and the third belongs to stroke animation. [Three passages rebuilt](precedents.md#three-passages-rebuilt)

## What the readers do not do

The standalone preview fits outlines to 0.01 local units. Nothing tightens the fit under magnification. Both build at most 16,777,216 points for one stroke. Both read the Level 1 and Level 2 artwork profiles and reject unsupported files. The standalone preview does not draw a stroked mask source, so it cannot run [enso-matte.nothing](enso-matte.nothing) or the masked case. `strip.py` reads filled paths and decodes images through ffmpeg. Its `bake` command handles one brushed stroke on a static open path.

## Dropped drafts

Three files from the first pass were removed once the reference changed to the Commons ensō. Nothing else depended on them.

- `enso-art-stroke.nothing` wrote a 520 × 715 ensō in spelling A with a trim from frame 0 to 36. `respell.py spell enso-brush.nothing A` prints the current scene in that spelling.
- `assets/bristle-strip.svg` was a 218 × 100 bristle strip cut from path 8 of "Patterns for paintbrush imitation 02" by Qexilber on freesvg.org, CC0. The ensō strip replaced it.
- `assets/enso-baked.svg` was a 227,511-byte baked outline of that first scene. `strip.py bend` and `strip.py bake` produce the same kind of output from the current scene.

## Scatter animation decision of 2026-12-13

The format owner chose fixed centers on the original contour and independent
phase after comparing four animated edits on the same willow trail.
Extending the visible end from zero produced the same drawing in both trials.
Moving the visible start shifted every surviving leaf in the withdrawn trial.
With fixed centers it removed only leaves passed by the cut. Moving both cuts
carried a row of six leaves in the earlier trial and revealed five or six
stationary leaves in the new one. An independent phase made both rows travel.

[Skia's rotating path effect](https://github.com/google/skia/blob/main/src/effects/Sk1DPathEffect.cpp)
with zero phase on a previously trimmed line starts at the cut.
Compensating for the missing distance preserved the original centers in
the comparison. The owner prioritized independent animation of an erase
and a slide. The [Level 2 rule](../../spec/brush-strokes.md#scattered-copies)
and [editable example](../../examples/brush-strokes/scatter/willow.nothing)
record that decision. The withdrawn trial above remains historical evidence.
The owner also chose local spacing after watching the width double from
24 to 48 on a fixed route. A constant spacing of 96 kept all 13 leaves
in place. Keying spacing from 48 to 96 alongside width moved the leaves
and reduced their count from 26 to 13. Independent scalar tracks allow
both edits. [Spacing case](../../conformance/brush-strokes/14-scatter-spacing.nothing)

### Overlapping copies

On 2026-12-13 the owner approved two ways for a scatter brush to combine the
alpha of its copies. [The rule](../../spec/brush-strokes.md#overlap-of-scattered-copies)
defaults to `accumulate`. A trail of smoke becomes denser when the gaps close.
With `max` a band of light can widen without a brighter center where two
identical soft spots meet. Stretch keeps its existing maximum coverage.
Automatic fitting is deferred. The owner subsequently chose [traveling variation](#variation-travels-with-the-copy).

The first comparison used one compound stretch stroke for maximum coverage
and separate translucent strokes for buildup. The
[editable comparison](../../examples/brush-strokes/scatter/overlap.nothing)
uses a single scatter stroke for each row. Its tip contains alpha 128.
At frame 44 the three overlap columns give coverage bytes 128, 128 and 128
above and 128, 192 and 223 below. Fading the group then scales each result
once. The study keeps tip alpha, stroke paint and group opacity independent.

The choice belongs before the paint stack. Two 50% samples and one 75% sample
both produce 75% accumulated coverage. Their maxima differ. A later change of
opacity cannot recover that distinction. Conversely, maximum coverage loses
the number of copies. Splitting copies among strokes can emulate buildup but
requires the author to maintain the partition as paths and spacing change.

- [Apple Motion](https://support.apple.com/guide/motion/style-pane-controls-motn9f4a08f2/6.4/mac/26.6)
  normally composites the dabs and separately controls the opacity of the
  stroke. This informs the scatter default.
- [Drawpile](https://docs.drawpile.net/help/common/update2x3x0.html) distinguishes
  Direct Build-Up, Indirect Soft and capped Wash. [Blender Grease Pencil](https://docs.blender.org/manual/en/5.0/grease_pencil/materials/properties.html)
  offers Self Overlap on its stroke material. These choices address the same
  artistic need. They do not specify our exact alpha arithmetic.
- [Google Ink](https://github.com/google/ink/blob/main/ink/storage/proto/brush_family.proto#L580-L618)
  records self-overlap on a coat. Its discard option is incompatible with a
  stamped texture. NCF can take a maximum even for a PNG because
  the image supplies only the mask and the stroke supplies its color.

### Automatic end fitting

On 2026-12-13 the owner deferred automatic end fitting for [#184](https://github.com/gridaco/nothing/issues/184).
Growing a straight path with spacing 92 leaves the existing centers still.
The last center may fall short of the endpoint. This is an accepted cost.

In the comparison, fitting both ends by rounding the number of intervals
made the row jump. The path grew from 592 units at frame 18 to 598 at
frame 19. The nearest number of gaps went from six to seven. The fifth
center after the start moved back about 66 units while the line grew by six.
Only the length changed. The trim stayed fully open.

Keeping seven leaves throughout instead gave continuous movement, at the
cost of changing the distance between leaves. On that straight path the
author can key spacing to one sixth of its length. The study used ordinary
spacing keys for both fitted rows. A fixed count for arbitrary changing
curves would be a separate decision. The [endpoint and seam rules](../../spec/brush-strokes.md#measured-boundaries)
leave the selected spacing unchanged.

## Variation travels with the copy

On 2026-12-13 the format owner chose B for [#184](https://github.com/gridaco/nothing/issues/184).
In the comparison a row advanced by 216 units at spacing 96. Then spacing
grew to 120 with phase held still. In A the same pattern repeated at every
whole period. The leaf under observation changed shape twice during travel
and once while the gaps widened. In B its scale and angle stayed with it
through all three crossings. Both choices let trim hide the first leaves
without changing the others.

The [Level 2 calculation](../../spec/brush-strokes.md#seeded-variation) uses the signed
index of the moving copy, its original subpath and a seed. Phase can move
by one spacing and restore the centers while different leaves occupy
them. To close an exact loop the [example](../../examples/brush-strokes/scatter/seeded.nothing)
returns phase and spacing to their initial values. A closed path does
not promise that an exiting leaf returns at the seam.

The owner chose uniform scale and rotation as the first two independent
controls. Their amounts can grow from zero without changing the underlying
draws. A held seed key deliberately changes the pattern. Random spacing,
sideways movement, opacity changes, a new draw per frame and a generator
for other effects remain outside this decision.

[Motion](https://support.apple.com/en-ie/guide/motion/motn173b5958/mac)
offers separate scale and angle randomness and a seed.
[Wacom Universal Ink](https://github.com/Wacom-Developer/universal-ink-library/blob/main/uim/model/inkdata/strokes.py#L769-L771)
stores a seed on a stroke. The signed index and the exact word calculation
are local choices. The test vectors in the [shared implementation](../../shared/scatter.rs)
let another reader reproduce the result without relying on a library's
random number sequence.

## Progressive stretch

The format owner chose to keep refit as the default for
[issue 185, item 2](https://github.com/gridaco/nothing/issues/185).
With the [progressive type](../../spec/brush-strokes.md#progressive-reveal)
a positive end slice supplies the reach of the advancing bristles (C).
Otherwise the trim cuts straight across (A). The other candidate moved
a copy of the actual end along the strip (B). That temporarily filled
dry gaps and erased the extra ink as the end moved on. With C a gap
may interrupt the tip. The [comparison](../../examples/brush-strokes/progressive/progressive.nothing)
also shows why refit remains useful for a short stroke that needs both
of its original ends at every frame.

A mask over the finished image can uncover both visits to the same
place. The brush knows their order. Selecting by distance keeps later
ink out of the first pass, for [SVG](../../conformance/brush-strokes/19-progressive-crossing.nothing)
and [PNG](../../conformance/brush-strokes/tonal/11-progressive-crossing.nothing).
The advancing edge caps translucent ink at the strongest alpha reached from
the end of its row. Multiplying two half-opaque samples would
reduce the result to a quarter opacity.

With `stretch-progressive`, moving the trim keeps the artwork and width
profile fixed. Changing the route itself still changes their fit.
Use `stretch` for shifted or repeated laps on a single closed contour.
Automatic end fitting is deferred. Interpolating width profiles belongs
to separate stroke animation work.

## Level 2 decisions of 2026-12-14

The format owner approved the following rules for [#184](https://github.com/gridaco/nothing/issues/184) and [#185, item 2](https://github.com/gridaco/nothing/issues/185).

### Required brush type

A static `trim-mode` in the local trial left a visible compatibility problem.
Both older readers treated the unknown attribute as host metadata and
rendered a refit. At frame 46 of the [comparison](../../examples/brush-strokes/progressive/progressive.nothing)
the dry gap then moves instead of staying in its final position. Both
readers rejected an unknown `type` on the brush and on a future held key.
The [glTF required extension rule](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#specifying-extensions)
illustrates why an essential effect without an authored fallback needs
explicit reader support.

The required, held `type` now selects `stretch`, `stretch-progressive`
or `scatter`. Authors who want independent repeating choices of brush family
and fit must combine them into changes on this track. The two trim cuts keep
independent tracks. Host `trim-mode` data stays opaque. Check
[the six new core names](../../spec/README.md#brush-compatibility) for collisions.
The [seed and draw order](../../spec/brush-strokes.md#seeded-variation)
are fixed because changing them would alter existing paintings.
[Filter Effects turbulence](https://www.w3.org/TR/filter-effects-1/#feTurbulenceElement)
also specifies its generator, channel order and a test value.

### Scatter boundaries

The original scatter proposal used a tolerance of one hundred-thousandth
of the route length. That can equal a whole spacing on long routes.
The [Level 2 rule](../../spec/brush-strokes.md#measured-boundaries) caps the
tolerance by applying the same fraction to the shorter of the contour
and the spacing. [SVG distance along a path](https://www.w3.org/TR/SVG2/paths.html#DistanceAlongAPath)
recognizes that length calculations can differ. The specific tolerance
and choice of who owns the seam are local design choices.

A missed center loses a complete mark. Duplicate coverage turns two
coincident half-opaque tips into 75% ink. The readers test both effects
on a [circle and fractional square](../../conformance/brush-strokes/20-scatter-boundaries.nothing).
The [lap test](../../conformance/brush-strokes/10-scatter-lap.expect)
also checks the last instant before a phase wraps. An exclusion band at
the seam alone could briefly reduce four evenly spaced marks to three.

[Blender's length sampler](https://github.com/blender/blender/blob/19b49268ac05cb5f3acdecb16927c0342a6836f8/source/blender/blenlib/BLI_length_parameterize.hh#L134-L146)
normally includes the endpoint on open routes and omits it on cyclic ones.
[QGIS](https://github.com/qgis/QGIS/blob/5b0b2c9482bd2c3eef17796398b82d88ce49a0b5/src/core/symbology/qgslinesymbollayer.cpp#L1717-L1721)
discards a repeated closing symbol.
[Skia](https://github.com/google/skia/blob/1e31a8372dd5764c3756f199e4eead4ac6a14718/src/effects/Sk1DPathEffect.cpp#L33-L44)
excludes even an open endpoint. An inclusive cut here lets an artist
finish a trail on its last leaf. On a ring, measure across the seam.
At spacing 100 on a 400-unit ring, a cut at 399.9994 reaches the mark at
zero, 0.0006 away. Two cuts can reach the same mark, which counts once.

### Progressive ink and artwork depth

The [progressive front](../../spec/brush-strokes.md#progressive-reveal)
keeps an artist’s dry gaps even when the moving tip contains ink.
[Cavalry](https://cavalry.studio/docs/nodes/shapes/common-attributes/)
offers a similar choice of full or trimmed fit for gradients. [Krita texture
modes](https://docs.krita.org/en/reference_manual/brushes/brush_settings/texture.html)
include taking minimum alpha and multiplying. Capping the source by the
strongest bristle reached keeps half-opaque ink half opaque under a
half-opaque tip. The one-sided reach rule is specific to this brush.
Keeping a progressive reveal inside one authored lap preserves its
existing seam and avoids specifying how a second pass repaints the first.

Both readers traverse nested SVG groups iteratively. The chapter retains
arbitrary nesting as in [SVG groups](https://www.w3.org/TR/SVG2/struct.html#Groups).
Reader budgets remain independent, as illustrated by
[librsvg's implementation limits](https://gnome.pages.gitlab.gnome.org/librsvg/devel-docs/security.html).
The nesting regression reaches 8,192 groups with inherited presentation
and checks the following sibling. This test size sets no format limit.
