# Correctives

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A morph's weight can follow the rig instead of its own keys. A `drive` inside a morph reads the angle between two groups, or another morph's weight, and maps it through a curve. A `combine` multiplies several weights or takes the smallest. The weight then blends the morph's targets as any weight does. A corrective is drawn once, on the art at rest, and follows the joint with no keys of its own.
[Shape keys](shape-keys.md) · [Skinning](skinning.md) · [Cases](../conformance/correctives/) · [Guide entry](../llms.txt)

The chapter adds two elements, `drive` and `combine`. A morph that holds a drive is *driven*, and one that holds a combine is *combined*. Every other morph is *keyed*: its weight is its `weight` attribute and its tracks.

## An elbow that keeps its corner

```xml
<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
  <group id="upper">
    <group id="fore" pivot-x="100" pivot-y="30">
      <animate attributeName="rotate" fill="freeze">
        <key frame="0" value="0" ease="hold"/>
        <key frame="1" value="45" ease="hold"/>
        <key frame="2" value="90"/>
      </animate>
    </group>
  </group>
  <group>
    <morph id="elbow">
      <drive from="upper" to="fore" angle="0 90" weight="0 1"/>
    </morph>
    <shape>
      <path d="M40 20 L100 20 L160 20 L160 40 L100 40 L40 40 Z">
        <skin bones="upper fore" weights="1 0  .5 .5  0 1  0 1  .5 .5  1 0"/>
        <morph-target morph="elbow" d="M40 20 L100 10 L160 20 L160 40 L100 40 L40 40 Z"/>
      </path>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>
```

