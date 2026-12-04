---
name: render-perf-n2
description: Benchmark, profile, or debug N2 renderer performance. Use for Grida Canvas camera motion, edit invalidation, scene loading, caching, culling, and the frozen v1 canvas WASM runtime. Routes N2-native tools and preserves the distinction between legacy Grida and the current n0 renderer.
---

# N2 render performance

Read [render-perf](../render-perf/SKILL.md) first for classification, evidence,
and fair comparisons. Read the [N2 contributor rules](../../../n2/AGENTS.md)
before selecting a renderer or making a change.

## Select the renderer

- **Legacy Grida Canvas and published v1 WASM.** The `grida` renderer and
  `grida_dev` benchmarks exercise the legacy runtime. Start with the
  [legacy crate guide](../../../n2/crates/grida/AGENTS.md) and the
  [optimization catalog](../../../docs/wg/feat-2d/optimization.md). Follow the
  [v1 freeze contract](../../../n2/AGENTS.md#the-freeze-contract-v1) for work
  affecting the shipped package.
- **Current n0 Web rendering.** Start with the [current renderer CLI
  contract](../../../n2/crates/n0_cli/README.md) and [n0 engine
  guide](../../../n2/crates/n0/README.md). Follow the N2 rules for realtime
  policy, cache correctness, and external pixel evidence. N2 conformance
  scoring remains subject to the N2 contributor rules. The legacy benchmark
  commands below exercise a different renderer.

### Current n0 probes

From the repository root, run the [raster probe](../../../n2/crates/n0/src/bin/probe.rs)
for per-stage distributions across view-only motion, mutation, and animation.
Use [the headless GL probe](../../../n2/crates/n0/src/bin/probe_gpu.rs) for
pan and scene raster cache comparisons on macOS or Linux.

```sh
cargo run --manifest-path n2/Cargo.toml -p n0 --release --bin probe -- --quick
cargo run --manifest-path n2/Cargo.toml -p n0 --release --bin probe -- --bless baseline.json
cargo run --manifest-path n2/Cargo.toml -p n0 --release --bin probe -- --baseline baseline.json
cargo run --manifest-path n2/Cargo.toml -p n0 --release --features native-gl-context --bin probe_gpu
```

Use a new local path for the raster baseline. Reuse the same matrix before
and after. The baseline comparison flags p99 changes beyond 5% as a
diagnostic screen. The GL probe times through submission and is a manual
comparison. Confirm GPU completion separately when that is the timing endpoint.

## Select a benchmark

| Question | N2 path |
| --- | --- |
| Which camera workload regressed across the corpus? | `grida_dev bench-report` on tracked `.grida` inputs. |
| Is pan, zoom, resize, or SurfaceUI expensive? | `grida_dev bench` with the relevant scene and scenario. Use `frameloop` and `frameloop_zoom` results for settle-frame jank. |
| Is a scene edit spending time in invalidation or painting? | `grida_dev bench --mutation` or `--translate`. Use `GRIDA_INVALIDATION_LOG=1` on a separate diagnostic run. |
| Is opening or switching scenes expensive? | `grida_dev load-bench`, then the shipped runtime if relevant. |
| Is a CPU algorithm responsible? | Run the matching raster Criterion benchmark. |
| Is the browser or WASM runtime responsible? | Measure matching native, WASM-on-Node, and browser stages where applicable. |

Read [native benchmark commands and fields](references/native.md) for the
relevant command, timing boundary, and scenario. Read [scene loading and
WASM](references/load-and-wasm.md) for layout comparisons and target-specific
profiling.

## Trace the legacy pipeline

- Follow camera classification in [camera.rs](../../../n2/crates/grida/src/runtime/camera.rs)
  and interaction/settle timing in
  [frame_loop.rs](../../../n2/crates/grida/src/runtime/frame_loop.rs).
- Follow queue/flush, cache capture, and renderer toggles in
  [scene.rs](../../../n2/crates/grida/src/runtime/scene.rs). Inspect
  [frame_strategy.rs](../../../n2/crates/grida/src/runtime/frame_strategy.rs)
  before changing when an image cache is used or captured. Check the next
  unstable frame after a full-quality stable frame as well as the stable frame.
- Follow promotion and layer image reuse in the
  [compositor cache](../../../n2/crates/grida/src/cache/compositor/). For
  invalidation, use the [runtime invalidation
  module](../../../n2/crates/grida/src/runtime/invalidation/) and measure both
  affected-subtree work and subsequent redraws.
- Use the [optimization catalog](../../../docs/wg/feat-2d/optimization.md)
  to resolve numbered item references and prior measurements. For a design
  question, use the most relevant [Chromium research
  note](../../../docs/wg/research/chromium/index.md).
