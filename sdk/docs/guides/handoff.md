---
title: Replace a shot and deliver the ending
description: Swap both uses of a sunset, preserve a pause, and check the final twelve frames as a separate cut.
calls: Timeline.replace_source, Timeline.excerpt, nothing.delivery.deliver, nothing.delivery.inspect, nothing.delivery.verify
---

An artist sends a finished sunset. It appears twice in your edit.
Keep four frames of black between the shots and give the client the
second shot as a separate project.

**Python only.** Project timelines and delivery are experimental.
This example needs no media downloads. It makes a pale placeholder
and an orange replacement. With a matching Nothing CLI it can also check
the delivery and inspect the saved edit.

## Run the handoff

[Set up Python](first-cut.md#set-up-a-folder), save `main.py` in an empty
folder and run `python main.py` there. Without `NOTHING_BIN` this writes
unchecked drafts in `sunset/first` and `sunset/review`.

To check the handoff on a Mac with Nothing on your path, run the following
in the same folder. Use a fresh destination for every attempt.

```sh
NOTHING_BIN=nothing python main.py --folder checked
nothing render --strict checked/review --frames 11,12,15,16,27 --out film-frames
nothing render --strict checked/review/ending --frames 0,11 --out ending-frames
```

## Keep both in-points

`replace_source` returns a new timeline. Every direct use of the exact
path `sketch.nothing` now points to `takes/final.nothing`. The first cut
still uses the sketch. Make the excerpt **after** replacement so the
ending sees the orange sun too. In the table a dash means no picture
from the source or no corresponding frame in the excerpt.

Film frame 16 becomes frame 0 of the ending. Both show source frame 24.
The last frame of both cuts uses source frame 35.

## Receive another take

Try `NOTHING_BIN=nothing python main.py --folder next --take sky.nothing` with
a trusted, self-contained 320 × 180 drawing at 24 fps. `assets` maps
that file to its destination inside the project. Supply any additional
dependencies explicitly if your own drawing needs them.

`deliver` checks both indexes before accepting the folder. A missing
take leaves the review folder unwritten. Fix the path and try a fresh
`--folder`. `receipt.verify` checks recorded bytes and reopens the
entries. The two placements from `inspect(...).uses(source)` should
report source heads 0 and 24.
Review the rendered pictures too. A file can pass inspection and still
show the wrong shot.

## Use a rendered movie

With an Nothing build that decodes movies, try `--take sky.mp4` instead.
Use a silent 320 × 180 H.264 export at 24 fps with limited-range
Rec.709 tags. The second shot needs 36 frames of source, even though
the whole edit lasts only 28 frames. A 35-frame export fails at
delivery. Include frame 35, then retry with a new folder.

[Build the two cuts](../examples/handoff/)