This is the [bar that bends](skinning.md#a-bar-that-bends) with a corrective. Linear blending pinches the joint: at 90° the outer middle point lands at (105, 25), inside the corner. The target, drawn on the straight bar, lifts that point to (100, 10). The drive turns the angle between `upper` and `fore` into the weight: 0 when straight and 1 at 90°. At 90° the lifted point skins to (110, 20), the outer corner.

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | The angle is 0 and the weight 0. The bar is drawn as authored. |
| Frame 1 | The angle is 45 and the weight 0.5. The blended point (100, 15) skins to (105.303, 17.197). Without the corrective it would be at (103.536, 21.464). |
| Frame 2 | The weight is 1. The outer middle point is at (110, 20). |
| Key `fore` to 120 | The weight clamps at 1. The point is at (108.660, 25). |
| Key `fore` to −45 | The weight clamps at 0. The bar bends the other way with no corrective. |
| Add `weight="0.5"` to the morph | Refused. A driven morph takes no weight of its own. |

## The drive element

`<drive>` is a direct child of a `morph`. It has no children, takes no track and has one of two forms. Other attributes follow the [host attribute rule](README.md#source-and-names).

| Form | Attributes | Input |
| --- | --- | --- |
| Angle | `from` and `to`, each a group ID, and `angle` | The angle from `from` to `to`, in degrees |
| Weight | `morph`, a morph ID, and `weight-at` | That morph's resolved weight |

Both forms require `weight`. `angle` or `weight-at` and `weight` are lists of numbers separated by whitespace, of the same length and at least 2. Paired, they are the points of a curve.

- **`angle`** strictly increases, and each value lies in [−180, 180].
- **`weight-at`** strictly increases. Its values are any finite numbers.
- **`weight`** values are any finite numbers.

The morph's weight is the curve at the input. Between two points the curve is linear. Below the first point it is the first weight, and above the last point the last weight. It clamps and never extrapolates. A curve with more than two points gives a weight that eases in or out.

### Drive by an angle

The input is a = wrap(θ(`to`) − θ(`from`)), with θ the [world angle](#world-angle) of a group at t.

wrap(x) = x − 360 · ⌈(x − 180) / 360⌉ maps any angle into (−180, 180]. Both 180 and −180 give 180. A difference that is exactly −180 can round to a value just above it, which would not wrap. So a wrapped value below −180 + 1e-9 reads 180, and rounding cannot move a pose across the seam.

Keys on `rotate` interpolate as ordinary numbers, so a forearm keyed to 223° reads −137°. A bend the other way is a second morph over negative angles. `from` and `to` may name one group, and the input is then 0.

### World angle

The *world angle* of a group is the direction of its local x axis in the root, in degrees.

- The root is the timeline's coordinate space, as in [skinning](skinning.md#evaluating). For a scene's content it is the scene's coordinates before its camera. For an inline sequence's content it is the sequence's content coordinates before its own placement.
- M is the linear part of the group's map at t: R · K · S of its own [local map](spatial.md#local-to-parent), composed with each ancestor's out to the root. Pivots and translations do not change it. Tracks, the targets of keyed morphs, solved [IK chains](inverse-kinematics.md) and the swing of [springs](springs.md) apply.
- M maps (1, 0) to (x, y). θ is atan2(y, x) in degrees. y points down, so positive is clockwise.

What follows:

- With no scale or skew on the way out, θ is the sum of the `rotate` values from the group to the root.
- A group's own `skew-x` and `scale-y` do not turn its x axis. A negative `scale-x` on the group adds 180°.
- An ancestor's skew or unequal scale can bend the axis. Under a group with `scale-x="2"`, a child with `rotate="45"` has a world angle of atan(0.5), about 26.565°. Under a group with `skew-x="45"`, a child with `rotate="90"` has a world angle of 45°.
- If the group or an ancestor on the way out has a scale of 0 on either axis at t, M is singular and the group has no world angle. A strict reader refuses that sample, as listed under [at a sample](#at-a-sample).

### Groups a drive reads

`from` and `to` name groups of the drive's document. The drive's timeline is its morph's declaring group's timeline. Each named group meets the three conditions of a [bone](skinning.md#bones):

- **The same timeline.** The group and the drive have the same nearest enclosing inline sequence, or neither has one.
- **Outside every shape.** The group has no `shape` ancestor.
- **No locator.** Neither the group nor any of its ancestors on the timeline carries `u`, `v`, `along` or `vertex`.

A group's world angle therefore depends only on transform attributes, their tracks, keyed morphs' targets, IK chains and springs. It never reads geometry. A group may be read by drives and also be a skin's bone.

### Drive by a weight

`morph` names a morph by the walk that [targets use](shape-keys.md#reaching-a-morph), starting from the group that declares the morph holding the drive. The walk stops where the content of an inline sequence begins. The input is the named morph's resolved weight, unclamped.

## The combine element

`<combine>` is a direct child of a `morph`. It has no children and takes no track.

| Attribute | Value |
| --- | --- |
| `morphs` | Required. Two or more morph IDs separated by whitespace. Each is found by the same walk as a drive's `morph`. An ID may appear more than once. |
| `by` | Required. `product` or `min`. |

The weight is the product, or the smallest, of the named morphs' resolved weights. Neither the inputs nor the result is clamped. `morphs="blink blink"` by `product` squares the blink. A product of a blink and a heavy lid closes the lid only when both are on.

## One source

A morph's weight has exactly one source:

- **Keyed.** Its `weight` attribute and weight tracks, as [shape keys](shape-keys.md#the-morph-element) define them.
- **Driven.** One `drive`.
- **Combined.** One `combine`.
- **Written by a spring.** One [physics output](physics.md#evaluating). It resolves with keyed weights at stage 1.

A morph holds at most one `drive` or `combine`. A driven or combined morph has no `weight` attribute, even `weight="0"`, and no weight track.

## Evaluating

Take one instant t of a timeline. Each stage reads only what earlier stages wrote.

1. **Keys.** Sample the tracks on their ordinary or [action clocks](performances.md#local-time). Resolve keyed weights with [saved performances](performances.md#saved-performances) and any [host inputs](parameters.md). Resolve [spring outputs](physics.md#evaluating) from these weights. Blend the targets of both sets of weights.
2. **IK.** Solve each chain in document order. It turns its two bones' `rotate`. [Inverse kinematics](inverse-kinematics.md#evaluating)
3. **Springs.** Turn each spring bone by its swing. [Springs](springs.md#evaluating)
4. **Driven and combined weights.** Resolve each after the weights it reads. A drive reads world angles after stage 3, solved chains and swinging springs included, and other morphs' weights.
5. **Shape keys.** Blend the targets of driven and combined morphs. Resolve [drawing helpers](performances.md#drawing-helpers) against these final group transforms before skinning.
6. **Skinning.** Move the blended points of each skinned contour or mesh by its bones. [Skinning](skinning.md#order)
7. **Geometry.** Resolve the moved geometry and paint in [scope order](draw-order.md#painting-a-scope) as in the [shape key stages](shape-keys.md#order).

A combined morph resolves at stage 4 even when every morph it reads is keyed. Its targets follow the limits of a driven morph's.

The stages order what reads what. They do not change how a property blends. A property's value is still its basis plus the offsets of every morph that sets it, including spring outputs, and then the [range rule](shape-keys.md#range). Because a driven or combined morph never [moves what a drive, a chain or a spring reads](#what-a-driven-or-combined-morph-may-set), the angles a drive reads at stage 4, the pose each chain solved and the inputs each spring read are the final ones.

A driven or combined weight is resolved at its declaring group's time, like a keyed weight. A drive that reads a spring bone follows its swing, which depends on the spring's inputs since its last start. The result is still a function of t. Seeking to an instant gives the same value as playing to it.

### Rest

At Base no track applies, and a keyed morph has its authored `weight`. IK chains are [solved at Base](inverse-kinematics.md#rest), and [springs](springs.md#rest) do not swing. A driven or combined morph resolves from the Base values it reads, solved chains included. Resolve following and aiming at Base with their static mix before binding the skin. Its targets on a bone's transform are part of that bone's [rest](skinning.md#rest). A joint authored bent therefore turns its helper bones at Base, and the art stays where it is drawn. The bones move the art only as far as the pose, helpers included, differs from Base. [Case 07](../conformance/correctives/07-helper.nothing)

### Cycles

A drive names one morph and a combine names several. These references form no cycle. A cycle is refused at the first `drive` or `combine` on it in document order. A drive that names its own morph is a cycle of one.

### What a driven or combined morph may set

A *read group* is a group named by a drive's `from` or `to`, a bone or the target of an [IK chain](inverse-kinematics.md), a bone of a [spring](springs.md), or an ancestor of one on the same timeline. Every other group is a *helper group*. A helper is typically a skin bone that carries a share of a joint's turn.

A target of a driven or combined morph may set only:

- **Contour geometry.** A path's `d`. The `points` of a polyline or polygon. A line's `x1`, `y1`, `x2` and `y2`. A rectangle's `width`, `height`, `corner-radius` and four corner radii. A circle's `r`. An ellipse's `rx` and `ry`. The `anchor-u`, `anchor-v`, `offset-x` and `offset-y` of a rectangle, circle or ellipse.
- **Painted geometry.** The `points` of a [mesh or warp](painted-meshes.md).
- **Opacity**, on any owner, read groups included.
- **[Draw order](draw-order.md)** on a member of a paint scope.
- **A helper group's transform**: its `translate-x`, `translate-y`, `pivot-x`, `pivot-y`, `scale-x`, `scale-y`, `skew-x` and `rotate`.

Anything else is refused. A drive, a chain and a spring read only group transforms, so a corrective can never move what they read. Keyed morphs keep the full [shape-key list](shape-keys.md#what-a-target-may-set), and their targets may move read groups at stage 1.

A property still takes a track or targets, not both. [Tracks or targets](shape-keys.md#tracks-or-targets)

## What is reported

A strict reader refuses a document with any of these conditions and samples nothing. A best-effort reader may instead report and ignore each refused drive, combine or target. A morph whose source is ignored has weight 0. Report each at the `<` of the element in the At column, with the message after the element's location. Positions in the messages are examples.

| Condition | At | Message |
| --- | --- | --- |
| Drive misplaced | drive | `a drive is a direct child of a <morph>` |
| Combine misplaced | combine | `a combine is a direct child of a <morph>` |
| Drive or combine child | child | `a drive has no children` · `a combine has no children` |
| Weight with a source | morph | `a driven or combined morph takes no weight attribute or weight track` |
| Two sources | morph | `a morph has at most one <drive> or <combine>` |
| Drive form | drive | `a drive reads from and to with angle, or morph with weight-at` |
| No weight | drive | `missing required attribute weight` |
| Bad number | drive | `invalid angle "ninety"; a curve value is a finite number`, and likewise for `weight-at` and `weight` |
| List lengths | drive | `angle has 3 values and weight 2; they pair up, at least 2` |
| Not increasing | drive | `angle must strictly increase` · `weight-at must strictly increase` |
| Angle range | drive | `angle 200 is outside [-180, 180]` |
| Unknown group | drive | `no group has id "hand"` |
| A camera or morph named as a group | drive | `"main" names a <camera>, not a <group>` · `"blink" names a <morph>, not a <group>` |
| Group across a sequence boundary | drive | `group "outer" is declared at 22:3, across a sequence boundary` |
| Group inside a shape | drive | `group "pin" is declared at 48:5 inside a <shape>; a drive reads group transforms only` |
| Group placed by a locator | drive | `group "loc" is placed by a locator at 6:3`, at the group or the ancestor that carries it |
| No `morphs` | combine | `missing required attribute morphs` |
| Too few morphs | combine | `a combine names at least two morphs` |
| Bad `by` | combine | `by must be product or min`, also when `by` is missing |
| Unknown morph | drive or combine | `no enclosing group declares a morph with id "lift"` |
| Out of reach | drive or combine | `morph "far" is declared at 3:5, outside this drive's enclosing groups`, with `combine's` for a combine |
| Across a sequence | drive or combine | `morph "outer" is declared at 3:5, outside the sequence that holds this drive` |
| A camera or group named as a morph | drive or combine | `"main" names a <camera>, not a <morph>` · `"arm" names a <group>, not a <morph>` |
| Cycle | first drive or combine on it | `weights depend on each other in a cycle (loop-a, loop-b)` |
| Target moves a read group | target | `cannot set rotate on <group>: group "upper" is read by the <drive> at 4:7; a driven or combined morph moves only helper groups`, with `<ik>` for a chain's bone or target and `<spring>` for a spring's bone |
| Target moves an ancestor of one | target | `cannot set translate-x on <group>: it encloses group "upper", which the <drive> at 4:7 reads; a driven or combined morph moves only helper groups`, with `<ik>` for a chain and `<spring>` for a spring |
| Target sets something else | target | `cannot set translate-x on <shape>: a driven or combined morph sets contour geometry, mesh or warp points, opacity, order or a helper group's transform` |

A drive or combine that is misplaced is reported with that message only. A cycle names its morphs in order, starting with the morph that holds the reported element. A target on a read group names the first drive, `ik` or `spring` in document order that reads it. A target on an ancestor names the first read group it encloses, in document order, and the first drive, `ik` or `spring` that reads that group. The [shape-key reports](shape-keys.md#what-is-reported) still apply, so a target that sets a property with a track is reported as a track and targets.

### At a sample

This condition belongs to one sample. The document is accepted. A strict reader refuses the sample that meets it and reports it at the first drive in document order that reads the group. The message names the requested instant.

| Condition | Message |
| --- | --- |
| Singular world map | `group "a" has no world angle at frame 1: its world map is singular` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Sculpt a corrective | The target's values, drawn on the art at rest. |
| Change where a corrective comes in | The drive's `angle` and `weight` lists. No target changes. |
| Ease a corrective in | Another pair of values in the drive's lists. |
| Retime the joint | The bone's keys. The corrective follows with no edit. |
| Make a keyed morph driven | Remove its `weight` and weight tracks, and add a `drive`. Its targets do not change. |
| Rename a group | The group's `id`, and every `from`, `to` and skin `bones` that names it. |
| Rename a morph | The morph's `id`, and every target `morph`, drive `morph` and combine `morphs` that names it. |

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `morph` | `drive` | | Drives the morph's weight from an angle or a weight. |
| element | `morph` | `combine` | | Gives the morph the product or minimum of other weights. |
| attribute | `drive` | `from`, `to` | | The groups whose angle the drive reads. |
| attribute | `drive` | `angle` | | The curve's input angles. |
| attribute | `drive` | `morph` | | The morph whose weight the drive reads. |
| attribute | `drive` | `weight-at` | | The curve's input weights. |
| attribute | `drive` | `weight` | | The curve's output weights. |
| attribute | `combine` | `morphs` | | The morphs combined. |
| attribute | `combine` | `by` | `product`, `min` | How they combine. |

## SVG interchange

SVG has neither drives nor morphs. An exporter writes each blended property as keys, as for [shape keys](shape-keys.md#svg-interchange), and reports that the drives are lost.

## Outside this chapter

1. **Other inputs.** A drive reads an angle or a weight. A translation, a distance or a speed is not an input.
2. **`max` in a combine.** A pupil clamped by the nearer of two lids needs it.
3. **Angle since rest.** A drive reads the angle between two axes, not its change since Base. A limb drawn bent with no `rotate` reads 0. Reading the change since rest is the alternative.
4. **Wider corrective targets.** Stroke width, gradients, trims and a shape's own transform are refused on a driven morph, though no drive reads them. Admitting appearance properties is the alternative.

## Design evidence

**Precedents.** [Blender’s corrective elbow](https://docs.blender.org/manual/en/4.5/animation/drivers/workflow_examples.html) drives a shape key from joint rotation through a curve. In NCF a `drive` supplies that curve. A `combine` can weight a corrective by the product of two poses.

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A drive reads the angle between two groups. | One group's own `rotate`, or its world angle alone. | A limb keeps its corrective when its parent turns, and a key on any ancestor counts. |
| The angle wraps into (−180, 180], with a tolerance at the seam. | Unwrapped angles. | A key at 405° and one at 45° are the same pose. Rounding cannot move a pose across the seam. |
| Curves clamp at both ends. | Extrapolate as weights do. | A corrective that overshoots past its last pose is rarely meant. An extra point gives the curve any shape inside its range. |
| One source per weight. | Add a drive to keys. | The weight's motion has one owner, as a property takes a track or targets. |
| `product` and `min`. | An expression language. | These two cover the rigs that were measured. Each is one word and needs no grammar. |
| Driven and combined morphs set contour geometry, mesh or warp points, opacity, draw order and helper transforms. | Any property, ordered by a dependency solve. | A fixed order of stages needs no solver, and a corrective can never move what it reads. |
| Keyed morphs keep every target. | Limit them too. | A keyed shrug moves a shoulder before the elbow's drive reads it. |
| A driven morph's targets at Base are part of the rest. | Leave them out. | The art at Base is what the author drew, as for a keyed morph with a static weight. |

**What ran.** Before this chapter, a working-group study rigged two characters with these rules. An elbow and knee bulged by their angles, a cuff turned with three helper bones on one driven morph, and a lower lid rose on a curve of the blink's weight, multiplied by a heavy-lid weight. Six edits to the full-body shot were made both live and by baking keys. No live edit left a corrective behind, and none changed a frame outside its reach. Three authors new to the rules wrote an arm with an elbow corrective and a product of two weights correctly at the first attempt. The [cases](../conformance/correctives/) carry hand-derived expectations for an implementation. [Conformance](../conformance/README.md#correctives)
