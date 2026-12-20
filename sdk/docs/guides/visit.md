---
title: Give a bee a softer landing
description: Revise three keys on a flower’s position and let its rig carry the leaves, petals and expression.
calls: Group.ik, Group.morph, Group.x
---

A bee lands on a daisy. The stem bows too far. Let the flower stay
higher as the bee settles, keeping the approach and blink on cue.

**Python only.** This example authors an experimental two-bone rig,
skinned curves and a spring. The TypeScript writer can direct exposed
controls on received artwork but doesn't create this rig.

## Change the target

[Set up Python](first-cut.md#set-up-a-folder) and unpack `visit.zip`
into an empty folder. Offline, save `visit.py` and `_visit_art.py`
together. Run both commands there.

```sh
python visit.py first
python visit.py gentle --gentle
```

Find `landing` in `visit`. It sets the flower's height at frames 66 and 96.
At frame 76 the flower bobs up by 22 units. Smaller y values mean higher
positions. The gentle take raises all three positions by 113 units.

`plant.ik` asks the two stem segments to reach the flower. The leaves
ride the skinned stem. `bend.drive_angle` reads the joint angle to vary
the expression. The spring lets the petals swing. The bee sits inside
the flower group, so the world position of the bee changes too.

## Check the retake

With a matching Nothing CLI, compare the approach, landing and a backward
seek to the cover picture.

```sh
nothing render --strict first --frames 54,66,74,76,96,74 --out first-frames
nothing render --strict gentle --frames 54,66,74,76,96,74 --out gentle-frames
```

Both approaches match at frame 54. Within each take, the two samples
at frame 74 should match frame 0 of its `thumbnail.nothing`. For a
middle ground, change 511 to 565 and run `python visit.py soft --gentle`.
Keep each project together. Both the cover and the film link to
`flower.nothing`. Restore that file from the same take if a move
breaks the link.

[Soften the landing](../examples/visit/)
