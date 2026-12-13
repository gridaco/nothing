# Physics

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A [spring](springs.md) can write morphs instead of turning bones. Weighted inputs move and turn a chain of virtual pendulums. Each pendulum's swing, scaled, becomes a morph's weight. That morph's targets can then bend a warp, move a mesh's points, turn a group or set anything else a keyed morph sets. Hair sways when the head turns, though no bone moves.
[Painted meshes and warps](painted-meshes.md) · [Springs](springs.md) · [Parameters](parameters.md) · [Shape keys](shape-keys.md) · [Cases](../conformance/physics/)

## Hair that trails a turn

```xml
<group>
  <morph id="turn" min="-1" max="1"/>
  <morph id="lockL1"/>
  <morph id="lockL2"/>
  <spring morphs="lockL1 lockL2" frequency="1.4 2.2" damping="0.26" reach="70 60" scale="0.08">
    <input morph="turn" x="64"/>
  </spring>
  <warp x="99" y="123" width="50" height="228" columns="1" rows="3" points="…">
    <morph-target morph="lockL1" points="…"/>
    <morph-target morph="lockL2" points="…"/>
  </warp>
</group>
```

A unit of `turn` moves the chain's pivot 64 units right. When a host turns the head, the two links lag, swing and settle. `lockL1` sways the lock from its root and `lockL2` flicks its tip. Each unit of weight is 12.5° of swing.

| Change or sample | Expected result |
| --- | --- |
| `turn` steps from 0 to 1 | The first link swings as a bone spring's would under a parent that steps 64 right. |
| `turn` held | Nothing swings. |
| `scale="-0.08"` | The weights mirror. |
| An input with `angle="20"` | The chain turns with the input, and its links lag the turn as a bone under a turning parent would. |
| Keys on `lockL1` | Refused. A spring writes a morph with no weight of its own. |

## The spring that writes morphs

