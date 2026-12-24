# Workloads and budgets

Choose the operation a person or caller experiences. Name the starting
state, stimulus, completion event, budget and allowed result before timing
it. Use a target derived from the request, display or interaction. A
24 fps timeline gives 41.67 ms per movie frame. A 60 Hz pointer replay
offers input every 16.67 ms. Neither specifies how long a path-traced
Final may take.

## Choose an entry point

| Operation | Measure | Evidence and neighboring checks |
| --- | --- | --- |
| Open or reload | First picture and usable controls, unfinished indexing and thumbnails | [Opening protocol](../../spec/host-protocol.md#opening-picture), first seek, repeated close and reopen |
| Hover, selection and hit testing | Input to correct control feedback, number of scene queries | [HUD](../../engine/hud/README.md), overlap, zoom, transforms and a miss |
| Manipulate or type | Input to HUD, tentative picture and exact release separately | [Gesture replay](interaction.md#measure-a-transform), cancellation, undo, caret and composition |
| Edit the timeline | Affected intervals, invalidated pictures and thumbnails | `just test-invalidation`, [affected and independent scenes](evaluation.md#a-small-edit-that-redraws-a-scene) |
| Skim or scrub | Freshness, distinct results and stop to correct picture | [Slow, fast and reversing input](interaction.md#skim-scrub-and-restore), stale responses and restoration |
| Animate a rig | First and repeated evaluation at explicit times | [Rig probe](evaluation.md#measure-a-rig), direct seek, reverse order and repeat |
| Seek or play media | Source identity, delivery against audio, competing jobs | [Media](media.md), native player and `nothing-host`, first visit and return |
| Render a sequence | Time per completed frame, as a draft and finished, and total work | [Frame cost](../../engine/examples/frame_cost.rs), [painting](rendering.md), cuts and repeated addresses |
| Change a view or cover | First and warm latency by size, actual readback and bytes | [Fitted rendering](resources.md#measure-fitted-rendering), native recovery and target switches |
| Navigate or relight a scene | Time to useful view, update cost, time to required Final | [Spatial checks](spatial.md), occlusion, camera return and interrupted trace |
| Export | Ordered delivery, pre-encode samples, wall time and memory | [Native consumers](../../spec/render-requests.md#native-consumers), concurrent viewer, cancellation and failure |
| Background work | Queue age, foreground latency, resource pressure and progress | [Contention probe](scheduling.md#measure-render-request-contention), isolated control and sustained load |

Use the built [CLI](../../cli/README.md) with `nothing render`, explicit
`--frames` and a fresh `--out` directory for exact pictures. Inspect
`receipt.json` for frame addresses, `compose_us` and the portion spent in
submission and readback. Use `frame_cost` for an ordered sequence without
PNG encoding or a presentation clock, and add `--draft` for the pictures
that hosts show while something moves. A sidecar response or completed
RGBA buffer cannot establish what a window presented. Use SDL for the
native player and Electron for the desktop interaction.

## Choose a request history

Vary history independently of input complexity. For reuse, check first
use, exact repeat, changing inputs and return after eviction or invalidation.
For playback, compare a continuous traversal with fresh requests and an
ordered walk across cuts in both directions. Preserve duplicates and
record which visits share a process. For a gesture or trace, include
interruption, late completion, settlement and close. Select transitions
that exercise the proposed change and a neighboring control.

## Add a workload

Choose from [project examples](../../examples/README.md), a pinned
external project or a small generated case. Version the actual inputs.
An evolving example needs a frozen copy and a content manifest for
comparison. Follow the [asset rules](../assets.md) and preserve originals.
Reduce costly or private inputs to independent regressions that distinguish
the proposed mechanism from its fallback. Keep an ordinary project and
an unrelated control even when a synthetic case isolates the cost.

Give a new operation a reproducible input, an ordinary case, a stressful
case and a control that should stay unaffected. Include the transition
where it can fail. Define the observed event precisely, such as the
return from a window submission. Claim physical display latency only
when the measurement reaches it. Keep device-specific targets and
historical numbers with the corresponding procedure. Apply the same
[verification rules](verification.md) when the implementation changes.
