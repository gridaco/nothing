# Character performances

**Level 1.** Ratified on 2026-12-14. [Character and rig motion](README.md#character-and-rig-motion) · [Decision and visual evidence](../rfcs/rig-primitives/review/README.md) · [Cases](../conformance/performances/)

A character can repeat a gesture while the rest of the scene keeps
moving. Two placements can direct that character differently. A drawing
can follow or point at a moving joint without changing the joint itself.

## Actions

A scene with a `frame-rate` may name a set of [property tracks](animation.md)
and play them together. Keep each `animate` on the element that owns its
property. One `action` directly under the scene supplies the clock for all
tracks that name it. It takes no drawing or audio slot.

```xml
<scene width="144" height="64" frame-rate="24">
  <action id="wave" dur="8f">
    <play begin="4f"/>
    <play begin="2/3s" rate="2" repeatCount="2" fill="freeze"/>
  </action>
  <group>
    <animate action="wave" attributeName="translate-x" fill="freeze">
      <key frame="0" value="40" ease="linear"/>
      <key frame="8" value="120"/>
    </animate>
    <shape>
      <path d="M0 8 L12 8 L12 20 L0 20 Z"/>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>
```

At frames 4, 6 and 12 the bar starts at x = 40, 60 and 0 respectively.
The faster play starts at 16, repeats at 20 and holds x = 120 from 24.
Move the first `begin` to `10f` and only that occurrence moves.
[Overlapping tracks](../conformance/performances/01-actions.expect) · [Play a bird’s hop twice](../docs/reference/play.md)

### Declaration and binding

An action requires a case-sensitive `id` unique among actions in its
document. Use one or more ASCII letters, digits, underscores or hyphens.
Action names have their own scope. Supply a positive `dur` and one or
more empty `play` children. Express duration, start and fade lengths as
integer frames with `f` or [exact seconds](sequences.md#sequence) with
`s`. The enclosing scene supplies the authored rate.

| On `play` | Meaning |
| --- | --- |
| `begin` | Required start on the scene clock. |
| `rate` | Positive integer or ratio of positive integers. Default 1. |
| `repeatCount` | Positive integer number of complete passes. Default 1. |
| `fill` | `remove` by default, or `freeze`. |
| `fade-in` and `fade-out` | Nonnegative lengths on the scene clock. Both default to zero. |

An unqualified `action` on `animate` selects the named declaration
anywhere in the same document, subject to [compatibility](#compatibility).
The track must belong to a `group`, `shape`, `morph`, `mesh`, `warp`,
`ik`, `follow` or `aim` on the scene's 2D timeline. The property's ordinary
keyability and base rules apply. An inline sequence's content has its own
clock, including an IK directly inside it. Actions cannot bind across
that boundary, cross a source reference, animate a camera, change sound
or change the timing of a placement.

### Local time

For each play let B be its start including any placement delay, D the
action duration, R its rate and N its repeat count. Use exact rational
time for addresses and comparisons.

1. The active interval is `[B, E)` with `E = B + N × D / R`. Before B the
   play contributes nothing. During the interval, use local time
   `q = ((t − B) × R) mod D`. Every pass starts at local zero.
2. At and after E, `remove` releases the play. With `freeze` use `q = D`.
3. Evaluate each bound track at q under its own [repeat and fill rules](animation.md#evaluation).
   Its first and last local keys F and L and its own repeat count M
   must satisfy `0 ≤ F < L` and `F + M × (L − F) ≤ D`.
   A released track contributes nothing even in a frozen play. To keep
   the final key of a track ending at D, freeze both track and play.
4. A track bound to an action has no independent occurrence on the
   scene clock. All plays and ordinary tracks keep advancing underneath
   a higher-priority contribution. Base ignores every timed occurrence.

An action changes only track sampling. At every history step of a
[spring](springs.md#spring-history) or [pose](poses.md), read the values
at that step's scene time. Plays, repeats, fades and releases do not
restart the simulation. When inferring an animation end from tracks, a
bound track contributes the latest play end of its action. A source's
placement still has its own explicit duration.

### Priority and transitions

Order the active and frozen contributions to one property by increasing
first activation time. For an ordinary track this is its first key time.
For each play of a bound track it is `B + F / R`. Repeats keep this
priority. Break ties by the order of the tracks on the owner, then by
the order of plays for the same track. Later contributions apply last.

Start with the property's authored value or default. Each contribution
normally replaces the result so far. On release, the lower contributions
are already at the requested instant. No transition occurs unless the
author supplies one.

For an entry length I and an exit length O, require `I + O ≤ E − B`.
A frozen play requires O = 0. Apply a single envelope across all repeats,
including time before a late first key. For a contributing track use
the following influence w.

| Interval | Influence |
| --- | --- |
| I positive and t before B + I | `(t − B) / I` |
| O positive and t after E − O | `(E − t) / O` |
| Otherwise | 1 |

Apply that influence to `translate-x`, `translate-y`, `pivot-x`,
`pivot-y`, `scale-x`, `scale-y`, `skew-x`, `rotate`, `x`, `y`, `weight`
and `mix`. For `opacity` apply it only if the track has at least one
linear or spline segment. With lower value A and current sample C, the
new result is `A + w × (C − A)`. Use numeric degrees for a rotation.
At zero influence keep A. Held-only opacity and all remaining properties
replace immediately, even at the first instant of a fade. This lets a
closed fist replace an open hand without showing both drawings.

In the [interruption case](../conformance/performances/04-interruption.nothing),
a track at x = 60 plays over x = t at frame t. At frame 6 the influence
is ½ and the result is 33. At frame 14 the influence is again ½ and the
result is 37. At frame 16 the lower track is at 16.

## Saved performances

A `sequence` referencing a `.nothing` source may contain one empty
`performance` child. Its required `inputs` attribute records the controls
for that placement. It is invalid on inline content, audio or footage.

**Make both birds hop together.** Save this scene as `pair.nothing` beside
[bird-hop.nothing](../docs/media/bird-pair/bird-hop.nothing).

```xml
<scene width="416" height="216" frame-rate="24">
  <sequence href="bird-hop.nothing" begin="0f" dur="48f" source-start="0s"/>
  <sequence href="bird-hop.nothing" begin="0f" dur="48f" source-start="0s" translate-x="208">
    <performance inputs="hop.delay=6f blink=1"/>
  </sequence>
</scene>
```

At [frame 8](../docs/media/bird-pair/8.webp) the left bird has risen 56
units. The right bird is only two frames into its hop and has risen 14.
Change `hop.delay=6f` to `hop.delay=0f` on the second placement. Both now
rise 56 units by frame 8. The left bird is unchanged and the right bird
keeps its eye closed. [Performance reference](../docs/reference/performance.md)

Supply one or more whitespace-separated assignments. An assignment
contains no whitespace. Resolve each name in the immediately referenced
source. Frame units use that source's rate. A rate is required for frame
addresses. The enclosing placement's `begin`, `dur` and `source-start`
retain their [usual meaning](sequences.md#resolving-a-composition-at-time-t).

- `ID=VALUE` holds a finite scalar throughout. `ID=VALUE@TIME,…` records
  one or more values at strictly increasing instants. Use the [parameter
  input grammar](parameters.md#the-host). Interpolate linearly, hold the
  two ends, then clamp to the parameter's range. Use a [parameter](parameters.md#the-range)
  with both `min` and `max` and no drive, combine or spring supplying its
  weight. Keyframes are optional.
- `ID.delay=TIME` shifts every play of the named action by one nonnegative
  source time. It changes neither the keys nor the duration of the
  placement. It is available only as a saved input. A parameter and an
  action may use the same ID.
- Reject an unknown control, a repeated assignment to the same control
  or delay, an invalid value, or an invalid time. Validate each assignment
  even when a host supplies an override.

At each timed sample, a matching host assignment wins over the saved
parameter track, which wins over the authored weight and its keys.
This selects a whole channel. At Base use the authored pose. Evaluate
the complete source history with the same inputs, including steps
before the source in-point. A direct seek to the same time must give
the same result as playback. Two placements sharing a file and time
can have different histories even when their current values agree.

In the [spring case](../conformance/performances/02-pair.nothing), both
placements start together. The second step excites its spring six frames
later. The [ordinary marker](../conformance/performances/02-pair.expect)
advances seven units on both sides by frame 7.

Saved inputs apply to one reference only. They do not propagate to a
nested reference. Host assignments remain available to matching parameters
in nested sources. Each nested placement resolves its own saved inputs.
Preserve unrelated host attributes when editing a take.

## Drawing helpers

Put at most one `follow` or `aim` directly on a receiving group. Set
`target` to a [group ID](skinning.md#group-ids) on the same timeline.
Both helpers accept `mix`, a scalar in [0, 1] with default 1. Their only
children are optional `animate` tracks on `mix`. Each key value must also
be in [0, 1]. Clamp the sampled mix to that range.
The target, axis and choice of helper are static.

Resolve the target's final pivot after tracks, morphs, IK, springs and
correctives, before [skinning](skinning.md#order) and the camera. Use
the root of the current timeline, before placement if inside an inline
sequence. At Base solve with the Base transforms and static mix before
binding skins. A zero mix leaves the receiver unchanged and skips the
geometric solve. Structural checks still apply.

A receiving group may carry art or serve as a skin bone. It cannot
itself be read by a drive, IK chain or spring, or move a group they read
through an ancestor on the timeline. Neither the target nor any of its
ancestors on this timeline may receive a helper constraint. The receiver's
ancestors on this timeline may not receive one either. This excludes
self-reference, a target under the receiver, indirect chains and cycles.
Both endpoints must be ordinary 2D groups outside shapes, warps and
planes, with no locator on the path to the root of their timeline.

Let P map the receiver's parent to the timeline root. Let H be the
receiver's pivot plus its translation in parent space before the solve.
Let T be the target pivot in root space. A nonzero mix requires an
invertible P. Reject a nonfinite result at the helper.

## Following

`<follow target="ankle" axis="x"/>` copies the target's horizontal pivot
position. Choose `x`, `y` or the default `xy`.

1. Compute the displacement `T − P(H)`. Set the components on the
   unselected root axes to zero.
2. Transform this vector by the inverse linear part of P. Multiply it
   by `mix` and add the result to the receiver's local translation.
   Leave every other component alone.

A rotated parent can require changes on both local axes to follow just
one root axis. Place any offset in the child art. To pick up or release
a prop, key the mix. The author must match the two poses at contact.
There is no automatic offset capture or change of parent.

## Aiming

`<aim target="ball"/>` turns the receiver's local positive x axis toward
the target. A nonzero mix requires a nonzero receiver `scale-x`.

1. Compute `v = inverse(P)(T) − H`. If its length is at most 1e−10
   parent units, keep the current rotation.
2. Otherwise use `atan2(v.y, v.x)` in degrees. Add 180° for a negative
   receiver `scale-x`. Subtract the receiver's current rotation and
   [wrap the difference](correctives.md#drive-by-an-angle) to (−180°, 180°],
   choosing +180° at the seam.
3. Add `mix` times that difference to the current rotation. The parent
   map already accounts for reflection. Leave translation, pivot, scale
   and skew unchanged.

The [helper case](../conformance/performances/03-helpers.expect) checks
both axes, a reflected parent, a partial turn, coincidence and release.
[Follow the ball](../docs/reference/follow.md) · [Aim the pointer](../docs/reference/aim.md)

## Compatibility

`action`, `play`, `follow` and `aim` elements activate [rig syntax](README.md#rig-syntax-and-host-attributes).
`performance` alone leaves the enclosing document's rig vocabulary
unchanged. The new attribute spellings `inputs`, `rate`, `fade-in`,
`fade-out`, `axis` and `action` remain opaque on pre-existing owners, with one exception. A bare
`action` attribute on `animate` stays opaque until the scene declares
an action, including in earlier rigs. Qualify conflicting host labels
before introducing a declaration. Namespaced attributes stay opaque.

The five new elements accept only the unqualified attributes defined
for them, together with namespaced metadata. An older strict reader
reports an unsupported element at its source. The [earlier experiment](../rfcs/rig-primitives/performers/README.md#migrate-the-earlier-trial)
used a namespaced attribute. It has no Level 1 effect.

## Diagnostics and editing

Report invalid declarations at the action or play, a missing action
or overflowing local interval at the track, a bad saved assignment
at its placement or performance, and an invalid dependency or failed
solve at the helper. Identify sampling failures at the requested time.
Apply the [document diagnostic rules](README.md#diagnostics-and-evidence).

| Intended edit | Change |
| --- | --- |
| Retime one occurrence | Its `play` start, rate or transition lengths. |
| Change every occurrence | The local key on its property owner. |
| Direct one copy | Its `performance` input list. |
| Change contact or turn | The receiver's `mix` keys, or the target's authored movement. |

A sampled picture carries the visible result. Keep the XML and its
referenced sources to retain the clocks, control tracks and relationships.
Cross-rig action libraries, additive layers, automatic parent switching,
live capture and interactive editor workflows remain outside this chapter.