A `spring` with `morphs` instead of `bones` is a direct child of a `group`. It takes the [constants](springs.md#the-spring-element) of a bone spring, `frequency`, `damping`, `reach` and `resets`, with one value per link or one for all. Each link must meet the [frequency and stability limits](springs.md#limits).

| Attribute | Value |
| --- | --- |
| `morphs` | Required. One or more morph IDs, one per link, outermost first. Each is reached by the [walk targets use](shape-keys.md#reaching-a-morph) from the spring's group. Static. |
| `scale` | What multiplies each link's swing in degrees to give its weight. One value, or one per link. Any finite number. Defaults to 1. Static. |

A morph a spring writes has no keys, no `weight`, no drive and no combine, and only one spring writes it. A `min` and `max` on it clamp the written weight. A host cannot set it.

The spring holds one or more `<input>` children:

| Attribute | Value |
| --- | --- |
| `morph` | Required. A keyed morph, a [parameter](parameters.md) included, reached by the same walk. Not driven, combined or written by a spring. |
| `x` `y` | How far one unit of weight moves the first link's pivot, in the timeline's root units. Default 0. |
| `angle` | How far one unit of weight turns the first link, in degrees. Default 0. |

`scale` also applies to a spring that turns bones. Its swing is then σ · `scale` · φ.

## Evaluating

The spring steps on the [steps](springs.md#steps) of its timeline, from its starts, with the recurrence of a bone spring and ρ = 1. Only the inputs at each step differ.

- **First link.** P = Σ wᵢ (xᵢ, yᵢ) and θ = Σ wᵢ angleᵢ, converted to radians, with wᵢ each input's weight at the step's instant.
- **Link k > 1.** It hangs from the tip of link k − 1. θₖ = θₖ₋₁ + φₖ₋₁, and Pₖ = Pₖ₋₁ + reachₖ₋₁ · (−sin θₖ, cos θₖ), with φₖ₋₁ that link's swing at the same step.
- **Weight.** Link k's morph has weight `scale`ₖ · φₖ in degrees, blended between steps as a bone's swing is. At Base, and before 0, it is 0.

This is the bone spring's model for a chain whose links hang straight down from each other, each as long as its reach. A spring that writes morphs and a spring that turns such a chain of bones give the same angles.

Inputs are keyed weights, so a spring's morphs resolve with keyed weights at stage 1, before IK, bone springs and drives read any pose. Their targets may therefore set what a keyed morph's targets set: a warp's points, a mesh's points, a group's transform, a group that holds spring bones or is read by a drive. A drive or combine may read a written weight, under the limits of [correctives](correctives.md).

## What is reported

A strict reader refuses a document with any of these conditions. Report each at the `<` of the spring, or of the input for an input's condition. The constants are reported as for bone springs.

| Condition | Message |
| --- | --- |
| Both kinds | `a spring turns bones or writes morphs, not both` |
| Misplaced | `a spring that writes morphs is a direct child of a <group>` |
| Empty | `morphs must name one or more morphs` |
| Listed twice | `morph "lockL1" is listed twice` |
| Not reached | `no enclosing group declares a morph with id "lockL1"` |
| Output has its own weight | `morph "lockL1" has its own weight; a spring writes a morph with no keys, weight, drive or combine` |
| Written twice | `morph "lockL1" is already written by the spring at 6:5` |
| No input | `a spring that writes morphs has at least one <input>` |
| Input not keyed | `morph "lean" is driven, combined or written by a spring; an input reads a keyed weight` |
| Input across a sequence | `morph "head" is declared at 3:5, outside the sequence that holds this input` |
| Bad input value | `invalid x "far"; a finite number` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Make a part sway | A morph, its targets on the part, and a spring that writes it. |
| Feed the sway from a control | An `<input>` per control, with `x`, `y` or `angle`. |
| More swing, or mirrored | `scale`. |
| Slower, looser hair | Lower `frequency`, lower `damping`. |
| A longer strand | More morphs in `morphs`, each with its own targets. |

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| attribute | `spring` | `morphs` | The morphs the spring writes, one per link. |
| attribute | `spring` | `scale` | Weight, or added rotate, per degree of swing. |
| element | `spring` | `input` | A keyed weight that moves and turns the first link. |
| attribute | `input` | `morph` | The weight read. |
| attribute | `input` | `x` `y` `angle` | The move and turn per unit of weight. |

## Outside this chapter

1. **Normalised inputs and outputs.** Live2D maps each input parameter's range onto a normalised range and back. Here the inputs carry units per unit of weight, and `scale` maps degrees to weight. A range on a written morph clamps it.
2. **Weight-only drives that move rig groups.** A drive from keyed weights alone could resolve as early as a written weight. Correctives limit every driven morph to helper groups, and the [refusal case](../conformance/correctives/10-target-refusals.expect) checks that limit even for keyed inputs. This keeps a single evaluation order for all drives. A written morph or a parameter can move any group.
3. **Wind and gravity.** No constant force acts on a link.

## Design evidence

**Precedent.** Live2D Cubism's physics reads input parameters, each with an influence and a type (a move along X or Y, or an angle), swings one pendulum or a chain of them, and writes each output parameter from a pendulum's swing times a scale, with an option to reflect. The outputs are ordinary parameters, so keyforms on deformers and meshes turn the swing into motion. [Physics settings](https://docs.live2d.com/en/cubism-editor-manual/physical-operation-setting/)

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A spring writes morphs. | A new `physics` element. | The bone spring's steps, recurrence, resets and cache carry over unchanged. The same angles come out, so one model serves both. |
| Inputs are keyed weights. | Any weight. | The written weights then resolve before anything reads the pose. Their targets are free, which is the point: a swing that bends warps. |
| Units per unit of weight. | Live2D's normalisation. | Each input's effect is one number in the root's units. |
| `scale` signed. | A separate reflect flag. | One number mirrors and scales. |
| Later links hang from the tip. | Each link from its own input. | It is the bone chain's geometry, so the second link flicks after the first. |

**What ran.** The [step case](../conformance/physics/01-step.nothing) and the [chain case](../conformance/physics/02-chain.nothing) reproduce the angles of the springs cases 01 and 09 to 1e-6 through written weights. The [turn case](../conformance/physics/03-turn.nothing) matches an angle input against a bone under a turning parent. Another case holds the refusals. [Coupled motion](../conformance/physics/05-coupled.nothing) follows a spring output through a rig. The [example](../rfcs/rig-primitives/physics.nothing) bends each side lock's lattice from two written weights as a host turns the head.
