# Legacy Grida Canvas native benchmarks

Run these commands from the repository root. Use release binaries for timing.
The `grida_dev` camera benchmarks use a headless GPU, synchronized
submission, and no window or display refresh. They measure renderer cost.
Use native or browser interaction evidence for end-to-end presentation.
The [bench CLI](../../../../n2/crates/grida_dev/src/bench/args.rs) and
[runner](../../../../n2/crates/grida_dev/src/bench/runner.rs) define defaults
and timing boundaries.

## Camera motion and resize

```sh
# Inspect scene indexes, then run an affected scene.
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --list-scenes
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --frames 200

# Run resize on a synthetic 100 × 100 rectangle grid.
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench --size 100 --resize --frames 50

# Measure the optional SurfaceUI overlay on the same scene and viewport.
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --frames 200 &&
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --frames 200 --overlay
```

`--width` and `--height` set the viewport. `--resize` alternates viewport
sizes and reports rebuild, invalidation, and redraw. `--no-aa` is a
diagnostic comparison that changes the paint policy. `--overlay` adds
the SurfaceUI path after content rendering, including visible label
paragraphs and their flush. Keep equivalent settings for a before/after
claim. Use scenes with many promoted nodes for layer caching, many visible
nodes for culling, and visible labels for overlay cost.

| Scenario kind | What it exercises |
| --- | --- |
| `pan`, `circle_pan`, `zigzag` | Linear and changing-direction pans across cache edges at varied speeds and zooms. |
| `zoom` | Zoom changes across bounded ranges. |
| `pan_with_settle`, `zoom_with_settle` | Explicit stable frames interleaved with motion. |
| `baseline_nocache_zoom` | Stable full-quality zoom draws for comparison with reuse. |
| `realtime` | Sleeping between input events and a simulated 240 Hz settle countdown. |
| `frameloop`, `frameloop_zoom` | Actual `FrameLoop` decisions across input intervals. Use these to probe stable frames interrupting slow motion. |

Back-to-back camera loops generally queue unstable frames directly. A
short pause or a deliberate settle frame exercises different work. Inspect
`p99_us`, `max_us`, and `settle_us` along with the median. Cover the frame
after settling: the legacy renderer captures a fresh snapshot after a
full draw whenever the strategy enables image caches, including stable
frames. Raster and eager rendering can disable them. Compare an equivalent
fresh render before changing capture or invalidation policy. See
[frame strategy](../../../../n2/crates/grida/src/runtime/frame_strategy.rs)
and [the optimization catalog](../../../../docs/wg/feat-2d/optimization.md).

For a new camera scenario, use continuous panning with a reversal, or bounded
zoom with a stable center. Repeated small left/right offsets can sample only
cache hits, and off-center `set_zoom_at` can move the target out of view.
Verify `CameraChangeKind` for the sampled motion, including combined pan
and zoom and quantized no-ops. Use [camera tests](../../../../n2/crates/grida/tests/camera_change_kind.rs)
as a starting point.

## Corpus report

```sh
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench-report fixtures/test-grida --frames 100 --output baseline.json
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench-report fixtures/test-grida/bench.grida --frames 200
```

Pass a file or directory. A directory is searched recursively for
`.grida` files. Reports include all scenes in the selected inputs. The local
fixture tree can extend a diagnostic run. A tracked baseline should name
the inputs explicitly and remain repeatable without local files.
Progress goes to stderr. JSON goes to the output path or stdout.

| JSON entry | Meaning |
| --- | --- |
| `meta` | Requested frames, viewport, input file count, and completed scene count. |
| `results[]` | File, scene name/index, `nodes`, `effects_nodes`, `fit_zoom`, legacy `pan`/`zoom`, and expanded `scenarios[]`. |
| `scenarios[]` | Name, kind, optional speed/zoom parameters, and `stats`. |
| `errors[]` | File load and GPU initialization failures. Check before interpreting a missing scene. |
| `PassStats` distribution | `avg_us`, `fps`, `min_us`, `p50_us`, `p95_us`, `p99_us`, and `max_us`. |
| `PassStats` stages | `queue_us` for culling and plan building, `draw_us` for paint commands, `mid_flush_us` for draw GPU work, `compositor_us` for cache updates, `flush_us` for the final flush, and `settle_us` for the full-quality frame after the pass. |

Use the same selected corpus in the after run. Look at unaffected motions
and non-effects scenes to catch displaced work. Compare timing fields with
the same timing boundary. Use the N2 pixel checks for rendering correctness.
[Report types](../../../../n2/crates/grida_dev/src/bench/report.rs)

## Scene mutations and invalidation

```sh
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --translate first --frames 200
cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --mutation all --frames 200
GRIDA_INVALIDATION_LOG=1 cargo run --manifest-path n2/Cargo.toml -p grida_dev --release -- bench fixtures/test-grida/bench.grida --scene 0 --translate first --frames 20
```

`--translate` accepts `first` or a numeric internal node ID. The mutation
suite can select `translate-root`, `translate-leaf`, `resize`, `paint`,
`delete` (delete and reinsert), or `all`. Viewport resize `--resize`
and node mutation `--mutation resize` measure different scopes.

The mutation pass edits the scene, runs `apply_changes`, queues, and flushes.
Read the separate `apply_changes` timing to isolate invalidation from
painting. Use the diagnostic trace to confirm dispatch branches and affected
counts. For a partial geometry rebuild, compare a small and a large scene
with the same affected subtree, then vary subtree size at fixed scene size.
An affected count or phase cost that grows with total scene size warrants
investigation. Large local `.grida` scenes under `fixtures/local/perf/grida/`
can be used for diagnosis when available. Retain a repo-owned workload for
recurring measurements. Collect timing without trace logging afterwards.
[Invalidation trace](../../../../n2/crates/grida/src/runtime/invalidation/mod.rs)

## CPU raster Criterion

```sh
cargo bench --manifest-path n2/Cargo.toml -p grida --bench bench_camera
cargo bench --manifest-path n2/Cargo.toml -p grida --bench bench_camera -- heavy_compositing/zoom
cargo bench --manifest-path n2/Cargo.toml -p grida --bench bench_load_scene
```

Camera benchmark names follow `{scene}_{config}/{operation}`. Read the
benchmark definitions for scene sizes, profiles, warm-up, and whether a
sample spans multiple frames. Criterion isolates raster/CPU work and its
confidence intervals help evaluate algorithmic changes. Confirm
GPU-only cache, atlas, texture and driver costs on the GPU benchmark.
[Camera bench](../../../../n2/crates/grida/benches/bench_camera.rs) ·
[Scene load bench](../../../../n2/crates/grida/benches/bench_load_scene.rs)
