# Shapes, paint, and coverage

**Level 1 review draft.** A `shape` owns editable geometry and the
operations that give it an appearance. At a sample time each stroke uses the
same evaluated geometry. A stroke can select an interval along a contour.
Paints are local to the fill or stroke that consumes them.
[Level 1 specification](README.md) · [Canonical specimen](../examples/canonical-draft.n0a)

## Non-destructive authoring

A `shape` retains its identity across geometry edits. Changing its `rect`
child to an `ellipse` edits the geometry of the existing shape. The shape
keeps its paint and its place in the scene. An animation targeting the shape
can therefore continue to target it across that edit.

A fill or stroke owns its gradient. Author the gradient and its stops
inline under the consumer's `paint` element. Two shapes can start with
identical gradients and an edit to a stop affects only the consuming paint.
In the canonical specimen, changing the circle's geometry and changing a
stop in its linear gradient are independent edits.

## Timed composition

A scene can contain shapes and timed placements in drawing order. A
`sequence` places audio, footage, a referenced scene, or inline content. Sampling
at time `t` determines which placements are active and their local sample times.
The same rule applies recursively inside a compound clip for both picture
and sound. Overlapping audio contributions mix on the output sample grid.
[Sequence syntax and sampling rules](sequences.md)

A timed scene declares its authored frame rate. An element owns the keyframes
for its animated properties. A key can address a frame or an exact instant in
seconds on the owning timeline. [Property animation](animation.md)

## Shapes

Each `shape` has exactly one geometry child. Geometry and paint use the
same local coordinates, with x increasing to the right and y increasing down.
The shape contributes one drawable to its enclosing scene, group, or inline sequence.
A shape under a boolean or mask contributes to its owner in the role given below.

| Owner      | Graphics children                                                                    | Meaning of order                                                                                                   |
| ---------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `shape`    | One geometry, zero or one `fill`, zero or more `stroke` siblings, zero or one `mask` | Fill precedes all strokes in the drawing result. Later strokes cover earlier ones. The mask applies to the result. |
| `boolean`  | Two or more operand shapes                                                           | The first operand supplies the starting region for subtraction.                                                    |
| `fill`     | One or more `paint` children                                                         | Later paints cover earlier paints within this operation.                                                           |
| `stroke`   | One or more `paint` children and zero or one `trim`                                  | Paints stack in authored order on the selected stroke region.                                                      |
| `paint`    | One `solid`, `image`, or `gradient`                                                  | The child supplies the paint value.                                                                                |
| `gradient` | Ordered `stop` children                                                              | Each stop owns its ramp position and color.                                                                        |
| `mask`     | One source shape                                                                     | The source supplies coverage in the owner's local coordinates.                                                     |

A property owner can also contain its `animate` declarations. These do not
occupy graphics slots. Report a missing or excess required child at its
owner, and identify a child or property attached to the wrong owner at its
source location. For example, a second fill is an error. A second stroke
starts another independent drawing operation.

| Geometry   | Definition                                                                          |
| ---------- | ----------------------------------------------------------------------------------- |
| `rect`     | Top-left corner (`x`, `y`), `width`, and `height`                                   |
| `circle`   | `cx`, `cy`, and `r`                                                                 |
| `ellipse`  | `cx`, `cy`, `rx`, and `ry`                                                          |
| `line`     | Endpoints (`x1`, `y1`) and (`x2`, `y2`)                                             |
| `polyline` | Straight segments through the coordinate pairs in `points`                          |
| `polygon`  | The same point sequence with a closing segment back to the first point              |
| `path`     | SVG path data in `d`                                                                |
| `boolean`  | Region formed by combining two or more ordered operand shapes                       |
| `text`     | Editable copy, spans, and their laid-out glyph geometry. [Text and layout](text.md) |

