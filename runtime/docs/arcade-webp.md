# Static WebP on Arcade’s painted meshes

On 2026-12-14 both readers rendered the original [30-layer Arcade study](../../ncf/rfcs/rig-primitives/README.md)
from PNG, lossless WebP and lossy WebP. **Lossless WebP saved 34.2%
of the texture bytes and matched every PNG frame.** PNG decoded fastest.
Keep the original PNGs for editing and for older readers. Use lossless
WebP for a smaller copy when matching the drawing matters.

## What changed

The original mesh draft (`6808e5ed`) specified PNG. The previewer's later
WebP work (`b4bf5486`) explicitly limited it to image fills. The shared
document check rejected other suffixes. The preview opened PNG pixels
directly and the native reader checked the PNG signature before taking a
texture snapshot. The triangle sampler already worked in image pixels.

The WebP extension kept the original PNG paths, rest coordinates and
interpolation rules. Both readers use the [WebP decoder](../../ncf/shared/image/src/webp.rs)
extracted from the native engine. It validates the container, retains alpha and converts
an embedded RGB profile to sRGB. Each painter premultiplies the result at
its usual precision.
[Conformance probes](../../ncf/conformance/painted-meshes/10-webp.expect)
isolate transparent edges, profile conversion, deformation and animation
refusal. Arcade alone cannot establish these rules.

The subsequent [shared still-image layer](../../ncf/spec/still-images.md)
also handles PNG, JPEG, single-image GIF and static SVG for both paints
and meshes. The measurements below record the original WebP trial.
The reproduction steps exercise the current reader.

## Results

The sizes cover only the 30 texture files. Times cover one sequential
decode of all 30 layers into immutable N4 images. The measurements used
an Apple M2 Pro on macOS 27.0, arm64, a release build with Skia GPU
enabled and no optional spatial SDK. Each set was warmed once. Its place
in the order rotated for 30 timed rounds. The 95th percentile is the
29th ordered observation. The encoded bytes were resident in memory.
Timing excludes file I/O, live cache hits, releasing the images, painting
and export. The native engine reuses live textures across frames.

| Textures | Bytes | Saved | Median decode | p95 decode | N4 exact frames | Preview exact frames |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| PNG | 1,556,432 | baseline | 14.18 ms | 14.66 ms | 96/96 | 96/96 |
| Lossless WebP | 1,023,614 | 34.2% | 19.74 ms | 20.39 ms | 96/96 | 96/96 |
| Lossy WebP, quality 90 | 315,538 | 79.7% | 34.85 ms | 35.80 ms | 0/96 | 0/96 |

Each comparison used the same reader, source and frame number. The PNG
row compares to a render from before the implementation. The WebP rows
compare to PNG on the new build. All 96 frames at 960 × 920 and 24 fps
were compared as decoded RGBA8 at full size. N4 used strict Metal
composition. The standalone preview rendered the scene directly at the
same 96 integer frames. Its triangle coverage differs from N4's.

All source alpha planes and all rendered alpha channels matched. Lossless
also preserved every source RGB channel, including under transparent pixels.
Lossy retained alpha at quality 100 and changed color in every frame.

| Lossy RGB against PNG | Mean absolute channel error | p99 absolute error | Peak error | PSNR across 96 frames |
| --- | ---: | ---: | ---: | ---: |
| N4 | 1.061 | 8 | 107 | 41.19 dB |
| Standalone preview | 1.022 | 8 | 107 | 41.56 dB |

Errors are per encoded RGB channel on a 0–255 scale, including the
unchanged backdrop. PSNR uses the mean squared error over all RGB channels
and frames. The largest frame mean squared error occurred at frame 0 in
both readers (39.24 dB). Inspect fine color boundaries before choosing
lossy compression. These results describe this artwork and encoder setting.

## Gallery portrait

On 2026-12-15 we repeated the frame comparison with the [51-layer Arcade
V3 portrait](../examples/arcade/README.md). Lossless WebP reduced the
textures from 1,757,094 to 1,208,412 bytes (31.2%) and matched PNG on all
96 frames in each reader. Quality 90 reduced the textures to 376,688 bytes
and changed RGB on every frame in both readers. The gallery keeps the original
PNGs. The decode timings above apply to the 30-layer study.

## Reproduce

The original [scene](../../ncf/rfcs/rig-primitives/arcade.nothing) SHA-256
was `0dccead8e8744a551ed125ece591273689190a379d3788778fedd914fc69f313`.
The [PNG files](../../ncf/rfcs/rig-primitives/art/) concatenated in filename
order hashed to `a74b64f6bcf0be5546be74eeebde238ad0f844c359754d112006d7c84d4a049d`.
The trial used cwebp 1.6.0, lossless preset 6 or lossy quality 90 with
method 6, sharp YUV and alpha quality 100. Both used `-exact -metadata icc`.

Build `cargo build --locked --release -p ncf-preview` from the
[NCF workspace](../../ncf/README.md). Run the following from `runtime/` with
cwebp, Pillow and NumPy available. The [qualification script](../tools/qualify-arcade-webp.py)
copies the study and its [96-frame timeline](../examples/arcade/composition.timeline),
changes only the texture references and records individual input hashes,
file sizes and frame measurements. To measure the [51-layer gallery portrait](../examples/arcade/README.md)
separately, use a new directory and add `--source examples/arcade` to
`prepare`. Pass `--baseline` with the
appropriate earlier render directory on either render step for the PNG
regression check.

```sh
cargo build --locked --release -p nothing-engine --no-default-features --features skia-gpu --bin nothing
mkdir -p .local
trial=$(mktemp -d "$PWD/.local/arcade-webp.XXXXXX")
sets="$trial/comparison"
python3 -B tools/qualify-arcade-webp.py prepare "$sets"
python3 -B tools/qualify-arcade-webp.py nothing "$sets"
python3 -B tools/qualify-arcade-webp.py preview "$sets"
NOTHING_MESH_TEXTURES="$sets/png/art:$sets/lossless/art:$sets/lossy/art" \
  cargo test --locked --release -p nothing-engine --no-default-features --features skia-gpu \
  --lib measure_mesh_decode -- --ignored --nocapture
```

Run the [decode test](../engine/src/render/ncf/paint/image/measure.rs)
on an idle machine. Each `mesh_decode` line lists the path, round number,
layer count and elapsed milliseconds. Keep the generated artwork private
to the trial. No example asset needs replacing.
