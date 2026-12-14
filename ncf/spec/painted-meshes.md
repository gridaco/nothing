# Painted meshes and warps

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).
The [shared still-image formats](still-images.md) are an [unreleased extension](../CHANGELOG.md#unreleased).

A `mesh` cuts triangles out of a still image. The painting follows the triangle corners
as they move. A `warp` bends the points of several meshes together. For example,
a cheek and the shadow on it can share the turn of a head while the cheek
keeps its own smile.
[Shape keys](shape-keys.md) · [Skinning](skinning.md) · [Cases](../conformance/painted-meshes/)

## Stretch a painting

The [first case](../conformance/painted-meshes/01-triangles.nothing) uses a
[20 × 20 image](../conformance/painted-meshes/half.png). Its left half is opaque
red. Its right half is red with alpha 128 out of 255. The group declares
`stretch` and keys it linearly from 0 at frame 0 to 1 at frame 10.

```xml
<mesh href="half.png" x="10" y="10" points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3">
  <morph-target morph="stretch" points="0,0 40,0 40,20 0,20"/>
</mesh>
```

| Frame | Painted x interval | Where the two halves meet |
| --- | --- | --- |
| 0 | 10 to 30 | x = 20 |
| 5 | 10 to 40 | x = 25 |
| 10 | 10 to 50 | x = 30 |

At frame 10 the right edge still samples the right edge of the original
image. Changing the authored points themselves would change the crop.

## The mesh element

A `scene`, `group`, inline `sequence` or `warp` can contain a mesh. A
[mask](#masks-and-clips) can use one as its sole source. A mesh takes one
drawing slot in its parent when drawn as content.

| Attribute | Value and animation |
| --- | --- |
| `href` | Required relative path to a local [still image](#texture-files), resolved from the owning document. Static. |
| `points` | Required. At least three finite `x,y` pairs separated by whitespace, in image pixels. Keyable unless skinned. |
| `triangles` | Required. At least one triple of zero-based point indices separated by whitespace or commas. Static. |
| `x`, `y` | Image origin in parent coordinates. Each defaults to 0 and is keyable. |
| `opacity` | Fraction from 0 to 1, applied once to the mesh. Defaults to 1. Keyable. |
| `blend-mode` | `normal` (default), `multiply` or `screen`. Held keys. |
| `id` | Optional [name for clips](clips.md#the-clip-element), unique among meshes, groups, cameras and morphs in this document. Static. |
| `order` | Keyable number, default 0. [Draw order](draw-order.md) |

Each index must name a point. Either winding is valid. The first pixel spans
(0, 0) to (1, 1), with its center at (0.5, 0.5). The authored points fix the
texture coordinates for the life of the mesh, including when the first key
gives different positions.

A mesh accepts tracks, `morph-target` children, at most one `skin` and at most
one `clip`. Targets can set `points`, `x`, `y`, `opacity` and `order`.
[Driven or combined weights](correctives.md#what-a-driven-or-combined-morph-may-set)
can set the points, opacity and order. A property takes either targets or
tracks. Every points key, including a held key, and every points target
keeps the authored point count and correspondence.

## Texture files

Use the same [resource and format rules](still-images.md#resource-and-format)
as an `image` paint. PNG, JPEG, static WebP, single-image GIF and static SVG
are accepted. A document check can verify a relative path and suffix without
opening the artwork. Resolving a missing, mismatched or undecodable texture
is an error on the mesh. The texture has no playback clock.

Use the [decoded grid](still-images.md#placement-and-color) directly.
A JPEG uses its oriented size and a GIF uses its logical canvas.
A [static SVG](still-images.md#static-svg) needs a `viewBox` or explicit
dimensions to establish the texture grid. Its own viewport transform
places the drawing in that grid. The mesh never fits or crops the source
to the bounds of the moving triangles.

The authored points address the original grid even after deformation.
Convert to encoded sRGB, then multiply color by alpha before interpolating
the four samples. This keeps color in fully transparent texels from
bleeding into an edge. The same texture supplies mask and clip coverage.
[Compare all five formats](../conformance/still-images/README.md)

To replace `half.png` above, encode the same pixels as lossless WebP and
change only `href` to `half.webp`. Keep the image dimensions, crop and
origin. The right edge still reaches x = 50 at frame 10. Keep the original
files for [older readers](still-images.md#reader-limits-and-compatibility).
[WebP case](../conformance/painted-meshes/10-webp.nothing) · [Pixel observations](../conformance/painted-meshes/10-webp.expect)

## The warp element

The same content parents can hold a warp. A warp can contain meshes, nested
warps and groups of them. A shape or a sequence cannot occur inside the
lattice, even inside a group. The warp passes its members up to the enclosing
[paint scope](draw-order.md#scopes-and-members).

| Attribute | Value and animation |
| --- | --- |
| `x`, `y` | Top left of the rest rectangle in parent coordinates. Each defaults to 0. Static. |
| `width`, `height` | Required positive dimensions of the rest rectangle. Static. |
| `columns`, `rows` | Required numbers of cells across and down. Each is an integer from 1 through 64. Static. |
| `points` | Positions of the corners in parent coordinates, as whitespace-separated `x,y` pairs. Keyable. |

Write (columns + 1) × (rows + 1) control points, left to right along each
row, starting at the top. When omitted they form a regular grid over the
rest rectangle and the warp leaves points in place. A track or a
`morph-target` on `points` requires an explicit starting list. Each key
and target keeps its count. A driven or combined weight can bend a warp.

### Mapping one point

For a point (X, Y) entering the warp, compute its coordinates in cells.
Clamp the cell indices to the grid. Keep the distance past the edge.

```text
u = (X − x) × columns / width       v = (Y − y) × rows / height
i = clamp(floor(u), 0, columns−1)   j = clamp(floor(v), 0, rows−1)
s = u − i                           t = v − j
a = clamp(s, 0, 1)                  b = clamp(t, 0, 1)
```

Let A, B be the sampled top left and top right corners of cell (i, j),
and C, D its bottom left and bottom right corners. The mapped point is

```text
F  = (1−a)(1−b)A + a(1−b)B + (1−a)bC + abD
Fu = (1−b)(B−A) + b(D−C)
Fv = (1−a)(C−A) + a(D−B)
P  = F + (s−a)Fu + (t−b)Fv
```

Inside the rectangle the last two terms vanish. Outside, extend the two
slopes at the nearest rim point. In the [lattice case](../conformance/painted-meshes/02-lattice.nothing)
only the bottom right corner moves. The center of the second cell moves
from (40, 20) to (45, 20). The point (60, 20) beyond the right edge maps
to (75, 20). Beyond both edges (70, 50) maps to (130, 50).

## Evaluating the mesh

1. Sample points from tracks or blend [targets](shape-keys.md#evaluating)
   in image space. Keep the original texture coordinates.
2. Apply [skinning](skinning.md#evaluating) to the sampled points. Use one
   weight row per image point in list order. The mesh's placement map
   includes its `x` and `y`. A skinned mesh takes no points track.
3. Place the resulting points at `x`, `y`. Walk outward through the tree.
   Apply each group's transform and each warp in the order encountered.
   Skins, drives, IK and springs read group maps with warps omitted.
   The [nested case](../conformance/painted-meshes/03-nested.nothing) maps the
   left edge to x = 73 by applying +8, ×2, +6, ×2, +20 and +5 to x = 1.
4. Apply the enclosing placement and camera. Connect the final corners
   with straight edges. A triangle with zero area there covers nothing.
   At each covered position use the triangle's barycentric weights on its
   original image points to find the texture position.
5. Sample the four neighboring pixel centers by bilinear interpolation of
   premultiplied color and alpha, clamping to the edge centers. A shared edge
   contributes once. Where triangles overlap the last covering triple wins,
   even where its paint is translucent. Apply the clip, opacity and blend
   to the assembled mesh.

## Masks and clips

A [mask](graphics.md#mask-on-a-shape) can take one nested mesh in place
of its source shape. The mesh is local to the masked content. A geometry
mask takes the union of its sampled triangles, ignoring the texture's alpha
and the mesh's opacity. Alpha and luminance masks use its paint including
opacity. The [mask case](../conformance/painted-meshes/04-mask.nothing)
checks all three with the same half-transparent painting.

A [clip](clips.md) instead names meshes elsewhere on the same timeline.
It reads their sampled texture alpha even when their opacity is zero.
A clip cannot occur inside a mask or name a mesh inside one.

## What is reported

A strict reader refuses malformed source or a missing texture. Report
the condition on its owner, at the opening `<`. Indices and counts below
are examples.

| Condition | Owner | Message |
| --- | --- | --- |
| Too few rest points | mesh | `a mesh needs at least three points` |
| Bad index | mesh | `invalid triangle index "-1"` |
| Missing point | mesh | `triangle index 4 is out of range; the mesh has 4 points` |
| Incomplete triple | mesh | `triangles holds 2 indices; it needs three per triangle, at least one triangle` |
| Unsupported texture suffix | mesh | `expected a PNG, JPEG, static WebP, single-image GIF or static SVG` |
| Nonlocal reference | mesh | `expected a local relative reference` |
| Animated WebP texture | mesh | `animated WebP` |
| SVG without a fixed grid | mesh | `mesh SVG requires intrinsic dimensions or a viewBox` |
| Points track with a skin | mesh | `a skinned mesh's points take no track` |
| Invalid extent | warp | `width must be a finite number greater than 0` |
| Invalid cell count | warp | `columns must be a whole number from 1 to 64` |
| Wrong lattice count | warp | `a warp of 2 × 1 cells has 6 points, not 5` |
| Unsupported content | child | `a <shape> cannot be inside a <warp>` |
| Missing point basis | animate or morph-target | `points needs an authored base on <warp>` |
| Wrong key count | animate | `a <mesh> points key has 3 pairs, expected 4` |
| Static property | animate | `invalid animation target mesh.triangles` |
| Multiple sources | mask | `expected exactly one mask source shape or mesh` |

## Editing

Change a point in a target to move the painting at one pose. Edit the
rest list to recut the image. Inserting or removing a point also requires
updating the triangle indices, key and target lists, and any weight rows.
Changing the number of cells requires a corresponding lattice in each list.

## Outside this chapter

Separate texture coordinates, glued edges between meshes, sparse point
edits, per-mesh tint colors and interpolation on a grid of several
parameters remain open. A turn and a blink can add their offsets
independently. To adjust just their overlap, give a corrective the
[product of both weights](correctives.md#the-combine-element). This
describes one interaction without requiring a form at every pair of
control values. The warp maps vertices only. Add vertices where
a long triangle edge must follow a bend.

## Design evidence

A [Cubism warp deformer](https://docs.live2d.com/en/cubism-editor-manual/making-and-placement-of-warp-deformer/)
can carry several children together. Level 1 defines its own bilinear map,
including how a point beyond an edge moves.

The [painted head](../rfcs/rig-primitives/README.md) uses separate pieces
of one painting. Sharing a lattice lets features follow one turn while
keeping their own targets and paint order. Using the rest points for the
image coordinates keeps one list per mesh. The [first four cases](../conformance/painted-meshes/)
distinguish that choice from stretching the crop, extending the bilinear
product around a corner, reversing nested maps or using paint for a
geometry mask. [Skinned points](../conformance/painted-meshes/05-skinned.nothing),
[tracks](../conformance/painted-meshes/06-tracks.nothing) and
[blending](../conformance/painted-meshes/07-order-and-blend.nothing)
check how those rules interact with the rest of the rig.
