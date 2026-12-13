# Level 1 conformance cases

The [compound-trim scene](compound-trim.nothing) has two animated paths of length 64. Both reach a pen lift at frame 6 of 8. The top stroke finishes its first line with a round cap and the second stroke finishes its square with a miter join. Neither starts the next line until after frame 6. The bottom stroke selects the last eight units before a lift and the first eight after it.

The [compound-path scene](compound-path.nothing) repeats two same-direction rectangles as painted geometry, a geometry mask and an intersection operand. Sample (12,12), (36,12) and (60,12). The centers are white at base and frame 0, and transparent at frame 1. The outer bands stay white.

[Font resolution cases](fonts/README.md) exercise missing families, glyph fallback, source preservation and relocated font environments.

The [boxed geometry cases](boxed-geometry/README.md) distinguish proportional
registration from fixed clearance during a resize, track children of a rotated ellipse as its width reaches zero, and test a centered rectangle before and after independent angle and width changes.

## Published reference examples

The [reference example manifest](reference-examples.json) records the sampled
scene, viewport, addresses, local resources, explicit font bindings and
independently prescribed pixel observations. The checker tests those
observations against the rendered RGBA pixels before encoding, then compares
the decoded delivery images to those pixels. The generated JSON carries the
selected XML excerpt verbatim, optional example description, sample captions,
and hashes of the complete source and declared resources. Each example bundles
the complete scene as `source.nothing` and preserves scene-relative asset
paths. The manifest identifies the pinned fonts to supply to the preview CLI.
The fonts stay in their fixture locations.

