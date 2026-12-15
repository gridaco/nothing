---
name: render-perf-n4
description: Diagnose, optimize and verify N4 editor, engine and host performance. Use for input and HUD latency, drag or text previews, evaluation, 2D and 3D rendering, audio, media, playback, skimming, memory, scheduling and export across Rust, CLI, SDL, sidecar and Electron.
---

# N4 performance

Run from `n4/`. Apply the [shared measurement method](../render-perf/SKILL.md),
[contributor guide](../../../n4/CONTRIBUTING.md) and
[engine principles](../../../n4/docs/engine.md). Read the affected
[contract](../../../n4/spec/README.md) and identify the [owner](../../../n4/wg/topology.md).
Keep component-specific constraints with that owner.

## Establish scope

1. Choose a [workload and completion event](../../../n4/docs/performance/workloads.md).
   Reproduce it through its actual consumer. Identify the accepted inputs,
   repeated operation, target, allowed intermediate states and required
   settled result. Pin the ordinary case and a stressful case.
2. Trace the excess work. Start at [L0](../../../n4/docs/performance.md#l0-performance-correctness).
   For each candidate record the principle, optimization level, workload
   and [consumer policy](../../../n4/docs/performance.md#execution-and-fidelity-policy).
   Use the [scope rules](../../../n4/docs/performance.md#scope-and-authority).
   A campaign may authorize L1 and qualified L2 across many iterations.
   A level never grants a new fidelity or delivery policy.
3. Compare alternatives against a measured baseline. For L2, apply the
   [coordination checks](../../../n4/docs/performance.md#l2-runtime-coordination)
   before retaining the change. Isolate unresolved design decisions
   and continue with other authorized candidates.

## Exercise the right boundary

- For input and editing, trace [gesture, HUD, tentative picture and commit](../../../n4/docs/performance/interaction.md).
  Check cancellation and restoration. Use `just test-invalidation` for
  retained results across edits. Exercise protocol and Electron when the
  claim concerns delivery or a visible gesture.
- For frame cost use `n4 render` receipts and [frame_cost](../../../n4/engine/examples/frame_cost.rs).
  Check [evaluation](../../../n4/docs/performance/evaluation.md),
  [painting](../../../n4/docs/performance/rendering.md) or
  [spatial work](../../../n4/docs/performance/spatial.md) independently.
- For [media and playback](../../../n4/docs/performance/media.md),
  distinguish first visits, repeats, source samples and actual presentations
  against audio. Use `n4-host` for sidecar behavior and the native player
  for SDL results.
- For [resource pressure](../../../n4/docs/performance/resources.md) or
  [scheduling](../../../n4/docs/performance/scheduling.md), measure the
  consumer under load, an isolated control and capacity after cleanup.

## Decide what to keep

Follow [verification](../../../n4/docs/performance/verification.md).
Check correctness independently of the old implementation. Test the work
invariant where possible. Run release comparisons sequentially, including
unaffected controls. Recheck the combined result at the original boundary.
Report commands, build, device, SDKs, variability, costs and remaining
uncertainty. Keep diagnosis separate from publication.

Leave supplied films intact. Keep inputs, paths, derivatives, measurements
and raw traces private under `.local/`. Use a private copy for authorized
experiments. Carry the isolated mechanism into a small independent
[repository-owned case](../../../n4/docs/assets.md). Consolidate durable
findings in the relevant guide, keeping run logs private.
