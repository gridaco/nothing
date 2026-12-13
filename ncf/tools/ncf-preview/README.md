# NCF → SVG preview

`ncf-preview` samples the picture of a Level 1 scene and writes a standalone
SVG. Open the SVG in a browser. Groups, clip paths, repeated geometry and
positioned glyph outlines in the output serve that one picture. Make edits
in the original NCF and run the command again.

From the repository root:

```sh
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/composition-card.nothing --frame 24 -o ncf/target/card.svg
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/conformance/cutout.nothing -o ncf/target/cutout.svg
```

Use `--time 1/3s` for an exact instant in seconds. `--frame` counts from
zero at the root scene's authored rate. With neither option the command
uses authored base values. Rendering a placement requires a sample time.
Use `--viewport 320x200` to supply dimensions for a scene that omits them.
Omitting `-o` writes the complete SVG to standard output.

Sample the [animated route](../../conformance/attached-drawables/02-markers.nothing) at frames 0 and 30 to see the markers follow its vertices. Add `--inspect-attachments` to annotate the SVG for inspection. By default the preview refuses an invalid locator. `--best-effort` applies the specified attachment fallbacks and reports the source locations on stderr. [Placement and diagnostics](../../spec/attached-drawables.md#what-is-reported)

The preview resolves font families from explicit bindings, bundled PT Serif
400 and 700 faces, and installed fonts. It chooses the nearest available
weight from bindings for the requested family before looking for that family
among installed fonts. Coverage fallback tries explicit faces in command-line
order, then the other bundled faces, then installed faces. An unavailable family
or unresolved grapheme cluster produces a source diagnostic on stderr and
rendering continues with an available substitute or a hollow missing-glyph mark.

Pass `--font 'Family@400=path/to/font.ttf'` for each static face. Add
`--fonts-only` to use exactly the faces supplied on the command line. This
gives a fixed environment for repeatable rendering or a controlled test.
With `--fonts-only` and zero bindings, text reports an empty environment.
Glyph outlines in the SVG carry the sampled layout to machines with different
installed fonts. [Font contract](../../spec/fonts.md) · [Font cases](../../conformance/fonts/README.md)

## What to review

- In the [moving card](../../examples/composition-card.nothing), sample frames
  12, 24 and 60. At frame 24 change only the right placement's `source-start`
  to `1.25s`. Its stripe advances six units. Set `inline-size="90"` to
  wrap the caption while retaining its bold green word. Move the left mask
  past its sequence, then move the progress shape inside the masked group.
  [Expected samples](../../conformance/composition-card.md)
- In the [cutout](../../conformance/cutout.nothing), exchange the rectangle
  and circle inside the subtraction. The blue rectangle with a circular
  hole becomes transparent. On the adjacent card, change the text operand from `BOOK` to `INK`. Its holes follow the new copy. [Operand and mask membership cases](../../conformance/README.md#reorder-or-reparent)
- In the [camera sample](../../conformance/cameras/index.nothing), sample
  frames 11, 12, 24 and 36 to see held cuts, animated framing, and a rolled view.
  The background stays in viewport coordinates. [Camera cases](../../conformance/README.md#camera-cuts)

## Preview coverage

The tool samples nested local `.nothing` references and inline placements using
exact rational clocks. It paints each scene’s sampled RGBA background over its resolved viewport, then applies local transforms, opacity, geometry masks,
and alpha or luminance masks with uniform or image-filled sources. It supports the basic
geometries, SVG 2 path data, solid paint stacks, single user-space linear or
radial gradients and sibling strokes. Scenes can select named 2D cameras, and a
referenced scene projects its picture before its enclosing placement.

The perspective focus trial samples perspective-only camera sets and held cuts between them. Root artwork is authored in planes, with shape, group and sequence children. The preview samples plane tilt and position, camera pose, clip depths, and lens tracks. It embeds the composited picture as a PNG inside the SVG. Plane textures and aperture integration are finite-resolution approximations. The attachment inspection flag annotates the vector output of 2D scenes. [Run the focus trial](../../conformance/README.md#perspective-focus-pull) · [Trial authoring fields](../../rfcs/spatial-cameras.md)

A stroke can trim
a line, polyline, polygon, rectangle, circle, ellipse or path by
local arc length across all its authored contours. On a single closed contour, `<trim start="0.875" end="1.125"/>`
draws a single band through the seam with a join there and a cap at each tip.
Editing a Bézier control point recomputes the cut at the
sampled distance. The [path syntax example](../../examples/path-syntax.nothing)
contains relative commands, smooth curves, and elliptical arcs. Booleans use transformed closed regions, including the
shaped outlines of editable text. The preview evaluates union, intersection,
subtraction and exclusion and paints the resulting path. The normal font and
text-layout limits apply to text operands.

A `brush` lays artwork along its stroke. Both stretch types support width profiles and `slice` to protect the ends. A `type="stretch"` brush refits the artwork to each trimmed piece, including up to 64 laps of a single closed contour. The required `type` takes held keys. [Reader compatibility](../../spec/README.md#brush-compatibility)

For SVG artwork the preview fits the filled paths and writes one nonzero outline under the stroke's paint. It approximates curves to 0.01 local units, so a greatly enlarged preview shows straight facets. For PNG artwork it embeds an alpha mask at the scale of the sampled scene. Stretch keeps the largest tone at each subpixel. A [`type="scatter"` brush](../../spec/brush-strokes.md#overlap-of-scattered-copies) accumulates the alpha of distinct PNG copies there by default. Set `overlap="max"` to keep the strongest one. Either way the preview applies the stroke paint once. Enlarging the resulting SVG also enlarges those mask pixels.

A [`type="stretch-progressive"` brush](../../spec/brush-strokes.md#progressive-reveal) uncovers artwork fitted to the full route before combining SVG coverage or PNG tones. On a single closed contour keep the selection within the authored lap. At frame 46 of the [comparison](../../examples/brush-strokes/progressive/progressive.nothing), look for a straight edge in the middle row and a bristled edge in the bottom row. Both gaps should stay at their frame 100 positions.

[Seeded variation](../../spec/brush-strokes.md#seeded-variation) works for both SVG and PNG copies. In the [three rows](../../examples/brush-strokes/scatter/seeded.nothing) compare frames 111 and 112 to see a held seed change. At frame 140 all rows match. Seeking directly to either frame gives the same draws as playing through it.

One stroke can build up to 16,777,216 points. The preview also limits each decoded PNG brush image and each output mask to 16,777,216 pixels. A stroked source under an alpha or luminance mask remains outside the preview, so a brushed mark can be masked but cannot yet be revealed through a trimmed stroke. [Brush strokes](../../spec/brush-strokes.md) · [Cases](../../conformance/README.md#brushed-strokes)

A rectangle can use one shared radius and individual corner radii, including when it supplies mask coverage. Its contour also clips a single local still PNG or UTF-8 SVG used as its fill. Set
`preserveAspectRatio="xMidYMid slice"` on the image paint to center and
cover the rectangle. The CLI resolves the image relative to the declaring
scene and embeds the asset bytes as an SVG image data URL in the sample. Internal SVG IDs stay local to the image. Use still artwork for this preview. Animation authored inside the image has no defined sampling clock here. [Picture and mask example](../../examples/linked-artwork/scene.nothing)

The preview samples ordered `blur`, `drop-shadow` and `inner-shadow` operations, and both outer and inset rectangle shadows. The raster checks use the linked-artwork alpha and distinguish a shadow from its box. [Layer filters](../../examples/layer-filters.nothing) · [Effects contract](../../spec/filters.md)

For drawable-owned backdrop blur, the CLI samples the previously painted scope
with its built-in resvg rasterizer and embeds the composited pixels in the
standalone SVG. Output detail depends on the sampled viewport dimensions.
[Backdrop panel](../../conformance/backdrop/panel.nothing) · [Backdrop scopes](../../conformance/backdrop/scopes.nothing)

The text profile shapes horizontal left-to-right Unicode text in script runs.
It supports extended grapheme clusters, held copy, nested span styles and solid
fills, line wrapping and anchoring. Right-to-left and bidirectional layout,
explicit variable-font instances, strokes on text, decoded audio or video, other image paint formats or
geometries, sweep and diamond gradients, and boolean polygon operands whose winding
and parity interiors differ are outside the
current preview. For example, the [canonical specimen](../../examples/canonical-draft.nothing)
currently reports its sweep gradient.

The preview reports a contour whose successive arc lengths exceed its numeric precision. Its host bounds can still place a drawable with `u` and `v`. An unsupported sampled operation reports its source file and XML location.
The CLI finishes sampling before replacing an output file. The exported
SVG contains one visual sample. The [format specification](../../spec/README.md)
defines the editable source.

## Checks

```sh
cargo test --manifest-path ncf/Cargo.toml -p ncf-preview
cargo build --manifest-path ncf/Cargo.toml -p ncf-preview
python3 ncf/conformance/check_attached_drawables.py ncf/target/debug/ncf-preview
```

For brushed strokes and pixel probes, use the same binary with the
`resvg` CLI on PATH and Pillow available to Python.

```sh
python3 ncf/conformance/check_brush_strokes.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_preview.py ncf/target/debug/ncf-preview
```

The probe edits temporary copies of the scenes and checks the rendered
rectangle, PNG crop and transparency, cutout, mask membership, source slip,
caption ink, trim and fade.
The cubic probe checks a half-length cut and its butt and round caps.
The Rust CLI suite checks perspective focus at three frames and exercises diagnostics for invalid spatial inputs.