| Published example | Derivation for the image checks |
| --- | --- |
| First scene | Subtract and add half the 40-unit rectangle extent on both axes of its translated center (28, 28), giving the painted interval [8, 48) on each axis. |
| Centered rectangle | The [boxed geometry cases](boxed-geometry/README.md) give the painted intervals and independent registration boxes. |
| Road arrow | The authored legs have lengths 60 and 40. The [attachment expectation](attached-drawables/01-road-arrow.expect) gives the translated origin and bearing of the marker. Probe inside the arrow and on each side of the stripe’s endpoint. |
| Signature | The [hand-authored path](signature-write-on.nothing) uses cubic Bézier segments for both the lettering and its underline. Summing chord lengths at 1,000 equal parameter intervals per cubic gives approximately 691 and 205 units, putting the pen lift just after frame 74 of 96. Check ink at the opening, letter end and underline, and white where the reveal has yet to arrive. |
| Paint swatches | The linear ramp samples both endpoint colors outside [24, 80] and their midpoint mix near x = 52. The separate solid stack composites the upper paint at alpha 128/255 onto opaque navy. |
| Editable cutouts | Probe inside and outside the circular cutter, the hollow O, a transparent letter stem and the later white rule. The [reparenting and text cases](#reorder-or-reparent) also exercise edits to the operands. |
| Frosted panel | The [layer effect observations](#layer-effects) identify the white exterior stripe, its darker interior, lift on the neighboring dark pixel, the sharp yellow foreground, and the shadow tinted by the panel’s alpha. |
| Caption | The [font case](fonts/README.md) gives independent font advances and baseline locations. Probe the opaque square letters, the gap between baselines and the fallback glyph ink. |
| Camera cuts | The [camera positions](#camera-cuts) come from applying the selected camera map to the marker center. The viewport background stays fixed. |
| Moving card | The [card observations](composition-card.md) derive the two source clocks, the sampled background colors, and the stripe positions from the authored keys and placement transforms. |

Use resvg 0.44.0 and Pillow 10.4.0. Regeneration also uses cwebp 1.6.0 from
the [WebP CLI release](https://developers.google.com/speed/webp/docs/precompiled).
From the repository root:

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
(cd ncf && cargo install --locked resvg --version '=0.44.0')
python3 -m pip install Pillow==10.4.0
(cd ncf && cargo build --locked -p ncf-preview)
python3 ncf/conformance/reference_examples.py ncf/target/debug/ncf-preview --write
python3 ncf/conformance/reference_examples.py ncf/target/debug/ncf-preview --check
python3 -B ncf/conformance/test_reference_examples.py ncf/target/debug/ncf-preview
```

Review and commit the generated WebPs, manifests, and downloadable source
copies in [docs/media](../docs/media/). If a case or frame is retired, remove
its obsolete output deliberately before regenerating. The CI check renders
with closed font environments and verifies the media tree, source bytes,
metadata, and lossless image pixels in place. The website stages this checked
bundle during development and build and serves it at `/format/`.

## Running the wider conformance cases

These cases give expected observations for implementers of the review draft.
They cover document structure, sampled values, rendering, and source patches.
Use a transparent destination for shape samples unless a case supplies a
backdrop. Sample interiors away from antialiased edges. A diagnostic should
identify the source owner and the violated rule.
[Specifications](../spec/README.md) · [SVG rectangle exchange](rectangle.md) · [Canonical specimen](../examples/canonical-draft.nothing)

Start with the [moving-card edit walkthrough](composition-card.md) to exercise
framing, source time, editable text, independent strokes and group opacity in one shot.

The [attached-drawable cases](attached-drawables/) pair each scene with a
hand-derived `.expect` file. Positions and angles are in scene coordinates.
An address such as `0/1` denotes the second drawable under the first scene
drawable. `0/mask` denotes its mask source. A case can change the frame,
caller viewport, or one source value before its next observation.

```sh
cargo build --locked --manifest-path ncf/Cargo.toml -p ncf-preview
python3 ncf/conformance/check_attached_drawables.py ncf/target/debug/ncf-preview
```

The runner reads transforms and paint order from the emitted SVG and checks
reported diagnostics. It also exercises the [four authoring briefs](../rfcs/attached-drawables/authors/).
Both font requests in these scenes bind to a purpose-built static font. At
1,000 units per em its advance is 600, its `hhea` ascender is 800, and its
descender is −200. The face requests OS/2 typographic metrics of 680 and
−320, and its glyph ink runs from −50 to 600. Those distinct values expose
which bounds the consumer used. Tests can predict exact positions with the preview's
ordinary shaping and layout. The [font generator](attached-drawables/make_font.py)
reproduces the committed face with fontTools.

The [SVG preview probes](check_preview.py) render temporary edits to the
moving card, [rectangle](rectangle.nothing) and [subtraction](cutout.nothing) through
the Rust CLI. [Run the checks](../tools/ncf-preview/README.md#checks)

### Brushed strokes

The [brushed-stroke cases](brush-strokes/) pair each scene with a hand-derived
`.expect` file. The standalone preview and N4 share 828 expectations across
53 scenes for Levels 1 and 2. The 369 checks on the first 33 scenes grew
by 303 for [scatter](../spec/brush-strokes.md#scattered-copies)
and 156 for [progressive reveal](../spec/brush-strokes.md#progressive-reveal).
The [boundary case](brush-strokes/20-scatter-boundaries.nothing)
checks an exact half lap, a pen lift, a decimal corner, a host namespace
and cuts within and beyond tolerance on both sides of a closed seam.
The new cases are original CC0-1.0 work.
The three seeded scenes reuse [tip.svg](brush-strokes/assets/tip.svg) and
[even.png](brush-strokes/tonal/assets/even.png). The progressive scenes
add [two SVG bristles](brush-strokes/assets/bristles.svg) and a
[translucent strip](brush-strokes/tonal/assets/bristles.png) generated by
the tonal script.

The collapsed corner scene, its two SVG rails, the single-column PNG and
the malformed SVG test file are original work dedicated to the public
domain under CC0-1.0.

- `frame N: ink X Y` can add an expected `#RRGGBBAA` color. For a translucent
  color, choose a point with no paint underneath.
- `frame N: clear X Y` requires zero coverage.
- `frame N: diag <element> reason` names the element at the source location
  and gives an identifying phrase from the diagnostic. For example,
  `frame 4: diag <stroke> centered` checks the stroke whose
  alignment changed, even though an `animate` child supplied the value.
  Both runners check the owner and the phrase. Mentioning the element in
  the explanation alone does not count.
- `edit: old -> new` replaces one unique run in the original scene. The
  observations that follow apply to that edit until the next `edit`.

Run the preview check from the repository root with `resvg` on PATH and
Pillow available to Python. CI uses resvg 0.44.0 and Pillow 10.4.0.

```sh
cargo build --locked --manifest-path ncf/Cargo.toml -p ncf-preview
python3 ncf/conformance/check_brush_strokes.py ncf/target/debug/ncf-preview
```

An ink or clear observation holds over a disc of radius 1.5 about its point.
For SVG outlines the runner tests twelve points on two rings of each disc.
For tonal masks and plain strokes it renders the SVG with `resvg` and checks
the pixel under the center at one pixel per unit. Color checks allow two
levels per premultiplied channel. N4 checks rendered pixels on a clear canvas. [Brush strokes](../spec/brush-strokes.md)

| Cases | What they establish |
| --- | --- |
| `01-refit` | The artwork is refitted to the trimmed piece at each frame and after the contour is lengthened. |
| `02-corner`, `10-reversal` | Square-cut ends, the turn of the artwork column about a corner, the clockwise half turn where a contour doubles back, and inert caps and joins. |
| `03-fold` | Coverage through a bend tighter than half the width, laid once under a translucent paint. |
| `04-lap`, `05-seam` | A closed contour as one open lap, the point where the lap begins on a rectangle, a circle and an ellipse, and a piece that runs through the seam. |
| `06-pieces`, `11-closed-pieces` | One fitted copy for each piece of a compound path, for open and for closed contours. |
| `07-artwork` | Inherited `fill`, a `fill-rule` on a group and on a path, a hole, ink beyond the box and a color that is not read. |
| `08-diagnostics` | Missing `type`, malformed artwork, inside and outside alignment, a held key that switches to outside alignment, and invalid scatter settings. |
| `09-paint` | Two brushed strokes on one contour and a paint stack laid through the mark. |

The eleven original scenes now carry 143 expectations, including scatter
diagnostics. In total there are 485 top-level observations on 26 scenes,
167 on eleven tonal scenes, 64 for profiles, 79 for slices and 33 for loops.

| Additional Level 2 cases | What they establish |
| --- | --- |
| `08-scatter`, `09-facing` | Trim selects complete copies. The original direction survives a cut at a corner. |
| `10-scatter-lap`, `11-held-type` | A wrapped window keeps its centers, including the outgoing direction at the seam. Even 65 laps paint one row. A held type key switches between stretch and scatter. |
| `12-phase`, `13-scatter-pieces` | Signed phase interpolates before repetition. Trimming across a pen lift preserves each subpath's origin. |
| `14-scatter-spacing` | Width changes the size of each copy. Only the spacing edit changes their separation. |
| [15-seeded-travel](brush-strokes/15-seeded-travel.nothing) | Each copy keeps its size and angle through a full step in either direction, a trim and a spacing change. Rotation follows the path at a corner and the seam. Invalid values name the brush. |
| [16-seed-controls](brush-strokes/16-seed-controls.nothing) | Size and angle vary independently. Seed keys hold, then the default returns. Trimming away a subpath or inserting a zero-length one preserves the pattern on the next. |
| [17-progressive](brush-strokes/17-progressive.nothing) | A protected end delays the shorter bristle while a hole stays fixed. A short pull, a moving start, an unprotected cut, a shorter contour and a switch to `stretch` separate the rules. Host metadata called `trim-mode` leaves the fit unchanged. |
| [18-progressive-paths](brush-strokes/18-progressive-paths.nothing) | Two unequal contours keep independent width profiles across a pen lift. A held key selects progressive reveal. The underlying `stretch` type returns outside the track. |
| [19-progressive-crossing](brush-strokes/19-progressive-crossing.nothing) | Selection happens before the two passes meet. The first alone leaves a different gap than the second alone. A square checks an interior corner and the one-lap restriction. |
| [20-scatter-boundaries](brush-strokes/20-scatter-boundaries.nothing) | Length measurement, endpoint tolerance and a closed seam counted once even when two cuts reach the same center. |
| [21-scatter-coordinates](brush-strokes/21-scatter-coordinates.nothing) | Moving an offset into the shape transform keeps the terminal copy and the direction at a corner. A cut just beyond tolerance still excludes the next copy. |
| [22-progressive-corners](brush-strokes/22-progressive-corners.nothing) | Both ends of a progressive trim cross decimal corners. SVG and PNG tips sweep a turn only when it lies inside the interval. |
| [tonal/07-scatter](brush-strokes/tonal/07-scatter.nothing) | Default and explicit accumulation, maximum coverage, RGB independence, one paint stack, trim, phase, pen lifts and 321 overlapping faint copies. |
| [tonal/08-overlap](brush-strokes/tonal/08-overlap.nothing) | Unequal tones, reversing the order, held switches, restoring the omitted default and reporting bad values at the brush. |
| [tonal/09-seeded](brush-strokes/tonal/09-seeded.nothing) | Each PNG copy scales and rotates before its alpha combines by accumulation or maximum. A seed alone leaves the copies unchanged. Stretch ignores variation. |
| [tonal/10-progressive](brush-strokes/tonal/10-progressive.nothing) | The end limits the original alpha without multiplying it. A hole in the tip stays put and each contour has its own advancing edge. |
| [tonal/11-progressive-crossing](brush-strokes/tonal/11-progressive-crossing.nothing) | Removing the stronger pass exposes the weaker one with its original tone. |

The [masked taper](brush-strokes/masked/taper-matte.nothing) uncovers a
finished mark through an alpha mask whose source carries the trim. At frame 0
it is 11 to a side at x = 110, where the refitted taper of `01-refit` is 2.
The standalone preview does not draw a stroked mask source, so N4 alone runs
this case. Its 10 expectations are separate from the shared count.

The [tonal cases](brush-strokes/tonal/) check how a Level 2 brush reads a
PNG image by its alpha. The first six scenes carry 59 expectations. The five additional scenes in the table above bring the total to 167.
`python3 -I ncf/conformance/brush-strokes/tonal/artwork.py`
writes their images byte for byte. [Tonal artwork](../spec/brush-strokes.md#tonal-artwork)

| Cases | What they establish |
| --- | --- |
| `01-tone` | Four tones along a line, clear rows across it, a refit under a trim, and a color in the image that is not read. |
| `02-fold`, `03-crossing` | The largest tone where the artwork folds in a tight bend, where a contour crosses itself and where two pieces cross. |
| `04-paint` | A paint stack assembled once and laid through the tone, and a translucent paint times the tone. |
| `05-full` | An image opaque in every pixel, and one without alpha, each drawing the plain band of `02-corner`, and the band along a gentle bend, which follows the curve and not its chords. |
| `06-diagnostics` | A file with the PNG signature that does not decode and a valid scatter replacement. |

The [profile cases](brush-strokes/profile/) check the Level 2 width profile
on a brushed stroke. Five scenes carry 64 expectations.
[Width along a piece](../spec/brush-strokes.md#width-along-a-piece)

| Cases | What they establish |
| --- | --- |
| `01-taper` | Widths spaced evenly without positions, positions that move the widest place, a single width held along the piece, a profile refitted under a trim and omitted lists before and after a held track. |
| `02-corner` | The artwork column turning about a corner at the width there. |
| `03-tone` | Tones that keep their values as the profile changes, including both sides of a width step in either direction. |
| `04-held` | A held key that changes the profile, and a key that would interpolate a list. |
| `05-diagnostics` | A profile on a plain stroke, positions without widths, counts that differ, positions out of order or out of range, and widths that are negative or missing. |

The [slice cases](brush-strokes/slice/) check how `slice` protects the ends of
the artwork at Level 2. Seven scenes carry 79 expectations.
[Protected ends](../spec/brush-strokes.md#protected-ends)

| Cases | What they establish |
| --- | --- |
| `01-ends` | A head and a tail that keep their length at the stroke width while the rail between them stretches, the same line without slices, slices of 0, one value for both ends, and a tail left to stretch. |
| `02-short` | Both ends shrunk by one factor on a piece shorter than the two, with their reach across unchanged, and the same ends at full scale under a narrower stroke. |
| `03-trim` | Ends of one length at every frame of a growing trim. |
| `04-tone` | Slices counted in PNG pixels and both ends of a short mark when those slices meet. |
| `05-profile` | Ends whose length follows `stroke-width` while a profile narrows them. |
| `06-diagnostics` | Values that are not one or two nonnegative numbers, slices that leave no artwork between them, omitted and empty values, a held key and a key that would interpolate. |
| `07-corner` | A collapsed middle at a corner. The largest tone can come from a slice boundary or a single interior column. Separate SVG streaks turn with a gap between them. |

The [loop cases](brush-strokes/loop/) check how a Level 2 brushed trim
closes a loop on a single closed contour. Four scenes carry 33 expectations.
[Closing a loop](../spec/brush-strokes.md#closing-a-loop)

| Cases | What they establish |
| --- | --- |
| `01-overlap` | A tail that runs on over the head of a circle, a span of exactly one lap that does not, a lap that begins a quarter of the way round, two and a half laps, and a plain stroke that stays unchanged. |
| `02-seam` | A piece that runs through the seam corner of a rectangle and covers its outside, and a lap whose seam stays open. |
| `03-tone` | Tonal artwork whose passes overlap without darkening. |
| `04-grow` | A trim that grows past one lap, refitted at each frame as the ring closes. |

### Camera cuts

In the [camera sample](cameras/index.nothing), look for the red marker at
pixel (32, 22) on frames 0 and 11, at (44, 44) on frame 12, at (32, 58) on
frame 24, and back at (32, 22) on frame 36. The cuts take effect at their key
addresses. The tracking view samples its animated center at frame 12. The
rolled view maps a point right of its center upward. Pixel (0, 0) stays the
scene background. In the wide view, the [referenced child's](cameras/child.nothing)
marker appears at (80, 22) and its background at (71, 13) after placement.
On frame 48, a marker beyond the original viewport appears at (50, 40).
Removing the base selector, introducing an unknown key value, declaring an
ID twice, or changing a zoom to zero requires a source diagnostic.
[Camera contract](../spec/spatial.md#cameras)

### Perspective focus pull

The [perspective fixture](cameras/perspective-focus.nothing) places three editable marks on one stationary tilted plane. Run the standalone preview from the repository root. Repeat with frames 12 and 24 to see the focus move from the near mark to the middle and then the far mark.

```sh
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- \
  ncf/conformance/cameras/perspective-focus.nothing --frame 0 -o ncf/target/focus-0.svg
```

All three centers stay at y = 540 and approximately x = 360.00, 1040.71 and 1564.34. The preview CLI test checks each center within 0.65 pixels and confirms that the mark on the focus plane has the highest peak intensity at each frame. The optical reference gives the ideal point diameters. [Run the preview tests](../tools/ncf-preview/README.md#checks) · [Optical checks](../rfcs/spatial-camera-focus.md#checks-for-this-example)

### SVG path data

Render the [path syntax example](../examples/path-syntax.nothing) through the preview
CLI at frames 0, 12, and 24. Replacing the mask's compact commands with
equivalent absolute commands preserves its pixels. The same replacement
preserves a trimmed stroke along that contour. The separate elliptical arc
starts hidden, reaches its crest at frame 12, and reaches its far end at
frame 24. Changing just the last trim key to 0.25 ends the stroke before the
crest. An empty path contributes no paint. A bad arc flag, an incomplete
group after valid commands, or a stray comma requires a diagnostic at the
path. For an unrelated paint edit, the original `d` bytes survive. [Path contract](../spec/graphics.md#path-data)

### Rounded rectangle edits

In the [four-corner rectangle](../examples/rectangle-corners.nothing), clockwise radii
are 0, 20, 40, and 10. At frame 0 the right edge limits their common factor
to 48/60. At frame 24 the bottom edge limits it to 30/50. Frame 48 restores
both the width and the opening pixels. The [moving card](composition-card.md)
exercises a different edit by keying just the top-left radius of a mask.

### Host metadata

The [labeled card](../examples/host-labels/README.md) uses two host attributes.
The SVG probe compares samples with their values present, renamed, or removed
and checks a misspelling against the host's list.

## Ownership and source edits

| Input or edit                                                                                         | Expected observation                                                                                                                                                                           |
| ----------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Open and save the canonical specimen without editing, including after a seek.                         | The saved bytes match the input.                                                                                                                                                               |
| Change the first rectangle's width from 64 to 80 and reopen.                                          | Only that attribute value changes. Its height, shape translation track, fill, and position in scene order survive.                                                                             |
| Select the subtraction's circular operand and change its `cx` from 48 to 80.                          | The hole moves right. At (48, 160) the original shape is transparent and the edited shape is blue. At (80, 160) the results are reversed. Only that operand's center changes in the source.    |
| Starting with the original subtraction, set `translate-y="24"` on the circle's operand shape.         | The circle center in parent coordinates becomes (48, 184). The hole moves down within the fixed rectangle. At (48, 160) the enclosing fill is now visible. The circle's own `cy` is still 160. |
| Add paint to the circular operand, then change the boolean's type from subtraction to intersection.   | Operand paint stays editable in both documents. The intersection paints the circular region using the enclosing fill.                                                                          |
| Give one shape both a rectangle and an ellipse, or give a single `paint` both a solid and a gradient. | A diagnostic identifies the second geometry or paint value and the owner with excess children.                                                                                                 |
| Give a shape two fills, then separately try one fill with two paints.                                 | The second fill causes a diagnostic. Both paints inside the single fill participate in document order.                                                                                         |
| Give a mask two source shapes, or a boolean only one operand.                                         | The mask or boolean is diagnosed for the wrong number of children.                                                                                                                             |

### Reorder or reparent

- **Boolean operands.** In the [canonical specimen](../examples/canonical-draft.nothing)
  at frame 0, the rectangle minus the circle paints (16, 160) blue and leaves
  (48, 160) transparent. Swap the two operand shapes and the result is empty
  because the circle lies entirely inside the rectangle. With `union`,
  `intersection`, or `exclusion`, each operation produces the same region
  in either order.
- **Text operand.** In the [cutout scene](cutout.nothing), the card stays blue inside the enclosed centers of both O glyphs in `BOOK` and the glyph ink is transparent. Change only the text to `INK`. The holes follow the new glyphs, the blue card stays fixed, and the later white line crosses the entire word. Changing operand paint or opacity leaves the holes intact.
- **Order among cutters.** Restore the rectangle as the first operand of
  `subtraction` and append a third operand, a circle at (80, 160) with
  radius 8. Exchange the two circle shapes. In both orders (48, 160) and
  (80, 160) are clear, and (16, 160) is blue.
- **Mask membership.** In the [moving card](../examples/composition-card.nothing)
  at frame 24, move the left group's `mask` from before its `sequence`
  to after it. The picture is identical. The stripe at (102, 32) is still
  visible and the progress line outside the group still paints (64, 174)
  mint. Now move the progress-line shape into the left group. The group's mask
  ends at y = 88, so (64, 174) becomes transparent whether the new child
  is placed before or after the mask. The right stripe at (274, 32) stays
  visible throughout.

### Ungroup a skewed rectangle

Place a square at 45° inside a group scaled (2, 1). Ungroup it, retaining
the rectangle geometry. A local rotation of about 26.565051°, X-skew of
−36.869898°, and scale (1.581138830084, 1.264911064067) keep its picture
fixed. Changing only the skew to zero makes its sides perpendicular again.
The [preview probe](check_preview.py) compares both authored scenes and
checks that removing the skew changes the picture.

## Placement timing

At 24 fps, `begin="48f" dur="12f"` and `begin="2s" dur="0.5s"` show
the same picture on frames 48–59. Change only the authored rate to 30 fps.
The first placement still occupies frames 48–59. The second occupies
frames 60–74. At either authored rate, sample on a 60 fps output grid by
passing `--time n/60s`; the first visible sample is 120 at 24 fps and 96
at 30 fps for the frame-addressed placement. The start is inclusive and
the end exclusive. [Placement contract](../spec/sequences.md#sequence)

## Property animation cases

These are expected outcomes for an implementation of the working spec.
[Property animation](../spec/animation.md) · [Canonical specimen](../examples/canonical-draft.nothing)

| Input                                                                                                                                                                              | Expected outcome                                                                                                  |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Sample the specimen's first shape at 24 fps, at frames 11, 12, 18, 24, then seek back to 18.                                                                                       | Translation values are 0, 40, 70, 100, and 70. The authored translation stays 0.                                  |
| Set the specimen's animation to `repeatCount="2"` and `fill="remove"`. Sample at frames 24, 42, and 48.                                                                            | Translation is 0 at the repeat boundary, 70 during the second ramp, and the base value 0 at the end.              |
| Author consecutive keys at frame 12 and time `0.5s` in a 30 fps scene. Change the authored rate to 24 fps.                                                                         | The keys initially resolve to 0.4s and 0.5s. The rate edit produces a diagnostic identifying the coincident keys. |
| Place a 24 fps child scene at `begin="1s"` and `source-start="0s"` in a 30 fps parent. In the child, animate linearly from 0 at frame 0 to 24 at frame 24. Sample parent frame 31. | Child time is 1/30s. The value is 0.8 between child frames 0 and 1.                                               |
| Sample the voice placement in the spec at 48 kHz, one sample after parent time 2s and again at 5s.                                                                                 | The first sample uses source time 10s + 1/48000s and gain 1/48000. At 5s the placement contributes silence.       |

## Gradient animation

The canonical specimen's circle has a linear gradient. Its middle stop owns
an offset track from frame 0 to frame 12. Use that track for the offset case.
For each other case, start from the same circle with its base values and
apply only the indicated track over frames 0 to 24 with `fill="freeze"`.
The cases also apply to a gradient used in a stroke.
[Paint vocabulary](../spec/graphics.md#paint) · [Property types and exceptions](../spec/animation.md#property-types-and-exceptions)

| Owner                | Property     | Keys (frames 0–24 unless specified)  | Expected outcome                                                                                                                                               |
| -------------------- | ------------ | ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Enclosing `shape`    | `opacity`    | `1` to `0`, linear                   | At frame 12 the composited shape has opacity 0.5. All stops retain their authored colors and offsets.                                                          |
| Linear `gradient`    | `x2`         | `128` to `160`, linear               | The endpoint is 144 at frame 12. The circle's center and radius retain their base values.                                                                      |
| Middle `stop`        | `offset`     | `0.4` to `0.65`, linear, frames 0–12 | At frames 0, 6, 12, 24, then 6 again, offsets are 0.4, 0.525, 0.65, 0.65, and 0.525. The outer stops stay at 0 and 1.                                          |
| First `stop`         | `stop-color` | `#083344FF` to `#67E8F9FF`, hold     | The stop has the first color at frame 12 and the second at frame 24.                                                                                           |
| First `stop`         | `stop-color` | `#FF000000` to `#0000FFFF`, linear   | At frame 12 straight RGBA is (0.5, 0, 0.5, 0.5). Its contribution on transparent black is (0.25, 0, 0.25, 0.5). The same keys on a solid give the same values. |
| Enclosing `gradient` | `offset`     | `0` to `0.5`, linear                 | Diagnostic on the animation. Only the stop owns this offset.                                                                                                   |

For the editor patch case, change the middle stop's frame-12 key value from
`0.65` to `0.70`. Its frame-6 offset becomes 0.55. The source diff should
contain only the changed key value. The base offset stays 0.4.

## Spatial gradient sampling

Use the unquantized paint value before compositing for these checks.
[Gradient rules](../spec/graphics.md#paint)

| Input and sample                                                                                                     | Expected observation                                                                                              |
| -------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| A linear ramp from (0, 0) to (100, 0), with transparent red at 0 and opaque blue at 1. Sample (50, 0).               | Straight RGBA is (0.5, 0, 0.5, 0.5). Its premultiplied contribution on transparent black is (0.25, 0, 0.25, 0.5). |
| Place opaque red at 0.6 and opaque blue at 0.4, in that order. Sample just before 0.6, exactly at 0.6, and beyond 1. | Red, blue, blue. The blue stop's effective position is 0.6 and its authored offset stays 0.4.                     |
| Sample a gradient without stops, then insert one opaque green stop at 0.8.                                           | Initially the paint is transparent. With the stop, the paint is opaque green throughout.                          |
| Evaluate the canonical circle's linear ramp at (104, 24) and the ellipse's radial ramp at (188, 24).                 | Both ramp coordinates are 0.5.                                                                                    |
| Evaluate the canonical sweep at (256, 32) and the diamond at (40, 89).                                               | The sweep coordinate is 0.25. The diamond coordinate is 0.5.                                                      |

## Paint stacks, strokes and mask coverage

Use the last rectangle in the canonical specimen. Check interior samples away from antialiased edges. [Working contract](../spec/graphics.md#paint) · [Specimen](../examples/canonical-draft.nothing)

| Edit or sample                                                                               | Expected result                                                                                           |
| -------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Sample the center, then reverse the two fill paints.                                         | Initially translucent orange covers opaque blue. After reversal the center is opaque blue.                |
| Sample the top edge two units inside, at x = 232.                                            | The white inside stroke covers the fill. Both pass the circle mask at this point.                         |
| Sample (194, 130), inside the rectangle and outside the circle.                              | The mask removes both fill and stroke.                                                                    |
| Set the rectangle's width to 96.                                                           | The mask's center moves from (232, 152) to (240, 152) with a single width edit.                            |
| Change the opaque black mask from alpha to luminance, then change its paint to opaque white. | Black hides the shape. White reveals it inside the circle.                                                |
| Use geometry coverage and change the mask source paint to transparent.                       | Coverage still follows the circle.                                                                        |
| Set the masked rectangle's opacity to 0.5 and sample it in isolation at (232, 130).          | The overlap of its opaque fill stack and opaque stroke has alpha 0.5. The mask admits both at this point. |
| Translate that same rectangle 40 units to the right.                                         | Its mask travels with it. The sample originally visible at (232, 130) is now visible at (272, 130).       |
| Give a horizontal open line an outside-aligned uniform stroke.                               | Its outline extends half the width on each side.                                                          |

For a blend-mode check, use two opaque solid paints with encoded RGB
channels (1, 0, 0) and (0, 0, 1) in a single fill. Set the upper paint
to `multiply` and sample inside the fill. The result is black. Change
only that paint's mode to `screen`. The same sample becomes magenta.
Both results have alpha 1.

For a luminance check, use a solid green mask source (`#00FF00FF`) with
shape opacity 0.5 on a group of overlapping opaque rectangles. On a
transparent canvas, an interior overlap sample has alpha 0.3576. Setting
the mask type to `alpha` gives 0.5. With opaque mid-gray `#808080FF` and
source opacity 1, luminance coverage is 128/255.

For an image-fit check, paint a 40 × 40 rectangle with an 80 × 40 image
using `xMidYMid slice`. Image columns 20 through 59 cover the visible
rectangle at one local unit per source pixel. A missing file must identify
the affected image paint in the diagnostic.

## Multiple strokes on one contour

Sample the road polyline in the canonical specimen. At frames 0, 6, and
12, the dark casing is 12, 14, and 16 units wide. The light center is
8 units wide throughout and covers the casing along the centerline.
At frame 12 the second vertex moves from (240, 76) to (240, 88). Both
strokes and the amber marker follow it. The marker faces halfway between
the arriving and leaving segments. Seeking back to frame 6 restores the
earlier bend, stroke width, and marker pose. [Attached drawables](../spec/attached-drawables.md)

Change the casing's frame-12 width key from 16 to 20. The editor patches
that key value alone. At frame 6 the casing is now 16 units wide. As a
separate edit, reverse the two stroke elements. The opaque casing now
covers the light center along the straight portions of the road.

## A linked SVG with no intrinsic aspect ratio

Use this SVG as an image paint on an 80 × 40 rectangle at the origin. Omit
both root dimensions and the viewBox. An 8 × 8 red square occupies the top
left, and the blue strip covers the rightmost eight columns.

```svg
<svg xmlns="http://www.w3.org/2000/svg">
  <rect width="8" height="8" fill="red"/>
  <rect x="90%" width="10%" height="100%" fill="blue"/>
</svg>
```

In Chromium, the sampled SVG and an HTML image displaying the linked file
at the same size match pixel for pixel. At (3, 3) the pixel is red and at
(75, 36) it is blue. On a transparent canvas (3, 14) is clear.
The resvg 0.44.0 CLI misses the red sample for this dimensionless source.
The automated resvg probes use the [viewBox-based artwork](../examples/linked-artwork/mark.svg)
to check aspect ratio, cropping, partial alpha and replacement.

## Layer effects

Render [layer filters](../examples/layer-filters.nothing) with the preview CLI. The [raster probes](check_preview.py) exercise rounded geometry shadows, transparent image pixels, repeated and reordered shadow steps, animated blur, and filtering before masking and opacity. The [inner shadows example](../examples/inner-shadows.nothing) checks the geometry inset and the alpha-preserving image operation.

The [backdrop panel](backdrop/panel.nothing) tests independent source and backdrop effects. At (21, 2) the white stripe stays white. At (21, 14) it darkens through the panel, while its black neighbor at (25, 14) receives light. The yellow foreground at (28, 14) stays opaque yellow. At (51, 16) the tint's source alpha casts a sharp red shadow outside the blur region. Change only the backdrop sigma from 3 to 0: the stripe edge becomes sharp under the tint and the shadow pixel stays identical. Move only the shadow offset: the stripe under the middle of the panel stays identical. A no-op save preserves the complete file and a sigma edit changes only its numeric value.

In [scopes](backdrop/scopes.nothing) the referenced [window](backdrop/window.nothing) samples its transparent scene. Frame 0 has a hard white-to-black edge across the plate. On frame 1, (6, 16) stays opaque black and (6, 15) stays white. At (22, 16) the placement itself samples earlier paint through its mask, producing opaque gray. At (29, 16) the mask ends and the plate stays black. Directly seeking to frame 1 produces the same samples as playing through frame 0.

In the [zoomed half-plane](backdrop/camera.nothing), camera zoom 2 maps the plate edge to picture x=32 and local sigma 2 to four picture pixels. Along y=16, alpha at x=0 stays 128 because the viewport edge clamps. At x=35 a Gaussian with sigma 4 yields alpha about 24 (allow 5 for kernel discretization). At x=63 the pixel stays clear. The partially transparent white remains white wherever alpha is nonzero.

## Drawable blending

In the [mode plate](blending/plate.nothing), read (8,4), (24,4) and (40,4). The opaque gray channel values are 64, 128 and 192 respectively (allow one code value for rounding). They distinguish an enclosing gray destination, an isolated group and the bottom Screen paint of a pass-through shape. At y=20, x=8,24,40 all give 96 within one code value. The middle sample includes both black children. The group mask and opacity cover their combined contribution once.

The [source-filter animation](blending/source-filter.nothing) puts the same yellow Multiply mark over blue and white twice. The upper group passes through. The lower group has a Gaussian source filter animated from zero at frame 0 to four at frame 4. At frame 0 the upper mark is black at (20,4) and yellow at (44,4). The lower mark is yellow at both (20,20) and (44,20). At (20,13) the blue plate is untouched at frame 0, receives a yellow contribution at frame 1 and receives more at frame 4. The lower mark's interior stays yellow at the start of the animation. Seek back to zero to recover the original samples. Remove the blur operation, leaving an empty filter. The lower mark now reads the plate and (20,20) turns black. This source edit changes the paint scope. Editing a sigma key changes only the blur.

The [placement](blending/placement.nothing) reuses the mode plate. At (24,4), the referenced picture contributes opaque gray 128 regardless of the parent. Its placement multiplies against the parent's gray at frames 0 and 1 (64), then switches to screen at frame 2 (192). At frame 3 the placement is inactive (128). Each expected gray channel allows one code value for rounding.
