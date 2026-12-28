# Repeating performance work

Use this procedure for a sequence of experiments or a handoff. For a
single local fix, the project's usual evidence can cover the same questions.

## Choose the assignment

| Assignment | What to deliver |
| --- | --- |
| Discovery | Reproduce the cost, test a prediction and keep only supported changes within the authorized scope. |
| Qualification | Independently replay fixed revisions and report gaps or regressions. Keep the implementation and acceptance criteria fixed. |
| Consolidation | Challenge the need for existing optimizations. Simplify or retire them where authorized and verified. |

Pin the original implementation and the last accepted one. Define the
target, controls, acceptable costs, reference and [run conditions](README.md#compare-a-series)
before searching. Reserve time for combined verification. Protect at least
one independent case from tuning. Use the actual consumer for claims about
what a user experiences.

## Run an experiment

Predict which work will change and what would disprove the idea. Compare
the simplest alternative. Use a counter or trace to show that the intended
path ran. Matching output with zero uses of a new path tells you about
the fallback. Check independent correctness, work, resource lifetime and
neighboring workloads before measuring the release pair.

## Qualify each claim

Define an operation, history, consumer, completion event and comparison
for each claim. Select the transitions that could falsify it. A fresh
request, uninterrupted replay, reversal, return after change, interrupted
operation and release can expose different costs at the same address.
Keep these questions separate.

| Claim | Minimum evidence |
| --- | --- |
| The reference is reproducible | Repeat the same build and history where determinism matters. Investigate variation on both sides before attributing differences. |
| The result is correct | Check the contract with an independent expectation. Preserve unresolved reference defects separately. |
| The candidate preserves behavior | Compare matched outputs, errors and transitions. State the exact coverage and any unsupported cases. |
| A mechanism saves work | Prove it ran and compare its work against the simpler path, including misses. |
| The consumer benefits | Measure through delivery. Compare both orders against same-build spread, tails and controls. |
| Resource costs are bounded | Check accounting, observed usage over time, overlapping owners and recovery separately. |

Mark each claim **supported**, **contradicted**, **inconclusive** (conflicting
or compromised evidence) or **unmeasured**. Include the observation, its
limits and the smallest check that would resolve a gap. Report absolute
targets separately from relative gains. A completed run is evidence for
only the boundary it reached.

Decide whether to retain the change against the last accepted implementation.
**Accepted** requires demonstrated benefit with justified costs. **Rejected**
records a counterexample. **Deferred** names a prerequisite for reconsideration.
Qualification alone can close with open claims and no implementation decision.

After a retained change, profile again. When the bottleneck moves or
interacting changes accumulate, compare the combined result against the
original. Repeat at close. Report correctness, individual benefits and
combined qualification separately. Never add isolated speedups. If timing
is blocked, continue independent correctness work and preserve the missing
comparison for the next session.

## Leave a private handoff

Keep a versioned machine-readable summary with the private evidence.
Pin identities, criteria, eligibility, order and retry limits before trials.
Checkpoint independent operations as they finish. Validate the input,
protocol, binaries and completed evidence on resume. Preserve incomplete
attempts and restart the affected comparison as a whole. Never combine
partial blocks. A blocked measurement can close inconclusive with the
missing condition and exact replay command. A different series gets a
new record.

Use the project's existing records where possible, such as the
[Nothing pair and case receipts](../runtime/performance/README.md). A small decision
record can refer to them. For example, a deferred experiment might carry
the following fields.

```toml
schema = 1
project = "runtime"
machine = "mac-01"
profile_revision = 1
original = "original revision"
accepted = "last accepted revision"
protocol = "workload, input digest, trigger and procedure revision"
evidence = "manifest.toml"

[[claims]]
operation = "continuous playback from first usable picture"
claim = "combined changes improve delivery against audio"
status = "inconclusive"
reason = "interrupted comparison"
next = "Repeat the complete player comparison on an eligible machine."

[[experiments]]
candidate = "candidate tree or patch digest"
prediction = "Worker preparation reduces time to a completed plane."
counterexample = "Repeated masks lose reuse on a fresh worker."
decision = "deferred"
reopen_when = "Coverage reuse and its resource limits survive worker changes."
evidence = "planes/manifest.toml"
```

Include commands, source and build identities, environment, input checks,
controls, path counts, reference results, individual runs including failures,
costs and rollback boundaries in the referenced evidence. Keep private inputs
and results out of guides. Carry forward only conclusions that change a
future decision, with an independent case where possible.

At close, review recurring measurement code. Promote a check when a second
use demonstrates the same need and an existing tool cannot answer it.
Give it an owner, a small public case and deterministic failure tests.
Keep workload selection, local automation, thresholds and raw evidence
with the study. Revisit the tool when its contract changes.

## Reconsider an optimization

Revisit a mechanism when its dependencies, workload, backend or competing
general path change. Compare against bypassing it or using the simpler
path. Exercise where it helped, where it misses, and where it fails or
releases resources. Include startup, tails and retained memory. Account for
the branches, state and invalidation future features must maintain.

Retire it when the simpler path preserves required behavior and meets
the agreed performance and resource bounds. Keep tests for the observable
contract and work limits. Replace checks specific to the retired mechanism
with checks of the surviving invariant. Consolidate the owner guide and
record the evidence and deliberate removals in the change. If evidence is
incomplete, keep the mechanism and identify the missing test.
