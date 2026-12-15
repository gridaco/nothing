# Shape keys

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A group can declare a *morph*, a named weight. A `morph-target` inside an element gives absolute values that some of that element's properties reach when the weight is 1. Between and beyond, the weight blends each property from its authored value toward the target. One keyed weight can drive many properties of many elements, so a pose and its timing are each written once.
[Property animation](animation.md) · [Cases](../conformance/shape-keys/) · [Guide entry](../llms.txt)

The chapter adds two elements, `morph` and `morph-target`. The only control needed here is a fixed or keyed weight. Other chapters extend the ID space, supply weights and add owners and properties.

## A box that stretches

```xml
<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
  <group>
    <morph id="stretch">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="10" value="1"/>
      </animate>
    </morph>
    <shape>
      <path d="M20 20 L60 20 L60 80 L20 80 Z">
        <morph-target morph="stretch" d="M20 20 L140 20 L140 80 L20 80 Z"/>
      </path>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>
```

The path's authored `d` is its *basis*. The target moves the right edge from x 60 to x 140. At weight w each number of the path is basis + w × (target − basis), so the right edge is at 60 + 80w.

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | w is 0. The box spans x 20..60. |
| Frame 5 | w is 0.5. The right edge is at 100. |
| Frame 10 and later | w is 1. The right edge is at 140. |
| Key the weight to 1.5 | The right edge overshoots to 180. |
| Add `<morph-target morph="stretch" at="0.5" d="M20 20 L120 20 L120 80 L20 80 Z"/>` to the path | An in-between. At frame 5 the edge is at 120. At frame 8, w is 0.8 and the edge is at 120 + 40 × 0.3 = 132. |
| Move the shape out of the group | No enclosing group declares `stretch`. The document is refused. |

## Turn and blink

