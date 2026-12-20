# Evaluation and invalidation

Start from a specific operation on a revision. Trace which sources, local
times and ordered draws it needs. A changed file can affect several
placements. Two requests at the same timeline frame can use different
input revisions or tentative poses. Compare the [frame plan](../../engine/src/plan.rs)
and the delivered result.

Use a fresh evaluation as the control for retained work. Vary one dependency
at a time, including a change outside the visible interval. Check that the
changed region updates and an independent region stays reusable. Count
evaluation, shaping, paint and upload separately. A faster repeat alone
does not identify which work survived.

## A small edit that redraws a scene

An editor revision can reuse the previous revision's movie indexes while the source files are unchanged. Direct placements also require the same sampling rate and raster size. Each revision validates the intervals it places. When measuring timeline edits, count full movie indexing calls separately from rendering and readback of the requested frame.

Compare a reopened revision with a fresh open. In Signal Atlas, sample both affected V1 intervals, a warm frame between them, and the independent V2 badge. Check that an audio-only edit preserves picture caches. For text and vector edits, distinguish reshaping or repainting from moving an existing raster. [Thumbnail cache tests](../../web/editor-kit/test/thumbnail-cache.test.ts) · [Text layout](../../engine/src/graphics/text_layout.rs) · [Transform tests](../../engine/src/native_tests/transform_group.rs)

Use `nothing render` with matching output dimensions and frame addresses. Compare `compose_us` and the submission and readback portion of the native receipt. For still or partly animated scenes, check raster hits across distinct frame addresses. [NCF cache regressions](../../engine/tests/ncf_cutover.rs)

## Measure a rig

Build the native renderer on a Mac with Metal. These commands run from `runtime/`.
The [small head](../../../ncf/rfcs/rig-primitives/README.md) uses original
CC0 pieces. The host and physics scenes take recorded inputs.

```sh
cargo build --release --locked -p nothing-engine --no-default-features --features skia-gpu --bin nothing --example rig_frame
review=$(mktemp -d)
rig=../ncf/rfcs/rig-primitives
target/release/examples/rig_frame "$rig/draw-order.nothing" --frames 0,24,60 --png |
  ffmpeg -f image2pipe -vcodec png -i - -vf tile=3x1 -frames:v 1 "$review/turn.png"
target/release/examples/rig_frame "$rig/physics.nothing" $(cat "$rig/host.args") --frames 0,21,22,23,24,25,60,24 --repeat 2
```

The [probe](../../engine/examples/rig_frame.rs) opens one project and submits
exact requests to one native session. Use `--fit 200x200` to change the
paint and readback size, or `--painter cpu` to use CPU Skia with the same
Metal compositor. The probe checks the actual painter, artwork extent and
readback dimensions. An unbounded host performance extends the review
window in memory. The source stays untouched.

Read the timings on stderr. `open_to_rgba_us` includes loading the source
and first picture. `request_us` measures each request through completed
RGBA. `submit_and_readback_us` is part of `compose_us`. The warm distribution
excludes the first request and picture cache hits. Measure contiguous frames
separately from seeks and revisits. `--png` writes the pictures to stdout
and reports encoding plus output separately. Use `--gpu-memory` on a separate
run for sampled Metal allocations. [Conformance checks](../tests.md#character-and-rig-motion)
