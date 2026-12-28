# Scheduling and contention

Start with [admission and completion](../../spec/render-requests.md#admission-and-completion).
An accepted exact request has its own outcome. An accepted replacement
can supersede unsettled work within its latest-only stream. A refused
replacement leaves the earlier request eligible.

Trace time waiting to start, service time, device completion and delivery.
Include completed pictures that the caller has yet to collect. A cancelled
request may be settled while its evaluator is still busy. Verify capacity
recovery, exactly one terminal outcome and progress for independent
consumers under sustained load. Check closure at stream, session and
instance boundaries. Use deterministic blocked workers for race checks
in the [runtime tests](../../engine/src/render_runtime.rs).

Compare isolated work against concurrent playback, previews and background
jobs. Separate an intended contention workload from accidental benchmark
interference. Extra workers can improve latency while retaining duplicate
resources. Account for both [memory and cleanup](resources.md).

In an ordered playback experiment, giving each in-flight frame a separate
engine improved average throughput but multiplied resident memory and left
long presentation gaps. Revisit frame concurrency if workers can share
expensive assets within a total budget. Include cold preparation, ordered
delivery across a slow cut, interruption and release. Compare one engine
with each proposed concurrency limit and count actual presentations.

## Measure render-request contention

Build the release probe from `runtime/` on a Mac with Metal access. It renders
Route Card at 800×450 and UI Assembly at 1920×1080. Both use their authored
24/1 project rate. The probe issues 32 viewer seeks while maintaining a queue
of five exact requests. It also measures idle seeks, warm cross-project
switches, and eight repeated session opens through first picture and close.
The timings run through RGBA readback. The probe checks the viewer's returned
size and compares pixels across switches and reopens. [Probe source](../../engine/examples/render_runtime_probe.rs)

```sh
cargo build --locked --release -p nothing-engine --example render_runtime_probe
/usr/bin/time -l target/release/examples/render_runtime_probe shared
/usr/bin/time -l target/release/examples/render_runtime_probe separate
```

The shared configuration uses one worker with two warm evaluator slots. An
interactive seek can wait for an exact render already in progress. The separate
configuration gives the batch a second instance, with its own worker on the
same Metal device. The Metal counter is sampled between requests and may miss
an allocation that is created and released during a single render. macOS
reports the peak process footprint and maximum resident set size separately.

One historical release run on a 32 GB Apple M2 Pro MacBook Pro (Mac14,10,
macOS 27.0) produced the following timings in milliseconds. The original
device and revisions are [unverified](../../../performance/baselines/runtime/viewer-idle-historical.toml).
Use a fresh matched pair for regression decisions.

| Workload | Shared instance p50 / p95 | Separate instances p50 / p95 |
| --- | ---: | ---: |
| Idle viewer seek | 2.7 / 6.6 | 1.8 / 6.5 |
| Viewer seek during exact batch | 103.5 / 135.9 | 7.2 / 14.9 |
| Warm batch-to-viewer round trip | 91.5 / 99.9 | 91.5 / 92.5 |
| Session open through first picture and close | 22.6 / 49.2 | 16.9 / 22.7 |

Peak process footprints were 3.40 GB shared and 3.43 GB separate, with maximum
resident set sizes of 81 MB and 88 MB. Both runs sampled 3.09 GB in Metal
allocations during the batch and 0.93 MB after closing the instances.
