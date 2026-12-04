---
name: render-perf-n4
description: Diagnose, measure, and qualify rendering and interaction performance in Nothing's N4 video engine. Use for slow films, render requests, opening, playback, seeks, scrubbing, edit previews, or memory across N4 Rust, the CLI, the native sidecar and player, and Electron.
---

# N4 render performance

Read and apply the shared performance workflow first. It covers causal diagnosis, fair A/B measurements, reuse, benchmark design, and picture checks. Run N4 commands from `n4/`. Read the performance guide, contributor guide, and the contract that governs the affected entry point. [Shared performance skill](../render-perf/SKILL.md) · [N4 performance guide](../../../n4/docs/performance.md) · [Contributing](../../../n4/CONTRIBUTING.md) · [Public contracts](../../../n4/spec/README.md)

## Start at L0

Reproduce the reported operation through the entry point that owns it. Start with L0 performance correctness. Find unnecessary work the existing contract permits you to skip or bound. Preserve the requested sample, revision, render target, fidelity, and compositing behavior. When possible, check the work invariant as well as representative pixels in a focused Rust or CLI regression.

Treat a new execution strategy, persistent harness or cache, or any change in preview fidelity as L1+. Keep that design decision outside a diagnosis or L0 fix unless the user has agreed to it. If an approximation is approved, verify the HUD and picture during the gesture, the exact result on release, and restoration on cancellation. [L0 and L1+](../../../n4/docs/performance.md#l0-performance-correctness) · [Render requests](../../../n4/spec/render-requests.md) · [Editor session](../../../n4/spec/editor-session.md)

## Choose the existing entry point

| Workload | Entry point |
| --- | --- |
| Exact frame paint, setup, and readback | Use `n4 render --frames ... --out ...` through the built CLI. Read `receipt.json` for requested frames, `compose_us`, and submit and readback time. Use the `frame_cost` Rust example for ordered full-quality frame timings without PNG encoding or a presentation clock. [CLI](../../../n4/cli/README.md) · [Frame cost](../../../n4/engine/examples/frame_cost.rs) |
| Fitted output, covers, and concurrent requests | Use `cargo run --locked --release -p n4-engine --example render_runtime_probe -- sizes` for fitted and native sizes. Use the same probe with `shared` and `separate` to measure contention. [Fitted rendering](../../../n4/docs/performance.md#measure-fitted-rendering) · [Contention](../../../n4/docs/performance.md#measure-render-request-contention) |
| Parked seek, playback delivery, or host cache use | Reproduce through `n4-host`. Match the viewer's requested dimensions and state whether timing ends at the control reply, complete RGBA receipt, or presentation. Record first visits and revisits separately. Use `just test-invalidation` to check retained pictures after small edits. [Host protocol](../../../n4/spec/host-protocol.md) · [Host contract tests](../../../n4/web/editor-kit/test/native-contract.mjs) |
| Scrub, transform, HUD, or display behavior | Use the Route Card SDL/Electron scrub replay or the Signal Atlas Electron transform replay. Check the exact release picture. [Paired scrub runner](../../../n4/tools/compare-scrub.py) · [Transform replay and build commands](../../../n4/docs/performance.md#measure-a-transform) |
| Decode, background jobs, and playback memory | Use the existing VFR and proxy fixture for reverse seeks or the generated long-GOP playback workload for loaded and unloaded runs. [VFR fixture](../../../n4/fixtures/video/screen-capture/README.md) · [Playback workload](../../../n4/engine/fixtures/playback/README.md) |

Report the commands and results, build profile, device, and optional SDKs. Use Rust or the CLI for engine behavior, the sidecar tests for protocol, and Electron for window input and presentation. [N4 test selection](../../../n4/docs/tests.md)

## Supplied films

Use externally authored projects as private diagnostic inputs. Keep supplied files, derivatives, and raw traces in private local storage. Keep the original unchanged during diagnosis and use a private copy for authorized experimental edits.

Carry the isolated mechanism into the repository with the smallest independent repo-owned scene or generator that reproduces it. Use the documented fixture policy for any assets the case requires. Keep tests and benchmarks runnable without the supplied film. [Assets and provenance](../../../n4/docs/assets.md) · [Shared fixtures](../../../n4/fixtures/README.md)
