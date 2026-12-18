# Replacing two cuts of an outside shot

**Internal experiment · 15 December 2026.** [The replacement brief](../../../../n4/wg/sdk-harness/jobs.md#j15-finish-a-film-while-a-replacement-is-in-flight)
asks an editor to keep working while two replacement takes finish in
the wrong order. This is a film-specific operator script. Nothing in
this directory is exported by `nothing`.

## Run from the N4 workspace

Use Python 3.11+, Pillow 10.4+, Arial, FFmpeg with libx264, ffprobe and
the [N4 native dependencies](../../../../n4/README.md#run-the-first-film) on an
Apple Silicon Mac with Metal. Include the editor feature when building
the CLI. Use a fresh destination for each replay. Keep assertions enabled.

```sh
python3.13 -m venv target/replacement-venv
source target/replacement-venv/bin/activate
python -m pip install ../sdk/python 'Pillow>=10.4'
export PYTHONPATH="$PWD/../sdk/python/examples"
trial=../sdk/python/experiments/replacement
python -B -m unittest discover -s "$trial" -v

cargo build --locked --release --bin n4 --no-default-features --features skia-gpu,host-audio
export N4_BIN="$PWD/target/release/n4"
SDL_AUDIODRIVER=dummy python -B "$trial/replay.py" target/replacement-run
```

The [five negative controls](test_replacement.py) need no native process.
They exercise a new request with unchanged cuts, an artist changing
the slot, a slip in the second placement, a damaged or unavailable
movie, and missing or mislabeled pictures.

## Watch the change

Open `target/replacement-run/active` in N4. The 72-frame film runs at
24 fps. It contains the 48-frame editable FIELD NOTES title, two six-frame
cuts of `shot.nothing` and a twelve-frame end card. Only the second cut
has the editable label. Inspect the exported movies or the strict PNGs
with matching directory names.

| Film | Frame 50 | Frame 54 |
| --- | --- | --- |
| `A-east.mp4` | Stripes, 1003 | Stripes, 1003, EAST |
| `A-west.mp4` | Stripes, 1003 | Stripes, 1003, WEST |
| `C-west.mp4` | Checks, 1003 | Checks, 1003, WEST |
| `repeat-A.mp4` | Stripes, 1003 | Stripes, 1003, EAST |

For example, compare `A-west/054-f0054.png` with
`C-west/054-f0054.png`. The rejected dots are visible in
`offline-producer/B/review/006-f0054.png`. The small cells below the wall
encode the source number, least significant bit on the left.

## How it works

1. [The external process](producer.py) renders ten synthetic PNGs at
   30 fps. Each invocation gets a private copy of the script and the
   current bytes of the same wall texture path. It records launches,
   pictures, completion and cancellation. A pipe pauses the worker
   after five frames, so scheduling requires no timing guesses.
2. [The operator](replay.py) preflights all ten pictures. The installed
   SDK and [two-cut example](../../examples/plates.py) independently
   sample the 24 fps edit. The return starts two **film** frames into
   the take. The operator verifies movie profile and timestamps and
   tests all twelve native samples in a separate staging project.
3. The operator approves A and retains a complete independent copy of
   the film. [The N4 editor](project.py) commits EAST → WEST in a real
   headless text session. The producer log must be unchanged through
   the second export. Only frames 54–59 may differ, within the sign.
4. B pauses halfway. C renders and wins approval. One operator checks
   the current request, the movie digest and the original slot and index
   bytes, installs a distinct movie, then switches the single shared
   drawing by rename. The open editor samples C. B then finishes and
   passes staging, but its explicit approval attempt must fail. D stops
   after five frames. A request for D must report it unavailable.
5. After all workers exit, move the producer inputs away. Reopen the
   active film, export C, export the pinned A again and revisit the
   boundaries in mixed order. Compare the ordered PNG pixels to the
   native encoder's input digest on all four exports. Compare repeated
   A deliveries by that digest too. Compressed file equality is optional.

`result.json` summarizes the observations. `offline-producer/producer.jsonl`
keeps the process records and actual approvals in order. On the trial
machine with an Apple M4 Pro, Metal, Python 3.13, Pillow 13 and FFmpeg 9,
the editor advanced from revision 1 to 2 after C. A, B and C each painted
ten frames. D painted five. The label edit launched no worker. Both A
deliveries produced the same pre-encode RGBA digest.

**Limits.** This tests whole movies, one operator and cooperative
cancellation in a separate Python process. The pattern and number probes
depend on this artwork. The control does not cover arbitrary scene
validation, process crashes, hostile writers, multi-user locking, reuse
within a changed take, live Python execution during playback or Electron.
The operator conservatively invalidates any changed timeline bytes.
Reproduction of A uses its archived movie and edit, with the same native
dependencies and fonts.

The synthetic artwork is original to this experiment and dedicated under
[CC0 1.0](../../../../n4/LICENSES/CC0-1.0.txt).
