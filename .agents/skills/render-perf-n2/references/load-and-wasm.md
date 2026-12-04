# Legacy Grida Canvas scene loading and WASM

## Native scene loading

`load-bench` profiles the cold scene load independently of steady-state
frame rendering. Run from the repository root.

```sh
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- load-bench fixtures/test-grida/bench.grida --list-scenes
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- load-bench fixtures/test-grida/bench.grida --scene 0 --iterations 5
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- load-bench fixtures/test-grida/bench.grida --scene 0 --iterations 5 --skip-text
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- load-bench fixtures/test-grida/bench.grida --scene 0 --iterations 5 --skip-layout
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- load-bench fixtures/test-grida/bench.grida --scene 0 --layout-diff
```

Read fonts, layout, geometry, effects, layers, and total time. The tool
measures stages independently, and the font stage simulates collection.
Measure the actual load or switch for an end-to-end claim. Within layout,
check Taffy tree construction, paragraph measurement, flex computation,
and extraction. `ParagraphMeasureStats` can identify the text cost.
`--skip-text` replaces measurement with zero-size stubs for diagnosis.

`--skip-layout` uses schema positions and sizes instead of Taffy and text
measurement. Compare against the full layout with `--layout-diff`. A lack
of flex alone cannot justify the shortcut, since auto-height text may
collapse. When a fully positioned and sized input supports the shortcut,
set `runtime_renderer_set_skip_layout(true)` before scene loading and check
the actual picture. The timed and comparison modes are defined by
[load_bench.rs](../../../../n2/crates/grida_dev/src/bench/load_bench.rs).

| Component | Source |
| --- | --- |
| Actual `Renderer::load_scene` and skip-layout setter | [Scene runtime](../../../../n2/crates/grida/src/runtime/scene.rs) |
| Taffy and schema-only paths | [Layout engine](../../../../n2/crates/grida/src/layout/engine.rs) |
| Text measurement statistics | [Paragraph cache](../../../../n2/crates/grida/src/cache/paragraph.rs) |
| Scale and repeated CPU measurements | [Criterion scene load](../../../../n2/crates/grida/benches/bench_load_scene.rs) |

## Legacy v1 WebAssembly

Use the [N2 freeze contract](../../../../n2/AGENTS.md#the-freeze-contract-v1)
and [WASM package instructions](../../../../n2/crates/grida-canvas-wasm/AGENTS.md)
for build and publishing boundaries. The WASM package binds legacy
`grida`. The current `n0` renderer has no WASM target in this tree.

| Host | Measurement boundary |
| --- | --- |
| Native | `load-bench`, Criterion, or native profiling for algorithm and stage discovery. |
| WASM-on-Node | Load the actual Emscripten module and time an equivalent exported compute operation with `performance.now()`. Move module startup and fixture setup outside steady-state samples. |
| Browser | Verify delivered load, animation, or interaction. Separate JS encoding, WASM decode and scene switch, GPU work, and presentation where relevant. |

The checked-in Node smoke test verifies package instantiation, exported
functions, and runtime memory APIs. Use it to check the setup before
running a local timed workload.

```sh
(cd n2/crates/grida-canvas-wasm && just build)
pnpm -C n2 --filter @grida/canvas-wasm test lib/__test__/environment-node-smoke.test.ts
```

For in-engine stage timing, use [`sys::perf_now()`](../../../../n2/crates/grida/src/sys/mod.rs).
It uses `emscripten_get_now()` rather than the native Rust timer on
Emscripten. The `grida/perf` dependency feature enables `[load_scene]`
lines with fonts, layout, geometry, effects, layers, and total in
milliseconds. Use the pinned SDK environment and release target from the
[WASM justfile](../../../../n2/crates/grida-canvas-wasm/justfile), and verify
that the Node or browser harness loads the instrumented binary. The normal
`just build` provides the uninstrumented production build.

Native and WASM stage rankings can differ. Historical loading profiles
found geometry and layout amplification from per-node hash access that
native profiles understated. Check dense internal node IDs and
[`DenseNodeMap`](../../../../n2/crates/grida/src/cache/fast_hash.rs) when
data access dominates. Measure before changing storage or recursion.
Test browser-specific paths separately, including GPU cache reuse,
overlay-only refresh, and work across the JS/WASM boundary. Report native,
Node, and browser timings as distinct measurements.
[Benchmarking strategy](../../../../docs/wg/feat-2d/wasm-benchmarking.md) ·
[Historical loading study](../../../../docs/wg/feat-2d/wasm-load-scene-optimization.md)