In [Noon's scene](../conformance/shape-keys/24-turn-and-blink.nothing), one weight changes the head contour and moves the nose from x = 156 to x = 204. The bell stays at x = 180. A second weight closes the eyes at frame 18 and opens them again at 21.

Move the last key of `turn` from frame 12 to 24. At frame 12 the face is now halfway through its turn, with the nose centered above the bell. The blink still happens at frame 18. [Original samples](../conformance/shape-keys/24-turn-and-blink.expect)

## Morph IDs

A morph's `id` is nonempty and case-sensitive. It uses only ASCII letters, digits, underscores or hyphens, like a camera ID. Targets name a morph by its ID. An ID has no other effect on the sample.

Morphs and cameras share one ID space per document. The [skinning chapter](skinning.md#group-ids) adds groups to this space and the [clips chapter](clips.md#the-clip-element) adds meshes. A document includes the content of its inline sequences. A scene placed by `sequence href` is another document. It may reuse an ID, and its targets reach only its own morphs.

An `id` is static. It takes no track.

## The morph element

`<morph>` is a direct child of a `group`. It takes no drawing slot, and its position among the group's children has no effect. The group is the morph's *declaring group*.

| Attribute | Value |
| --- | --- |
| `id` | Required. |
| `weight` | Any finite number. Defaults to 0. Keyable. |

A morph's only children are tracks on `weight`, or one `drive` or `combine` that gives the weight instead. [Correctives](correctives.md#one-source) The weight is a scalar property under the ordinary [animation rules](animation.md): addresses, eases, `repeatCount`, `fill` and track priority all apply. It is sampled on the declaring group's clock. Weights are unbounded by default. [Parameters](parameters.md) add a range and allow a host to set the weight. A [spring output](physics.md) can supply the weight instead of keys. Only the spring can set that weight. Other attributes follow the [host attribute rule](README.md#source-and-names). A host can keep a display name in one.

## The morph-target element

`<morph-target>` is a direct child of the element whose properties it sets, the same placement as `animate`. That element is the target's *owner*. The owners are the elements listed in [what a target may set](#what-a-target-may-set). A target takes no drawing slot, has no children and takes no track. Inside `text` or `span` it adds no copy, but character data beside it is copy, as beside `animate`.

| Attribute | Value |
| --- | --- |
| `morph` | Required. The ID of a morph the target [reaches](#reaching-a-morph). |
| `at` | A number greater than 0 and at most 1. Defaults to 1. A target with `at` below 1 is an *in-between*. |
| Any other unqualified attribute | Sets the owner's property of that name. The value uses the property's grammar and units and is absolute. |

Each attribute other than `morph` and `at` names a property [a target may set](#what-a-target-may-set) on its owner. Its value is valid as a key value of that property, inside the property's range. A namespaced attribute is host metadata and sets nothing. A target sets at least one property.

### Reaching a morph

Resolve `morph` by walking out from the owner: the owner itself if it is a group, then each enclosing group, nearest first. The first group that declares a morph with that ID supplies it.

The walk stops where the content of an inline sequence begins. A target in a sequence's content reaches only morphs declared inside that content. A sequence's own properties, its targets, its mask and its filters belong to the enclosing timeline, so their walk continues past the sequence.

A target therefore never reaches across a change of clock. A weight and the properties it drives share one timeline.

### In-betweens

For one morph on one owner, each `at` value occurs at most once. A property set by an in-between is also set by that morph's target at 1 on the same owner. Each property builds its own curve from the targets that set it, so an in-between may set fewer properties than the target at 1.

## Evaluating

Take one property P of one owner at an instant t of the owner's timeline.

1. The *basis* b is P's authored value, or its fixed default.
2. For each morph m that has targets setting P, take m's [resolved weight](correctives.md#one-source) w at t. m's curve passes through (0, b), then each in-between (at, value) in order of `at`, then (1, the value at 1). Between points it is linear. Below 0 it extends its first segment, and above 1 its last. m's offset is curve(w) − b.
3. P's value is b plus the sum of every morph's offset, then the [range rule](#range).

With only a target at 1, the value is b + w × (target − b). Offsets add, so the order of morphs, targets and attributes has no effect.

### Paths and point lists

A path or point list blends number by number. A target's `d` has the same expanded commands as its basis: implicit repetitions expanded, the same commands and coordinate modes in order, `Z` and `z` alike, and the same arc flags. A flag cannot be interpolated by a weight beyond 0 or 1, so flags do not blend. A blended arc radius below 0 is read as its magnitude, as SVG reads one. A target's `points` has the same number of pairs as its basis.

### Tracks or targets

A property takes a track or targets, not both. If the owner has an `animate` on P, no target sets P. The owner's other properties may take tracks. To key a transform and also blend it, nest a group: one group takes the track and the other the targets.

### Skinned contours

A target may set the `d` or `points` of a [skinned contour](skinning.md#shape-keys). It is not a track, so the rule that a skinned contour takes no track does not refuse it. Targets blend the points in rest space, and skinning then moves the blended points.

### What reads the blended value

The blended value is P's sampled value. Everything that reads P reads it exactly as it reads a keyed value: fill and stroke coverage, trim lengths, bounds, masks, boolean operands, attached drawables and paint. Trim positions measure the blended contour.

### Order

Use the stages that apply to the scene. With shape keys alone, use steps 1 and 7.

1. Sample tracks and base values using the applicable [action clocks](performances.md#local-time) or the ordinary local time. Resolve keyed weights, including [saved performances](performances.md#saved-performances), [host overrides and ranges](parameters.md), then the [weights written by springs](physics.md#evaluating) from those inputs. Blend the targets of these weights.
2. Solve each IK chain in document order. A chain turns its bones' `rotate` from the values of stage 1. [Inverse kinematics](inverse-kinematics.md#evaluating)
3. Turn each spring bone by its swing, from the pose after stage 2. [Springs](springs.md#evaluating)
4. Resolve every driven and combined morph's weight, each after the weights it reads. A drive reads group angles after stage 3. [Correctives](correctives.md#evaluating)
5. Blend the targets of driven and combined morphs. Resolve [drawing helpers](performances.md#drawing-helpers) against the resulting transforms before skinning.
6. Move the blended points of each skinned contour or mesh by its bones. [Skinning](skinning.md#order)
7. Resolve geometry, including [warps](painted-meshes.md), attachments, trims and booleans. Paint in [scope order](draw-order.md) with masks, [clips](clips.md) and [pose fades](poses.md).

A property's value is its basis plus the offsets of every morph that sets it, whichever stage resolves the morph, then the range rule. Weights never read geometry, and targets never read each other. A drive, an IK chain and a spring read group transforms, and a driven or combined morph never sets one that they read, so there is no cycle. Springs and pose fades also read earlier inputs at fixed steps. A keyed morph that moves a spring's bone sets it swinging. The result is still a function of t. Seeking to an instant gives the same value as playing to it.

## Range

A blend can leave a property's range only at some samples, because a weight is animated and overshoot is often the intent.

- **Closed bounds clamp.** After summing, a value beyond a closed bound takes the bound. `opacity` and a stop's `offset` clamp to [0, 1]. The nonnegative values clamp at 0: rectangle `width`, `height` and corner radii, circle `r`, ellipse `rx` and `ry`, `stroke-width`, `gain` and every `sigma`. Clamping keeps every sample defined.
- **An open bound is an error at the sample that reaches it.** No value inside an open range is a natural limit. This covers `skew-x`, strictly between −90 and 90, and the strictly positive gradient `r`, `rx` and `ry`, `font-size`, `inline-size` and `line-height`. A strict reader refuses that sample. Other samples are unaffected.
- **A range that depends on the contour is not clamped.** Trim's `start` and `end` and the locators `along` and `vertex` admit values that depend on the sampled contour. The property's own rule checks the blended value at each sample. A value it rejects is reported like an open bound.
- Every other property a target may set has no range.

A target's own value still lies in its property's range. The range applies to each target, and the clamp or check applies to the blended sum.

For example, a `stroke-miterlimit` target must be at least 1. Its blended value has no bound. Below 1 every corner exceeds the limit and takes a [bevel](graphics.md). [Stroke case](../conformance/shape-keys/27-stroke.expect)

## What a target may set

A target sets properties of its owner whose type is continuous: a scalar, a point list or path data. In the [type model](type-model.md#morph-targets) these are the attributes marked `Keys=Scalar`, `Keys=PointList` or `Keys=Path`. Colors are not blended. Properties that change only at held keys, such as `font-weight`, `fill-rule`, `blend-mode` and a gradient's `type`, are not set by targets. Neither are static values, such as `href`, `begin`, `dur` and `source-start`, nor text copy.

The owners are `shape`, `group`, `sequence`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `stroke`, `trim`, `gradient`, `stop`, `blur`, `drop-shadow`, `inner-shadow`, `box-shadow`, `text` and `span`. The scene and its cameras lie outside every group, so their properties are not set by targets. A target may sit on its declaring group, so a group's own transform and opacity can follow its morph. A [mesh or warp](painted-meshes.md) accepts `points`. A mesh also accepts `x`, `y` and `opacity`. Members of a paint scope can take [`order`](draw-order.md). [Driven and combined morphs](correctives.md#what-a-driven-or-combined-morph-may-set) set a subset of these properties.

Each set property needs a base. It has a fixed default, or the owner authors it. A property whose default derives from another value, or whose track needs an authored base, needs the authored attribute: the per-corner radii, `line-height`, `inline-size`, a span's `font-size`, the locators `u`, `v`, `along` and `vertex`, and a gradient's geometry. Required attributes are always authored. The [type model](type-model.md#morph-targets) lists the bases and ranges for the properties it covers. Use the authored points for a mesh or warp and 0 for an omitted `order`.

## The spatial trial

Morphs are not part of the spatial trial. A morph or a target inside a `plane` is refused.

## What is reported

A strict reader refuses a document with any of these conditions and samples nothing. A best-effort reader may instead report and ignore each refused morph or target. Report each at the `<` of the element in the At column, with the message after the element's location. Positions in the messages are examples.

| Condition | At | Message |
| --- | --- | --- |
| Morph misplaced | morph | `a morph is a direct child of a <group>` |
| Morph in the spatial trial | morph | `a <morph> cannot be inside a <plane>` |
| Missing ID | morph | `missing required attribute id` |
| Malformed ID | morph | `id must be nonempty and use only ASCII letters, digits, underscores or hyphens` |
| Duplicate ID | later morph, group, camera or mesh | `duplicate id "turn" (first declared at 3:5)` |
| Bad weight | morph | `invalid weight "half"; a weight is a finite number` |
| Morph child | child | `a morph's only children are weight tracks, a <drive> or a <combine>` |
| Track on another name | animate | `a morph's only keyable property is weight` |
| Bad weight track | as the animation chapter says | The animation chapter's key and track rules |
| Target misplaced: its parent is not an owner | target | `a morph target cannot be placed under <fill>` |
| Target in the spatial trial | target | `a <morph-target> cannot be inside a <plane>` |
| No `morph` | target | `missing required attribute morph` |
| Out of reach | target | `morph "turn" is declared at 3:5, outside this target's enclosing groups` |
| Across a sequence | target | `morph "outer" is declared at 3:5, outside the sequence that holds this target` |
| A camera named | target | `"main" names a <camera>, not a <morph>` |
| A group named by ID | target | `"arm" names a <group>, not a <morph>` |
| Unknown ID | target | `no enclosing group declares a morph with id "lift"` |
| Bad `at` | target | `at must be a number greater than 0 and at most 1` |
| Repeated `at` | later target | `a second target for morph "m" at 1 on this <path> (first at 7:9)` |
| In-between without an end | each in-between | `sets d at 0.5, but no target for morph "m" at 1 sets it` |
| Not a property | target | `cannot set stroke-width on <path>: <path> has no property stroke-width` |
| Color | target | `cannot set color on <drop-shadow>: colors are not blended` |
| Held value | target | `cannot set font-weight on <text>: font-weight changes only at held keys` |
| Static value | target | `cannot set href on <sequence>: href is not animatable` |
| No base | target | `corner-top-left-radius needs an authored base on <rect>` |
| Track and targets | target | `d is also keyed by <animate> at 6:9; a property takes a track or targets, not both` |
| Invalid value | target | `invalid d: …`, with the property's own reason |
| Path structure | target | `path structure differs from its basis (basis: M L L L Z, 5 commands; target: M L L Z, 4 commands)` · `path structure differs from its basis at command 2 (basis L, target l)` |
| Arc flags | target | `arc flags differ from its basis at command 2 (basis 0 1, target 1 1)` |
| Point count | target | `point count differs from its basis (basis: 4 pairs; target: 3 pairs)` |
| Target out of range | target | `opacity 1.5 is out of range; it must be within [0, 1]` |
| Target child | child | `a morph target has no children` |
| Target sets nothing | target | `sets no property` |

A morph or target that is misplaced, or inside a `plane`, is reported with that message only. A reader checks path structure after it reads both values. It counts commands from 1, after implicit repetitions are expanded. A range is written as `within [0, 1]`, `at least 0`, `greater than 0` or `strictly between -90 and 90`.

### At a sample

These conditions belong to one sample. The document is accepted. A strict reader refuses the sample that meets one and reports it at the first target in document order that sets the property. The message names the requested instant.

| Condition | Message |
| --- | --- |
| Open bound reached | `skew-x reaches 90 at frame 1; it must stay strictly between -90 and 90` |
| Contour range left | `end reaches 1.25 at frame 1;` followed by the property's own rule |

## Editing

| Gesture | Source patch |
| --- | --- |
| Pose a property | The value on the target at 1. The weight's keys do not change. |
| Retime a pose | The weight's keys. No target changes. |
| Add a property to a pose | One attribute on the target at 1. |
| Add an in-between | A `morph-target` with `at`. |
| Change the rest | The owner's authored attribute. Targets are absolute, so the pose at weight 1 does not move. |
| Rename a morph | The morph's `id` and the `morph` of every target that names it. |
| Move an owner out of the declaring group | Its targets no longer reach the morph. Move the morph to a group that still encloses both. |

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `group` | `morph` | | Declares a named weight. |
| element | the owners above | `morph-target` | | Values the parent's properties reach at a morph's weight. |
| attribute | `morph` | `id` | | Names the morph in the document. |
| attribute | `morph` | `weight` | | The blend weight. Keyable. |
| attribute | `morph-target` | `morph` | | The morph this target follows. |
| attribute | `morph-target` | `at` | | The weight at which the values apply. |

## SVG interchange

SVG has no morph. An exporter writes each blended property as keys on its owner, sampled at the scene's frames, and reports that the weights are lost.

## Outside this chapter

1. **In-betweens outside (0, 1].** `at` lies in (0, 1]. A pose past full weight, or on the far side of rest, comes from extrapolation only. A control whose curve bends on both sides of rest needs two morphs, one for each side.
2. **Relative in-betweens.** In-betweens store absolute values. Changing the target at 1 means redrawing each in-between.
3. **Reusing a rig.** IDs are unique per document, so a rig pasted twice into one document needs its morphs renamed. A rig placed as its own scene keeps its IDs. Scoping IDs to their group, with the walk that targets already use, would allow reuse.
4. **A track and targets on one property.** Refused. Reading the track's value as the basis, with offsets measured from the authored value, is the alternative.
5. **Colors and held values.** Not blended. A color that follows a pose is keyed separately.

## Design evidence

**Precedents.** [Blender's relative shape keys](https://docs.blender.org/manual/en/5.0/animation/shape_keys/introduction.html#relative) add weighted offsets and allow extrapolation. Blender can choose another key as a reference. Here every offset uses the owner's basis. [Spine's deform keys](https://esotericsoftware.com/spine-keys#Deform-keys) store vertex data on an attachment. Here a path target holds a complete contour, and its timing can also drive placement and paint. [Live2D's mouth example](https://docs.live2d.com/en/cubism-editor-manual/parameter/) assigns closed and open forms to keys on one parameter. Here a named weight can drive several properties, each with its own in-betweens.

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A group declares a morph, and targets reach it by walking out. | Document-wide names. | Reach follows the tree. Moving an owner away from its morph is a visible error. |
| Targets hold absolute values. | Offsets from the basis. | The value on the page is the value at weight 1. |
| A target may set any continuous property. | Contour geometry only. | A placement that follows a pose stays one target. Keying it separately copies the weight's timing into other tracks, which drift when the pose is retimed. |
| Offsets from several morphs add. | Normalised or exclusive weights. | Controls such as a turn and a blink combine without knowing each other. |
| Closed bounds clamp, open bounds fail at the sample. | Refuse any document that could leave a range. | Only a sample shows whether a keyed weight leaves a range. |
| A property takes a track or targets. | Add offsets to a track's value. | The value's motion has one owner. The additive reading stays [open](#outside-this-chapter). |
| Targets blend a skinned contour before its bones move it. | Add the targets' offsets to the skinned points. | The pose is drawn at rest like the art, so its offset turns with the bones that carry it. |
| A target never reaches across a sequence. | Resolve across clocks. | A weight and what it drives share one timeline, so a sample needs no time mapping. |
| Groups, cameras, meshes and morphs share IDs. | Separate spaces. | An ID names one thing, and a target that names a camera or a group gets a clear report. |

**What ran.** Before this chapter, a working-group study wrote a character bust and the face of a full-body shot as morphs under these rules. It measured five edits against a rig script that baked keys. Three authors new to the rules wrote five scenes each from a one-page guide, all valid at the first attempt. The [evaluator tests](../shared/motion/tests/shape_keys.rs) exercise the first 100 owner and property pairs. The [inventory test](../shared/motion/src/sample/morph.rs) checks all 109 pairs including [painted geometry and draw order](type-model.md#painted-geometry-and-draw-order). The [conformance scenes](../conformance/README.md#shape-keys) check hand-derived points, pixels and diagnostics in two readers that share the evaluator.
