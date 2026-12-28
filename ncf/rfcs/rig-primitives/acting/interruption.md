# Interrupting Wren’s second wave

[Wren](../wren.nothing) marches in place and waves at frames 80 and 184.
At frame 210, mid-wag, her right arm breaks away to tap a coral button.
The fist closes at 213, the button lights at 216 and the hand opens at
219. The wave keeps running underneath. At release, frame 222, its wag
is already at −12°. Delaying the interruption six frames moves contact
to 222 and release to 228, where the resumed wag is at 0°.

[The trial](interruption.py) gives the two waves a common full-body
camera and keys the return to folded arms between them. Both versions
place the same 12-frame reach over the second wave. Change the reach
play’s `begin` from `210f` to `216f` to move the arm, grip and light
together. The button stays in place.

- **Cut.** The reach replaces the arm immediately. The wave resumes at
  full strength when the play ends.
- **Fade.** Add `fade-in="4f" fade-out="4f"` to the play. Sample both
  gestures at the current instant. Over the first four frames increase
  the reach’s share linearly from zero to one. Reverse this over the
  last four. Held opacity keys switch the palm, fist and light as units.

## Evidence

| Reach begins | Contact | Peak step with cut | Peak step with fades |
| --- | --- | --- | --- |
| 210 | 216 | 183.52 | 67.29 |
| 216 | 222 | 176.18 | 55.27 |

Each step measures one frame of travel of the same local knuckle point
(690, 1000) in stage units before the camera, including entry and release.
Nothing placed that point 34.56 and 35.25 units from the center of the
37-unit button at the two contacts. Only local frames 0–3 and 9–11
differed between the cut and fade pictures. Shorter steps support offering
explicit fades. The [ratification decision](../review/README.md#approved-scope) keeps
cuts as the default and permits explicit fades.

The controls use ordinary scene keys. A separate pose sheet specifies
the six arm channels, and a bisection solver samples the original
wag and wrist curves. Fade controls key the result every quarter frame.
Between these samples their linear segments only approximate the blend.

- All four controls kept exactly one of five hand drawings visible at
  1,152 quarter-frame samples each.
- The preview matched all 60 control PNGs from one frame before each
  reach to one after release. Eight fresh seeks around the two hand
  switches also matched the fade controls.
- Nothing headless CPU matched 40 transform probes per version, including
  backward seeks. The foot and ponytail transforms stayed on the march
  clock in all 160 probes.

## Reproduce

From `ncf/`, with the [preview and native runners](README.md#reproduce)
built in release mode, generate the scenes and run both checks.
Omit the two binary options to generate only the scenes and check
the keyed controls.

```sh
python3 -B rfcs/rig-primitives/acting/interruption.py target/ratification/actions \
  --nothing ../runtime/target/release/examples/rig_cases --preview target/release/ncf-preview
```

Compare `cut.nothing` and `fade.nothing` at frames 209–223, then
`cut-late.nothing` and `fade-late.nothing` at 215–229. Each has a
matching `-control.nothing` file. `march.nothing` omits the interruption.
