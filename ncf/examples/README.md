# Examples

## Level 1 review set

Render the moving card with `cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/composition-card.nothing --frame 24 -o ncf/target/card.svg` from the repository root. [Preview CLI and supported operations](../tools/ncf-preview/README.md)

- [Linked artwork](linked-artwork/scene.nothing). Sample frames 0, 6 and 12. One shape moves while a second uses the same [SVG](linked-artwork/mark.svg) as an alpha mask. Edit the SVG to change both. The original geometric artwork is dedicated to the public domain under CC0-1.0.
- [Inner shadows](inner-shadows.nothing). Compare a rounded rectangle inset with a linked image’s animated inner shadow and outer drop shadow.
- [Layer filters](layer-filters.nothing). Render the rectangle shadow and the linked image’s alpha shadows. Change a blur key or swap the shadow steps and compare the sampled pixels.
- [Host labels](host-labels/README.md). Render a labeled placement of the moving card and lint its metadata with a host-supplied list.
- [Moving card](composition-card.nothing) and [its picture source](card-picture.nothing). A split-screen placement with one animated mask corner, centered editable caption, two-stroke progress line and shared exit animation. At frames 24–48 the completed line leans to the right around its baseline. Try a six-frame slip to sample the picture source’s animated canvas color at a different time, or narrow the caption measure. [Edit and sample walkthrough](../conformance/composition-card.md)
- [Four-corner rectangle](rectangle-corners.nothing). The width shrinks from 64 to 30 and returns. Sample frames 0, 24, and 48 to see the same four authored radii adapt to each size.
- [Hopping bird](performances/bird-hop.nothing) and [two performances](performances/bird-pair.nothing). One action moves the body and wing together. At frame 8 the second bird trails by six frames and keeps its eye closed. Keep the two files together.
- [Ball tracker](performances/ball-tracker.nothing). At frames 0, 8 and 16 the pointer turns with the ball while its shadow stays at y = 206. Change the aim mix to halve the turn.
- [Path syntax](path-syntax.nothing). Preview relative and shorthand commands, implicit repeats, and elliptical arcs in a silhouette and an animated trim. The original geometric artwork is dedicated to the public domain under CC0-1.0. [Path contract](../spec/graphics.md#path-data)
- [Fixed-canvas rectangle](../conformance/rectangle.nothing). Start here for the smallest complete document. The [exchange case](../conformance/rectangle.md) pairs it with SVG and identifies the bytes to patch when widening the rectangle.
- [Boolean cutouts](../conformance/cutout.nothing). A circle cuts the first rectangle. Editable text cuts the second card. Change `BOOK` to `INK`, keeping the white line in front.
- [Canonical scene](canonical-draft.nothing). A 320 × 224 scene at 24 fps with editable geometry, all four gradient types, an animated stop, two independent strokes and a vertex marker on the same road, circle and letter cutouts, image paint, and a mask centered on its host's bounds. Compare the road at frames 0, 6, and 12. [Expected samples](../conformance/README.md#multiple-strokes-on-one-contour)
- [Nested graphic](graphic.nothing). The canonical scene places this graphic at 2 seconds. Its inline sequence makes the rectangle visible from 2.5 seconds up to 5 seconds in the parent. When opened independently, it uses the caller's viewport. [Sequence rules](../spec/sequences.md)

The [animated route](../conformance/attached-drawables/02-markers.nothing), [text caret](../conformance/attached-drawables/20-caret.nothing) and [responsive card](../conformance/attached-drawables/04-card.nothing) double as runnable examples of [attached drawables](../spec/attached-drawables.md). Each has a sibling `.expect` file with positions to check after a seek or source edit.

The [growing taper](../conformance/brush-strokes/01-refit.nothing) is the smallest runnable [brushed stroke](../spec/brush-strokes.md). The [ensō write-on](../rfcs/artistic-strokes/enso-brush.nothing) draws a public-domain brush circle with one stroke, one trim key pair and a linked [strip of artwork](../rfcs/artistic-strokes/assets/enso-strip.svg). Sample frames 8, 24 and 40. [How the strip was made](../rfcs/artistic-strokes/README.md)

The [brush examples](brush-strokes/README.md) hold one scene for each point settled in the brush review, each beside one file of original artwork. The [arrow](brush-strokes/arrow.nothing) shows one file as a picture and as a brush. The [check](brush-strokes/check.nothing) shows a brush mark turning a sharp corner. The [curl](brush-strokes/curl.nothing) winds a mark tighter than its own width, in ink that a disc shows through. The [chalk bulb](brush-strokes/chalk.nothing) is redrawn at every pose with one brush: play frames 0 to 95. The [write-on](brush-strokes/write-on.nothing) grows a dry-brush swash with one trim track: play frames 0 to 59. Nothing and the standalone preview render the first four Level 2 scenes. The [wash](brush-strokes/wash.nothing) lays a picture's alpha as tone along a looping route. The [bamboo](brush-strokes/bamboo.nothing) shapes leaves, a culm and twigs from one band of streaks with width profiles. The [bars](brush-strokes/bars.nothing) keep one flat brush's head and tail whole on five bars of different lengths. The [circled spot](brush-strokes/circled.nothing) closes a brush ring round a pin with its tail over its head: play frames 0 to 83.

For the Level 2 brush types, compare the [three fronts](brush-strokes/progressive/progressive.nothing) at frame 46 to see where the grain stays fixed. The [willow trail](brush-strokes/scatter/willow.nothing) shows trim and phase moving independently. Compare [overlapping tips](brush-strokes/scatter/overlap.nothing) at frame 44 and [seeded leaves](brush-strokes/scatter/seeded.nothing) before and after the seed changes at frame 112.

The [lake](shaders/README.md) shows two provisional [shaders](../spec/filters.md#shaders) in plain WGSL files. One ripples a mirrored placement, and one on the camera turns the whole frame from day to night. The page lists samples to compare and an edit to try.

The `assets/` symlink points to shared images in the repository's `fixtures/`
directory. The original Draft 0 and Version 3 XML examples remain in the
legacy fixture corpus. [Migration and fixture provenance](../docs/n2-xml-migration.md)
