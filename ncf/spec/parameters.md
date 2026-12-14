# Parameters

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A parameter is a morph that accepts input from a host or a [saved performance](performances.md#saved-performances). Its range clamps the weight that targets, drives, poses and springs read.
[Shape keys](shape-keys.md) · [Correctives](correctives.md) · [Poses](poses.md) · [Cases](../conformance/parameters/)

## A head a host turns

```xml
<group>
  <morph id="turn" min="-1" max="1"/>
  <morph id="look" min="-1" max="1"/>
  <morph id="mouth" min="0" max="2"/>
  <pose morph="mouth" parts="smile open o" fade="0.1s"/>
</group>
```

These three controls start at 0 without input. A host that sends `turn` 1 turns the head. A host that sends `mouth` 2 switches to the third mouth.

| Change or sample | Expected result |
| --- | --- |
| A key at 2 on a parameter with max 1 | The weight is 1. |
| The host sets `turn` to 0.5 | The weight is 0.5 at every instant, whatever the keys say. |
| The host sets −3 | The weight is −1. |
| The host stops setting it | The saved value, if any, or the source weight applies again. |
| `min="1" max="-1"` | Refused. |

## The range

A `morph` is a parameter when it declares both `min` and `max` and no `drive`, `combine` or spring supplies its weight. **Keyframes are optional.** On a [spring output](physics.md) the same bounds clamp the result without accepting input.

| Attribute | Value |
| --- | --- |
| `min` | The lowest weight. A finite number. Static. |
| `max` | The highest weight. A finite number greater than `min`. Static. |

An authored `weight` lies within the range. At a timed sample use the host value if supplied, then the
[placement's saved input](performances.md#saved-performances) if present,
otherwise the source track or its base `weight` (0 if omitted). Clamp the selected value to [`min`, `max`].

## The host

A skin binds to the authored [rest pose](skinning.md#rest). Host and saved values affect timed samples and leave that binding unchanged.

A host addresses a parameter by its morph's `id`. It supplies the value as a function of the timeline's time. A value it sets replaces the weight at every instant it covers, a [spring](springs.md)'s or a [pose](poses.md)'s earlier steps included. A host that sends one value per frame decides the value between frames.

A host may set only parameters. A host value for any other morph, or for an ID the document does not declare, is an error of the host, not of the document.

The standalone preview takes host values on its command line:

```sh
ncf-preview head.nothing --set turn=0.5 --frame 12 --png -o head.png
ncf-preview head.nothing --set turn=0@0f,1@20f,-1@56f --frames 0..95 --png -o -
```

`ID=VALUE` holds one value at every instant. `ID=VALUE@TIME,…` lists values at instants, written as `begin` is, in increasing order. The value is linear between them and held before the first and after the last.

## What is reported

A strict reader refuses a document with any of these conditions. Report each at the `<` of the morph.

| Condition | Message |
| --- | --- |
| One bound | `a parameter declares both min and max` |
| Bad bound | `invalid min "low"; a bound is a finite number` |
| Empty range | `min must be less than max` |
| Driven or combined | `a driven or combined morph is not a parameter` |
| Weight outside | `weight 3 is outside min -1 and max 1` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Offer a control to a host | `min` and `max` on the morph. |
| Animate it without a host | Keys on its weight, as for any morph. |
| Direct a copy | Give its placement a `performance` with a saved parameter value or track. |
| Narrow it | A smaller range. Keys, saved values and host values beyond it clamp. |

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| attribute | `morph` | `min` `max` | The parameter's range. |

## Outside this chapter

1. **A default.** A Live2D parameter has a default between its bounds. Here the base is the authored `weight`, 0 when absent.
2. **Blending host and keys.** A host value replaces the keys. Adding a host's offset to a keyed motion, as Live2D motions can, is not defined.
3. **Parameter groups and display names.** These belong to an editor or a host's manifest.

## Design evidence

**Precedent.** A Live2D model's parameters have an ID, a minimum, a default and a maximum. Every keyform, deformer, physics input and pose reads parameters. An application, such as a face tracker, sets them each frame. [Parameters](https://docs.live2d.com/en/cubism-editor-manual/parameter/)

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A parameter is a morph with a range. | A new `parameter` element. | A morph already is a named weight that targets, drives and poses read. The range marks it as offered to a host. |
| Only parameters take host values. | Any morph. | The document states its controls. A host cannot reach a weight the rig computes. |
| A host value replaces the keys. | Added to them. | A tracked face is the whole value. Live2D's SDK can set a value or add to it; setting is the common case. |
| Ranges clamp keys and host values. | Clamp host values only. | One weight, one rule. Live2D clamps parameter values to their range. |
| The host's history counts for springs and poses. | Only the current value. | Seeking then gives what playing gives, as for keys. |

**What ran.** The [case](../conformance/parameters/01-host.nothing) checks keys clamped by the range, a held host value, a clamped host value, a host track and three refusals. Its samples pass `--set` with the runner's `args:` line. [Rest and drive](../conformance/parameters/02-rest-and-drive.nothing) follows a parameter into a corrective. The [example](../rfcs/rig-primitives/host.nothing) shows draw order, poses and clips on one head. Its controls are parameters with no keys, set from [host.args](../rfcs/rig-primitives/host.args) as a face tracker would set them.
