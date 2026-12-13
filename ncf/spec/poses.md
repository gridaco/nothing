# Poses

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A `pose` makes parts take turns showing. Each part is one or more groups. A keyed weight selects the part to show. When the selection changes, the new part fades in over a set time while the old one fades out under it. One arm set replaces another without passing through a third, whatever their numbers.
[Draw order](draw-order.md) · [Shape keys](shape-keys.md) · [Springs](springs.md) · [Cases](../conformance/poses/)

## Three arms, one at a time

```xml
<group>
  <morph id="arm">
    <animate attributeName="weight" fill="freeze">
      <key frame="0" value="0" ease="hold"/>
      <key frame="24" value="1" ease="hold"/>
      <key frame="48" value="2"/>
    </animate>
  </morph>
  <pose morph="arm" parts="a b,b-tip c" fade="0.5s"/>
  <group id="a">…</group>
  <group id="b">…</group>
  <group id="b-tip">…</group>
  <group id="c">…</group>
</group>
```

Weight 0 shows `a`, 1 shows `b` with `b-tip`, and 2 shows `c`. At frame 24 `b` starts to fade in. Over the next half second it reaches full opacity, and `a` falls to 0.

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | `a` alone. |
| Frame 30 | `b` and its tip at 0.508, `a` at 0.695. |
| Frame 36 | `b` and its tip alone. |
| Key the weight straight from 0 to 2 | `a` hands over to `c`. `b` never shows. |
| `fade="0s"` | Each switch is a cut at its step. |
| Name a driven morph | Refused. A pose reads a keyed weight. |

## The pose element

`<pose>` is a direct child of a `group`. It has no children, takes no track and takes no drawing slot. Other attributes follow the [host attribute rule](README.md#source-and-names).

| Attribute | Value |
| --- | --- |
| `morph` | Required. A keyed morph, reached by the [walk targets use](shape-keys.md#reaching-a-morph) from the pose's group. Its weight, rounded half up and kept within the parts, is the selected part, counted from 0. |
| `parts` | Required. Two or more parts separated by whitespace. A part is one or more group IDs joined by commas. |
| `fade` | How long a part takes to fade in, written as `begin` is: `12f` or `0.5s`. At least 0. Defaults to `0.5s`. Static. |

Each named group is a group of the pose's document on the pose's timeline: the same nearest enclosing inline sequence, or none. A group is named once, in at most one pose.

## Evaluating

A pose runs on the steps of [springs](springs.md#steps), h = 1/240 s of its timeline, from step 0. It reads the morph's weight at each step's instant. Let p be the selected part at step k, and o the opacities of the parts.

- **Step 0.** o_p = 1. Every other part is 0.
- **Step k > 0.** First the shown part rises: n = min(1, o_p + h / fade), or 1 when the fade is 0. Then every other part is held under a cap c: c = 1 − n, or 1 − 0.15 / (1 − n) when n (1 − n) > 0.15. A part above c drops to c. A part below it stays.
- **Between steps.** As for springs, the opacity blends linearly between the two steps around the instant. Before step 0 it is step 0's.
- **Base.** The part the authored weight selects shows at 1, the others at 0.

The cap holds the outgoing part up while the incoming one is faint, so the two together never let much of the background through. Seeking gives what playing gives. A cold seek replays about 240 steps a second, each reading one weight.

A part's opacity multiplies the sampled `opacity` of each of its groups. A group in a pose therefore [composites](draw-order.md#scopes-and-members): it is one unit of its draw-order scope.

## What is reported

A strict reader refuses a document with any of these conditions. Report each at the `<` of the pose.

| Condition | Message |
| --- | --- |
| Misplaced | `a pose is a direct child of a <group>` |
| Children | `a pose has no children`, at the child |
| No morph or parts | `missing required attribute morph` · `missing required attribute parts` |
| Morph not reached | As for a target: `no enclosing group declares a morph with id "arm"` |
| Spring output | `morph "out" is written by a spring; a pose reads a keyed weight` |
| Driven or combined morph | `morph "arm" is driven or combined; a pose reads a keyed weight` |
| One part | `a pose names at least two parts` |
| Empty name | `a part is one or more group IDs joined by commas` |
| Group listed twice | `group "a" is listed twice` |
| Unknown or not a group | `no group has id "a"` · `"a" names a <morph>, not a <group>` |
| Across a sequence | `group "a" is declared at 3:5, across a sequence boundary` |
| Group in two poses | `group "a" is already in the pose at 4:5` |
| Bad fade | `invalid fade "soon"; a fade is an integer frame count with f or exact seconds with s, at least 0` |
| Spatial trial | `a pose cannot be inside a <plane>` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Switch parts at a time | A held key on the weight. |
| Slow a switch | `fade`. |
| Add a part | Its group's ID in `parts`, and a weight that selects it. |
| Keep a sleeve in another place in the stack | List the sleeve's group with its arm, joined by a comma, and give each group its own `order`. |

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| element | `group` | `pose` | Parts that take turns showing. |
| attribute | `pose` | `morph` | The keyed weight that selects a part. |
| attribute | `pose` | `parts` | The parts, each one or more group IDs. |
| attribute | `pose` | `fade` | How long a part takes to fade in. |

## Outside this chapter

1. **Resets.** A pose runs from 0. A cut that should switch at once needs a `fade` of 0, or a reset like a spring's.
2. **Selection by a driven weight.** A pose reads a keyed weight, which a host may set. A drive would make the selection follow a joint.
3. **Linked parts' own opacity.** Every group of a part takes the same opacity. Live2D links child parts the same way.

## Design evidence

**Precedent.** Live2D Cubism's pose groups parts so that one shows at a time. A motion sets the parts' visibility in steps, and the pose fades the change over 0.5 s by default. Each update the visible part rises by the elapsed time over the fade. Each other part is capped by a rule that keeps the background from showing through, with a threshold of 0.15. Linked parts follow their part's opacity. [Pose (SDK)](https://docs.live2d.com/en/cubism-sdk-manual/pose/) · [Pose settings](https://docs.live2d.com/en/cubism-editor-manual/pose-setting/)

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| One weight selects the part. | One visibility weight per part, as in Live2D. | A host or a key sets one number. The rounding makes any value select one part. |
| Fade by time, on the springs' steps. | Fade by the weight passing through values. | A switch from the first part to the third never shows the second. The step makes seeking equal playing. |
| Live2D's cap, with its 0.15. | A plain cross-fade. | A plain cross-fade lets the background show through by up to a quarter at its middle. Live2D's rule is what Live2D rigs are tuned for. |
| A part's groups composite. | Multiply the opacity into each drawable, as Live2D does. | Group opacity composites once in Level 1, so parts of one arm do not show double where they overlap. A sleeve kept elsewhere in the stack is its own group of the part. |
| A part is one or more groups. | A wrapper group per part. | A part's groups can sit in different branches and at different orders. |

**What ran.** The [case](../conformance/poses/01-fade.nothing) checks three parts by pixels across two switches, a cut and two refusals, with colours derived from the rule. [Interrupted fades](../conformance/poses/02-interrupted.nothing) covers switching mid-fade. The [plane case](../conformance/poses/03-plane-refusal.expect) checks the spatial trial boundary. The [example](../rfcs/rig-primitives/poses.nothing) switches three mouths on the turning head.
