# Skinning

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A path, polyline or polygon can move its points with groups. A `skin` inside the geometry names the groups, called its bones, and gives every point a weight for each. At each instant a point moves by the weighted motion of its bones since their rest pose. The rest pose is the scene at Base. The art is drawn once, at rest, and the bones bend it.
[Spatial composition](spatial.md) · [Cases](../conformance/skinning/) · [Guide entry](../llms.txt)

The chapter adds one element, `skin`, and one attribute, `id` on a group. A bone is an ordinary group. Nothing else marks it, and its own content draws as before.

## A bar that bends

```xml
<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
  <group id="a"/>
  <group id="b" pivot-x="100" pivot-y="30">
    <animate attributeName="rotate" fill="freeze">
      <key frame="0" value="0" ease="hold"/>
      <key frame="1" value="45" ease="hold"/>
      <key frame="2" value="90"/>
    </animate>
  </group>
  <shape>
    <path d="M40 20 L100 20 L160 20 L160 40 L100 40 L40 40 Z">
      <skin bones="a b" weights="1 0  .5 .5  0 1  0 1  .5 .5  1 0"/>
    </path>
    <fill><paint><solid color="#000000FF"/></paint></fill>
  </shape>
</scene>
```

The path has six points. Each pair of weights is one point's row, one weight for `a` and one for `b`. The left end follows `a`, which does not move. The right end follows `b`. The two middle points follow both, half and half.

At frame 2, `b` has turned 90° clockwise about the joint (100, 30). The right end hangs down, with its corners at (110, 90) and (90, 90). The top middle point would turn with `b` from (100, 20) to (110, 30). Half of that motion puts it at (105, 25).

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | `b` is at its authored rotation. Every point is where `d` puts it. |
| Frame 1 | `b` has turned 45°. The right end's corners are at (149.497, 65.355) and (135.355, 79.497). The middle points are at (103.536, 21.464) and (96.464, 38.536). |
| Change both middle rows to `0 1` | The middle points turn fully with `b`. At frame 2 they are at (110, 30) and (90, 30). |
| Move the shape into `b` | No point moves. The shape now paints as part of `b`. |
| Set `opacity="0.5"` on `b` | The bar does not fade. A bone's opacity applies to its own content, not to what it skins. |

## Group IDs

A `group` may carry an `id`. An ID is nonempty and case-sensitive. It uses only ASCII letters, digits, underscores or hyphens, like a camera ID. A skin names its bones by ID. An ID has no other effect on the sample.

