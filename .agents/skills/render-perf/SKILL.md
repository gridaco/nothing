---
name: render-perf
description: Diagnose rendering performance and qualify changes in Nothing. Use for profiling, benchmark design, regressions and optimization retirement. Pair with the N2 Canvas or Nothing runtime skill for project-specific workflows.
---

# Rendering performance

Use this shared method with the owning project's instructions. When starting
here, open the matching project skill for its commands, workloads, and
correctness gates. In cross-project work, use both within their respective
scopes. Establish a matched baseline for each engine and compare equivalent
timing endpoints across engines.

- [render-perf-n2](../render-perf-n2/SKILL.md) for Canvas, `.grida`, and
  native or WASM rendering in N2.
- [render-perf-runtime](../render-perf-runtime/SKILL.md) for the Nothing editor, runtime,
  media, 2D and 3D rendering, and native or Electron hosts.

For repeated experiments or a fresh review, use the
[campaign procedure](../../../performance/campaigns.md). Match the assignment
to the user's authority. Qualification keeps the candidate fixed. Discovery
and consolidation may change it only within the requested scope. Read
earlier counterexamples and identify what changed before retrying an idea.

## Classify the change

The shared distinction is L0 and L1+. The Nothing runtime further classifies execution
and coordination under its [own performance standard](../../../runtime/docs/performance.md).
Use the owning project's rules for scope and permitted output.

**L0 performance correctness** fixes work that violates a defensible
invariant of the requested operation. Name the invariant and trace the
excess work to its cause. Examples include a redundant pass with one
source-over draw or a scratch surface that covers far more than the
affected pixels. A guard belongs here when the rendering semantics prove
its safety for every accepted input. Preserve the requested sample,
state, and fidelity, and validate the result against the project contract.
Use [etiology](../etiology/SKILL.md) to trace the defect.

**L1+ performance optimization** changes how a valid operation is
executed. Compare strategies against a measured baseline before adding
a cache, scheduling policy, speculative work, workload-specific hot path,
or a persistent benchmark harness. Even exact reuse has a validity and
lifetime contract. Any proposal that changes preview pixels or displayed state
needs an explicit fidelity and recovery policy from the owning project.
State the expected gain, alternatives, and acceptance measurements. When
adapting another renderer's strategy, account for the target's data, backend,
and scheduling model. Measure each increment that can be evaluated on its own.

## Measure at the boundary that matters

1. Reproduce the reported operation through its normal entry point. Pin
   the input, frame or gesture sequence, quality, output size, backend,
   build revision, and profile. Record the hardware, software, background
   work, and cold or warm starting condition.
2. Name the endpoints before measuring. Separate state update, geometry
   or layout, paint, composition, submission, readback, and presentation
   where they matter. Distinguish queued GPU work from completed work.
   Use profiles to attribute costs and uninstrumented runs to quantify
   them. Sample timing inside hot loops sparingly.
3. Establish a matched baseline before changing the path. Apply the
   [reference machine and run rules](../../../performance/README.md)
   to quantitative claims. Compare releases sequentially in balanced
   order on the delivered platform and backend. CPU microbenchmarks
   isolate algorithmic work. A renderer trace ends before host presentation.
4. Repeat the same workload. Report a median, tail or individual slow
   cases, and the conditions that produced them. Compare an ordinary
   workload and the suspected worst case. Include relevant neighboring
   operations and the memory or fidelity costs of the change.

## Design a benchmark that exercises the intended work

Define one operation per sample, its request history and frame count.
Keep setup and warm-up outside the timed range when measuring steady
state. Measure startup separately when that is the symptom. Consume
results so the compiler retains the work.

Confirm that counters or traces show the intended path, configuration,
state transition, and cache condition. Motion workloads should include
continuous motion and reversal where relevant. Check for drift, clamping,
quantized no-ops, and repeated samples that turn a miss test into a hit
test. Replays of user input should include pauses and the settled result
when the host changes policy during or after a gesture.

## Qualify correctness

- Separate [claims and decisions](../../../performance/campaigns.md#qualify-each-claim).
  Check same-build repeatability where exactness matters. When the reference
  varies, isolate the cause on both builds before attributing a difference.
  Keep work counts, realized resource costs, relative gains and absolute
  delivery targets independent.
- Check the result at the same sample, revision, and requested fidelity.
  Measure differences against the applicable contract and report their
  scope. A before/after comparison checks preservation. Use an independent
  reference or an expected pixel or state assertion to establish correctness.
  Add a work counter or extent assertion when the invariant can be checked
  deterministically.
- For stateful reuse, compare with a fresh evaluation and apply the
  owning project's equivalence rule. Exercise relevant invalidation and
  lifecycle events, including edits, input replacement, eviction, failed
  work, and return from any preview policy.
- For regressions found in a nonpublic input, follow the owning project's
  asset rules. Preserve the evidence privately and isolate the mechanism
  in a small, repo-owned case. Use [fixtures](../fixtures/SKILL.md) for
  fixture design and the oracle guidance in
  [render-reftest](../render-reftest/SKILL.md).

## Carry decisions forward

Reprofile after a retained change. Compare the combined result against
the starting revision at checkpoints and close. Distinguish local wins,
independent correctness and cumulative qualification. Preserve failures
and inconclusive runs in the private evidence. Leave replay instructions
for work that crosses sessions. Validate pinned inputs, tools and completed
evidence before resuming. Repeat a disrupted comparison as a whole. At
close, check whether a recurring verifier belongs with its owning project.

Consolidate the owning guide when a finding changes a future decision.
Include consequential failed alternatives, their counterexamples and the
condition for another attempt. When assumptions change, compare bypass
or removal against the current path. Preserve behavioral and work
invariants and follow the project's contract and retirement rules.
