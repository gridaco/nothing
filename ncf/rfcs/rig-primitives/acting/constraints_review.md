# Review Wren’s contact and aim

Run the [generator](constraints_review.py) from `ncf/` with Python 3.9 or
newer. For `--check`, use release builds of [the preview](../../../tools/ncf-preview/README.md#first-build)
and [native `rig_cases`](../../../../runtime/docs/tests.md#character-and-rig-motion).
Omit the flag to write only the scenes. The default destination is
`target/ratification/helpers/`. Use `--out` to choose another directory.

```sh
python3 -B rfcs/rig-primitives/acting/constraints_review.py --check
target/release/ncf-preview target/ratification/helpers/cup.nothing --frame 241 --png -o target/release-pose.png
```

Play at 24 fps. The frame ranges include both endpoints.

| Scenes | Frames | What to look for |
| --- | --- | --- |
| `cup`, `cup-miss` | 184–248 | The handle meets the finger at 192. The cup stays upright as the wrist turns. At 241 the cup rests on the right stand. The missed release jumps 64 drawing units left. |
| `foot`, `foot-stale` | 12–60 | At 26 the left shoe moves 30 units farther right. Its shadow should move with it and stay on the floor. The old shadow lags until 42. |
| `aim`, `aim-mirror` | 196–240 | Follow the arrow from the moving wrist to the red ball. At 217 the balls are at (568, 101) and (248, 101) to the nearest pixel. |
| `pointer` | 0–95 | At 0 the pointers ignore their targets. At 8 they face down, halfway through the positive half-turn. At 48 the balls cross the pivots and the pointers take their authored, inward poses. At 94 the mix returns to zero. |

The [prop study](props.py) supplies the grip and contact frames. The
[shadow study](corrections/follow.py) supplies the edited shoe and a
reference with two matching tracks. The close-up uses stronger contrast
on the moving shadow in all three copies. The reflected rig reverses
the signed [angle curves](../../../spec/correctives.md#world-angle)
so the elbow and knee keep their original corrections.

Nothing checks all 204 Wren poses and both pointers over 96 frames plus two
backward seeks. Invisible markers in temporary copies expose the joint
maps and corrective weights. The check constructs the left knee from
the two bone lengths, hip and target. A separate horizontal follower
under a rotated parent takes half the solved tip’s displacement. The
visible shadow follows the shoe pivot. At sampled frames both painters
check the cup, ball and shadow, including the missed contacts. These
checks do not model collisions or automatic grip offsets.

**Camera crop.** In a copy of `foot.nothing`, set camera `zoom="1.36"`
and `center-y="927"`. At frame 26 both readers now paint the shoe at
(304, 342). The preview previously lost it when nested pass-through
groups extended far beyond the crop. The [two-rectangle regression
test](../../../tools/ncf-preview/src/render.rs) reproduces the problem
without a rig. The fix skips redundant isolation on opaque pass-through
groups. Deeply nested translucent groups can still clip in the SVG rasterizer.
