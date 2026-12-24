# NCF → SVG preview

`ncf-preview` samples the picture of a Level 1 scene and writes a standalone
SVG. Open the SVG in a browser. Groups, clip paths, repeated geometry and
positioned glyph outlines in the output serve that one picture. Make edits
in the original NCF and run the command again.

## First build

The preview embeds PT Serif when it compiles, even for a scene without
text. Use a checkout with symlinks enabled. From the repository root,
initialize the pinned [font fixtures](../../../fixtures/) before building.

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
```

Run these examples from the same directory.

```sh
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/composition-card.nothing --frame 24 -o ncf/target/card.svg
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/conformance/cutout.nothing -o ncf/target/cutout.svg
```

Use `--time 1/3s` for an exact instant in seconds. `--frame` counts from
zero at the root scene's authored rate. With neither option the command
uses authored base values. Rendering a placement requires a sample time.
Use `--viewport 320x200` to supply dimensions for a scene that omits them.
Omit `-o` or use `-o -` to write the complete SVG to standard output. Add `--png` to
write the same sample as a PNG raster at one pixel per scene unit instead.
`--frames 0..239 -o 'out/f{frame:03}.png'` renders a run of frames in one
process. `{frame}` alone is unpadded. A run reuses the checked rig and its
spring and pose steps while the source and host inputs stay the same.
Before writing the first file, the preview checks every destination against
bound fonts and local inputs, including images, meshes and brush artwork
in inactive placements and referenced scenes.
`--frames 0..239 --png -o -` streams the frames to standard output one
after another, so an encoder can read them without a frame folder:
`ncf-preview scene.nothing --frames 0..239 --png -o - | ffmpeg -f image2pipe
-framerate 30 -c:v png -i - out.mp4`.

**Character and rig motion.** The preview and [Nothing](../../../runtime/docs/tests.md#character-and-rig-motion)
read the Level 1 rig chapters by default. They share the
[motion evaluator](../../shared/motion/README.md) and have separate painters.

A rig element such as `morph-target` or `action`, a group with an `id` or
an animation of `order` activates rig syntax for the whole document,
including inline sequences. A `performance` child alone leaves the
enclosing vocabulary unchanged. Each referenced file is checked
independently. Without rig syntax, `weight` and `order` remain host
metadata. On `animate`, `action` stays metadata until the scene declares
an action. Use a namespace for host attributes on `action`, `play`,
`performance`, `follow` and `aim`.
[Rig syntax and host attributes](../../spec/README.md#rig-syntax-and-host-attributes)

A `morph-target` blends its parent's continuous properties by the weight of
the morph it reaches, sampled on the same clock as the property. Every reader
of that property then sees the blended value: geometry, transforms, opacity,
paint, trim, attached drawables, masks and booleans. A skin then moves a
blended contour's points. The preview checks every
morph and target before it samples and refuses the document with the
chapter's located message. A blended value that reaches an open bound, or a
trim or locator that leaves its contour, refuses only that sample, reported at
the first target that sets it. `--best-effort` does not relax these
refusals. [Shape keys](../../spec/shape-keys.md) · [Shape-key cases](../../conformance/README.md#shape-keys)

A `drive` or `combine` inside a morph gives its weight instead of keys. At each
sample the preview resolves every driven and combined weight after the weights
it reads, from the keyed pose's world angles, then blends their targets before
skinning. At Base the same weights resolve from Base values, so a driven pose
is part of a bone's rest. The preview checks every drive, combine and corrective
target, and refuses reference cycles, before it samples. A group with no world
angle refuses only that sample, reported at the first drive that reads it.
[Correctives](../../spec/correctives.md) · [Corrective cases](../../conformance/README.md#correctives)

An `ik` turns its two bone groups so the end of the chain reaches its target
group's pivot. At each sample the preview solves the two-bone triangle exactly
in the first bone's parent space, from the keyed pose and the chains it reads,
and adds `mix` times each wrapped turn to the bone's keyed `rotate`. Drives,
skins and drawing then read the solved angles. Base solves every chain too, so
a solved pose at Base is part of a bone's rest. The preview checks every `ik`
before it samples and refuses the document with the chapter's located message,
including a condition of the solve that the authored values meet at Base. A
first bone that scales unevenly or skews, a zero-length bone or a singular
parent refuses only that sample, reported at the `ik`. `--best-effort` does not
relax these refusals. [Inverse kinematics](../../spec/inverse-kinematics.md) · [IK cases](../../conformance/README.md#ik)

A `spring` makes its bone groups lag the motion that carries them. At a sample
the preview adds σ·φ to each spring bone's `rotate` after keys and IK chains,
with φ from the chapter's recurrence: semi-implicit Euler in binary64 on steps
of 1/240 s of the bone's timeline, replayed from the latest start at or before
the step, and blended linearly between two steps. Each step reads the bone's
pivot and world angle in the timeline's root from the keyed and solved pose at
that step's instant, with every spring bone among its ancestors already turned,
before the camera and before the timeline's own placement. IK chains read the
pose before springs, and drives, skins and drawing read the swing. A cold
sample replays from the latest start. A seek reuses the same steps when
available. Base shows no swing. The preview checks every `spring`
before it samples and refuses the document with the chapter's located message.
A singular world map at a step the sample reads, or a condition of keys or IK
at that step, refuses only that sample, reported with the step. `--best-effort`
does not relax these refusals. [Springs](../../spec/springs.md) · [Spring cases](../../conformance/README.md#springs)

A [painted mesh](../../spec/painted-meshes.md) cuts a [still image](../../spec/still-images.md)
into triangles. The authored points stay fixed in the image grid while
the corners follow targets, skins, groups and warp lattices. For SVG,
supply a `viewBox` or explicit dimensions. The preview converts color to
sRGB and premultiplies before interpolation. Keep the same grid and
transparent margins when replacing artwork. The preview embeds the
deformed result in the SVG.
Mesh and clip rasters extend 64 pixels beyond the viewport. A later filter
that draws from farther away can lose part of a shadow or blur at the edge.
[Mesh and warp cases](../../conformance/README.md#painted-meshes-and-warps)

In a rig, `order` on a shape, mesh, sequence or a group that composites sorts the members of
its scope, lowest first, ties in document order. Open groups and warps pass their drawables to
the scope, and each member is painted with the transforms and warps above it. A scope with no
`order` paints in document order. [Draw order](../../spec/draw-order.md)

A `pose` selects one of its parts by a keyed weight, rounded, and fades the change on
the springs' 1/240 s steps from 0 by Live2D's pose rule. A part's opacity multiplies its groups'
opacity. Pose states are cached per source text like spring states. [Poses](../../spec/poses.md)

A `clip` names meshes. The preview rasterizes them in output pixels where they are at
the sample, joins their alpha, and applies it as an alpha mask placed back into the clipped
drawable's content space. [Clips](../../spec/clips.md)

Use `--set ID=VALUE` for a constant host input or `--set ID=VALUE@TIME,…`
to interpolate linearly between instants. The named morph must have `min`
and `max`. The input replaces its keys at every instant, including earlier
spring and pose steps. The range clamps the result. The authored rest pose
stays fixed when the input moves a bone. [Parameters](../../spec/parameters.md)

A `spring` with `morphs` steps a chain of virtual pendulums on the bone springs' steps
and cache. Its first link is moved and turned by its `<input>` weights, each later link hangs
from the tip of the one before, and each link's swing times `scale` is its morph's weight.
[Physics](../../spec/physics.md)

[Performances](../../spec/performances.md) let several tracks share an
action clock. Change a play's `begin` to move them together. A `follow`
or `aim` uses the target group's final pivot. To see one delayed action,
sample the [paired pendulums](../../conformance/performances/02-pair.nothing)
at frames 1 and 7. Both placements read the same source. The second one's
`performance` delays its step by six frames while the ordinary marker
keeps moving. Host `--set` values override saved parameter values. Save
action delays on the placement. [Performance cases](../../conformance/README.md#performances)

A track's key times and eases are parsed and checked once per document; a later sample parses
only the keys it blends. A dense track that a spring reads at every step stays cheap to seek.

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

A rectangle can use one shared radius and individual corner radii, including
when it supplies mask coverage. A shape's contour can clip a single image
fill. With `preserveAspectRatio="xMidYMid slice"` or the attribute omitted,
the artwork centers and covers the local bounds. The [linked artwork
scene](../../examples/linked-artwork/scene.nothing) uses one SVG as a
picture and again as an alpha mask.

Image fills and meshes share the [same reader](../../shared/image/README.md)
as Nothing. Choose a local PNG, JPEG, static WebP, single-image GIF or
self-contained UTF-8 SVG. Match the file suffix to the contents and
resolve `href` relative to the scene. Animation is invalid, including APNG
and a one-frame animated WebP. [Reader limits and compatibility](../../spec/still-images.md#reader-limits-and-compatibility)

The exported SVG embeds image paints as data URLs. JPEG and GIF paints
use resolved PNG pixels. A linked SVG keeps its own IDs and internal
references. For pixel comparisons use `--png`, which applies the shared
orientation, color conversion and viewport rules before the preview
rasterizes the scene. [Still-image checks](../../conformance/still-images/README.md)

For drawable-owned backdrop blur, the CLI samples the previously painted scope
with its built-in resvg rasterizer and embeds the composited pixels in the
standalone SVG. Output detail depends on the sampled viewport dimensions.
[Backdrop panel](../../conformance/backdrop/panel.nothing) · [Backdrop scopes](../../conformance/backdrop/scopes.nothing)

The preview reads and checks a [shader](../../spec/filters.md#shaders) and its
controls, but an SVG can't hold one. The same goes for every step in a
[camera's `filter`](../../spec/filters.md#on-a-camera). The preview refuses the
sample and names the `shader` or the camera's `filter`. With `--best-effort` it
leaves that one out, says so, and draws the rest. [Cases](../../conformance/README.md#shaders)

The text profile shapes horizontal left-to-right Unicode text in script runs.
It supports extended grapheme clusters, held copy, nested span styles and solid
fills, line wrapping and anchoring. Right-to-left and bidirectional layout,
explicit variable-font instances, strokes on text, decoded audio or video,
image strokes, multi-paint image fills, sweep and diamond gradients, and boolean polygon operands whose winding
and parity interiors differ are outside the
current preview. For example, the [canonical specimen](../../examples/canonical-draft.nothing)
currently reports its sweep gradient.

A `skin` moves the points of a path, polyline, polygon or mesh with its bone groups
before anything reads the contour: fill, stroke, trim, attached drawables,
masks and booleans. The preview checks group IDs and every skin before it
samples and refuses the document with the chapter's located message. With
`--best-effort` it reports each refused skin or ID instead and draws that
contour as authored. [Skinning](../../spec/skinning.md) · [Skinning cases](../../conformance/README.md#skinning)

The preview reports a contour whose successive arc lengths exceed its numeric precision. Its host bounds can still place a drawable with `u` and `v`. An unsupported sampled operation reports its source file and XML location.
The CLI finishes sampling before replacing an output file. The exported
SVG contains one visual sample. The [format specification](../../spec/README.md)
defines the editable source.

## Checks

Complete the [first build setup](#first-build) and run the checks from
the repository root. The workspace tests also read `fixtures/images/`.

```sh
cargo test --locked --manifest-path ncf/Cargo.toml --workspace
cargo build --locked --manifest-path ncf/Cargo.toml -p ncf-preview
python3 ncf/conformance/check_attached_drawables.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_skinning.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_shape_keys.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_correctives.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_ik.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_springs.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_painted_meshes.py ncf/target/debug/ncf-preview
python3 ncf/conformance/still-images/check.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_draw_order.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_poses.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_clips.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_parameters.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_physics.py ncf/target/debug/ncf-preview
python3 ncf/conformance/check_performances.py ncf/target/debug/ncf-preview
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
