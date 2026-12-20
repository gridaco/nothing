# Still images in NCF

The same local file can supply the paint of a shape and the texture of a moving mesh. These scenes check both consumers in [NCF preview](../../tools/ncf-preview/) and [Nothing](../../../runtime/README.md). The [still-image contract](../../spec/still-images.md) defines the common decoding and sizing rules.

## Level 1 ratification

On 2026-12-14 the format owner approved the [shared still-image contract](../../spec/still-images.md) for Level 1. The reviewed readers, specification and test inputs are in `27d39ff0`. A change from a flat paint to a mesh should keep the same colors, transparency and source coordinates. An `image` fits that source to the paint bounds. A `mesh` samples the fixed source grid as its vertices move.

Approval covers the five [listed formats](../../spec/still-images.md#resource-and-format), SVG viewport resolution, color and alpha, diagnostic locations and [reader limits](../../spec/still-images.md#reader-limits-and-compatibility). [Timed footage](../../spec/sequences.md), [brush artwork](../../spec/brush-strokes.md#the-artwork) and the [deferred standalone image drawable](../../rfcs/native-size-images.md) remain separate. The [release status](../../RELEASING.md) is unchanged.

| Review on 2026-12-14 | Result |
| --- | --- |
| Three scenes and their edits | All 140 expectations passed in preview and in each N4 mode tested on an Apple M2 Pro. N4 used headless CPU, CPU artwork on Metal and GPU artwork on Metal. |
| Four complete frames, preview against strict N4 | Of 118,272 pixels, 117,414 matched exactly. Only the stretched postcard at frame 8 differed, by at most one 8-bit level per channel in 858 pixels. |
| [Arcade](../../../runtime/docs/arcade-webp.md), 30 painted layers | Each reader matched its own earlier PNG output on all 96 frames. Lossless WebP matched that output on all 96 frames and saved 34.2% of texture bytes. Lossy WebP preserved alpha and changed RGB. |

## What to look for

| Scene | Expected result |
| --- | --- |
| [Postcards](01-postcards.nothing) · [85 checks](01-postcards.expect) | Rows from top to bottom use PNG, lossless WebP, progressive JPEG, GIF and SVG. Read across each row to see the full image, a centered crop and a mesh. At frame 8 only the mesh stretches. The sun moves from x = 148–164 to x = 166–190. |
| [SVG viewport](02-viewport.nothing) · [26 checks](02-viewport.expect) | The SVG meets its own 64 × 48 viewport with 12-unit transparent bands at top and bottom. Both consumers use the same alpha as masks below. An edit removes the intrinsic aspect ratio. The image uses its paint bounds and the mesh reports the missing extent. |
| [Format boundaries](03-boundaries.nothing) · [32 checks](03-boundaries.expect) | Both paths first display a baseline JPEG. Replace one resource at a time to test linear PNG conversion, a suffix mismatch, a missing JPEG end marker, animation, external SVG resources, scripting, size limits and invalid references. A refusal identifies the affected element. |
| [Placed artwork](04-placed.nothing) · [4 checks](04-placed.expect) | Both crops center on the left edge of the sun. The edge stays sharp through nested 4× and 2× placements and through a single 16× placement. |
| [One-unit lines](05-lines.nothing) · [32 checks](05-lines.expect) | Two placements enlarge the [same scene](placed/lines.nothing) by 2× and 4×. Read down each column to compare a moving mesh, a moving mesh clip and two SVG fills using Normal and Multiply over white. At frame 1 all four lines should match in width and color. |

The [postcard](card.svg) uses a nonzero viewBox origin and an internal reference for the sun. The JPEG stores a 48 × 64 image with EXIF orientation 6. The GIF places a 56 × 40 interlaced patch at (4, 4) in a 64 × 48 logical screen. Its local palette gives the ripple transparent pixels, while the PNG, WebP and SVG use half opacity. A loop extension on this one image is valid. The two-image GIF has no loop extension and still requires rejection. The animated PNG and WebP each contain just one frame.

Magnify the left edge of the sun. The PNG and the fixed-grid SVG mesh interpolate the two adjacent colors linearly at 96×. The SVG paint stays sharp at 8×, including through scene references. A separate [panorama](panorama.svg) fits a 1000:1 viewBox into a 64 × 48 paint. Only the middle 64 pixels of a nominal 48,000-pixel span are visible.

## Run the checks

Use the repository root for the commands below. The [expectation runner](../check_shape_keys.py) checks a two-by-two block around each named coordinate. The four pixels must each be within two 8-bit levels of the independently specified color. Refusal cases run against temporary copies.

```sh
python3 ncf/conformance/still-images/check.py ncf/target/debug/ncf-preview
python3 runtime/tools/check-rigs.py --headless still-images
```

Build the preview and the [native `rig_cases` adapter](../../../runtime/tools/check-rigs.py) first. Drop `--headless` to check the strict compositor on a supported device. For a full-frame comparison with the strict Nothing CLI, use a new output directory. The comparison keeps both PNG sets and the native render receipts. It allows one 8-bit level per channel for rounding and checks every pixel of each unedited frame.

```sh
python3 ncf/conformance/still-images/compare.py \
  ncf/target/release/ncf-preview runtime/target/release/nothing ncf/target/still-review
```

## Provenance

These scenes, their geometric artwork and all derived image fixtures are original to the Nothing project and dedicated to the public domain under [CC0 1.0](../../../runtime/LICENSES/CC0-1.0.txt). The [generator](generate.py) defines the postcard and produces `card.svg` and every binary input in this directory. The other SVG controls are hand-authored. The intentionally malformed and animated files test error handling.

Testing requires Python's standard library and the built readers. To regenerate the inputs, run `python3 ncf/conformance/still-images/generate.py` with `cjpeg` (libjpeg-turbo 3.1.2) and `cwebp` (1.6.0) on the command path.
