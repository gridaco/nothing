# Still images

**Level 1.** Ratified on 2026-12-14. [Decision and evidence](../conformance/still-images/README.md#level-1-ratification) · [Reader compatibility](#reader-limits-and-compatibility)

An [image paint](graphics.md#paint) fits artwork
inside a shape. A [painted mesh](painted-meshes.md#texture-files) bends the
same artwork by moving triangle corners. Both read one still picture from
`href`. The file determines the picture's colors, coverage and coordinate
system. The consuming element determines where those pixels go.

## Use the same artwork twice

Save this scene next to [card.svg](../conformance/still-images/card.svg).
The left shape shows the central 32 units of a 64 × 48 postcard. The
right mesh shows the whole postcard. Change both paths to
[card.png](../conformance/still-images/card.png) and the sun stays in place.

```xml
<scene width="112" height="48">
  <shape>
    <rect width="32" height="48" anchor-u="0" anchor-v="0"/>
    <fill><paint><image href="card.svg"/></paint></fill>
  </shape>
  <mesh x="48" href="card.svg"
        points="0,0 64,0 64,48 0,48" triangles="0 1 2 0 2 3"/>
</scene>
```

In the [animated case](../conformance/still-images/01-postcards.nothing),
move from frame 0 to frame 8. Only the mesh stretches. The authored
points keep sampling the same part of the file as the sampled positions
change. [Expected pixels](../conformance/still-images/01-postcards.expect)

## Resource and format

Resolve the static `href` relative to the file that declares it, including
inside a placed scene. Keep its spelling when editing the scene. Use a
local relative path with a suffix from the table, ignoring ASCII case.
A document reader can check the path without opening it. An evaluating
reader must verify that the bytes decode in the named format. Report a
missing, mismatched, corrupt, animated or unsupported resource at its
`image` or `mesh`, identifying the reference and the reason.

| File | Picture and coordinate grid |
| --- | --- |
| `.png` | One PNG, including palette, grayscale, truecolor, transparency and alpha. Reject APNG, including a default image followed by animation. |
| `.jpg`, `.jpeg` | Opaque JPEG, including baseline, progressive and grayscale. Apply EXIF orientation before measuring or sampling. |
| `.webp` | Lossy VP8 or lossless VP8L, including extended stills with alpha. Use coded orientation. Reject the animation flag or an `ANIM` or `ANMF` chunk even with just one frame. |
| `.gif` | Exactly one image descriptor. Use its logical screen, local or global palette, interlace order, offset and transparent index. A loop extension alone is permitted. |
| `.svg` | One self-contained static SVG document. Resolve its viewport as described below. |

A still has no playback clock. Replacing the file affects every reference
on the next accepted render. Seeking, posing or retiming a character never
selects a frame inside an image. Use a [timed placement](sequences.md)
for moving footage. [Brush artwork](brush-strokes.md#the-artwork) has its
own ink and tone rules.

For GIF, begin with transparent black if the image has a transparent
index. Otherwise use the global background color when valid, falling
back to transparent black. Draw the patch at its screen offset, skipping
transparent indices. Reject interactive images, out-of-bounds patches,
invalid palette indices and extra images, even without a loop extension.

## Static SVG

Read UTF-8 SVG in its own document scope. Resolve styles, IDs and fragment
references such as `#sun` there. Allow embedded PNG, JPEG, WebP and GIF
data URLs under the same still rules. Reject scripts, event handlers,
animation, external resource references, foreign content and document
type declarations. Convert text to outlines for portable artwork. The
host supplies no fonts, interaction, external style sheets or network
access to the picture.

1. Two positive absolute root dimensions establish the intrinsic viewport.
   Use CSS pixels at 96 per inch. Percentage lengths and `auto` supply
   no absolute dimension.
2. With just one absolute dimension and a `viewBox`, derive the missing
   dimension from its aspect ratio. With neither dimension, use the
   positive width and height of the `viewBox`.
3. With no resolvable pair, an `image` uses the local paint bounds as its
   viewport. A `mesh` requires a stable grid. Supply both dimensions or
   a `viewBox`, or report a missing extent at the mesh.

Apply the SVG's own `viewBox` origin and `preserveAspectRatio` **inside**
this viewport. For example, `viewBox="10 5 64 48"` alone makes a 64 × 48
texture. The SVG point (10, 5) becomes texture position (0, 0).
A root with both `width="64" height="48"` and `viewBox="0 0 128 48"`
uses the default centered meet fit, leaving 12 transparent units above
and below the drawing. [Viewport and mask case](../conformance/still-images/02-viewport.nothing)

## Placement and color

- An `image` uses `preserveAspectRatio="xMidYMid slice"` by default.
  Scale the whole picture uniformly to cover the local geometry bounds,
  center it, then apply the operation's coverage. Use the resolved paint
  viewport directly when the SVG has no intrinsic ratio. Render vector
  detail at the paint scale, including [enlargement through nested placements](../conformance/still-images/04-placed.nothing).
  Only the visible rectangle needs a sampling
  surface, even when the source is a very wide panorama.
- A `mesh` samples its fixed grid directly. Rasterize a vector texture
  at its resolved intrinsic size, rounding each extent to the nearest
  whole pixel, ties up, with a minimum of one. Neither the deformed
  bounds nor the camera changes the grid. The first pixel center is
  (0.5, 0.5). [Mesh sampling](painted-meshes.md#texture-files)

Use encoded sRGB for untagged rasters and GIF palettes. Honor PNG color
information and EXIF orientation. Convert embedded RGB profiles on PNG,
JPEG and WebP and grayscale profiles on grayscale PNG and JPEG to sRGB
with relative colorimetric intent. Reject invalid or unsupported profiles.
For portable photos, export RGB or grayscale. An ICC-tagged CMYK JPEG
is outside this profile.

Keep alpha independent of the color transform. Premultiply the converted
color by alpha before filtering so an invisible texel cannot tint an edge.
For magnification, interpolate the four neighboring samples bilinearly,
clamping at the edges of the raster.
Use the resulting coverage for alpha masks and textured clips too.

## Reader limits and compatibility

The common preview and Nothing profile accepts at most 256 MiB per file,
8,192 pixels per axis, 16,777,216 pixels per decoded raster or SVG sampling
surface, and 4 MiB per ICC profile. Embedded rasters in one SVG share the
pixel budget. A vector paint can reduce its sampling density to fit
the surface budget. A fixed texture grid must fit as authored. Report
a limit violation instead of silently dropping art. The previous standalone
WebP preview allowed 16,384 pixels on a single axis. Both readers now
use the common 8,192-pixel limit.

The shared contract adds no XML names and requires no scene migration.
Existing PNG and static WebP meshes keep their authored coordinates.
For older readers, use a PNG at
the same oriented dimensions. A host's other media importers may accept
a wider range of files. Matching names and bytes, explicit image sizes
and a single still picture keep the scene portable.

[Conformance cases and reproduction](../conformance/still-images/README.md) ·
[Linked picture and mask](../examples/linked-artwork/scene.nothing)
