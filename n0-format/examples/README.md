# Examples

## Level 1 review set

Render the moving card with `cargo run -p n0a-preview -- n0-format/examples/composition-card.n0a --frame 24 -o target/card.svg` from the repository root. [Preview CLI and supported operations](../tools/n0a-preview/README.md)

- [Linked artwork](linked-artwork/scene.n0a). Sample frames 0, 6 and 12. One shape moves while a second uses the same [SVG](linked-artwork/mark.svg) as an alpha mask. Edit the SVG to change both. The original geometric artwork is dedicated to the public domain under CC0-1.0.
- [Inner shadows](inner-shadows.n0a). Compare a rounded rectangle inset with a linked image’s animated inner shadow and outer drop shadow.
- [Layer filters](layer-filters.n0a). Render the rectangle shadow and the linked image’s alpha shadows. Change a blur key or swap the shadow steps and compare the sampled pixels.
- [Host labels](host-labels/README.md). Render a labeled placement of the moving card and lint its metadata with a host-supplied list.
- [Moving card](composition-card.n0a) and [its picture source](card-picture.n0a). A split-screen placement with one animated mask corner, centered editable caption, two-stroke progress line and shared exit animation. At frames 24–48 the completed line leans to the right around its baseline. Try a six-frame slip to sample the picture source’s animated canvas color at a different time, or narrow the caption measure. [Edit and sample walkthrough](../conformance/composition-card.md)
- [Four-corner rectangle](rectangle-corners.n0a). The width shrinks from 64 to 30 and returns. Sample frames 0, 24, and 48 to see the same four authored radii adapt to each size.
- [Path syntax](path-syntax.n0a). Preview relative and shorthand commands, implicit repeats, and elliptical arcs in a silhouette and an animated trim. The original geometric artwork is dedicated to the public domain under CC0-1.0. [Path contract](../spec/n0a.md#path-data)
- [Fixed-canvas rectangle](../conformance/rectangle.n0a). Start here for the smallest complete document. The [exchange case](../conformance/rectangle.md) pairs it with SVG and identifies the bytes to patch when widening the rectangle.
- [Boolean cutouts](../conformance/cutout.n0a). A circle cuts the first rectangle. Editable text cuts the second card. Change `BOOK` to `INK`, keeping the white line in front.
- [Canonical scene](canonical-draft.n0a). A 320 × 224 scene at 24 fps with editable geometry, all four gradient types, an animated stop, two independent strokes and a vertex marker on the same road, circle and letter cutouts, image paint, and a mask centered on its host's bounds. Compare the road at frames 0, 6, and 12. [Expected samples](../conformance/README.md#multiple-strokes-on-one-contour)
- [Nested graphic](graphic.n0a). The canonical scene places this graphic at 2 seconds. Its inline sequence makes the rectangle visible from 2.5 seconds up to 5 seconds in the parent. When opened independently, it uses the caller's viewport. [Sequence rules](../spec/sequences.md)

The [animated route](../conformance/attached-drawables/02-markers.n0a), [text caret](../conformance/attached-drawables/20-caret.n0a) and [responsive card](../conformance/attached-drawables/04-card.n0a) double as runnable examples of [attached drawables](../spec/attached-drawables.md). Each has a sibling `.expect` file with positions to check after a seek or source edit.

## Migration examples

The other `.n0a` files are seeds in the original Draft 0 and Version 3 XML
syntax. [Source examples](../../fixtures/test-n0-xml/examples/)

The `assets/` symlinks point to shared images in the repository's `fixtures/`
directory.
