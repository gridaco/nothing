---
name: render-perf-runtime
description: Diagnose, optimize, independently qualify or consolidate Nothing editor, engine and host performance. Use for input and HUD latency, gestures, text previews, evaluation, 2D and 3D rendering, audio, media, playback, skimming, memory, scheduling and export across Rust, CLI, SDL, sidecar and Electron.
---

# Nothing runtime performance

Run from `runtime/`. Apply the [shared measurement method](../render-perf/SKILL.md),
[contributor guide](../../../runtime/CONTRIBUTING.md) and
[engine principles](../../../runtime/docs/engine.md). Read the affected
[contract](../../../runtime/spec/README.md) and identify the [owner](../../../runtime/wg/topology.md).
Keep component-specific constraints with that owner.

## Establish scope

1. Choose a [workload and completion event](../../../runtime/docs/performance/workloads.md).
   Reproduce it through its actual consumer. Identify the accepted inputs,
   repeated operation, target, allowed intermediate states and required
   settled result. Pin ordinary, stress and control cases. Use canonical
   examples, frozen external inputs or generated fixtures as appropriate.
2. Trace the excess work. Start at [L0](../../../runtime/docs/performance.md#l0-performance-correctness).
   For each candidate record the principle, optimization level, workload
   and [consumer policy](../../../runtime/docs/performance.md#execution-and-fidelity-policy).
   Use the [scope rules](../../../runtime/docs/performance.md#scope-and-authority).
   A campaign may authorize L1 and qualified L2 across many iterations.
   A level never grants a new fidelity or delivery policy.
3. Compare alternatives against a measured baseline. For L2, apply the
   [coordination checks](../../../runtime/docs/performance.md#l2-runtime-coordination)
   before retaining the change. Isolate unresolved design decisions
   and continue with other authorized candidates. For a qualification
   assignment, replay the fixed pair before consulting earlier conclusions.
   For native raster qualification use the [matched-pair workflow](../../../runtime/performance/README.md).
   Pin the protocol and select [request histories](../../../runtime/docs/performance/workloads.md#choose-a-request-history).
   Check the probe on an ordinary project before a private workload.

## Exercise the right boundary

- For input and editing, trace [gesture, HUD, tentative picture and commit](../../../runtime/docs/performance/interaction.md).
  Check cancellation and restoration. Use `just test-invalidation` for
  retained results across edits. Exercise protocol and Electron when the
  claim concerns delivery or a visible gesture.
- For frame cost use `nothing render` receipts and [frame_cost](../../../runtime/engine/examples/frame_cost.rs).
  Check [evaluation](../../../runtime/docs/performance/evaluation.md),
  [painting](../../../runtime/docs/performance/rendering.md) or
  [spatial work](../../../runtime/docs/performance/spatial.md) independently.
- For [media and playback](../../../runtime/docs/performance/media.md),
  distinguish first visits, repeats, source samples and actual presentations
  against audio. Use `nothing-host` for sidecar behavior and the native player
  for SDL results. For cold Play run the [release trial](../../../runtime/hosts/native/README.md#measure-cold-play)
  with `--playback-start first-usable`. The default waits for the filmstrip.
  Check actual trigger, pending thumbnails, distinct presentations, audio
  slots, wall deadlines, holds and starvation independently.
- For [resource pressure](../../../runtime/docs/performance/resources.md) or
  [scheduling](../../../runtime/docs/performance/scheduling.md), measure the
  consumer under load, an isolated control and capacity after cleanup.
  Distinguish accounting limits, per-owner costs, sampled device usage,
  process peaks and delayed release.

## Decide what to keep

Follow [verification](../../../runtime/docs/performance/verification.md).
Check correctness independently of the old implementation. Test the work
invariant where possible. Run release comparisons sequentially, including
unaffected controls. Recheck the combined result at the original boundary.
Report commands, build, device, SDKs, variability, costs and remaining
uncertainty. Mark unsupported boundaries explicitly. Check both measurement
orders and same-side variation. An interrupted block leaves its timing
claim open even when strict pictures agree. Keep diagnosis separate from publication.

Leave supplied films intact. Keep inputs, paths, derivatives, measurements
and raw traces private under `.local/`. Use a private copy for authorized
experiments. Carry the isolated mechanism into a small independent
[repository-owned case](../../../runtime/docs/assets.md). Follow the
[decision and retirement guidance](../../../runtime/docs/performance/verification.md#keep-the-evidence-useful).
For a campaign, leave a [private handoff](../../../performance/campaigns.md#leave-a-private-handoff)
including any unqualified controls. Retiring reuse or coordination still
requires checking invalidation, pressure, cancellation and fresh results.
