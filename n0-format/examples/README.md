# Examples

## Level 1 review set

Render the moving card with `cargo run -p n0a-preview -- n0-format/examples/composition-card.n0a --frame 24 -o target/card.svg` from the repository root. [Preview CLI and supported operations](../tools/n0a-preview/README.md)

- [Moving card](composition-card.n0a) and [its picture source](card-picture.n0a). A split-screen placement, centered editable caption, two-stroke progress line and shared exit animation. Try a six-frame slip and a narrower text measure. [Edit and sample walkthrough](../conformance/composition-card.md)
- [Fixed-canvas rectangle](../conformance/rectangle.n0a). Start here for the smallest complete document. The [exchange case](../conformance/rectangle.md) pairs it with SVG and identifies the bytes to patch when widening the rectangle.
- [Canonical scene](canonical-draft.n0a). A 320 × 224 scene at 24 fps with editable geometry, all four gradient types, an animated stop, two independently sized strokes on one road, boolean subtraction, image paint, and a mask. Compare the road at frames 0, 6, and 12. [Expected samples](../conformance/README.md)
- [Nested graphic](graphic.n0a). The canonical scene places this graphic at 2 seconds. Its inline sequence makes the rectangle visible from 2.5 seconds up to 5 seconds in the parent. When opened independently, it uses the caller's viewport. [Sequence rules](../spec/sequences.md)

## Migration examples

The other `.n0a` files are seeds in the original Draft 0 and Version 3 XML
syntax. [Source examples](../../fixtures/test-n0-xml/examples/)

The `assets/` symlinks point to shared images in the repository's `fixtures/`
directory.
