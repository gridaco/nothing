# Character motion studies

A foot lands farther to the right. Does the knee bend to match? Does the
shoe still cast a shadow in the right place? These studies follow edits
like this from the authored keys to the rendered picture.

The [first eleven rig chapters](../../spec/README.md#character-and-rig-motion)
joined Level 1 together on 2026-12-14. They define the behavior readers
must reproduce. This report records the experiments, design choices and
remaining gaps. The [original study videos](https://github.com/gridaco/nothing/issues/195)
show earlier versions. Their draft labels and renderer limitations date
from that work.

[Edit the foot plant](#two-editable-scenes) · [Compare the shots](#what-changed-when-the-rig-replaced-baked-keys) · [Check the gaps](#decisions-and-remaining-gaps) · [Review the survey](#where-the-original-survey-stands)

The [follow-up studies](performance.md) repeat the wave and shadow edits,
direct two copies independently and redraw one corner of Arcade's face.
The [twelfth chapter](../../spec/performances.md) adds actions, saved
placement inputs, following and aiming. Portrait presets remain a recipe.

## Two editable scenes

| Scene | What to try | What it exercises |
| --- | --- | --- |
| [Wren](wren.nothing) · frames 0–287 | Watch the weight shift at frame 26, the folded arms at 56 and the wave at 206. | Shape keys, skinned paths, correctives, two-bone inverse kinematics (IK) and springs. The entire drawing is in the file. |
| [Arcade](README.md) · frames 0–95 | Compare frame 24 in the host and physics scenes with the same [inputs](host.args). Watch the hair after the turn stops. | Painted meshes, warps, draw order, pose changes, clips, parameters and spring outputs. The portrait has no skinned limbs or IK. |

Use these ranges at 24 fps to reproduce the shots. Both files contain
keys beyond the last displayed frame. Wren is an original character
traced from a generated concept, with additional drawn parts. Nothing
dedicates its rights in Wren’s drawing, film and rendered frames to the
public domain under [CC0 1.0](../../../runtime/LICENSES/CC0-1.0.txt). Both the
standalone preview and Nothing read the rigs directly. The preview embeds
[shared fonts](../../tools/ncf-preview/README.md#first-build) when built.
To see the foot plant, run these commands from the repository root.

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
cd ncf
cargo build --release --locked -p ncf-preview
target/release/ncf-preview rfcs/rig-primitives/wren.nothing --frame 26 --png -o plant.png
```

In a copy, find the group with `id="foot-L"`. In its `translate-x` track,
change the value at frame 26 from 42 to 72. Render that frame again.
The shoe moves right and the knee and trouser leg follow. The shadow
stays behind. Its position has a separate track. The smaller
[skinned leg case](../../conformance/ik/05-skin.expect) gives exact points
for a bend, a straight leg and a fold.

## What changed when the rig replaced baked keys

The first two films in [the comparison](https://github.com/gridaco/nothing/issues/195)
stored the results of a script as keys. Films 03–04 moved the face to
shape keys. Films 05–06 added bones and springs. For those four films a
converter still expanded the rig to keys before Nothing drew it.

The table counts bytes of scene text and all `key` elements in the
original 288-frame shots. The bust includes the call interface. Linked
assets are excluded. The supplied Wren scene keeps the full-body motion
and gives each key its own line, so its byte count differs.

| Shot | Baked | Face on shape keys | Rig with bones |
| --- | ---: | ---: | ---: |
| Bust · bytes | 2,354,961 | 460,431 | 390,585 |
| Bust · keys | 16,084 | 3,357 | 2,304 |
| Full body · bytes | 1,882,697 | 1,845,360 | 180,378 |
| Full body · keys | 9,806 | 8,735 | 1,035 |

Three edits explain the differences.

- **Delay a head turn by six frames.** With geometry-only targets, 44
  locations changed, 33 by hand. Allowing targets to move and fade parts
  reduced that to 12 locations, two by hand. The original script needed
  one edit and another bake. [Shape key decision](../../spec/shape-keys.md#design-evidence)
- **Move a foot plant.** IK solved the leg again. Heel lift still depended
  on step speed and fell short by up to 4.7° in the original edit trial.
  The two lifts, both shadow opacities and the far pupil account for 317
  baked keys on five tracks in Wren. A [drive](../../spec/correctives.md#outside-this-chapter)
  reads an angle or weight. Speed, translation, distance and a `max`
  combination remain open.
- **Delay the wave.** The springs and elbow corrections followed the new
  timing. Ten tracks had to move together. Leaving out one foreshortening
  control spoiled 39 frames. The [action study](acting/README.md) replaced all 63 timing
  edits with a single play start after preparing the gesture once.

Films 07–10 tried path animation, two cut-out performances and a
frame-by-frame fire effect. These used keyed shapes, drawing switches
or separate exposures. Films 11–14 baked a skeletal mesh, two painted
characters and a puppet controlled by pins. The two painted scenes alone
used 58,894 and 35,906 keys. Their characters differ from Arcade.
The pin experiment solved deformation outside the reader. Level 1 has
no puppet-pin solver.

## Decisions and remaining gaps

“Unverified” means the reviewed studies lacked a direct test. It leaves
the design question open. A workaround shows how one shot was made.

### Skeleton and timing

| Question | Result |
| --- | --- |
| How far can a leg reach? | **Decided.** [Two fixed lengths](../../spec/inverse-kinematics.md#solving-a-chain) preserve the drawn proportions. Wren's hem rose about three pixels where the script stretched the leg. Longer chains, poles, soft limits and stretch remain outside this solve. |
| How does a joint bend? | **Decided.** [Linear skinning](../../spec/skinning.md#outside-this-chapter) can pinch on large turns. Wren uses helper bones and angle corrections. Rotation-preserving blending was considered and left out. |
| Can a hand have its own bind pose? | **Decided.** A skin binds at [rest](../../spec/skinning.md#rest). The early painted rig had to place a raised hand there first. Wren uses shape keys to shorten an arm in projection. Its springs act on separate bones from the leg chains. |
| Can computed weights move bones? | **Decided.** Parameters and spring outputs can move groups early. Later drives and combinations cannot change transforms read by the rig. This prevents feedback in one pass. [Worked interaction](../../conformance/physics/05-coupled.expect) · [Refusals](../../conformance/correctives/10-target-refusals.expect) |
| Can a spring hang or hit a stop? | **Workaround.** Wren uses a helper to cancel half the tilt and another to limit a lock visually. A large reach reduces the effect of translation. Rest angles, rotation-only springs and physical stops remain [open](../../spec/springs.md#outside-this-chapter). |
| Does repeating a track restart a simulation? | **Decided.** [Track repeats](../../spec/animation.md#character-and-rig-motion) preserve swing. Resets are explicit. A moving outer placement does not drive the inner spring. A keyed source clock and a seamless loop of the whole rig remain separate problems. |

### Painted characters

The larger pilot tested the head, hair, body, clothing, three arm sets
and expression overlays. Its working scene contains 219 meshes, 55 warps
and 48 springs. The [six painted examples](README.md)
use a reduced portrait. They show how a brow crosses the bangs, how the
eye white clips a moving iris, and how one mouth switches directly to
another. The pilot used the same mechanisms for moving shadows and arm
changes. The full pilot and source footage are outside this collection.

| Question | Result |
| --- | --- |
| Can two controls share a drawing? | **Tested combination.** The pilot split horizontal and vertical turns into positive and negative weights. Four [products](../../conformance/correctives/05-combine.expect) corrected the corners of a 3 × 3 turn. Level 1 adds offsets and correctives. Arbitrary grids across two or three parameters remain open. |
| How does a folded mesh paint? | **Decided.** [Deformation and camera placement](../../spec/painted-meshes.md#evaluating-the-mesh) precede rasterization. At an overlap the [last covering triangle wins](../../conformance/painted-meshes/01-triangles.expect). Output sizing is a [renderer option](../../../runtime/docs/performance.md#measure-a-rig). |
| What drives hair and jewelry? | **Partly covered.** Weighted inputs and signed per-link [output scales](../../spec/physics.md#design-evidence) are supported. Head and body controls drive the bangs’ shared warp through a spring. Inputs read those weights in authored units. They never sample the deformed vertices. Automatic range normalization, gravity and wind are absent. A counter-turn keeps the pilot's charm upright. |
| What can a host set? | **Decided.** A [host](../../spec/parameters.md#the-host) can override a bounded keyed morph at sample time. The rest pose stays fixed. Bounds on spring outputs only clamp them. The authored weight gives the base, zero when omitted. A separate reset value is undefined. A static weight works without a track. An inverse can use a [drive curve](../../spec/correctives.md#the-drive-element). |
| Can expressions be mixed by name? | **Workaround.** The pilot keyed blush, tears, eye swaps and other overlays. Level 1 has no named preset mixer or additive host layer. Neither was tested here. The pose switch selects parts and fades them over time. |
| Can the background stay fixed? | **Workaround.** A second transform cancelled the camera move in the pilot. A screen-fixed layer remains open. |
| Can a target store only edited points? | **Observed cost.** All 595 point targets in the pilot repeat the complete mesh or lattice. [Sparse edits](../../spec/painted-meshes.md#outside-this-chapter) and relative in-betweens remain open. No sparse encoding was benchmarked in this pilot. |
| Can two meshes share an edge? | **Unverified.** The eyelash and corner were shaped to move together. The study found no comparison of a glue constraint against that workaround. |
| Can a mesh have its own multiply or screen tint? | **Unverified.** The pilot used painted overlays. [Pixel checks](../../conformance/painted-meshes/07-order-and-blend.expect) cover blending with the backdrop. Per-mesh color controls still need a separate trial. |

**Visual limits of the larger pilot.** Close inspection showed a pale
sliver near mouth closure, approximate outlines in some vowel blends, a
small offset during a smiling blink and a ripple under sliding hair clips.
The available checks cover selected poses and performances. A continuous
render of the latest 7,107-frame sweep remains unverified.

## Where the original survey stands

| Proposal | Evidence and scope |
| --- | --- |
| 1. Seeded noise | [Five passages](../artistic-strokes/precedents.md#five-passages-in-motion) needed repeatable variation. [Scatter](../../spec/brush-strokes.md#seeded-variation) varies size and angle per copy. A source of noise sampled by time and position for geometry or values remains open. |
| 2. Stepped time | **Measured need.** All five passages held drawings for several frames. One grew from 678 to 1,262 keys. Individual holds work. A [shared stepped clock](../../TODO.md#animation) remains open. |
| 3. Width along a plain stroke | **Studied separately.** [Width precedents](../artistic-strokes/precedents.md#width-along-a-piece) informed [brush profiles](../../spec/brush-strokes.md#width-along-a-piece). Plain strokes remain outside that rule. |
| 4. Shape keys | **Level 1.** [Turn and blink](../../docs/reference/morph.md) shows how to change one motion independently. |
| 5. Keyed time remapping | **Precedent only.** The [motion graphics survey](../../../docs/wg/research/motion-graphics/index.md#lottie) records time remapping. [Placements](../../spec/sequences.md#resolving-a-composition-at-time-t) play at unit rate from an offset. No NCF trial of a keyed remap was found in these studies. |
| 6. Bones and meshes | **Level 1.** Wren exercises the skeleton. Arcade exercises painted deformation. A [skinned mesh](../../conformance/painted-meshes/05-skinned.nothing) checks their intersection. |

The survey also asked how much motion can be expressed as relationships.
[Contour attachments](../../spec/attached-drawables.md), drives, products,
minimums and IK cover specific relationships. General expressions,
interactive state machines and live broadcasting are outside this work.

## What the playback checks establish

The preview and [Nothing](../../../runtime/docs/tests.md#character-and-rig-motion)
share the [motion evaluator](../../shared/motion/README.md) and paint
separately. The [conformance cases](../../conformance/README.md) use
hand-derived points, colors and errors. Matching renders alone would
miss a shared error. Mesh edges can differ between painters.

In separate M4 Pro runs, Nothing with Metal and GPU artwork took a median
8.08 ms per warm frame for Arcade at 960 × 920 and 79 ms for the full
pilot at 2520 × 2016. Both include readback and exclude PNG encoding.
The larger rig exceeded the 33.3 ms budget for 30 fps. A long jump from
frame 2053 to 3421 took 942 ms at 1260 × 1008. Independent workers still
replay spring history. [Measurement method](../../../runtime/docs/performance.md#measure-a-rig)

The [standalone tracker](../../../bin/face-track/README.md) supplied
recorded controls in a pilot trial. Live device capture and delivery to
a running player remain unverified. Interactive rig editing and picking
in Nothing remain [separate work](../../TODO.md#animation).
