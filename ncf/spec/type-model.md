# Scene format type model

The [WebIDL model](scene.webidl) describes the structure of 50 Level 1
elements, their Level 2 additions and the separate perspective trial.
The generated [reference](../docs/reference/index.md)
shows legal owners, child slots, exact spellings, defaults, and keyability.
The specification chapters define evaluation, including timing and rendering.

The standalone preview, Nothing, [keyword table](../docs/vocabulary.md) and
reference generator use the same [inventory](vocabulary.tsv). A rig element,
an `id` on a group or a track on `order` activates the rig vocabulary in
that document. Without one, a bare `order` remains
[host metadata](README.md#rig-syntax-and-host-attributes). An `action`,
`play`, `follow` or `aim` activates rig syntax. A `performance` belongs
to the placement and leaves the enclosing document's profile unchanged.

The standalone preview and Nothing exercise the proposed perspective syntax
alongside Level 1's 2D cameras. The trial includes the `plane` element, the
camera's perspective fields and the scene's metric scale. The
[perspective optics decision](perspective-camera-optics.md) defines ratified
focus behavior. The [spatial camera proposal](../rfcs/spatial-cameras.md)
describes source syntax under review and discusses further projections.

A stroke's `brush` is part of Level 1 with its stretch type, for opaque ink
artwork. [Brush strokes](brush-strokes.md)

[Level 2](README.md#level-2) adds width profiles, protected ends, tonal PNG
artwork and closure past a lap. The same required, held `brush.type`
also accepts `stretch-progressive` and `scatter` at Level 2.
[Progressive reveal](brush-strokes.md#progressive-reveal) · [Scattered copies](brush-strokes.md#scattered-copies)

## Find the governing rule

| Authoring question | Reference | Governing rule | Evidence |
| --- | --- | --- | --- |
| How does a document resolve its viewport, clock and sources? | [Scene](../docs/reference/scene.md) | [Canvas and clock](README.md#canvas-and-clock), [source-preserving editing](README.md#source-preserving-editing), [diagnostics](README.md#diagnostics-and-evidence) | [Document and patch cases](../conformance/README.md#ownership-and-source-edits) |
| What can paint inside a shape and how does it stack? | [Shape](../docs/reference/shape.md), [Fill](../docs/reference/fill.md), [Paint](../docs/reference/paint.md), [Mask](../docs/reference/mask.md) | [Graphics and coverage](graphics.md) | [Paint stacks, strokes and masks](../conformance/README.md#paint-stacks-strokes-and-mask-coverage) |
| Which point stays fixed while geometry resizes? | [Registration](../docs/reference/registration.md) | [Size, registration and offset](boxed-geometry.md#size-registration-and-offset) | [Boxed geometry cases](../conformance/boxed-geometry/README.md) |
| Does blur read the drawable or earlier paint? | [Filter](../docs/reference/filter.md), [Backdrop filter](../docs/reference/backdrop-filter.md) | [Filters and shadows](filters.md) | [Layer effects](../conformance/README.md#layer-effects) |
| How do I repaint a drawable or a whole frame with a function of my own? | [Shader](../docs/reference/shader.md), [Shader control](../docs/reference/param.md) | [Shaders](filters.md#shaders), [filters on a camera](filters.md#on-a-camera) | [Shader cases](../conformance/README.md#shaders) |
| Which element owns a track, and how do its addresses resolve? | [Animate](../docs/reference/animate.md), [Key](../docs/reference/key.md) | [Property animation](animation.md) | [Property animation cases](../conformance/README.md#property-animation-cases) |
| Which clock controls a sequence and which clock controls its source? | [Sequence](../docs/reference/sequence.md) | [Resolving a composition](sequences.md#resolving-a-composition-at-time-t) | [Moving card](../conformance/composition-card.md) |
| How does a child stay attached to a changing contour? | [Locator](../docs/reference/locator.md) | [Attachment hosts and locators](attached-drawables.md#hosts) | [Attachment conformance](../conformance/README.md#running-the-wider-conformance-cases) |
| How does a contour bend with groups as bones? | [Skin](../docs/reference/skin.md), [Group](../docs/reference/group.md#id) | [Skinning](skinning.md) | [Skinning cases](../conformance/README.md#skinning) |
| How does one keyed weight drive many properties? | [Morph](../docs/reference/morph.md), [Morph target](../docs/reference/morph-target.md) | [Shape keys](shape-keys.md) | [Shape-key cases](../conformance/README.md#shape-keys) |
| How does a joint angle or another weight drive a corrective? | [Drive](../docs/reference/drive.md), [Combine](../docs/reference/combine.md) | [Correctives](correctives.md) | [Corrective cases](../conformance/README.md#correctives) |
| How does a leg reach a foot that is keyed? | [IK](../docs/reference/ik.md) | [Inverse kinematics](inverse-kinematics.md) | [IK cases](../conformance/README.md#ik) |
| How does hair swing behind a head that is keyed? | [Spring](../docs/reference/spring.md) | [Springs](springs.md) | [Spring cases](../conformance/README.md#springs) |
| How do several paintings bend together? | [Mesh](../docs/reference/mesh.md), [Warp](../docs/reference/warp.md) | [Painted meshes and warps](painted-meshes.md) | [Mesh cases](../conformance/README.md#painted-meshes-and-warps) |
| How can the same part move in front of another part or behind it? | [Order](../docs/reference/drawable.md#order) | [Draw order](draw-order.md) | [Paint scopes](../conformance/README.md#draw-order) |
| How can one weight switch the visible set of parts? | [Pose](../docs/reference/pose.md) | [Poses](poses.md) | [Pose fades](../conformance/README.md#poses) |
| How does an iris stay inside a moving eye? | [Clip](../docs/reference/clip.md) | [Clips](clips.md) | [Clip cases](../conformance/README.md#clips) |
| Which weights can a host set? | [Morph range](../docs/reference/morph.md#min) | [Parameters](parameters.md) | [Host values](../conformance/README.md#parameters) |
| How can one weight make a second one swing? | [Input](../docs/reference/input.md), [Spring outputs](../docs/reference/spring.md#morphs) | [Physics](physics.md) | [Physics cases](../conformance/README.md#physics) |
| How do several tracks play the same gesture twice? | [Action](../docs/reference/action.md), [Play](../docs/reference/play.md), [Animate](../docs/reference/animate.md#action) | [Actions](performances.md#actions) | [Playback](../conformance/performances/01-actions.nothing), [interruption](../conformance/performances/04-interruption.nothing) |
| How do two placements of the same scene perform differently? | [Performance](../docs/reference/performance.md) | [Saved performances](performances.md#saved-performances) | [Paired placements](../conformance/performances/02-pair.nothing) |
| How does a helper move or turn toward a solved pivot? | [Follow](../docs/reference/follow.md), [Aim](../docs/reference/aim.md) | [Following](performances.md#following), [aiming](performances.md#aiming) | [Helper groups](../conformance/performances/03-helpers.nothing) |
| How do groups, transform pivots and cameras affect coordinates? | [Group](../docs/reference/group.md), [Transform](../docs/reference/transform.md), [Camera](../docs/reference/camera.md) | [Spatial composition](spatial.md) | [Camera cuts](../conformance/README.md#camera-cuts), [drawable blending](../conformance/README.md#drawable-blending) |
| Which fonts and resources do I bind to reproduce the layout? | [Text font fields](../docs/reference/text.md#font-family) | [Font matching and resources](fonts.md#reproducing-a-layout) | [Font resolution cases](../conformance/fonts/README.md) |
| How do I replace a word and preserve its style through reflow? | [Text](../docs/reference/text.md), [Span](../docs/reference/span.md), [Text copy](../docs/reference/text-copy.md) | [Text content and ownership](text.md#content-and-ownership) | [Editable caption and moving card](../conformance/composition-card.md) |
| How do I reveal just one stroke along its contour? | [Trim](../docs/reference/trim.md) | [Contour distance and coverage](contour-trim.md) | [Trim acceptance checks](contour-trim.md#checks-for-implementation-and-review) |
| How do I draw a stroke with artwork that follows its contour? | [Brush](../docs/reference/brush.md) | [Pieces and fitting](brush-strokes.md#pieces), [the artwork file](brush-strokes.md#the-artwork) | [Brushed stroke cases](../conformance/README.md#brushed-strokes) |
| Which perspective rules are ratified and which authoring fields are in trial? | [Camera](../docs/reference/camera.md), [Plane](../docs/reference/plane.md) | [Perspective optics](perspective-camera-optics.md), [spatial camera proposal](../rfcs/spatial-cameras.md) | [Perspective focus pull](../conformance/README.md#perspective-focus-pull) |

Use the [standalone preview coverage](../tools/ncf-preview/README.md#preview-coverage)
and the [authoring readiness record](../AGENT_READINESS.md) to distinguish
recognized source, sampled results, and verified editing operations.

## XML annotations

Each concrete interface declares its case-sensitive XML tag with
`[Xml="…"]`. An `[Abstract]` interface names shared structure or an element
family. WebIDL inheritance and `includes` carry members to each concrete
owner. Abstract interfaces and mixins have their own reference pages.

- Writable members describe XML attributes. The member name gives the
  spelling unless it has an `[Xml="…"]` annotation. `double` uses the finite
  decimal grammar. Enums supply exact legal named values. `DOMString`
  represents a lexical form described by `[Grammar="…"]`. `[Unit="…"]`
  records units.
- `[Required]` means the concrete owner needs an authored attribute.
  `[Default="…"]` records an omitted value or resolution rule.
  `sampled <attribute>` refers to another field's sampled value.
  `[DefaultOverride="member=value"]` changes an inherited default.
  `[ValuesOverride="member=a,b"]` narrows an inherited enum for one owner.
  Both use the WebIDL member name. `[Constraint="…"]` records conditional
  requirements such as paired fields, type-specific geometry and leaf copy.
- `[Keys=Scalar]`, `[Keys=Color]`, `[Keys=PointList]`, and `[Keys=Path]`
  use the corresponding continuous interpolation rules. `[Keys=Hold]`
  permits held changes. The trial's `[Keys=Focus]` uses scalar interpolation
  between positive f-numbers and holds when crossing between zero and a
  positive value. `[Keys=Control]` on a shader's control uses scalar
  interpolation for a number and that of colors for a color. Attributes without a key annotation are static, such as
  the `id` of a group or morph, both attributes of `skin`, a morph target's
  `morph` and `at`, and every attribute of `drive`, `combine` and `spring`.
  On `ik`, `follow` and `aim`, only `mix` takes keys.
  `[Target]` gives an animation-only property its own heading and removes
  it from the XML attribute set. An owner with a keyable attribute or
  logical target admits `animate` children. [Property animation](animation.md)
- Readonly members denote child slots. An interface type gives one child, a
  nullable type gives zero or one, and `FrozenArray<T>` gives zero or more.
  `[Min="1"]` or `[Min="2"]` raises the minimum for a repeated slot. A union
  or abstract type supplies alternatives in the same slot. `[Order="…"]`
  records how source order affects evaluation.
- `[Parents="…"]` lists allowed XML parents, or `document` for the root and
  `property` for an animation. An animation's actual parents follow from
  the keyable properties. `[TrialParents="…"]` records additional parents
  in the spatial trial. `[Status=Trial]` marks trial elements, members and
  child slots. `[Status=Provisional]` marks Level 2 syntax whose rules stand
  in the specification and await the format owner's review. Members inherit
  the status of their declaring element or mixin unless marked separately.
- `[Title="…"]` names an entry. Concrete reference headings use the XML
  tag. `[Summary="…"]` supplies a short page description.
  `[Meaning="…"]` and `[Constraint="…"]` explain the role and restrictions.
  `[Spec="chapter.md#section"]` links to the governing rule. When a member
  gives no rule of its own, it uses its declaring interface or mixin's link.

## Performance ownership

The [performance chapter](performances.md) adds five Level 1 elements.

- A scene declares zero or more actions. Each action has a required
  `id`, a positive `dur` and at least one `play`. Each play requires
  `begin`. Its `rate` and `repeatCount` default to 1, `fill` to `remove`,
  and both fades to zero. Action and play attributes are static.
- A track can name an action on a `group`, `shape`, `morph`, `mesh`,
  `warp`, `ik`, `follow` or `aim` on the scene's 2D timeline. Keys stay
  on the property owner. The static `action` reference changes the key
  addresses to local action time. The first scene action declaration
  activates this meaning for all tracks in the document, including
  earlier ones. With no declaration it remains a host label.
- A sequence referencing a `.nothing` scene accepts one optional
  `performance`. Its required `inputs` attribute holds a static list of assignments.
  Recorded points in that list use the source clock. They do not create
  `animate` children or change which properties can be keyed.
- A group has one optional slot shared by `follow` and `aim`. Each
  requires a static `target` on the same timeline. Only `follow` takes
  `axis`, which defaults to `xy`. Both have scalar `mix` with a default
  of 1 and a sampled clamp to [0, 1]. Neither accepts morph targets.

The new attribute spellings `inputs`, `rate`, `fade-in`, `fade-out`,
`axis` and `action` remain opaque on pre-existing owners outside these
uses, including in rigs. Existing fields such as `target`, `begin` and
`fill` retain their previous owner rules. The five performance elements
require a namespace for [host metadata](performances.md#compatibility).
A namespaced attribute cannot supply any core field.

## Morph targets

A `morph-target` sets continuous properties of its parent. The model marks them `Keys=Scalar`, `Keys=PointList` or `Keys=Path` on owners that admit `morph-target` children. A morph's `weight` is an unbounded scalar by default, with an omitted value of 0. Its tracks follow the ordinary animation rules. The [shape-key chapter](shape-keys.md) defines evaluation. A morph that holds a `drive` or `combine` has no `weight` attribute or track. In the table below it can set contour geometry, opacity and [helper group transforms](correctives.md#what-a-driven-or-combined-morph-may-set).

[Parameters](parameters.md) add bounds and host input. A [physics output](physics.md) supplies a weight in place of keys and excludes host input. Its targets follow the same property rules as keyed weights.

Each set property needs a base. *Default* means the owner may omit the attribute and the target blends from that fixed value. *Authored* means the owner must author the attribute before a target can set it, because the property is required, its default derives from another value, or its track needs an authored base. The range rule applies to the blended sum. *Clamp* takes a closed bound. *Open* refuses the sample that reaches the bound. *Contour* checks the property's own rule, which depends on the sampled contour.

| Owners | Properties | Base | Range after blending |
| --- | --- | --- | --- |
| `shape`, `group`, `sequence` | `translate-x`, `translate-y`, `pivot-x`, `pivot-y`, `rotate` | Default 0 | None |
| `shape`, `group`, `sequence` | `scale-x`, `scale-y` | Default 1 | None |
| `shape`, `group`, `sequence` | `skew-x` | Default 0 | Open, strictly between −90 and 90 |
| `shape`, `group`, `sequence` | `opacity` | Default 1 | Clamp to [0, 1] |
| `shape`, `group`, `sequence` | `u`, `v` | Authored | None |
| `shape`, `group`, `sequence` | `along`, `vertex` | Authored | Contour |
| `sequence` | `gain` | Default 1 | Clamp at 0 |
| `rect` | `width`, `height` | Authored | Clamp at 0 |
| `rect` | `corner-radius` | Default 0 | Clamp at 0 |
| `rect` | `corner-top-left-radius`, `corner-top-right-radius`, `corner-bottom-right-radius`, `corner-bottom-left-radius` | Authored | Clamp at 0 |
| `rect`, `circle`, `ellipse` | `anchor-u`, `anchor-v` | Default 0.5 | None |
| `rect`, `circle`, `ellipse` | `offset-x`, `offset-y` | Default 0 | None |
| `circle` | `r` | Authored | Clamp at 0 |
| `ellipse` | `rx`, `ry` | Authored | Clamp at 0 |
| `line` | `x1`, `y1`, `x2`, `y2` | Authored | None |
| `polyline`, `polygon` | `points` | Authored | None. Same number of pairs |
| `path` | `d` | Authored | None. Same expanded commands and arc flags |
| `stroke` | `stroke-width` | Authored | Clamp at 0 |
| `stroke` | `stroke-miterlimit` | Default 4 | None |
| `trim` | `start`, `end` | Authored | Contour |
| `gradient` | `cx`, `cy`, `x1`, `y1`, `x2`, `y2` | Authored | None |
| `gradient` | `r`, `rx`, `ry` | Authored | Open, greater than 0 |
| `stop` | `offset` | Authored | Clamp to [0, 1] |
| `blur`, `drop-shadow`, `inner-shadow`, `box-shadow` | `sigma` | Default 0 | Clamp at 0 |
| `drop-shadow`, `inner-shadow`, `box-shadow` | `dx`, `dy` | Default 0 | None |
| `box-shadow` | `spread` | Default 0 | None |
| `text` | `x`, `y` | Default 0 | None |
| `text`, `span` | `font-size` | Authored | Open, greater than 0 |
| `text` | `inline-size`, `line-height` | Authored | Open, greater than 0 |

### Painted geometry and draw order

The table covers 100 owner and property pairs. Nine further pairs bring
the total to 109. All are part of Level 1.

- A [mesh or warp](painted-meshes.md) takes a `points` target with the same
  count as its authored list. Even a warp needs an explicit list here.
- A mesh also accepts `x` and `y` with a default of 0 and no bound, and
  `opacity` with a default of 1 and a clamp to [0, 1].
- A shape, mesh, sequence or compositing group takes an
  [`order`](draw-order.md#the-order-attribute) target with a default of
  0 and no bound.

Among these nine pairs a corrective can set points, opacity and order.
Colors, held values and static fields cannot be targets.

## Keeping the reference current

The generated reference keeps existing element and owner heading links
stable. A page's ID is the XML spelling for an element and the kebab-case
type or mixin name for a shared definition.

From [the format reference tool](../tools/reference/), run `npm ci`,
`npm run generate`, `npm run check`, and `npm test`. Parity compares every
expanded element context, attribute owner and enum value set, and
animation-only target with the shared vocabulary.
Parity requires matching incoming and outgoing child slots. The freshness check reports missing,
stale, and orphan pages. Cardinality, conditional rules, and interpolation
live in the type model and the linked chapters.