Supply the geometry fields listed above in local units. The document-wide
lexical and viewport rules apply. Rectangle dimensions and circle or ellipse
radii are nonnegative. A zero dimension or radius yields empty geometry.
An SVG importer resolves omitted geometry values or relative lengths using
their SVG meanings. Author point lists as ordered `x,y` pairs separated
by whitespace. The single-contour examples use straight segments between
successive points. [SVG shapes](https://www.w3.org/TR/SVG2/shapes.html)

The review profile covers explicitly written absolute path commands. Each
subpath starts with `M x y`. Use `L x y` for a line, `Q cx cy x y` for a
quadratic Bézier curve, `C c1x c1y c2x c2y x y` for a cubic Bézier curve,
and `Z` to close to the subpath start. Parameters follow SVG path-data
separation rules. Additional SVG commands and implicit command repetition
remain interchange work. [SVG paths](https://www.w3.org/TR/SVG2/paths.html)

### Boolean geometry

A `boolean` occupies the geometry slot of a `shape`. It owns two or more
ordered `shape` children as operands. In this example the circle cuts a hole
in the rectangle. Moving the circle moves the hole.

```xml
<shape>
  <boolean type="subtraction">
    <shape>
      <rect x="0" y="128" width="96" height="64"/>
    </shape>
    <shape>
      <circle cx="48" cy="160" r="16"/>
    </shape>
  </boolean>
  <fill>
    <paint>
      <solid color="#3366FFFF"/>
    </paint>
  </fill>
</shape>
```

| Required `type` | Region of the result                                          |
| --------------- | ------------------------------------------------------------- |
| `union`         | Inside at least one operand                                   |
| `intersection`  | Inside every operand                                          |
| `subtraction`   | Inside the first operand and outside every subsequent operand |
| `exclusion`     | Inside an odd number of operands                              |

Only direct `shape` children are operands. Reordering them preserves the
region for union, intersection, and exclusion. For subtraction, the first
shape is the region to cut. The remaining shapes can be reordered freely.
In the example, reversing the two operands gives an empty result because the
rectangle contains the entire circle. Preserve the authored order on save,
including for operations whose resulting region is invariant under reordering.

An operand contributes its geometry in the enclosing shape's coordinate space.
Apply the operand shape's sampled local-to-parent transform to its contour before
the boolean operation. Transforming the enclosing shape moves the entire result.
Each operand retains its identity and any authored appearance. Resolving an operand
requests only its geometry and local transform. Only the enclosing
shape paints the result, so a stroke on that shape follows the boundary of
the result, including holes. Changing `type` preserves the operand shapes and
their order. A child shape can itself have boolean geometry for a nested
operation.

This rule covers simple closed operands, the union of filled glyph outlines
from a text operand, and nested boolean results. Subtracting a letter cuts
out its ink while preserving material inside its counters. [Glyph geometry](text.md#glyph-geometry)
How an
open contour or the expanded outline of an operand's stroke could supply a
boolean region remains open, as do winding rules for self-intersecting paths.

## Paint

A shape may own at most one fill and any number of sibling `stroke`
elements. Draw the fill first, then the strokes in document order, bottom
to top. Each stroke expands the same shape geometry with its own width,
alignment, caps and joins. Sampling a width track changes only the stroke
that owns it. Sampling the geometry supplies the contour for every stroke.
An optional `trim` owned by a stroke selects a local arc-length interval
for that stroke and all its paints. Its siblings retain their own coverage.
[Stroke trimming](contour-trim.md)

The fill and each stroke own one or more ordered `paint` children. The first paint
is the bottom layer. Every paint owns exactly one typed value. Reordering
two paints changes their stacking order while preserving their editable values.
An omitted operation contributes nothing. Text can have independent fills on
authored spans even when the enclosing shape has no fill. [Text appearance](text.md#appearance-and-editing)

A paint's `blend-mode` defaults to `normal` (source over). This draft also
defines `multiply` and `screen` with their usual separable blend functions
`s × d` and `s + d − s × d` on normalized channels. Within a stack,
combine each upper paint with the accumulated lower paints. Apply coverage
once to the assembled stack and use the bottom paint's mode to composite
the stack onto its destination. Apply this rule separately to each stroke's
paint stack using that stroke's expanded outline. Solid alpha comes from
`color` once. Use encoded sRGB channels for these blend functions and
source-over alpha for compositing. Reference values precede output-device
conversion and quantization.
[Compositing and blending](https://www.w3.org/TR/compositing-1/) · [Paint stack precedent](../docs/renderer-precedents.md)

A stroke owns its explicit nonnegative `stroke-width`. Zero width contributes
no coverage. For uniform strokes on a single
contour, `stroke-linecap` accepts butt (default), round or square,
`stroke-linejoin` accepts miter (default), round or bevel, and
`stroke-miterlimit` defaults to 4. A miter beyond the limit becomes a bevel.
`stroke-align` accepts center (default), inside or outside. For a simple
closed contour an inside or outside stroke occupies its full width on that
side. An open contour uses center alignment. Per-side and variable widths
and multi-contour alignment require further rules.

A `solid` carries a `color`. An `image` carries an `href` relative to
the document that declares the paint. Report a missing image at that paint.
The reference form uses `preserveAspectRatio="xMidYMid slice"`. Scale the
intrinsic image uniformly until it covers the local geometry bounds on both
axes, center it in those bounds, and paint through the operation's coverage.
A `gradient` carries ordered stops and a required `type`
that determines how the stops map onto the shape. Changing the type can
reuse the same stops in the same order.

| Gradient `type` | Geometry               | Meaning                                                                                   |
| --------------- | ---------------------- | ----------------------------------------------------------------------------------------- |
| `linear`        | `x1`, `y1`, `x2`, `y2` | A ramp from the first endpoint to the second                                              |
| `radial`        | `cx`, `cy`, `r`        | Offset zero at the center and one at the radius                                           |
| `sweep`         | `cx`, `cy`             | One clockwise revolution around the center, starting on the positive x axis               |
| `diamond`       | `cx`, `cy`, `rx`, `ry` | Offset zero at the center and one on the diamond whose vertices lie at the two axis radii |

For a nondegenerate linear gradient with start `a` and end `b`, the ramp
coordinate at point `p` is the dot product of `p - a` and `b - a` divided
by the squared length of `b - a`.
For a radial gradient, divide distance from the center by `r`. For a sweep,
a quarter-turn clockwise from the positive x axis gives 0.25. For a diamond
with positive radii, the ramp coordinate is `abs(x - cx) / rx + abs(y - cy) / ry`.
These coordinates locate a point on the ramp before evaluating its stops.
[SVG gradient geometry](https://www.w3.org/TR/SVG2/pservers.html) · [Sweep and diamond renderer precedent](../../crates/grida/src/painter/gradient.rs)

The linear and radial gradients explicitly select local coordinates with
`gradientUnits="userSpaceOnUse"`. The sweep origin uses ramp position zero.
Coincident linear endpoints and zero or negative gradient radii lie outside
this review profile and require a diagnostic on the gradient.

Gradients carry ordered `stop` children, each with an `offset` from zero to
one and a `stop-color`. Solid and stop colors use `#RRGGBBAA`, with encoded
sRGB red, green and blue, followed by linear alpha. Each byte represents
its unsigned value divided by 255.

At a given time, sample each stop's properties. Compute its effective
position as the greater of its sampled offset and the preceding effective
position. The first position is the first sampled offset. This preserves
document order and every authored value when animated stops cross.

- Zero stops contribute transparent paint. One stop colors the whole ramp.
- Before the first effective position, use the first color. Beyond the last,
  use the last color. At coincident positions use the last color there.
- Between distinct positions, interpolate the four **straight** channels
  independently, using the fraction of the interval traversed. Approach a
  group of coincident stops using its first color and leave it using its last.
  Apply alpha when compositing the sampled color.

These spatial rules adopt SVG's stop ordering, endpoint padding, and
straight-color interpolation. Between color keys the same four channels use
the interval fraction supplied by temporal easing. [Property interpolation](animation.md#property-types-and-exceptions) · [SVG gradient stops](https://www.w3.org/TR/SVG2/pservers.html#GradientStops) · [Gradient animation cases](../conformance/README.md#gradient-animation)

## Mask on a shape

A `mask` is an optional direct child of a `shape`, `group`, or `sequence`.
Its parent supplies the content. Its one nested `shape` supplies coverage
in the parent's local coordinates. The declaration occupies no drawing slot.
Moving it among the same parent's children preserves the result. Moving it
to a different eligible parent changes which content receives its coverage.
Apply the mask once to the assembled picture. On a shape this includes
the fill and every stroke. Outside the source, coverage is zero.

- `type="geometry"` takes the filled interior of the source geometry with
  its local transform. It admits simple closed contours, the glyph region
  of text, and closed regions produced by the admitted boolean operations.
  Skip the source's paint, strokes, opacity and own mask. [Letter matte and cutout](text.md#a-letter-as-a-matte-or-cutout)
- `type="alpha"` uses the rendered source alpha. Opaque black and opaque
  white both reveal the owner.
- `type="luminance"` samples the composited source in encoded sRGB. For
  straight components in [0, 1], coverage is
  `A × (0.2126 R + 0.7152 G + 0.0722 B)`. At zero alpha coverage is
  zero. Opaque black hides and opaque white reveals. This fixes the color
  space for the CSS Masking procedure and takes the channel weights from
  Filter Effects Level 1. [Mask processing](https://www.w3.org/TR/css-masking-1/#MaskValues)
  · [Luminance to alpha](https://www.w3.org/TR/filter-effects-1/#feColorMatrixElement)

The mask source owns its geometry, paint and animation in the usual way.
Groups and placements use the same coverage operations in their own local
coordinates. The spatial chapter specifies their coordinate spaces and how
the assembled layer enters its parent. SVG mask regions and bounding-box units
remain open. [Spatial composition](spatial.md) · [Renderer precedents and remaining decisions](../docs/renderer-precedents.md) · [CSS mask processing](https://www.w3.org/TR/css-masking-1/)

## Evaluating a shape

1. Sample the shape, its geometry, paint, and mask properties at the owning
   composition's time. Base evaluation uses their authored values.
2. Resolve the geometry. Paint the fill and each stroke as described above.
3. Apply the sampled mask coverage and the shape's `opacity` to the completed
   appearance. Opacity ranges from 0 to 1 and defaults to 1. Where opaque
   fill and stroke overlap on a transparent destination, a shape opacity
   of 0.5 produces alpha 0.5 even in the overlap.
4. Apply the shape's local-to-parent transform. Its geometry, paints and
   mask travel together. Groups and placements follow the same spatial
   contract. [Spatial composition](spatial.md)

These rules determine source ownership, order, and coverage. A paint's blend
mode works within the owner's appearance. Group compositing follows the
spatial contract. Sampling at antialiased edges and output device color
management require further rendering rules. [Property defaults and sampling](animation.md#property-types-and-exceptions)
