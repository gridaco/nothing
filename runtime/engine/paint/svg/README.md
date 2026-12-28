# Linked SVG artwork

[Nothing Paint](../README.md) has two front ends. The engine describes a
scene at a time and a size. `nothing-svg` describes a resolved `usvg::Tree`
at one viewport. Both produce a [picture](../picture/src/lib.rs). The same
[wgpu painter](../wgpu/src/paint.rs) draws both in native previews and exports.

## From a file to a sample

1. [The shared image reader](../../../../ncf/shared/image/src/svg.rs) checks
   [static SVG](../../../../ncf/spec/still-images.md#static-svg), normalizes
   embedded raster data and closes external resource access. It retains
   the source for export. Its `read` feature supplies the tree and the fit.
   Its default `decode` feature also provides the CPU renderer used by the
   standalone NCF preview.
2. [The engine](../../src/render/ncf/paint/image.rs) asks for a centered
   cover at the paint's density or the fixed texture size for a mesh.
   The logical viewport determines how percentages resolve. The grid
   determines how finely to sample. A fixed document shares one tree.
   Responsive artwork resolves again when its logical bounds change.
   A live asset revision keeps one mesh grid and up to four recent fits.
   Replacing bytes at the same path starts a separate revision.
3. [Document](src/lib.rs) walks ordinary groups with an explicit stack.
   It caches outlines, gradient tables and decoded images against the
   immutable tree. [Paths](src/path.rs) produce separate ordered fills
   and strokes. [Paint servers](src/server.rs) supply gradients or repeated
   tiles. Groups isolate the source, then apply filters, clip, mask,
   opacity and blend in that order.
4. An [image source](../picture/src/image.rs) can hold pixels or a picture
   with an optional [filter graph](../picture/src/filter.rs). A fill and a
   mesh can read the same source. Repetition wraps each tap at the tile
   boundary. The [painter](../wgpu/src/paint/artwork.rs) finishes dependent
   grids on transparency first, then binds their textures directly. There
   is no readback and upload between them. The device cache separates
   qualities and drops unused entries under pressure.
5. [Picking](../../src/render/ncf/pick.rs) uses the same picture at unit
   density, without a device. A [point query](../picture/src/point/image.rs)
   follows the filter inputs needed by each texel and shares repeated taps
   for the duration of the query. Each 8 × 8 block holds only the samples
   already visited. A uniform solid area shares one color. A gradient still
   uses each center. A mask shows its subject from half a byte of alpha.

   Path queries on a grid follow the [same chords](../picture/src/outline/curve.rs)
   as the painter and use the 64 positions of a finished pixel. The query
   rounds vertices to 1/256 pixel and stores intermediate group colors in
   bytes. A device can round a triangle edge or a mask differently. At
   very faint edges even one coverage sample can change the result of a
   pick. Direct geometric point tests still use the original curves.

[The filter compiler](src/filter.rs) reads indexed inputs and primitive
subregions from the resolved tree. It keeps only ancestors of the final
result. Conversions between stored and linear colors are explicit. The
same source can feed several branches. Blurs use the discrete spans and
weights from `filtra_core`. The [device](../wgpu/src/paint/filter.rs)
evaluates the operations and releases intermediates at their last use.
The [point evaluator](../picture/src/point/filtered.rs) implements the same
sampling rules independently. Both work in premultiplied colors and round
between operations, retaining fractional bytes between axes of a separable sum.

The native dependency tree contains `usvg` and its path representation
`tiny-skia-path`. The CPU rasterizers `resvg` and `tiny-skia` stay in the
NCF workspace. SVG brushes, saved syntax and the independent preview keep
their own contracts.

## Limits

The [image limits](../../../../ncf/shared/image/src/decode.rs) apply before
drawing. The [reader](../../../../ncf/shared/image/src/svg/limits.rs) allows
4,096 cubics per expanded arc and a million across the document. The CPU
preview also checks stroke thickness against its signed coordinate range.
The compiler bounds nested resources to 32 levels, charges
work against a million units and allows up to 64 Mi pixels of additional
grids per fit, with at most 8,192 pixels on either axis. A graph allows
4,096 steps and at most 2³² taps. The painter checks device limits and
live intermediate bytes before running the graph. Each mask query has a
256 MiB budget for cached samples. Exceeding it reports a selection error.
The native engine never retries through a CPU SVG renderer.

## Quick checks

Run from `runtime/` with the [native build prerequisites](../../README.md#build-and-run).
The first command needs no graphics device. The adapter tests also run on
software devices in CI. Editor picking requires the `host-audio` feature and
SDL2. On macOS, prefix just the `render::ncf::pick` command with
`LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"`.

```sh
cargo test --locked -p nothing-svg --lib
cargo test --locked -p nothing-svg --example svg_replay
cargo test --locked -p nothing-picture -p nothing-paint-wgpu
cargo test --locked -p nothing-engine --features host-audio,native-decode --lib -- render::ncf::pick
cargo build --locked -p nothing-engine --no-default-features --example rig_cases --bin nothing
python3 tools/check-rigs.py still-images painted-meshes
```

Expect seven editor picking tests, including the same filtered link used
in a paint, a mesh and two masks. A CLI-only build omits that test module.

Also run the [independent preview and full-frame comparison](../../../../ncf/conformance/still-images/README.md#run-the-checks).
These check the finished scene, including the fitted paints, animated
meshes and masks that a direct SVG replay cannot exercise.

## Full replay

Use a fresh directory. The [comparison tool](../../../tools/check-svg.py)
requires a clean checkout of the pinned [resvg test suite](https://github.com/linebender/resvg-test-suite),
Python 3 with NumPy, release builds in the workspaces' default target
directories and a graphics adapter. Keep the checkout, archive and reports
local. Run the following in `runtime/`.

```sh
mkdir -p .local
run=$(mktemp -d .local/linked-svg.XXXXXX)
git -c core.autocrlf=false clone https://github.com/linebender/resvg-test-suite.git "$run/suite"
git -C "$run/suite" -c core.autocrlf=false checkout --detach d8e064337faf01bc5a9579187a56dbdbe3eacc72
(cd ../ncf && cargo build --release --locked -p ncf-image --example svg_reference)
cargo build --release --locked -p nothing-svg --example svg_replay
python3 tools/check-svg.py "$run/suite" "$run/reference.zip" --freeze
python3 tools/check-svg.py "$run/suite" "$run/reference.zip" --compare "$run/finished.jsonl"
python3 tools/check-svg.py "$run/suite" "$run/reference.zip" --compare "$run/draft.jsonl" --draft
```

The paired PNG supplies only the grid size. The CPU reference is the linked
image reader with `resvg` 0.51.0 at `eba0eb0e`. The archive records the profile,
input hashes, refusals, sizes, pixel hashes and premultiplied RGBA8 bytes.
The tool verifies the manifest against the original run before comparing.
Keep the original archive when changing dependencies. A new reference
requires a separate review of the acceptance set and pixel changes.

Check all 1,679 rows. The 448 refusals must match their diagnostics. The
1,231 images must keep their grids, repeat exactly on a warm device and
repeat again after clearing its cache. The report records the candidate
revision, binary digest, quality and per-image errors in byte levels.
Append `--exact` to fail on any byte difference from the CPU renderer.

### Interpreting differences

- Read the maximum absolute difference across RGBA at each pixel before
  compositing. The tool records its sum, peak, position, both colors and
  counts above two and 32. A five-pixel outer band often contains the
  suite's black frame. The report identifies changes confined there and
  includes those pixels in every limit.
- The device averages coverage samples after composition. Coincident edges
  can therefore cover a lower color completely. [Overlaid strokes](examples/svg_replay/tests.rs)
  check the result against painting only the upper stroke. Check filter
  arithmetic and paint placement separately with the [compiler tests](src/tests.rs).
- For differences above two, compare each pixel with the other image's
  3×3 channel ranges in both directions. Check flat interiors separately.
  A missing line or a new leak into a fully transparent neighborhood fails
  even if it is too small to affect the image mean. The tool bounds the
  unshifted peak, neighborhood error, changed area and mean per case.
- Three hard-edge drawings and one spotlight threshold have separate
  counts for binary edge decisions. Three nearly straight cubic stroke
  cases keep their actual end tangents and turns. Their larger differences
  are restricted to the caps and turns checked by the geometry tests.
  Inspect cases marked `review` before changing any bound. A numerical
  pass alone cannot establish the intended shape, filter or paint order.
