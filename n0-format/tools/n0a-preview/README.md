# N0A → SVG preview

`n0a-preview` samples the picture of a Level 1 scene and writes a standalone
SVG. Open the SVG in a browser. Groups, clip paths, repeated geometry and
positioned glyph outlines in the output serve that one picture. Make edits
in the original N0A and run the command again.

From the repository root:

```sh
cargo run -p n0a-preview -- n0-format/examples/composition-card.n0a --frame 24 -o target/card.svg
cargo run -p n0a-preview -- n0-format/conformance/cutout.n0a -o target/cutout.svg
```

Use `--time 1/3s` for an exact instant in seconds. `--frame` counts from
zero at the root scene's authored rate. With neither option the command
uses authored base values. Rendering a placement requires a sample time.
Use `--viewport 320x200` to supply dimensions for a scene that omits them.
Omitting `-o` writes the complete SVG to standard output.

The default font environment binds PT Serif weights 400 and 700 to the
repository's [fixture faces](../../../fixtures/fonts/PT_Serif/).
To add or override a binding, pass `--font 'Family@400=path/to/font.ttf'`
for each static face. Glyph outlines in the SVG carry the sampled layout
to machines with different installed fonts.

## What to review

- In the [moving card](../../examples/composition-card.n0a), sample frames
  12, 24 and 60. At frame 24 change only the right placement's `source-start`
  to `1.25s`. Its stripe advances six units. Set `inline-size="90"` to
  wrap the caption while retaining its bold green word. Move the left mask
  past its sequence, then move the progress shape inside the masked group.
  [Expected samples](../../conformance/composition-card.md)
- In the [cutout](../../conformance/cutout.n0a), exchange the rectangle
  and circle inside the subtraction. The blue rectangle with a circular
  hole becomes transparent. [Operand and mask membership cases](../../conformance/README.md#reorder-or-reparent)

## Preview coverage

The tool samples nested local `.n0a` references and inline placements using
exact rational clocks. It applies local transforms, opacity, geometry masks,
and uniform filled alpha or luminance masks. It supports the basic
geometries, explicit absolute M/L/Q/C/Z paths, solid paint stacks, single
user-space linear or radial gradients and sibling strokes. A stroke can trim
a line, polyline, polygon, rectangle or single-subpath M/L/Q/C/Z path by
local arc length. On a closed contour, `<trim start="0.875" end="1.125"/>`
draws a single band through the seam with a join there and a cap at each tip.
Editing a Bézier control point recomputes the cut at the
sampled distance. Subtraction supports axis-aligned rectangle, circle and ellipse
operands where the tool can establish containment or disjointness.

A rectangle can use a single local still PNG as its fill. Set
`preserveAspectRatio="xMidYMid slice"` on the image paint to center and
cover the rectangle. The CLI resolves the image relative to the declaring
scene and embeds the PNG bytes in the sampled SVG.

The text profile shapes horizontal left-to-right printable ASCII with
tab and LF, using the bound static fonts. It supports held copy, nested
span styles and solid fills, line wrapping and anchoring. Broader script
coverage, strokes on text, decoded audio or video, other image paint formats or
geometries, sweep and diamond gradients, crossing boolean contours, and trims on circle and ellipse primitives are outside the
current preview. For example, the [canonical specimen](../../examples/canonical-draft.n0a)
currently reports its sweep gradient. Migration examples use earlier dialects.

An unsupported sampled operation reports its source file and XML location.
The CLI finishes sampling before replacing an output file. The exported
SVG contains one visual sample. The [Level 1 specification](../../spec/README.md)
defines the editable source.

## Checks

```sh
cargo test -p n0a-preview
```

For pixel probes, build the binary, then run the following with the
`resvg` CLI on PATH and Pillow available to Python:

```sh
cargo build -p n0a-preview
python3 n0-format/conformance/check_preview.py target/debug/n0a-preview
```

The probe edits temporary copies of the scenes and checks the rendered
rectangle, PNG crop and transparency, cutout, mask membership, source slip,
caption ink, trim and fade.
The cubic probe checks a half-length cut and its butt and round caps.
