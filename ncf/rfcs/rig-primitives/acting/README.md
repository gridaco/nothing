# Delaying Wren’s wave

Keep the foot plant at frame 26, the folded arms at 56 and the blink at
189–190. Delay only the wave by six frames at 24 fps. Compare frame 210 in
the two versions. The open palm should become a curled hand while the head
and shirt keep moving on their original clock.

This is an authoring experiment with [Wren](../wren.nothing). The
[original study](../studies.md#what-changed-when-the-rig-replaced-baked-keys)
found that missing one foreshortening control spoiled 39 frames.
The [timing sheet](reference.txt) specifies this edit independently of the
two proposed representations. The [trial](trial.py) produces editable copies
and a unified diff in a separate directory. A second agent received only the
original scene and the edit brief. Its 63 changed time addresses matched
the reference file byte for byte. It identified the boundary between the
folded-arm release and the right arm’s anticipation as the ambiguous edit.
A [separate study](corrections/README.md)
examines the five baked tracks for heel lift, shadows and gaze.

## Three ways to edit the shot

| Representation | Setup | Next delay | Second wave |
| --- | --- | --- | --- |
| Existing tracks | 1,035 keys in the shot | Change 63 addresses on ten tracks | Copy the gesture keys and fit them to the existing tracks |
| Shared offset | Mark the same 63 keys with `segment="wave"` | Change `offset="0f"` to `offset="6f"` | The offset moves the original keys. Another occurrence needs another set. |
| Named action | Ten local tracks share one action. Six initial keys bring the shot to 1,041. | Change one `begin` | Add one `play`. Editing a shared key changes both uses. |

The offset preserves the original track structure and expands to the
hand edit byte for byte. It works for a single delay as long as the moved
keys remain in order. For reuse, the action is preferable. The curves stay
beside their properties, including the five owners with no ID. The sleeve
still binds to the shirt, upper arm and cuff helpers in one coordinate space.
A [sequence](../../../spec/sequences.md) around the arm would separate the
bones from the skinned sleeve.

The action version moves keys in frames 184 through 256 inclusive to a local
clock. Earlier keys, including fractional times, and the final anchors at
287–292 remain on the original tracks. Hold the last earlier pose until
the action takes over. Restate each missing initial pose so a second wave
can start after the first has lowered the hand. The two wag tracks already
begin and end at zero and keep their own three repeats.

```diff
- <action id="wave" dur="72f"><play begin="184f" fill="freeze"/></action>
+ <action id="wave" dur="72f"><play begin="190f" fill="freeze"/></action>
```

The hand drawings switch on held opacity keys. Fist gives way to curl at
195, wave at 211, curl at 241 and relaxed at 245. Only one is visible at
once. At 212 the upper arm reaches −36.963° and `near-R` reaches 0.2649.
The forearm reaches 262.83° at 214. The wrist lags by −6° at 215. At 216
the hand reaches 6° and the first wag reaches 12°. The second and third
wags begin at 222 and 230.

## What the trials show

- **Timing.** The ordinary-track expansions match the original and the
  hand edit at 585 half-frame instants per version, through frame 292.
  The check compares held values or the exact segment endpoints, easing
  and interpolation fraction for all ten tracks and the untouched hip hand.
- **Pictures.** In the standalone preview, the action and its reference
  produced identical PNGs at all 81 frames from 183 through 263, both
  before and after the edit. Comparing the two performances changed 70
  pictures, frames 185–254. The camera moves in during recovery, so the
  local checks also cover the hand after it leaves the picture.
- **Native samples.** Nothing matched the edited reference at 22 probes of
  the hand, sleeve outline, ponytail and foot, including a backward seek.
  The CPU painter also checked two interior pixel blocks at frame 210.
- **Reuse.** The march adds alternating foot lifts and a fixed full-body
  view. A double-speed wave starts at 80. Moving the second play from 184
  to 190 moves its wrist peak from 212 to 218 and leaves the first peak at
  94. Changing one local key at frame 28 from 6° to 9° changes both
  pictures. Plays replace values directly. The first can cut into the
  preceding arm pose. A [separate comparison](interruption.md) established
  optional fades with a cut by default. Additive mixing remains open. The [overlap case](../../../conformance/performances/01-actions.expect)
  checks priority, release and repeat boundaries separately.
- **Two performers.** In `duet.nothing`, two placements of `action.nothing`
  start together. Only the right placement sets
  `<performance inputs="wave.delay=6f"/>` in the
  [performance case](../../../conformance/performances/02-pair.nothing).
  At frame 210 both readers show an open hand on the left and a curl on
  the right. The other movements keep their timing. The reference pair
  uses two separate files. Nothing reads a wrist peak of 6° at 212 on the left
  and 218 on the right. One edit to the shared key raises both to 9°.
  The preview matched the reference pair at both peaks before and after
  the wrist edit.
- **Dynamics.** Wren’s five springs move hair and earrings. They have no
  arm input. In a separate [pendulum](../../../conformance/physics/01-step.expect),
  delaying the input from frame 1 to 7 gives 0°, 28.6478898° and
  19.4687037° at frames 6, 7 and 8. Fresh preview seeks match the expected
  angles. All 81 samples from step 0 through 80 agree within 0.000001°
  with a separate integration at 240 Hz.

## Carry a cup and point at a ball

The [prop trial](props.py) keeps both arm chains. In one copy of Wren
the curled hand picks up a cup at 192 and sets it down at 241. The
receiving group stays on the stage. Its [follow](../performance.md#follow-or-aim)
mix rises from zero to one at pickup and returns to zero at release.
The handle coincides with the finger marker at both instants. Move the
second table or retime the hand and the author must match the release
pose again. No offset is captured automatically.

In a second copy, an arrow on the wrist aims its local x axis at a ball.
Moving the ball's middle x key at 217 changes the arrow's direction while
leaving the hand, arm and shirt intact. Aiming the forearm directly would
change an input to the elbow corrective. The reader refuses that feedback.

The native probe checks the cup's position and upright orientation on
65 frames, including both contacts. The vector from the arrow base to
its tip stays parallel to and points toward the ball across all 30 frames
of its motion. The paired shot starts at Wren's frame 184. From `ncf/`,
use a fresh output path.

```sh
python3 -B rfcs/rig-primitives/acting/props.py target/wren-props \
  --nothing ../runtime/target/debug/examples/rig_cases
target/release/ncf-preview target/wren-props/props.nothing --frame 30 --png -o target/props.png
```

## Reproduce

Use Python 3.9 or later. From `ncf/`, use a new output directory for each
run. The first command needs only the [original scene](../wren.nothing),
the [pendulum scene](../../../conformance/physics/01-step.nothing) and
the scripts in this folder.

```sh
out=$(mktemp -d)
python3 -B rfcs/rig-primitives/acting/trial.py "$out"
```

For the [render checks](render.py), build the
[release preview](../../../tools/ncf-preview/README.md#first-build) and
[native CPU case runner](../../../../runtime/docs/tests.md#character-and-rig-motion)
with [Level 1 performances](../../../spec/performances.md). Omit `--full` for four selected wave frames.
Each binary is optional.

```sh
out=$(mktemp -d)
python3 -B rfcs/rig-primitives/acting/trial.py "$out" \
  --preview target/release/ncf-preview --full \
  --nothing ../runtime/target/debug/examples/rig_cases
```

Compare `original.nothing`, `reference.nothing` and `reference.diff`.
The offset experiment is stored in `offset.xml` and `offset-late.xml`.
Only their expansion uses current property syntax. Compare `action.nothing`
and `delayed.nothing` to review the single edit. `expanded.nothing` is
the delayed action expressed with ordinary tracks. The expander covers
the frozen plays used here. It has no general loop or release support.
A sampled SVG preserves the pose at that instant and loses the shared
timing relationship.
