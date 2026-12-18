---
title: Recut a train arrival
description: Give the train more time on screen without moving its return at frame 32.
calls: Composition.place, Placement.crop, Placement.move, Placement.slip, Placement.replace_window, Placement.replaceWindow, Placement.source_time, Placement.sourceTime
---

In *Station*, the same train appears twice. The first pass
feels rushed. Give it eight more frames and leave the return alone.

## Run the two cuts

[Set up the package](first-cut.md#set-up-a-folder) for Python 3.11+
or Node 24+. Use a fresh folder for each language and revision.
The scripts overwrite existing files. Run `python main.py`
in the Python environment or `node main.ts` in the Node project you set up.
The script saves two cuts. Keep `first.nothing` (short) and
`main.nothing` (long) beside their shared source, `train.nothing`.

Both cuts run at 24 fps. Keep the handle from each call to `film.place`.
Only `arrival` needs editing.

1. **Crop** away the first six frames. Film frame 6 still shows source frame
   18, exactly `seconds(3, 4)` into the train shot. Half a frame later,
   film time 13/48 s maps to source time 37/48 s. Use `seconds` to keep
   that fraction exact.
2. **Move** that selection to film frame 9. It still starts at source 18.
3. **Slip** to source frame 24. The train now starts farther across the
   screen. The short cut still occupies film frames 9 through 26.

## Retry a longer selection

Save the short cut in memory with `film.files()`. Then ask for 26 frames
starting at film frame 2. Starting at source frame 24 would use frames
24 through 49, but the shot ends at 47. Python raises `ValueError` and
TypeScript raises `RangeError`. Check that the short cut survived,
then retry on `arrival` from source frame 6.

Each number under a cut is a frame in `train.nothing`. A dash means
neither placement is visible.

[Recut the arrival](../examples/station/)

## Check the return

At film frame 9, compare the two carriage positions. In the longer cut
the train is 11 source frames earlier, or 44 pixels farther left.
At frame 32 both cuts show the very first picture of the train again.

For a different arrival, change the last `source_start` or `sourceStart`
from 6 to 22. This uses every remaining frame of the shot. Try 23 to
find the first invalid selection.
