# Reference machines and measurements

Use the same physical machine for both sides of a timing claim. Projects
own their probes, fixtures, correctness checks, targets and release decisions.
Run deterministic checks in ordinary CI. Reserve quantitative comparisons
for controlled sessions on a reference machine.

## Register a machine

Copy [mac-01](machines/mac-01.toml) to a new neutral ID under `machines/`.
Use one file per device, even for identical models. Verify the fields on
the machine. For example, on macOS use `uname -m` and inspect only the
model identifier, chip, memory, core counts and graphics support from
`system_profiler SPHardwareDataType SPDisplaysDataType`. Review the selected
values. Never commit raw inventories, serials, hostnames, accounts, paths
or a mapping to people. Keep the association with the physical device local.

Increment `profile_revision` when correcting a profile or changing installed
hardware. A replacement machine gets a new ID. Verify the ID before each
run. If only the model matches, the device identity is unknown.

## Compare a series

Record the machine ID and profile revision with every reference run.
For example, [N2](../.agents/skills/render-perf-n2/SKILL.md) can pair
`mac-01@1` with `n2 / n2 probe --quick`. [Nothing](../runtime/docs/performance/workloads.md)
can pair it with `runtime / native Play / first-usable`. The same trial with
`filmstrip` starts a different series.

1. Pin the project, operation, input content and request sequence, protocol
   revision, trigger, completion event, units, fidelity and cache state.
   Identify both source revisions, any patches, build recipe, toolchain,
   SDKs, backend and binary hashes. Record OS, power source and mode,
   display, refresh rate and background work where relevant.
2. Decide in advance what would invalidate a run, how many blocks to
   attempt and how to interpret order effects. Check machine conditions
   before and during each block. Keep deliberate competing work identical.
   Separate builds, tracing and hashing from timing. If variability matters,
   repeat the same build first to estimate noise.
3. Run both releases sequentially in balanced order. Record each run,
   counts, median and tails or stalls, resource costs, checks and failures.
   Preserve failed blocks. Repeat a whole block after independent evidence
   of interference. A slow result, starvation or allocation spike alone
   cannot disqualify a run. Compare adjacent A/B and B/A differences with
   same-side variation. Leave conflicting directions inconclusive.
4. Change series when device, environment, workload or protocol changes
   materially. Where possible run a fixed revision on both sides of a
   transition. A baseline describes an observation. A project defines
   what experience it requires.

Keep raw runs and [campaign handoffs](campaigns.md) private. Only selected,
reviewed summaries of redistributable workloads belong under
`baselines/<project>/`. Preserve the original evidence. The
[historical example](baselines/runtime/viewer-idle-historical.toml) matches
the hardware description in [the original table](../runtime/docs/performance/scheduling.md#measure-render-request-contention).
Its device and revisions remain unverified. Exclude such records from
regression thresholds and matched comparisons.

## Rehearse with a public workload

Follow the [Nothing setup](../runtime/CONTRIBUTING.md) in two clean checkouts on
a Mac with Metal. In each `runtime/` directory build the same probe before
timing. Keep each checkout with its binary because the probe locates
the examples relative to its build tree.

```sh
cargo build --locked --release -p nothing-engine --example render_runtime_probe
```

Set `A` and `B` to the absolute paths of the two `runtime/` directories.

```sh
(
  set -eu
  runs=$(mktemp -d)
  echo "$runs"
  for side in A1 B1 B2 A2; do
    case "$side" in A*) root="${A:?}" ;; B*) root="${B:?}" ;; esac
    (cd "$root" && target/release/examples/render_runtime_probe sizes) \
      >"$runs/$side.txt" 2>"$runs/$side.log"
  done
)
```

Require four successful exits. The [probe](../runtime/engine/examples/render_runtime_probe.rs)
checks target and readback dimensions. Compare the same film, source,
size and event across all four files. Separate cold samples from warm
requests. Apply the [project's pixel checks](../runtime/docs/performance/verification.md)
before drawing conclusions about a rendering change.
