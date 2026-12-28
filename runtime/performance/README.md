# Qualify two native raster builds

Use this workflow for [fixed-pair qualification](../docs/performance/verification.md)
on Apple Silicon macOS. It covers strict native raster readback and the
SDL first-usable trial. Use the existing [workload guides](../docs/performance/workloads.md)
for fitted targets, Final, interactive edits, export and other consumers.

## Prepare the pair

Start in `runtime/` with Python 3.11+, the [native dependencies](../CONTRIBUTING.md),
the OpenUSD SDK, SDL2, Metal and pinned fixtures. Verify the physical
[machine association](../../performance/README.md#register-a-machine)
locally. The hardware check cannot distinguish two identical machines.
Use trusted local commits. Set `BASE`, `CANDIDATE` and `MACHINE` first.

```sh
umask 077
mkdir -p .local
study=$(mktemp -d "$PWD/.local/qualification.XXXXXXXX")
export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
export OPENUSD_DIR="$PWD/target/openusd-sdk"
python3 -B performance/build_pair.py "$study/pair" "$BASE" "$CANDIDATE" --machine "$MACHINE"
```

[The builder](build_pair.py) checks extracted files and modes against Git
objects. It locates the engine workspace, library name and player target
from each revision's Cargo manifest. Pair schema 3 stages both players
as `nothing-player`. To repeat a comparison, build a fresh pair from the
same commits. To inspect a schema 2 pair, use the exact builder and tools
recorded with the run. Keep its binary names, receipts and timings intact.
[Archived sources](../../archive/cutover.md)
It requires clean matching shared dependencies, adds an identical
[readback example](verify_frames.rs) and builds locked releases in sequence.
It takes executable paths from Cargo's compiler-artifact messages, checks
the package and target kind, and copies each binary before building the
other side. It records toolchain versions from each extracted workspace.
Keep the dependencies fixed. Use `--target-dir` only for an exclusive
disposable Cargo cache.
For older revisions, `--overlay REV` replaces exactly the sound host,
player main and playback trial from one reviewed instrumentation commit.
Review its diff first. The builder rejects different starting blobs in
those files. It never rewrites the working tree.

For a range that already contains player changes, pin the two engine
revisions immediately before the instrumentation, and pass the same
reviewed player revision as `--overlay`. For example, the historical
comparison of `ba854101` and `7214b29b` uses `--overlay d34e83e9` for
schema 2. Compare the overlay against both revisions and check the
remaining production diff. A later engine fix needs its own comparison.
Never overlay a change under test.

## Pin a case

Freeze a self-contained project directory with real files. Include external
assets in the freeze or use another procedure. With `--manifest FILE`,
each line must be a SHA-256 digest, two spaces and `./relative/path`.
The entire file set must match. For qualification, use `--protocol FILE`
to copy the private [claims, controls and stopping rules](../../performance/campaigns.md#qualify-each-claim)
into the case. Omit it for a smoke check. Select a walk with cuts, repeats
and returns. The public example below uses Route Card.

```sh
case_dir="$study/route"
python3 -B performance/qualify.py "$case_dir" init "$study/pair" examples/route-card --walk 0,52,95,52,0
```

Use a new case for a different input, device condition, policy or tool
revision. The default is playback on AC power. Choose `--power battery` in
advance for a separate series. Clear runtime, WGPU, SDL and DYLD overrides.
Do not change power, audio or display settings during a block.

## Run independent blocks

```sh
python3 -B performance/qualify.py "$case_dir" run ABBA
python3 -B performance/qualify.py "$case_dir" run BAAB
python3 -B performance/qualify.py "$case_dir" run linear
python3 -B performance/qualify.py "$case_dir" run walk
python3 -B performance/qualify.py "$case_dir" run fresh
python3 -B performance/qualify.py "$case_dir" status
```

- **ABBA** and **BAAB** launch four fresh [native players](../hosts/native/README.md#measure-cold-play)
  in the stated order. Each uses real audio with monitor output muted.
  Run the planned timing blocks before readback. Keep disk and driver caches
  intact. The [runner](native.py) samples [desktop and device state](conditions.m),
  checks for common competing jobs and requires a visible window sample.
  FFmpeg processes directly launched by the measured player count as
  its own work. An unrelated decoder still invalidates the block.
  It rejects observed disappearance or resizing after visibility. The
  player also records drawable sizes. Sampling can miss interference
  between observations and cannot establish physical scanout. Inspect
  observations, errors, peak footprint and maximum RSS. Set `--timeout`
  at initialization for projects needing more than 900 seconds per process.
- **linear** traverses the entire timeline on A then B. **walk** replays
  the ordered requests in four processes, ABBA. **fresh** opens a separate
  process at each unique walk address per side. [The reader](frames.py)
  hashes complete RGBA including alpha and keeps diagnostics, path counts
  and [allocation samples](../docs/performance/resources.md). The sequence
  digest hashes the ordered binary frame digests. It differs from the hash
  of concatenated export bytes. Readback timings are outside the player trial.
  Status lists each side's open, first, last, sampled maximum, idle and
  post-drop device bytes. Check recovery generation changes before comparing
  samples. The probe holds a device clone after engine drop. Neither full
  device teardown nor settled memory follows from a fixed delay.
- **status** verifies checkpoint contents and compares overlapping addresses
  across completed histories. A/A and B/B compare each later visit to the
  first on that build. A/B compares every corresponding visit, including
  repeats, in order. Brackets give the zero-based request index in each
  receipt. An absent comparison has no evidence. Check the first differing
  visit and both same-build controls before attribution. A changed work
  count or row pitch is reported separately from pixels, render metadata
  and diagnostics. Review diagnostics against the independent reference
  even when both sides agree.

[The scorer](playback.py) checks per-shot counts and holds against raw
presentations. It excludes parked EOF, counts addresses once, rounds exact
rational frame boundaries to 48 kHz and uses the first Play picture as
wall origin. Recheck saved reports with `python3 -B performance/playback.py FILE...`.
A duplicate upload of the same address extends the current hold. Silent
mixes advance the callback without consuming PCM. Review delivery versus
authored duration, starvation, holds, gaps and clock lag separately.

## What the checks establish

- The runner requires the opening picture and every traced upload to
  match the GPU raster profile and native image size. Fresh renders must
  also match target and readback sizes. Cache hits carry neither work
  measurement. Recovery notices, changed drawable size and unexpected
  rendering invalidate the comparison. Raw reports remain available.
- The scorer validates clock origin and counter domains. A clock beyond
  delivered samples is inconsistent. A measured shortfall against authored
  duration remains visible in `delivery_delta_samples`. Real misses, holds
  and starvation remain evidence.
- Manually verify hardware identity, expected dimensions and rate against
  the pinned project, per-address diagnostics, backend equivalence, memory
  costs, other interference and the independent correctness reference.
  Review both orders and controls before making a [delivery claim](../docs/performance/media.md#playback-against-the-audio-clock).

## Resume and review

[The case runner](qualify.py) writes private schema 2 records. Preserve
older cases with their original reader. They lack the new checks and
cannot qualify a new series. `pair.json`
identifies builds, tools and binaries. `plan.json` pins the pair, project,
walk and conditions. Each numbered attempt holds raw evidence and a
checksummed `result.json`. The block, attempt and process order must match
the directory and plan. Replay verifies the receipt inventory and frame
visits or the playback commands and scores. Checksums detect accidental
changes within a trusted local study. A missing terminal checkpoint is incomplete.
Run `status` after interruption. Repeat the same `run` command for the
affected block only. It starts a new attempt and rechecks pinned identities
and earlier receipts. Completed blocks cannot be overwritten. Use the
pinned tool revision for replay. A later reader can rescore raw receipts
for a separate audit. Keep its conclusions and any external interference
alongside the original study. Keep all raw files private.

Completion means the procedure finished. Exit 2 on a picture discrepancy
preserves the counterexample. A failed process or condition leaves an
incomplete attempt. The tool makes no acceptance or real-time decision.
Record per-claim conclusions and remaining gaps in the [private handoff](../../performance/campaigns.md#leave-a-private-handoff).

Run the protocol tests without hardware or timing thresholds.

```sh
python3 -B -m unittest discover -s performance
rustfmt --edition 2024 --check performance/verify_frames.rs
```
