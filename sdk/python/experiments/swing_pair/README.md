# Night Line

Two straps hang in a train. Which one has almost settled? Bake the
angles of the same simulated joint at two different points in its
swing. Then remove the earlier jolt and make both hang straight.

**Private dev20 experiment.** [Findings](../../../../runtime/wg/sdk-harness/native-evaluation.md)
· [Brief](../../../../runtime/wg/sdk-harness/comparison-briefs.md#two-readings-from-one-drawing)
· [Single placement](../../../../runtime/wg/sdk-harness/runtime.md)

[The history comparison](../../../../runtime/wg/sdk-harness/foundation.md#which-answer-can-be-reused)
adds a [Rust test](tests.rs) with two performances at the same source
time. Both supports reach the same position. Delaying one step by six
frames sends the bobs in opposite directions. The test uses the existing
[paired fixture](../../../../ncf/conformance/performances/02-pair.nothing)
and runs with `cargo test` below or the [development harness](../../harness/README.md).

## Read the pair

Run from `runtime/` with the [pinned Rust toolchain](../../../../CONTRIBUTING.md#rust-toolchains)
and Python 3.11+ with the
[private SDK from this checkout](../../README.md) installed. The numeric comparison
uses the Rust format and motion libraries directly. It needs no GPU,
editor, Python binding or running Nothing process. Use a fresh output directory.

```sh
trial=../sdk/python/experiments/swing_pair
mkdir -p .local
work=$(mktemp -d .local/swing-XXXXXX)
export CARGO_TARGET_DIR="$PWD/$work/target"
cargo build --manifest-path "$trial/Cargo.toml"
cargo test --manifest-path "$trial/Cargo.toml"
probe="$CARGO_TARGET_DIR/debug/swing-pair"
python -IB "$trial/cases.py" "$work/cases"
"$probe" "$work/cases/step" shared 0 7 0
PYTHONPATH=../sdk/python python -B -m experiments.swing_pair.verify "$probe" "$work/cases" > "$work/report.json"
```

- [Cases](cases.py) uses the installed timeline writer. The two cuts
  have identical indexes. Only the frame-zero support translation differs.
- [Probe](main.rs) takes the two direct, coextensive 24 fps rows of
  this self-contained fixture. Use `shared` for a single prepared sample,
  `split` for one per placement and `fresh` for a new sample per reading.
  Use `full` without frame arguments to read source frames 0–48.
  [Capture test](tests.rs) keeps old and new readers alive while the
  source and index change at the same paths.
- [Verifier](verify.py) checks both placements against dev20 times, the
  [reference angles](../../../../ncf/conformance/springs/01-step.expect),
  a separate recurrence and uninterrupted playback. Try `shared 0 25 0`.
  The end is exclusive. A failed batch writes no readings.

To count integrations, have the dependencies of `ncf-motion`'s tests
available in the Cargo cache. [Measure](measure.py) builds a temporary
copy offline with a counter at the spring step, checks it against an
existing seek test and removes the copy afterward. Run after the build
above so the trial's local Cargo lock is present.

```sh
python -IB "$trial/measure.py" "$work/cases" > "$work/steps.json"
```

## Watch the result

Use the [release CLI](../../../../runtime/README.md#run-the-first-film) on an Apple
Silicon Mac with Metal, host audio, Avenir Next and FFmpeg. Only the
[picture checks](pictures.py) require Pillow. They compare full RGBA
frames for each isolated track and the composite, then sample 64 points
per frame in three headless editor sessions. Only scratch copies change.

```sh
export NOTHING_BIN="$PWD/target/release/nothing"
PYTHONPATH=../sdk/python python -B -m experiments.swing_pair.pictures "$work/cases" "$work/pictures"
python -IB "$trial/night_line.py" "$work/report.json" "$work/night-line"
"$NOTHING_BIN" check "$work/night-line"
"$NOTHING_BIN" render "$work/night-line" --strict --frames 0,6,18,42,74,75,124 --out "$work/frames"
"$NOTHING_BIN" export "$work/night-line" --strict --out "$work/Night-Line.mp4"
```

[The train](night_line.py) assigns V1's measured turns to the left
strap and V2's to the right. It stretches the moving keys threefold
and the stationary ones twofold with linear interpolation. The editable
film plays without the probe. Rebuild after a change to the simulation.
The train artwork is original to this experiment and dedicated under
[CC0](../../../../runtime/LICENSES/CC0-1.0.txt). The font stays on the host.
