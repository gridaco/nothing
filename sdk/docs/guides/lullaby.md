---
title: Add stars to a night sky
description: Double the density of a scatter brush without changing the crescent moon or the timing of the reveal.
calls: Path.stroke, Stroke.brush, Brush.spacing
---

The moon is asleep. A trail of stars appears above the clouds. Fill in
the gaps between stars and finish the trail at the same time.

**Python only.** This example uses an experimental scatter brush and an
SVG tip. The TypeScript writer doesn't author brushes.

## Make two skies

[Set up Python](first-cut.md#set-up-a-folder), then unpack `lullaby.zip`
in a fresh folder. For an offline copy save both `lullaby.py` and
`_short.py` side by side. Run these commands in that folder.

```sh
python lullaby.py first
python lullaby.py dense --dense
```

In `sky`, one curved path carries a stroke. The stroke’s `end` moves
from 0 to 1 over frames 6 through 90. The brush stamps a whole star
each time it travels another `spacing` units along the curve. Halving
the spacing from 59 to 29.5 fits twice as many intervals per unit
of distance. The tip, random seed and moon stay the same.

## Compare the halfway point

With a matching Nothing CLI, render the opening, frame 48 and the last frame.

```sh
nothing render --strict first --frames 0,48,95 --out first-frames
nothing render --strict dense --frames 0,48,95 --out dense-frames
```

Both takes open on an empty arc. At frame 48 half the arc is visible
in each, with more stars in the dense take. Try 40 instead of 29.5
and run `python lullaby.py medium --dense`. Spacing must be positive.
Keep `spark.svg` beside `main.nothing` when moving a take. If the tip
is missing, restore the file or generate a fresh folder.

[Make a denser sky](../examples/lullaby/)
