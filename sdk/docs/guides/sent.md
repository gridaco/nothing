---
title: Delay a send confirmation
description: Shift a button’s label, progress ring and bounce together while keeping the text and check mark aligned.
calls: Rect.attached, Text.value, Stroke.end
---

A button reads “Sending” while a ring fills. When the ring closes,
the label changes to “Sent” and the button shrinks to fit. Give the
transfer one extra second. The bounce should feel just as quick.

**Python only.** The button uses editable text keys and attachments
to a shape’s bounds. Those operations are experimental in the Python
writer. A matching Nothing renderer needs Arial Bold for this example.

## Move one cue

[Set up Python](first-cut.md#set-up-a-folder) and unpack `sent.zip` into
a fresh folder. Offline, save `sent.py` and `_short.py` together.
Run both takes from that folder.

```sh
python sent.py first
python sent.py late --late
```

The `done` cue is in seconds. The script also computes the corresponding
frame at 24 fps. A held key changes the word exactly at the cue, the
button reaches its narrowest width six frames later, and it settles
after another six frames. The check mark takes eight frames to draw.

## Keep the margins

The text sits 58 units inside the left edge of the rectangle.
The icon sits 84 units inside the right. `pill.attached(u=0, v=.5)`
follows the middle of the left edge. Changing `u` to 1 gives the
right edge. The button’s width drives both positions.

```sh
nothing render --strict first --frames 48,54,60 --out first-frames
nothing render --strict late --frames 72,78,84 --out late-frames
```

The corresponding pictures should match. At frame 60 in the late take
the ring is still filling. For a quicker transfer, change the default
duration from 2 to 1 and run `python sent.py quick`. If a take already
exists, choose another folder. Keep the earlier takes for comparison.

[Retake the confirmation](../examples/sent/)
