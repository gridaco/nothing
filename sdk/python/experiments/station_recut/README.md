# The Coast Line

A five-shot Station film. Get to East Harbor half a second earlier.
The platform sign still has to read as arrived for the last nine frames.
Leave the air vent at its booked time even though the caption moves.

**Station recut.** [Results and decisions](../../../../runtime/wg/sdk-harness/editorial-timing.md)
· [Original brief](../../../../runtime/wg/sdk-harness/station.md#timeline)
· [The separate two-take experiment](../station/README.md)

The [window comparison](../../../../runtime/wg/sdk-harness/placement-time.md) follows
the head crop through a move, slip, wider selection and another move.
Run the [consumer checks](../../harness/README.md) for all three types
of placement and the 48 fps boundary. The [retained handle test](../../harness/test_windows.py)
uses the same handles throughout.

## Make the edit

Use a running picture frame for a new cut. An audio placement can make
`film.duration` much later than the last picture. In [cut.py](cut.py)
the handles also tell us when to place the chapters.

```python
from cut import assemble, chapters, shorten

film, rows = assemble(sign_frames=48)
revised = chapters(film, rows)

draft, existing = assemble()
shorten(existing, 48)
assert chapters(draft, existing).index() == revised.index()
assert rows["window"].start == 258
assert rows["harbor"].end == 492
assert revised.duration == 504
```

The imports above are local to this folder. `shorten` trims the sign,
then moves Window, Harbor and the caption on a disposable draft. Write
the ruler chapters into that draft only after the moves succeed. A failed
last move can leave earlier moves in place. For an edit that already has
ruler chapters, rebuild from the list to keep the right cues.

Compare `crop` and `list` at 257. Both cut to Window at 258. Only `list`
gets the amber disc into the ring. The director can change the five
keys in `EARLY` by hand. The alternate `handles` take derives them from
`ORIGINAL` using a constant nine-frame ending. Try 44 frames next.
Recompute from the original keys to avoid rounding the same time twice.

## Reproduce the comparison

From `runtime/`, use a virtual environment with Python 3.11+ and the
[private SDK from this checkout](../../README.md) installed. Use the [release CLI](../../../../runtime/README.md#run-the-first-film)
on a Mac with Apple silicon. Install Avenir Next, FFmpeg and Pillow. Use the
[pinned Mist Cuts footage](../../../../runtime/examples/mist-cuts/README.md).
Only the verifier imports Pillow. Use fresh output folders.

```sh
export PATH="$PWD/target/release:$PATH"
export NOTHING_BIN="$PWD/target/release/nothing"
trial=../sdk/python/experiments/station_recut
mkdir -p .local
work=$(mktemp -d .local/station-XXXXXX)
python -IB -m unittest discover -s "$trial"
python -B "$trial/build.py" "$work/cuts"
python -IB "$trial/ripple.py" "$work/cuts/original"
python -B "$trial/verify.py" "$work/cuts" "$work/review"
```

- [Build](build.py) creates `silent-original`, `silent-recut`,
  `original`, `crop`, `list` and `handles`. Open any as an Nothing project.
  Each retains editable [artwork](art.py). The bed and air vent are
  synthesized noise. The drawings and effects are original to this
  experiment and dedicated under [CC0](../../../../runtime/LICENSES/CC0-1.0.txt).
  The system font stays on the recipient's machine.
- [Verify](verify.py) reopens all six, renders the four sound edits,
  checks repeat seeks and exports `review/Coast-Line.mp4` with the
  revised timing. The last half second carries sound over black.
- [Editor comparison](ripple.py) opens scratch copies in a headless
  session and checks the saved rows, markers, refusal and undo.
- [Timing tests](test_cut.py) compare a scene move with a crop on all
  three parents. They also cover a second change, key collisions and
  recovery. [Lookup tests](test_lookup.py) compare
  [inverse and forward search](lookup.py) across two other films.
  Both use `report.definition_ids` and the placements from one checked
  inspection. A cover supplied beside the timeline can be absent from
  its definitions. The search never opens media or guesses from filenames.
