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

Classify the result against the last accepted implementation. **Accepted**
requires demonstrated benefit with justified costs. **Rejected** records a
counterexample. **Deferred** names a prerequisite for reconsideration.
**Inconclusive** identifies missing or compromised evidence. A campaign
can close with no code changes.

After a retained change, profile again. When the bottleneck moves or
interacting changes accumulate, compare the combined result against the
original. Repeat at close. Report correctness, individual benefits and
combined qualification separately. Never add isolated speedups. If timing
is blocked, continue independent correctness work and preserve the missing
comparison for the next session.

## Leave a private handoff

Keep a short machine-readable summary with the private evidence. Update it
at checkpoints. A new session should be able to replay a decision without
the conversation. This illustrative TOML shows a deferred experiment.
Use actual identities and relative evidence paths within the private study.

```toml
schema = 1
project = "n4"
machine = "mac-01"
profile_revision = 1
original = "original revision"
accepted = "last accepted revision"
protocol = "workload, input digest, trigger and procedure revision"
evidence = "manifest.toml"
combined = "inconclusive"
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
