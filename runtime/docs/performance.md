# Engine performance

Use the [engine principles](engine.md) across editing, rendering, media
and host work. Describe a change by the principle it serves, the work it
changes, the [workload](performance/workloads.md) and the consumer's
permitted result. Begin with the cost of the operation as experienced.
Trace it to the responsible component before choosing a technique.

## L0 performance correctness

Start here. Name an invariant that makes work unnecessary for every
input the guard accepts. A single normal stroke can use the existing
source-over draw. A bounded opacity group can avoid a canvas-sized
temporary surface. A discarded branch can still owe validation or
sampled errors. Prove the result and, where practical, the work saved.

## L1+ performance optimization

L1+ is the shared term for changing how valid work is performed.
Nothing distinguishes two responsibilities below. Classify each separable
change by what it introduces. Implementation difficulty, hardware and
visual quality do not determine the level.

### L1 execution efficiency

Change the algorithm or representation within an operation. Examples
include vectorizing a mix, batching compatible draws and moving coverage
to compute. Compare alternatives against a measured baseline after
applicable L0 fixes. Show eligibility, equivalence, fallback and the
total cost including preparation, synchronization and transfers.

### L2 runtime coordination

Change which work runs across operations, when it runs or what survives.
Examples include a retained GPU scene, shared layout cache, predictive
decode and scheduling across requests. Even byte-exact reuse adds a
validity contract. In addition to L1 evidence, establish all of the following.

- A named owner at an existing or approved boundary, inputs and identity.
- A dependency-based validity rule tested against fresh evaluation.
- Bounded memory, outstanding work, backpressure and release.
- Correct invalidation, cancellation, failure and recovery.
- Progress for competing consumers and a way to disable or replace the
  strategy without changing authored meaning.

For example, accelerating a single fit is L1. Retaining fits across
requests is L2. Removing a proven duplicate fit is L0. If a change
combines responsibilities, apply every relevant check.

## Scope and authority

Use L0 as the default for a performance fix. Diagnosis alone authorizes
no implementation. A task can authorize L1 and L2 for a whole campaign.
Within that scope, proceed independently when the evidence supports the
level. Keep proposals with unresolved ownership, validity or behavior
separate for review. Continue with independent candidates.

For a permanent benchmark or specialized path, show what existing tools
or general execution miss, compare alternatives, and justify maintenance
cost. Prefer small repository-owned cases. An external workload can reveal
a mechanism but must never select a production path.

## Execution and fidelity policy

The level grants no change in observable behavior. Determine the permitted
result from the [request](../spec/render-requests.md), [editor](../spec/editor-session.md)
and [host](../spec/host-protocol.md) contracts. Check these questions
independently.

| Decision | Example |
| --- | --- |
| Which input and time? | An exact frame or a specifically authorized temporal tolerance |
| Which raster and quality? | Requested native or fitted target, permitted Draft or required Final |
| Which results may be omitted? | Independent exact requests or supersession within a latest-only stream |
| Which intermediate states may appear? | Tentative pose, progressive refinement and the required settled or restored state |

A latest-only hover can still require the exact requested sample and
target. A caller requesting a fitted raster authorizes that size. An
[adaptive skim controller](performance/interaction.md#evaluating-adaptive-feedback)
would be L2. Adopting it also needs an approved preview policy covering
eligibility, bounds, visibility, exit and recovery. This classification
adds no such permission. Keep the full-quality benchmark intact.

### Applying the rules

| Principle and operation | Change | Required evidence |
| --- | --- | --- |
| Work proportional to change during a drag | Reuse a stable draw prefix across poses (L2) | Vary the first edited layer and a dependent backdrop. Check tentative pictures, exact release and cancellation. |
| Bounded work during painting | Skip a discarded stretch layer (L0) or compute its visible coverage on the GPU (L1) | Preserve sampled errors, compare mask bytes and prove which path ran. |
| Independent feedback and completion in 3D | Retain a completed trace across viewer requests (L2) | Change a material, camera or live surface. Only a matching Final can satisfy a required Final request. |

## Choose a workload

Use the [workload table](performance/workloads.md) to select a reproducible
operation, completion event, budget and neighboring control. Run commands
from `runtime/`. Use the [regression guide](tests.md) for prerequisites.

For each claim, specify the request history and evidence at the owning
boundary. Apply the [shared qualification rules](../../performance/campaigns.md#qualify-each-claim)
at every level. A work reduction, a delivery gain and an absolute budget
each require their own evidence. [Verify the fixed pair](performance/verification.md)
before drawing a combined conclusion.

## Measure the interaction

Measure opening, motion, reversals, settled results and interruption at
their actual boundaries. See [interaction](performance/interaction.md)
and [playback against audio](performance/media.md#playback-against-the-audio-clock).

### Measure a rig

[Replay a pose sequence](performance/evaluation.md#measure-a-rig) with
explicit samples, recorded inputs and optional GPU memory measurements.

### Measure a transform

[Replay a move or resize](performance/interaction.md#measure-a-transform)
and compare control feedback, picture submission and release.

### Measure render-request contention

[Compare shared and separate instances](performance/scheduling.md#measure-render-request-contention)
under viewer and batch load.

### Measure fitted rendering

[Compare targets and readback](performance/resources.md#measure-fitted-rendering)
across cold allocation, steady state and size changes.

## Diagnose the expensive stage

### Decode and presentation

[Separate decode, upload and presentation](performance/media.md#decode-and-presentation)
and check source identity across seeks.

### A small edit that redraws a scene

[Check damage and reuse](performance/evaluation.md#a-small-edit-that-redraws-a-scene)
on affected and independent intervals.

### Source blur and a moving focus band

[Distinguish source and backdrop dependencies](performance/rendering.md#source-blur-and-a-moving-focus-band)
when testing reuse.

### Tonal brush strokes

[Check fitting, coverage and composition](performance/rendering/tonal-brushes.md)
including edge rounding, work limits and fallback.

### Temporal effects and spatial shots

[Check history, spatial scenes and projected artwork](performance/spatial.md)
across cuts, camera changes and refinement.

## Qualifying a change

Follow the [verification procedure](performance/verification.md) for
independent references, matched release comparisons and acceptance.
For repeated work follow [the campaign procedure](../../performance/campaigns.md)
and [consolidate decisions](performance/verification.md#keep-the-evidence-useful)
in the owning guide. Keep this page for shared rules and navigation.
