# Qualifying a performance change

Use [the owning contract](../../spec/README.md) and a
[workload](workloads.md) to decide what success means. Define the expected
benefit, acceptable costs and evidence of failure before selecting a winner.

## Establish the reference

| Question | Evidence |
| --- | --- |
| What should happen? | Applicable specification, independently derived value, trusted reference or reviewed conformance case |
| Is the reference stable? | Repeated independent executions of each build under the same conditions |
| Did behavior change? | Same operation on the previous accepted implementation, including intermediate states |
| Is reuse valid? | Fresh evaluation of the same accepted inputs after each relevant transition |
| Did work disappear? | Deterministic work counts, extents, allocation or execution traces |
| Did the user benefit? | Repeated measurements through the actual consumer |

A baseline can reproduce a bug. When a stronger reference contradicts it,
reduce the discrepancy to a small independent case. Record the old result,
establish the expectation and show the old implementation failing. Correct
the defect separately when the contract is clear and the task permits it.
Rebaseline before measuring the optimization. For ambiguous semantics,
preserve the evidence and take the decision to the owner. Continue
independent work. Never regenerate an expectation or expand a tolerance
to admit a candidate.

If an exact comparison fails, repeat A/A and B/B under the same history.
Reduce the first divergent address, intermediate or diagnostic. If the
reference varies, keep the exactness claim open and isolate the source
before assigning a regression. A distributional comparison needs its own
independently justified rule. Keep different painters, Draft and Final,
and different targets in separate comparisons.

## Check equivalent operations

- Match session inputs, revision, sample and history, target, painter,
  fidelity and policy. For an exact substitution on a deterministic path
  compare all relevant bytes, including alpha. Identify differences by
  frame, location, magnitude and cause. Check diagnostics, ordering and
  failures even when pixels match. Prove the candidate actually ran.
- Check intermediates when later composition could hide a defect. Exercise
  edges, unsupported inputs, pressure and fallback. For an approved
  sampling difference, use independently defined expectations at each
  size or fidelity. A fitted preview and a native Final may differ.
  The [MP4 report](../../spec/render-requests.md#native-consumers) hashes
  ordered RGBA before conversion and encoding.
- For edits, verify visible feedback, exact release, cancel, failed
  acceptance and history. For reuse, interleave edits, seeks, input
  replacement, resize, eviction, resource loss and close where relevant.
  Test same-numbered revisions in different sessions. For scheduling,
  check supersession, refusal, failure and settlement under contention.
- Before experimenting with a heuristic that can affect visible behavior,
  establish a reviewed reference on the existing path. Verify the authorized
  intermediate result, its duration and the transition back to exactness.
  Keep full-quality and adaptive scores separate.

## Compare builds

Use the [shared machine and comparison rules](../../../performance/README.md).
Pin the reference, benefit and control limits before the experiment. Keep
the trigger and instrumentation identical. If a trial needs a new probe,
verify it on a known case and apply the same probe to both revisions.

For matched native raster builds use the [qualification tools](../../performance/README.md).
Record each [claim](../../../performance/campaigns.md#qualify-each-claim)
against its [history](workloads.md#choose-a-request-history). Compare
repeated visits to fresh results as well as to the other build. Score the
native trace independently. State which outcomes remain unmeasured if a
host, renderer, SDK or eligible timing window is unavailable.

1. Alongside the shared run record include the command, quality, dimensions,
   codec, timeline rate and pending background jobs as applicable. Record
   setup and warm-up. A fresh process can still have warm disk or driver
   caches.
2. Profile to locate cost. Quantify each separable change in matched
   release builds with tracing overhead removed or held equal. Run
   sequentially on one device. Balance order, for example A B B A.
   Include ordinary, expensive and unaffected cases. Separate first use
   from steady state. Consume the result, including completed GPU work.
3. Report individual runs, median, tail or individual stalls, sample
   counts, peak and settled resource use, and the relevant correctness
   checks. Account for work shifted to startup, another consumer or
   cleanup. Repeat a noisy or conflicting trial with the baseline nearby.
   Mark inconclusive results as such.
4. Recheck the combined change against the original baseline. For an
   interactive claim include the real input or playback path. A faster
   isolated stage can coexist with fewer delivered pictures. Retain a
   change only for a demonstrated benefit with justified costs and no
   unresolved correctness or material control regression.

## Keep the evidence useful

Follow [test selection](../tests.md) and [fixture policy](../assets.md).
Keep supplied projects, paths, derivative captures, raw traces and local
experiment notes private under `.local/`. Leave source projects intact.
Isolate the mechanism in a small independent repository-owned regression.
Prefer a work invariant in tests to a timing threshold from one machine.

Update the owning guide in place. Explain the repeated cost, the chosen
mechanism, its validity and failure boundaries, the evidence and the
condition for replacement. Link tests and definitions of tuning constants.
Explain how to reassess a cutoff when a backend or workload changes.
Split a guide by durable responsibilities when navigation warrants it.

Preserve a rejected or deferred approach when knowing the counterexample
would change the next investigation. State what failed, under which
conditions, what could reopen the decision and which control would catch
the failure. See [plane preparation](spatial.md#alternatives-for-multiple-planes).
An interrupted comparison establishes uncertainty. Leave it in the
[private handoff](../../../performance/campaigns.md#leave-a-private-handoff).

When a dependency changes, [review retirement](../../../performance/campaigns.md#reconsider-an-optimization).
Check a simpler path with the original stress case, current ordinary case
and affected consumers. Recheck errors, fallback and state transitions
even if the old optimization no longer saves time. Preserve the evidence
behind a decision. Keep open work in the [backlog](../../wg/todos/README.md)
and significant proposals in the [working group](../../wg/README.md).
