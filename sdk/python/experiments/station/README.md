# Direct the Station insert with libnothing

**Internal trial · 15 December 2026.** A director delays a word,
changes the destination, shortens the train's journey and moves a caption
break. The two takes run back to back at 24 fps for 12 seconds. The
announcement keeps its original wording. Both takes are silent.

[Read the script](station.py) · [Installed primitives](../../README.md)
· [Compare with JAnim and Motion Canvas](../../../../runtime/wg/sdk-harness/direction/README.md)
· [Try a late replacement](../replacement/README.md)

## Make the film

From `runtime/` use Python 3.11 or newer and a fresh output folder. The script
needs only the local trial installed in that environment. Check and
render with the [Nothing CLI](../../../../runtime/README.md#run-the-first-film), Arial
and a Metal device on macOS. Pillow is used only for verification.

```sh
python3.13 -m venv target/station-env
source target/station-env/bin/activate
python -m pip install ../sdk/python
trial=../sdk/python/experiments/station
python -I -B -m unittest discover -s "$trial"
python -B "$trial/station.py" target/station
cli=target/release/nothing
"$cli" check target/station
python -m pip install 'Pillow>=10.4'
python -B "$trial/verify.py" --nothing "$cli" --project target/station --out target/station-checks
```

Open `target/station` as an Nothing project or watch
`target/station-checks/station.mp4`. The verifier also writes strict
frames, the control inputs and `report.json`. No Python runs during
playback. The synthetic drawings and example copy are original to this
trial and dedicated under [CC0 1.0](../../../../runtime/LICENSES/CC0-1.0.txt).
Arial is a system dependency and is not redistributed.

## Direct the change

The only changes between takes are the four arguments in `program()`.

```python
a = station(name="HARBOR", entrance=8, end_x=400, break_before="d")
b = station(name="QUAY", entrance=12, end_x=300, break_before="c")
```

| Local frame | First take | Revision |
| --- | --- | --- |
| 10 | HARBOR is a quarter visible | QUAY has not entered |
| 43 | The whole sign is halfway out | Same |
| 60 | Marker center at x = 640 | Marker center at x = 587.5 |
| 80 | No caption | East Harbor. with no highlight |
| 96 | Train arrives at x = 1080 | Train arrives at x = 970 |

### Let the parent carry the badge

A child group holds the dot, ticket and number. The whole assembly
moves on one track. Scale the route around its origin. Everything
outside the route stays fixed. This is the essential motion in isolation.

```python
import nothing as n

scene = n.Scene(1280, 720, fps=24)
route = scene.group(at=(640, 400))
train = route.group(at=(-400, 0))
train.circle(at=(0, 0), r=18, fill="#FFBB55FF")
train.text("07", at=(0, -51), font="Arial", size=32, anchor="middle", fill="white")
move = train.x.linear([(24, -400), (96, 400)], fill="freeze")
for axis in (route.scale_x, route.scale_y):
    axis.linear([(24, 1), (96, 1.1)], fill="freeze")

first = scene.freeze()
move.set_key(frame=96, value=300)
second = scene.freeze()
assert first.ncf() != second.ncf()
```

Group scale changes the gap to the label too. A screen-space label
with a constant gap would need a different construction.

### Change the sign without moving letters by hand

A single line uses `anchor="middle"` and two spans. The destination starts
with a literal space. Each fade interpolates only the alpha byte of that
word's solid fill. The hidden letters still contribute to layout. The
parent fades the complete title from 40 to 46. Changing the entrance to
32 makes the end of the entrance coincide with the start of the exit.
A later start fails before adding the title.

In a copy of `base/station.nothing`, replace the uppercase `HARBOR` with
`WATERFRONT`. Keep the mixed-case announcement intact. Open the project
again at frame 20. The longer line stays centered. The verifier compares
this source-only change with the SDK's `longer` take at frames 10, 20
and 43. The native [canvas copy command](../../../../runtime/engine/src/editor/ncf.rs)
currently redirects text containing spans to a source edit.

### Keep a page visible during a pause

[The caption recipe](captions.py) groups already timed tokens by ID.
A page is visible from its first onset up to its last exclusive end.
Each highlight has its own interval. The pause [78,84) falls between
pages in the first take and within a page in the second. The transcript
in `station.py` retains IDs, times and original spaces. Keep that script
for repagination. The painted spans alone cannot recover this data.

### Cut the same drawing twice

[The edit recipe](edit.py) returns in-memory files. It accepts adjacent
V1 placements with a common canvas and one rate. Equal drawing bytes
share one named source. The author chooses paths and writes the files.
In `revised/recut`, the second placement starts at 72 with in-point 64.
At project frame 88 it reads source frame 80 and shows the pause.

## Verification results

On Apple silicon, [the independent check](verify.py) inspected the
timeline bounds and all 288 frames, including the cut at 143/144 and the
return of captions at 192. Maximum marker and badge center errors were
0.462 and 0.466 pixels. Peak green in the title regions tracked expected
opacity within 0.0042. The visible ink centers were 642.5, 642.5 and 642
pixels for HARBOR, QUAY and WATERFRONT. The reader centers advances,
so the ink center can differ slightly from 640.

The caption regions matched the [independent NCF control](../../../../runtime/wg/sdk-harness/direction/reference.py)
pixel for pixel. The frame sequence also matched the native encoder's
pre-compression RGBA digest. Eleven repeated requests, twenty trim
samples and seven seeks in a fresh process agreed with the originals.
The overall title geometry and track artwork differ from the old control.
The comparison does not require identical pixels across systems.

The wheel exposes the drawing and property operations. Caption paging,
title choreography and sequence assembly remain ordinary Python in this
experiment. This one production cannot settle package names, automatic
wrapping, font fallback or promotion to shared tools.
