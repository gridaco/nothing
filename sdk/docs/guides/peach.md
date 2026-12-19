---
title: Turn a blink into a wink
description: Change one eye in Peach’s second expression and keep the first blink, smile and heart on cue.
calls: Group.morph, Morph.weight, TargetableChannel.target
---

Peach blinks, then turns and smiles as a heart floats up. Give that
second beat a wink.
At frame 55 the eye on the viewer’s left should stay open while the
other squeezes shut. Both eyes still blink at frame 14. By frame 66
the two takes should look identical again.

**Python only.** This example creates morph controls and assigns targets
to shapes. The current TypeScript package can read a control from a scene
but cannot author these targets.

## Make two takes

[Set up Python 3.11+](first-cut.md#set-up-a-folder) with the wheel or checkout.
Unpack `peach.zip` below into an empty folder. If you're reading offline,
save the two Python blocks as `peach.py` and `_short.py` in the same
folder. Run these commands there.

```sh
python peach.py first
python peach.py revised --wink
```

Each folder contains a drawing, `main.nothing`, and a four-second
`composition.timeline` at 24 fps. The helper creates a new folder each
time. If a name already exists, choose a fresh one and keep the old take.

With a matching Nothing CLI, render just the three frames for comparison.

```sh
nothing render --strict first --frames 14,55,66 --out first-frames
nothing render --strict revised --frames 14,55,66 --out revised-frames
```

## Change which eye listens

Keep the `blink` and `squeeze` handles separate. Inside the loop,
`eye.ry.target(blink, 5)` flattens both eyes for the first blink.
The `if side == 1 or not wink` condition decides which eyes also
respond to `squeeze`. Leave the smile and heart attached to that same
control so they still move together.

To wink on the other side, change `side == 1` to `side == -1` and
run `python peach.py opposite --wink`. Only the second expression
should switch sides.

[Download and run Peach](../examples/peach/)