Groups, cameras, [morphs](shape-keys.md#morph-ids) and [meshes](clips.md#the-clip-element) share one ID space per document. A document includes the content of its inline sequences. A scene placed by `sequence href` is another document. It may reuse an ID, and its skins name its own groups.

An `id` is static. It takes no track.

An unqualified `id` on a group activates [rig syntax](README.md#rig-syntax-and-host-attributes).
A qualified attribute such as `host:id` remains host metadata and never names
a bone. Preserve its spelling and value on unrelated edits.

## Bones

A skin's `bones` names groups of its own document. Each one is a bone of that skin. A group is a bone only because a skin names it. Several skins can name the same group.

A bone meets three conditions:

- **The same timeline.** The skin and the bone have the same nearest enclosing inline sequence, or neither has one. A sequence's own placement properties belong to the enclosing timeline.
- **Outside every shape.** A bone has no `shape` ancestor. A group inside a shape is attached to its host, whose geometry may itself be skinned.
- **No locator.** Neither the bone nor any of its ancestors on the timeline carries `u`, `v`, `along` or `vertex`. A locator reads geometry, and a bone's place must not.

A bone's place therefore depends only on transform attributes and their tracks. Otherwise a bone can be anywhere on the timeline: in another subtree, or as an ancestor of the skinned shape.

The skinned shape follows the same locator rule. Neither it nor any of its ancestors on the timeline carries a locator. It may sit inside another shape. Without a locator it keeps its frame at its host's origin.

## The skin element

`<skin>` is a direct child of a `path`, `polyline`, `polygon` or [`mesh`](painted-meshes.md#evaluating-the-mesh), at most one per element. It has no children and takes no drawing slot. For vector art the geometry that holds it is the *skinned contour*, and its shape is the *skinned shape*. For a mesh, the mesh itself owns the placement and supplies one weight row per image point.

| Attribute | Value |
| --- | --- |
| `bones` | Required. One or more group IDs separated by whitespace, each listed once. Their order gives the weight columns. |
| `weights` | Numbers separated by whitespace or commas. A comma carries no meaning. Required with two or more bones. A one-bone skin may omit it, and every weight is then 1. |

### Points

A point of a `polyline` or `polygon` is one pair of its `points`. A point of a `path` is one coordinate pair of a command, in source order, after implicit repetitions are expanded. Control points count. An `M` or `L` has one point, a `Q` has two and a `C` has three. `Z` has none. A path or point list with no coordinates has no points.

The path `M40 60 C80 60 120 60 160 60 L160 80 L40 80 Z` has six points. The second and third are the cubic's handles.

### Weights

`weights` is dense. It holds one row per point, in point order. Each row holds one weight per bone, in `bones` order. A skin with n points and k bones has exactly n × k weights.

Each weight is a finite number in the [number grammar](README.md#source-and-names), and none is negative. Each row sums to 1 within 0.001, so its sum lies in [0.999, 1.001]. A sum within 1e-9 of either bound counts as inside it. Each row is then divided by its sum. `.333 .333 .333` is accepted and read as thirds. A row of zeros is refused. A point can have any number of bones.

### Path commands

A skinned `d` uses absolute `M`, `L`, `C`, `Q` and `Z` commands only. A lowercase `z` is read as `Z`. Relative commands, `H`, `V`, `S`, `T` and `A` are refused. Under a blended map a horizontal line need not stay horizontal, a reflected handle need not stay reflected and an arc need not stay an arc. A skinned path may have several subpaths.

### Static

A skin takes no track. The skinned contour's `d` or `points` takes no track. A [morph target](shape-keys.md#skinned-contours) may still set it, because a target is not a track. The geometry's other properties, such as `fill-rule`, keep their tracks.

## Rest

The rest pose is the scene at Base. Every transform attribute has its authored value or its default, and no track applies. A bone's rest includes all of its transform attributes and those of its ancestors: translate, pivot, scale, skew and rotate. An [IK chain](inverse-kinematics.md#rest) is solved at Base from these values, so a chain bone's rest includes its solved turn. A [spring](springs.md#rest) does not swing at Base, so a spring bone's rest has no swing. Include [following and aiming](performances.md#drawing-helpers) in the rest transforms before binding any points.

At Base a keyed morph has its authored `weight` and no track. So a morph with a nonzero authored weight that targets a bone's transform is part of that bone's rest, and the art stays where it is drawn at Base. A keyed weight is a track, so its targets move the bone away from rest. A driven or combined morph resolves at Base from the Base values it reads, so its targets on a bone's transform are part of the bone's rest too. [Correctives](correctives.md#rest)

**Bind = rest.** The skin binds each point where it is drawn at rest. No bind matrices are stored. Keying a bone, or one of its ancestors, away from its authored values moves the points the bone carries. A bone whose map equals its rest map moves nothing.

A bone or skinned shape whose rest map is singular is refused. An authored scale of 0 makes it singular.

## Evaluating

Take one instant t of the skin's timeline.

- The **root** is the timeline's coordinate space. For a scene's content it is the scene's coordinates before its camera. For an inline sequence's content it is the sequence's content coordinates before its own placement.
- The **map** of a group or shape composes its own [local map](spatial.md#local-to-parent) with each ancestor's, out to the root, at t. Its **rest map** does the same at Base.
- Wᵢ(t) is bone i's map and Wᵢ⁰ its rest map. O(t) is the skinned shape's map and O⁰ its rest map.
- Bᵢ(t) = O(t)⁻¹ · Wᵢ(t) is bone i measured in the skinned shape's local coordinates, the coordinates the contour is written in. At rest, Bᵢ⁰ = (O⁰)⁻¹ · Wᵢ⁰.

A point p of the contour, as authored, is drawn at

```text
p′ = Σᵢ wᵢ · Bᵢ(t) · (Bᵢ⁰)⁻¹ · p
```

in the shape's local coordinates. Here wᵢ is the point's weight for bone i, divided by its row's sum. O(t) then places the contour like any geometry. Because each row sums to 1, the same point lies in the root at

```text
O(t) · p′ = Σᵢ wᵢ · Wᵢ(t) · (Wᵢ⁰)⁻¹ · O⁰ · p
```

### What follows

- **Only bones move points.** O(t) cancels. A track on the shape's own transform, or on an ancestor that is not a bone, moves no skinned point. The shape's authored transform places the art at rest.
- **Once, not twice.** A bone inside an animated group carries its points with that group once. A shape inside its own bone moves with the bone once.
- **Rigid attachment.** With one bone, the shape moves as that bone has moved since rest. It keeps its own place in paint order, which can be far from the bone's subtree.
- **Whole transforms.** A bone's scale stretches what it carries and its skew shears it.
- **Rest.** While every bone's map equals its rest map, each point is where its authored transforms put it.

### What still applies

Skinning moves points and changes nothing else.

- **Paint order** is the skinned shape's place in the tree.
- **Appearance.** The opacity, masks, filters and blend modes of the shape and its ancestors apply as before. A bone's opacity, mask and filters apply to its own content, not to what it skins.
- **Local drawing.** Fills, strokes, paints, trims and attached drawables are drawn in the shape's local coordinates and placed by O(t). A scale track on an ancestor therefore widens a skinned stroke, though it moves none of its points.
- **A collapsed map.** If O(t) is singular, the shape draws nothing, like any [collapsed drawable](spatial.md#local-to-parent). A bone whose map is singular at t collapses the points it carries. That is allowed.

### Shape keys

Morph targets that set a skinned contour's `d` or `points` blend its points in rest space first. The point p above is the authored point blended by those targets at t, and skinning then moves the blended point, so a target's offset turns with the bones that carry it. [Shape keys](shape-keys.md#skinned-contours) · [Case 12](../conformance/skinning/12-key-then-skin.nothing)

### What reads the skinned contour

At t the skinned contour replaces the authored one for everything that reads the shape's geometry. That includes fill and stroke coverage, trim lengths, bounds, and the contour and vertices that [attached drawables](attached-drawables.md) use. It also includes a mask whose source is the shape and a boolean that uses the shape as an operand. The vertices of a skinned path are the skinned end points of its segments.

### Order

1. Sample each property at its owner's time, applying [action clocks and saved performances](performances.md) where present. Keyed morphs' targets blend the properties they set.
2. Solve each IK chain in document order. It turns its bones' `rotate`. [Inverse kinematics](inverse-kinematics.md#evaluating)
3. Turn each spring bone by its swing. [Springs](springs.md#evaluating)
4. Resolve driven and combined weights, and blend their targets. A skinned contour's `d` or `points` may be set by either kind of morph. [Correctives](correctives.md#evaluating)
5. Resolve [drawing helpers](performances.md#drawing-helpers), then compute each bone's map and rest map. Neither reads geometry.
6. Move the blended points of each skinned contour.
7. Resolve the geometry as usual: attachments, trims, masks, booleans and paint.

Skins do not read each other, so their order does not matter and there is no cycle. The result is a function of t. A spring bone carries the history of its spring, and seeking to an instant still gives the same contour as playing to it.

## What is reported

A strict reader refuses a document with any of these conditions and samples nothing. A best-effort reader may instead report and ignore each refused skin or ID, and draw the contour as authored. Report a malformed ID at the group that carries it, and a duplicate ID at its later declaration. Report every other condition at the `<` of the skin, with the message after the element's location.

A reader checks a skinned `d`'s commands before it counts points. Points and commands are counted from 1, after implicit repetitions are expanded.

| Condition | Message |
| --- | --- |
| Duplicate ID | `duplicate id "arm" (first declared at 3:3)` |
| Malformed group ID | `id must be nonempty and use only ASCII letters, digits, underscores or hyphens` |
| Skin misplaced | `a skin is a direct child of <path>, <polyline>, <polygon> or <mesh>` |
| Second skin | `a second <skin> on this <path> (first at 13:7)` |
| Children | `a skin has no children` |
| No bones | `bones must name one or more groups` |
| Bone listed twice | `bone "a" is listed twice` |
| Unknown group | `no group has id "hand"` |
| A camera named | `"main" names a <camera>, not a <group>` |
| A morph named | `"smile" names a <morph>, not a <group>` |
| Across a sequence boundary | `group "outer" is declared at 22:3, across a sequence boundary` |
| Bone inside a shape | `group "pin" is declared at 48:5 inside a <shape>; a bone is placed by group transforms only` |
| Bone placed by a locator | `group "loc" is placed by a locator at 6:3`, at the bone or the ancestor that carries it |
| Skinned shape placed by a locator | `the skinned shape is placed by a locator at 11:3` |
| Singular rest | `the rest map of group "flat" is singular` · `the rest map of the skinned shape is singular` |
| Weights omitted | `missing weights; only a one-bone skin may omit them` |
| Weight count | `7 weights for 4 points × 2 bones; expected 8` |
| Bad weight | `invalid weight "-0.5" at point 1; a weight is finite and not negative` |
| Row sum | `point 2 weights sum to 0.99; each point's weights sum to 1 within 0.001` |
| Command | `a skinned d uses absolute M, L, C, Q and Z only (command 2 is H)` |
| Keyed contour | `d is keyed by <animate> at 51:7; a skinned contour takes no track`, and likewise for `points` |
| Spatial trial | `a skin cannot be inside a <plane>` |

The positions in the messages are examples. Skinning is not part of the spatial trial, so a skin inside a `plane` is refused.

## Editing

| Gesture | Source patch |
| --- | --- |
| Pose a bone | A key on the bone's transform attribute. No point or weight changes. |
| Move a point of the art | The contour's `d` or `points`. Its weight row stays. |
| Reshape the art with a pose | A morph target's `d` or `points`. The pose is drawn at rest, and the bones carry it. |
| Change a bone's rest | The bone's authored attribute. The art at rest does not move. Posed instants change, because the bone's keys now differ from its rest by other amounts. |
| Insert or delete a point | A structural edit. The editor inserts or removes that point's row in `weights`. |
| Paint weights | The `weights` value. |
| Add a bone | Its ID at the end of `bones`, and one more weight in every row. |
| Rename a group | The group's `id` and every `bones` list that names it. |
| Move the skinned shape in the tree | Its paint order changes. Its points stay if its rest map is unchanged. |

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `path`, `polyline`, `polygon`, `mesh` | `skin` | | Moves points with weighted bone groups. |
| attribute | `group` | `id` | | Names the group in the document. |
| attribute | `skin` | `bones` | | The bone groups, in weight-column order. |
| attribute | `skin` | `weights` | | One row per point and one column per bone. |

## SVG interchange

SVG has no skinning. An exporter writes the skinned contour at each sample as `d` or `points` keys in the shape's local coordinates, and reports that the bones are lost.

## Outside this chapter

These were considered and left out. None is blocked by the rules above.

1. **Rotation-preserving blends.** Points blend linearly. A joint that turns far pinches its middle points. Dual-quaternion blending is not adopted. Add points or helper bones near the joint.
2. **Stretch and stops.** A bone has no length and no limits.
3. **Keys on a skinned contour.** A skinned contour takes no track at all, even one whose structure stays fixed. Morph targets reshape it instead.
4. **A rig pasted twice.** IDs are unique per document, so a pasted rig needs its groups renamed. A rig placed as its own scene keeps its IDs.
5. **Bounds for culling.** A skinned contour's bounds change with each sample. Nothing normative is said about a conservative bound.
6. **Other geometry.** A `line`, `rect`, `circle`, `ellipse`, `text` or `boolean` takes no skin. Write a path or point list instead.
7. **The spatial trial.** Skinning on a `plane`.

## Design evidence

**Precedents.** [Spine weights](https://esotericsoftware.com/spine-weights) assign the influence of several bones at each vertex. NCF uses linear blend skinning with the authored scene at Base as its bind pose.

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A bone is an ordinary group, named by `id`. | A bone element with a length. | A group already owns a pivoted transform and its tracks. A group can carry content and be a bone at once. |
| Bind = rest = Base. | Stored bind matrices. | Nothing has to stay in sync. The rest is what an author sees at Base, and changing it is one attribute. |
| Bones act in the skinned shape's coordinates, so only bones move points. | Bones in the root, then the shape's ancestors applied again. | A bone and its shape under the same animated group would otherwise carry the points twice. |
| Paint order comes from the tree. | From the bone. | A rigid attachment can paint beneath other art, such as a hand behind a hip. |
| Dense weight rows. | Sparse pairs of bone and weight. | One row per point lines up with the points and is simple to check. |
| Rows sum to 1 within 0.001 and are normalised. | Exact sums, or any positive sum. | Weights written to three decimals rarely sum exactly to 1. A wider tolerance would hide painting mistakes. |
| Absolute `M`, `L`, `C`, `Q` and `Z` only. | Any path data. | A blended map does not preserve `H`, `V`, `S`, `T`, `A` or relative offsets. |
| A skinned contour takes no track. | Keys and a skin together. | The contour's motion has one owner. |
| Bones lie outside shapes and carry no locator. | Allow them. | A bone that reads geometry could depend on a contour it moves. |
| Groups, cameras and morphs share IDs. | Separate spaces. | An ID names one thing, and a skin that names a camera or a morph gets a clear report. |
| A shape's own transform places the art at rest. | It moves the points too. | The art is drawn once where the author sees it at Base. Moving it is the bones' job. |
| Drawing stays in the shape's local coordinates. | Draw the skinned contour in the root. | Strokes, paints and attachments keep one coordinate system with or without a skin. |

**What ran.** Before this chapter, a working-group study rigged two characters with these rules, and three authors new to them wrote skinned scenes correctly at the first attempt. The [cases](../conformance/skinning/) carry hand-derived expectations for a second implementation: nine scenes with numeric points and pixel probes, and three scenes of refusals that cover every message above. The format's previewer implements this chapter and passes every case. [Conformance](../conformance/README.md#skinning)
