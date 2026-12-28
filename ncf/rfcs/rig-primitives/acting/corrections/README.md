# Wren's five baked tracks

This trial measures three possible corrections against [Wren](../../wren.nothing).
Run `python3 rfcs/rig-primitives/acting/corrections/trial.py` from `ncf/`
after [building the release preview](../../README.md#render-the-loop).
The [script](trial.py) samples all 288 frames. These are fits to the shot,
with no claim to recover the original script or its subframe behavior.

## Move the left foot at frame 26

Change the horizontal position from 42 to 72. The original has two
identical 26-key translation tracks, one on the shoe and one on its
shadow. Leaving the second track untouched shifts the shoe 30 local
units away from the shadow. [The trial](follow.py) compares that mistake
with three ways to move both.

| Source arrangement | Translation keys | Values edited for one plant |
| --- | ---: | ---: |
| Separate tracks | 52 | 2 |
| One Level 1 morph, one unit of translation per weight unit on both owners | 26 | 1 |
| One foot track and an experimental horizontal follow on a shadow group | 26 | 1 |

The follow group uses the foot's pivot x = 300. The ellipse remains at
x = 372, preserving the original 72-unit offset. Neither heel rotation
nor vertical position transfers to the shadow. Both single-edit versions
matched the two-edit preview PNG at frames 21, 24, 26, 34 and 42. The
mistake changed the three interior samples. At frame 26 both versions
matched the reference on all 294 Nothing CPU probe blocks. Of those, 167
detected the misplaced shadow. An authored translation can already be
shared with a morph in this shot. The [ankle case](../../../../conformance/performances/03-helpers.expect)
checks the additional need to follow a solved joint.

Run from `ncf/` with the [same readers](../../performers/README.md#reproduce).
Scene variants and frames go to `target/performers/foot/`.

```sh
python3 rfcs/rig-primitives/acting/corrections/follow.py --nothing ../runtime/target/debug/examples/rig_cases
```

## Contact shadows

The existing angle drive can read each heel relative to the stage and
the left tap relative to its heel. The candidate maps lift from 0° to
18.75° onto opacity 1 to 0.25, clamping beyond either end. Each degree
of left toe tap subtracts another 0.03.

| Side | Opacity keys replaced | Mean absolute difference | Largest difference |
| --- | ---: | ---: | ---: |
| Left | 48 | 0.00243 | 0.02587 |
| Right | 51 | 0.00230 | 0.02660 |

The script writes `target/performers/wren-shadows.nothing`. This variant
uses three drives and three targets in place of 99 keys. The shoe positions
retain their existing tracks. An animator who needs the exact baked
opacity should keep the original. The source rig remains unchanged.

## Heel lift

The 102 left and 106 right rotation keys include a weight shift that can
continue during a hold. At frames 8 and 41 the left foot has no horizontal
speed but the heel angles are 0° and −22°. Speed alone loses that choice.

For a trial fit, set a directed lift from the horizontal foot position
within each phase of the step. Add a speed contribution capped at 14°.
The speed is the absolute difference in local horizontal position over
a centered 1/12 second window, divided by that duration. Hold the first
or last value outside the shot. Multiply speed in source units per second
by 2.2/24. Use the opposite rotation sign on the left foot.

| Peak angular error | Left | Right |
| --- | ---: | ---: |
| Directed lift alone | 14.0059° | 14.0062° |
| With speed | 0.0370° | 0.0108° |

Changing the left frame-26 position from 42 to 72 changes the speed
contribution at frame 24 from 2.4314° to 14°. Moving that key to frame 32
instead gives 0.7218°. A centered window reads the future and anticipates
a hold ending. This trial covers continuous foot slides only. Cuts and
repeats need a separate rule. Existing correctives cannot read speed or
move an ancestor of the IK target. Keep the 208 authored angles.

## The far pupil

The existing eyelid weights give a local y offset of
`10 − 42 × wide + 24 × heavy`. The extra ten-key track affects 23 integer
frames, by up to 4.2 units. At frames 101 and 114 both lids give −23.999
but the additional displacement is 3.5 and 4.2 respectively. The authored
`look` drives horizontal movement. There is no separate vertical gaze
input against which to verify a replacement.

[Maximum](maximum.nothing) tests the identity
`max(x, y) = −min(−x, −y)` using two inverse drive curves and a target
with a negative slope. In the preview all four tests, including a tie
and two negative inputs, reproduced the expected width. The curves clamp
outside their declared range. A shorter spelling for maximum would save
helper declarations but cannot recover missing gaze data. Keep these ten
keys until a shot with independent vertical gaze tests the relationship.
