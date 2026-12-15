# Inverse kinematics

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

Two groups, a parent and its child, can turn so that a point on the child reaches another group. An `ik` names the two groups, called its bones, the point at the end of the chain, a target group and the side the joint bends to. At each instant it turns both bones toward the target's pivot. An animator keys the target, such as an ankle carried by a foot, and the knee follows.
[Skinning](skinning.md) · [Correctives](correctives.md) · [Cases](../conformance/ik/) · [Guide entry](../llms.txt)

The chapter adds one element, `ik`. A chain writes only the `rotate` of its two bones. Its bones are ordinary [groups with IDs](skinning.md#group-ids), and their content draws as before.

## A leg that reaches

```xml
<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
  <group id="hips">
    <ik bones="thigh shin" tip-x="60" tip-y="80" target="foot" bend="cw"/>
    <group id="thigh" pivot-x="60" pivot-y="20">
      <shape>
        <path d="M54 20 L66 20 L66 50 L54 50 Z"/>
        <fill><paint><solid color="#000000FF"/></paint></fill>
      </shape>
      <group id="shin" pivot-x="60" pivot-y="50">
        <shape>
          <path d="M54 50 L66 50 L66 80 L54 80 Z"/>
          <fill><paint><solid color="#000000FF"/></paint></fill>
        </shape>
      </group>
    </group>
  </group>
  <group id="foot" pivot-x="60" pivot-y="80">
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="0" ease="hold"/>
      <key frame="1" value="30"/>
    </animate>
    <animate attributeName="translate-y" fill="freeze">
      <key frame="0" value="0" ease="hold"/>
      <key frame="1" value="-30"/>
    </animate>
  </group>
</scene>
```

The hip is the thigh's pivot (60, 20), the knee the shin's pivot (60, 50), and the chain ends at the ankle (60, 80), given by `tip-x` and `tip-y`. Both bones are 30 long. The goal is the foot's pivot. At frame 0 it is on the ankle, and nothing turns.

At frame 1 the foot has moved to (90, 50). The knee must be 30 from the hip and 30 from the goal, so it is at (60, 50) or (90, 20). `bend="cw"` takes the one clockwise of the line from the hip to the goal: (60, 50). The thigh keeps its angle and the shin turns −90°, so the shin now points right, from (60, 50) to (90, 50).

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | The goal is on the ankle. Both bones keep their keyed `rotate`, here 0. |
| Frame 1 | The thigh's `rotate` is 0 and the shin's −90. The shin bar covers x 60 to 90 and y 44 to 56. |
| `bend="ccw"` | At frame 1 the knee is at (90, 20). The thigh's `rotate` is −90 and the shin's 90. The shin hangs from (90, 20) to the goal. |
| Key the foot to (150, 50) | Out of reach. The leg points straight at the goal, 18.435° below the x axis, and stops short at (116.921, 38.974). |
| `mix="0.5"` | At frame 1 each bone turns half way from its keyed angle toward the solved one. The shin's `rotate` is −45. |
| Move `foot` into `shin` | Refused. The target lies inside a bone of its own chain. |

## The ik element

`<ik>` is a direct child of its first bone's parent: a group, an inline sequence or the scene. It takes no drawing slot, and its position among the parent's children does not change paint order. Its only children are tracks on `mix`. Other attributes follow the [host attribute rule](README.md#source-and-names).

| Attribute | Value |
| --- | --- |
| `bones` | Required. Exactly two group IDs separated by whitespace, a then b. b is a direct child group of a. |
| `tip-x`, `tip-y` | Required. Finite numbers: the end of the chain, a point in b's local coordinates, the space b's children are drawn in. |
| `target` | Required. A group ID. The goal is that group's pivot. |
| `bend` | Required. `cw` or `ccw`: the side the joint bends to. |
| `mix` | A number in [0, 1], default 1. Keyable with `<animate attributeName="mix">` inside the `ik`. |

Every attribute but `mix` is static. A group has no length, so the chain needs its tip. a's own length comes from b's pivot.

A *chain* is one `ik`. a is its first bone and b its second. The chain's *parent* is a's parent, the element that holds the `ik`.

### Groups an ik names

`bones` and `target` name groups of the `ik`'s document. Each named group meets the three conditions of a [bone](skinning.md#bones):

- **The same timeline.** The group and the `ik` have the same nearest enclosing inline sequence, or neither has one.
- **Outside every shape.** The group has no `shape` ancestor.
- **No locator.** Neither the group nor any of its ancestors on the timeline carries `u`, `v`, `along` or `vertex`.

A group *lies inside* a bone when it is that bone or one of its descendants. Then:

- **The target lies inside neither bone of its own chain.** Such a target, a or b included, would move with the solve that aims at it.
- **A bone is in at most one chain.**
- **No forward dependency.** Chains solve in document order of their `ik` elements. A chain whose bones or target lie inside a bone of a later chain on the same timeline is refused, because the later chain would move them after this one has read them. A chain inside another chain's bone therefore comes after it in the document. Writing each `ik` before its bones keeps outer chains first.

The target may lie anywhere else: in another subtree, inside a bone of an earlier chain, or inside a group that carries it, such as an ankle carried by a foot that turns on its toe.

## Solving a chain

Take one instant t of the chain's timeline. Every value below is sampled at t after the keys and after earlier chains. The solve runs in the chain's *parent space*, the coordinates a's [local map](spatial.md#local-to-parent) maps into. ∠v is the direction of a vector v as atan2(y, x) in degrees. y points down, so positive is clockwise, as for a [world angle](correctives.md#world-angle).

1. **Positions.** A is a's pivot mapped by a's local map: its translate plus its pivot. J is b's pivot mapped by b's local map, then a's. T is the tip mapped by b's local map, then a's. G is the target's pivot mapped by its map out to the [root](skinning.md#evaluating), then back by the inverse of the parent's map to the root. When the parent is the scene, or an inline sequence's content, that map is the identity.
2. **Lengths.** l1 = |J − A| and l2 = |T − J|. d = |G − A|.
3. **Direction.** u = (G − A) / d. If d = 0, u points from A toward T, and if T = A too, toward J.
4. **Reach.** c is d clamped to [|l1 − l2|, l1 + l2]. e = (c² + l1² − l2²) / (2c), and e = 0 when c = 0. k = √max(0, l1² − e²).
5. **Joint.** n = (−u_y, u_x) is u turned a quarter clockwise on screen. The solved joint is J* = A + e·u + s·k·n, with s = 1 for `cw` and −1 for `ccw`.
6. **Turns.** Δa = wrap(∠(J* − A) − ∠(J − A)). Turning a by Δa carries the tip to T₁ = A + R(Δa)·(T − A), where R(θ) is the rotation of the [local map](spatial.md#local-to-parent). Then Δb = wrap(∠(A + c·u − J*) − ∠(T₁ − J*)).
7. **Write.** a's `rotate` becomes its sampled value plus mix · Δa, and b's its sampled value plus mix · Δb, with mix sampled at t and clamped to [0, 1].

wrap is the [drive's wrap](correctives.md#drive-by-an-angle), with its seam tolerance: it maps an angle into (−180, 180], and a wrapped value below −180 + 1e-9 reads 180.

A `rotate` turns about the pivot after scale and skew, so adding Δa to a's `rotate` turns a and everything inside it rigidly about A in the parent space, whatever a's own scale and skew. At mix 1 the joint lands on J* and the tip on A + c·u.

### What follows

- **Bend, in a picture.** With `cw` the joint lies clockwise of the line from A to the goal, on screen with y down. A chain reaching right bends its joint below that line. A leg reaching down puts its knee to the left. `ccw` is the mirror. The solve runs in the parent's own coordinates, so under a parent mirrored by a negative scale the bend mirrors with the art.
- **Out of reach.** When d > l1 + l2, c = l1 + l2 and k = 0. The chain points straight at the goal and stops short.
- **Too close.** When d < |l1 − l2|, c = |l1 − l2| and the chain folds along u. Nothing stretches.
- **On the root.** When d = 0, u comes from the keyed pose, and a chain of equal bones folds back on itself, its joint a quarter turn from u on the `bend` side.
- **Keys still count.** With mix below 1 the keyed `rotate` of each bone is kept in part. At mix 1 the keyed `rotate` changes nothing that is drawn, because Δ is measured from it.

### Mix takes the shorter way

Δa and Δb are wrapped, so a partial mix turns each bone from its keyed angle toward its solved angle the shorter way round, never through more than 180°. The shorter way changes side where Δ passes ±180. A goal that moves across that line flips a partial-mix pose from one side to the other in one frame, though the fully solved pose moves smoothly. A Δ of exactly ±180, within the seam tolerance, reads +180 and turns clockwise. At mix 0 and at mix 1 there is no flip. Keep a partial mix away from poses where the keyed and solved angles are opposite, or key the bones nearer the solved pose.

### Where the solve holds

Turning a is a rotation in the parent space. Turning b is a rotation in a's local coordinates, and a's own map carries it into the parent space. That is a rotation there only when a scales uniformly and has no skew. So at each sample:

- a's sampled `scale-x` equals its `scale-y`, and its `skew-x` is 0. A negative uniform scale is a half turn and is allowed.
- l1 and l2 are not 0.
- The parent's map to the root is not singular.

b's own scale and skew are free: b turns about its pivot, and its scale only sets l2. The scale and skew of the parent and its ancestors are free too, because the whole solve happens inside their coordinates. The goal is still reached in the root, since a point that coincides in the parent space coincides everywhere.

A sample that breaks one of these is refused, as listed under [at a sample](#at-a-sample).

### World angles

The solve's directions use the same convention as a group's world angle. A drive reads the world angles of the solved bones by the [world-angle rule](correctives.md#world-angle), from their solved `rotate`. When the parent's map to the root has no scale or skew, Δa is exactly the change of a's world angle. Under an unequal scale or a skew it is not, and the world-angle rule accounts for that, as it does for keys.

## Evaluating

Take one instant t of a timeline. Each stage reads only what earlier stages wrote.

1. **Keys.** Sample tracks on their ordinary or [action clocks](performances.md#local-time). Resolve keyed weights with any [saved performances](performances.md#saved-performances) and [host inputs](parameters.md). Resolve [spring outputs](physics.md#evaluating) from these weights. Blend the targets of both sets of weights. A keyed morph may set a chain bone's `rotate` or a target's transform.
2. **IK.** Solve each chain in document order of its `ik`. A chain reads the pose after stage 1 and after earlier chains, and writes its bones' `rotate`.
3. **Springs.** Turn each spring bone by its swing, read from the pose after stage 2. [Springs](springs.md#evaluating)
4. **Driven and combined weights.** Resolve each after the weights it reads. A drive reads world angles after stage 3, so it reads the solved bones. [Correctives](correctives.md#evaluating)
5. **Shape keys.** Blend the targets of driven and combined morphs. Resolve [drawing helpers](performances.md#drawing-helpers) against the resulting transforms before skinning.
6. **Skinning.** Move the blended points of each skinned contour by its bones, solved chains included. [Skinning](skinning.md#order)
7. **Geometry.** Resolve the moved geometry and paint in [scope order](draw-order.md#painting-a-scope) as in the [shape key stages](shape-keys.md#order).

What follows:

- **The keyed `rotate` is the forward pose.** A key, or a keyed morph's target, on a chain bone's `rotate` is the pose that the mix starts from. A property still takes a track or targets, not both. [Tracks or targets](shape-keys.md#tracks-or-targets)
- **Driven and combined morphs cannot move a chain.** A chain's bones and target, and their ancestors on the timeline, are [read groups](correctives.md#what-a-driven-or-combined-morph-may-set). A driven or combined morph that sets their transform is refused, so no stage after springs moves what a chain read.
- **Springs come after.** A spring cannot turn a chain's bone. A chain whose target lies inside a spring bone reads the target before the swing, and a chain inside a spring bone is solved and then carried by the swing. A spring bone inside a chain bone swings with the solved pose. [Springs](springs.md#evaluating)
- **Skins follow.** A chain bone that a skin names moves the skinned points by its solved map. A shape inside a bone moves with it as usual.
- **One pass.** Every chain is solved once per sample, in document order. Chains never read later chains, so there is no iteration. The result is a function of t. Seeking to an instant gives the same pose as playing to it.

### Rest

[Base](animation.md#evaluation) is a sample too. At Base no track applies, and each chain is solved from the authored values with its authored `mix`. A chain bone's [rest](skinning.md#rest) includes that solved turn. If the authored target sits on the tip, the solve turns nothing and the rest is the authored pose. If it sits elsewhere, draw the skinned art in the solved pose that Base shows. Either way the art stays where it is drawn until the target or a bone moves. [Case 05](../conformance/ik/05-skin.nothing)

Because the rest needs it, the conditions of a sample also hold at Base. A chain that breaks one at Base is refused when the document is read.

## What is reported

A strict reader refuses a document with any of these conditions and samples nothing. A best-effort reader may instead report and ignore each refused `ik`, whose bones then keep their keyed `rotate`. Report each at the `<` of the element in the At column, with the message after the element's location. Positions in the messages are examples.

| Condition | At | Message |
| --- | --- | --- |
| Misplaced | ik | `an ik is a direct child of its first bone's parent` |
| Children | child | `an ik holds only tracks on mix` |
| No bones | ik | `missing required attribute bones` |
| Bone count | ik | `an ik names exactly two bones` |
| Not parent and child | ik | `"c3" is not a direct child group of "a3"` |
| Missing attribute | ik | `missing required attribute bend`, and likewise for `target`, `tip-x` and `tip-y` |
| Bad tip | ik | `invalid tip-x "left"; a tip coordinate is a finite number`, and likewise for `tip-y` |
| Bad bend | ik | `bend must be cw or ccw` |
| Bad mix | ik or key | `invalid mix "1.5"; mix is within [0, 1]` |
| Unknown group | ik | `no group has id "hand"` |
| A camera or morph named as a group | ik | `"main" names a <camera>, not a <group>` · `"blink" names a <morph>, not a <group>` |
| Group across a sequence boundary | ik | `group "outer" is declared at 22:3, across a sequence boundary` |
| Group inside a shape | ik | `group "pin" is declared at 48:5 inside a <shape>; an ik reads group transforms only` |
| Group placed by a locator | ik | `group "loc" is placed by a locator at 6:3`, at the group or the ancestor that carries it |
| Target in its chain | ik | `target "toe" lies inside bone "shin" of this chain` |
| Bone in two chains | the later ik | `bone "shin" is already in the chain at 18:5` |
| Forward dependency | the earlier ik | `target "grip" lies inside bone "fore" of a later chain at 27:5` · `bone "toe" lies inside bone "shin" of a later chain at 27:5` |
| A condition of the solve at Base | ik | Any message under [at a sample](#at-a-sample), ending `at Base` |
| Spatial trial | ik | `an ik cannot be inside a <plane>` |

An `ik` that is misplaced is reported with that message only. A group inside both bones of a chain names b. A bone named by two chains is reported as already in a chain, at the later `ik`, and not as a forward dependency. A forward dependency names the chain's bones before its target, and the first later chain in document order. [Correctives](correctives.md#what-is-reported) report a driven or combined morph that moves a chain's bone, its target or an ancestor of one.

### At a sample

These conditions belong to one sample. The document is accepted. A strict reader refuses the sample that meets one and reports it at the `ik`. The message names the requested instant.

| Condition | Message |
| --- | --- |
| First bone not uniform | `bone "thigh" must scale uniformly without skew; it has scale 1.5 × 1 and skew 0 at frame 1` |
| Zero length | `bone "shin" has zero length at frame 1`, naming a when l1 = 0 and b when l2 = 0 |
| Singular parent | `the parent of bone "thigh" has a singular world map at frame 1` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Plant or lift a foot | Keys on the target's transform, or on a group that carries it. No bone changes. |
| Flip a knee | The `ik`'s `bend`. |
| Blend between keyed and solved poses | Keys on `mix`. The keyed `rotate` of each bone is the pose at mix 0. |
| Bake a chain | Replace it with `rotate` keys on its two bones, sampled at each frame. The chain's `ik` is removed. |
| Change where the chain ends | `tip-x` and `tip-y`. |
| Rename a group | The group's `id`, and every `bones` and `target` that names it, with skin `bones` and drive `from` and `to`. |
| Reorder chains | Move an `ik` among its parent's children. Paint order does not change. Only a chain that would then read a later chain is refused. |

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `scene`, `group`, `sequence` | `ik` | | Turns two groups so the end of the second reaches a target group's pivot. |
| attribute | `ik` | `bones` | | The two groups, parent then child. |
| attribute | `ik` | `tip-x`, `tip-y` | | The end of the chain in the second group's local coordinates. |
| attribute | `ik` | `target` | | The group whose pivot is the goal. |
| attribute | `ik` | `bend` | `cw`, `ccw` | The side the joint bends to. |
| attribute | `ik` | `mix` | | How far the solve turns the bones from their keyed angles. |

## SVG interchange

SVG has no inverse kinematics. An exporter writes each chain bone's solved `rotate` as keys at each sample, and reports that the chains are lost.

## Outside this chapter

1. **Longer chains.** A chain has exactly two bones. A foot or a finger with more joints needs another chain or keys.
2. **Stretch, softness and limits.** A bone never stretches, the chain snaps straight at full reach, and a joint has no angle limits. A knee that bends toward the camera is a [corrective](correctives.md) driven by the knee angle.
3. **Pole targets.** The joint's side is `bend`, not a group the joint aims at.
4. **Springs on chain bones.** A [spring](springs.md) cannot turn a chain's bone, because its swing would move the tip off the goal. A spring bone may hang inside a chain's bone or carry a chain.
5. **A non-uniform first bone.** Its sample is refused. Solving in a's own coordinates would let b turn rigidly, but a would then shear what it carries.

## Design evidence

**Precedents.** [Spine IK constraints](https://esotericsoftware.com/spine-ik-constraints) support one or two bones, with a bend direction for two bones and a mix with the keyed pose. Level 1 specifies the two-bone case and solves it directly.

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| The `ik` is a child of the first bone's parent. | A child of a bone, or anywhere. | The parent owns both bones, and the constraint is not hidden inside a bone it turns. |
| The tip is a point in b's coordinates. | A third group, or a length attribute. | A group has no length. One point is the least the chain needs. |
| The goal is a target group's pivot. | A point attribute, or the target's origin. | A foot already turns about pivots. The ankle is a point that the foot carries, and keys on any group that carries it move the goal. |
| `bend` is `cw` or `ccw` on screen with y down. | `left` and `right`, or a sign. | The words describe the joint's side in the coordinates the solve uses, and mirror with a mirrored parent. |
| Solve in the parent's coordinates. | Solve in the root. | Turning a is rigid there for any parent map, and the bend mirrors with the art. |
| Refuse a non-uniform or skewed first bone at the sample. | Allow it with another rule. | It is exactly where turning b stops being a rotation, so the triangle has no meaning. Every other scale and skew is free. |
| Out of reach, point straight at the goal. | Stretch the bones. | The solve preserves the two lengths. |
| `mix` interpolates the wrapped Δ. | Interpolate positions, or unwrapped angles. | Angles keep the bones rigid. The shorter way never spins a limb through more than 180°, at the cost of a stated flip at ±180. |
| IK writes `rotate` only. | Also translate. | A chain is a joint turning. Keys and keyed morphs still place everything else. |
| Chains solve once, in document order, and refuse forward dependencies. | A dependency sort, or iteration. | The document fixes the order, so no implementation chooses, and a chain never reads a pose that changes after it. |
| Keyed morphs act before IK. | After IK. | A keyed shrug moves a hip or a foot before the leg reaches. |
| Driven and combined morphs cannot move what a chain reads. | Solve again after them. | One pass needs no solver of solvers, as for drives. |
| Base solves each chain. | Base leaves chains unsolved. | The rest is the scene an author sees at Base, as for driven morphs. A scene with no keys then draws its art where it is drawn. |

**What ran.** Before this chapter, a working-group study rigged a full-body character's legs with these rules, the foot carrying the ankle through toe and heel pivots, while its arms stayed keyed. The arms showed why IK stays optional: keyed joint angles keep arcs, drag and winding that a solved wrist would lose. The [cases](../conformance/ik/) carry hand-derived expectations for an implementation. [Conformance](../conformance/README.md#ik)
