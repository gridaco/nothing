# Still images in NCF

The same local file can supply the paint of a shape and the texture of a moving mesh. These scenes check both consumers in [NCF preview](../../tools/ncf-preview/) and [N4](../../../n4/README.md). The [still-image contract](../../spec/still-images.md) defines the common decoding and sizing rules.

## What to look for

| Scene | Expected result |
| --- | --- |
| [Postcards](01-postcards.nothing) · [82 checks](01-postcards.expect) | Rows from top to bottom use PNG, lossless WebP, progressive JPEG, GIF and SVG. Read across each row to see the full image, a centered crop and a mesh. At frame 8 only the mesh stretches. The sun moves from x = 148–164 to x = 166–190. |
| [SVG viewport](02-viewport.nothing) · [26 checks](02-viewport.expect) | The SVG meets its own 64 × 48 viewport with 12-unit transparent bands at top and bottom. Both consumers use the same alpha as masks below. An edit removes the intrinsic aspect ratio. The image uses its paint bounds and the mesh reports the missing extent. |
| [Format boundaries](03-boundaries.nothing) · [32 checks](03-boundaries.expect) | Both paths first display a baseline JPEG. Replace one resource at a time to test linear PNG conversion, a suffix mismatch, a missing JPEG end marker, animation, external SVG resources, scripting, size limits and invalid references. A refusal identifies the affected element. |

The [postcard](card.svg) uses a nonzero viewBox origin and an internal reference for the sun. The JPEG stores a 48 × 64 image with EXIF orientation 6. The GIF places a 56 × 40 interlaced patch at (4, 4) in a 64 × 48 logical screen. Its local palette gives the ripple transparent pixels, while the PNG, WebP and SVG use half opacity. A loop extension on this one image is valid. The two-image GIF has no loop extension and still requires rejection. The animated PNG and WebP each contain just one frame.

Two edits magnify the left edge of the sun. The PNG interpolates the two adjacent colors linearly at 96×. In the SVG at 8× the edge remains sharp. A separate [panorama](panorama.svg) fits a 1000:1 viewBox into a 64 × 48 paint. Only the middle 64 pixels of a nominal 48,000-pixel span are visible.

## Run the checks

Use the repository root for the commands below. The [expectation runner](../check_shape_keys.py) checks a two-by-two block around each named coordinate. The four pixels must each be within two 8-bit levels of the independently specified color. Refusal cases run against temporary copies.

```sh
python3 ncf/conformance/still-images/check.py ncf/target/debug/ncf-preview
python3 n4/tools/check-rigs.py --headless still-images
```

Build the preview and the [N4 rig_cases adapter](../../../n4/tools/check-rigs.py) first. Drop `--headless` to check the strict compositor on a supported device. For a full-frame comparison with the strict N4 CLI, use a new output directory. The comparison keeps both PNG sets and the N4 receipts. It allows one 8-bit level per channel for rounding and checks every pixel of each unedited frame.

```sh
python3 ncf/conformance/still-images/compare.py \
  ncf/target/release/ncf-preview n4/target/release/n4 ncf/target/still-review
```

## Provenance

These scenes, their geometric artwork and all derived image fixtures are original to the Nothing project and dedicated to the public domain under [CC0 1.0](../../../n4/LICENSES/CC0-1.0.txt). The [generator](generate.py) defines the postcard and produces `card.svg` and every binary input in this directory. The other SVG controls are hand-authored. The intentionally malformed and animated files test error handling.

Testing requires Python's standard library and the built readers. To regenerate the inputs, run `python3 ncf/conformance/still-images/generate.py` with `cjpeg` (libjpeg-turbo 3.1.2) and `cwebp` (1.6.0) on the command path.
