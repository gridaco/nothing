# Scene format type model

The [WebIDL model](scene.webidl) describes the structure of all 33 Level 1
elements, their Level 2 extensions and the separate perspective trial. The generated [reference](../docs/reference/index.md)
shows legal owners, child slots, exact spellings, defaults, and keyability.
The specification chapters define evaluation, including timing and rendering.
The [vocabulary inventory](vocabulary.tsv) remains the input to existing
format validators.

The standalone preview and N4 exercise the proposed perspective syntax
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
| Which element owns a track, and how do its addresses resolve? | [Animate](../docs/reference/animate.md), [Key](../docs/reference/key.md) | [Property animation](animation.md) | [Property animation cases](../conformance/README.md#property-animation-cases) |
| Which clock controls a sequence and which clock controls its source? | [Sequence](../docs/reference/sequence.md) | [Resolving a composition](sequences.md#resolving-a-composition-at-time-t) | [Moving card](../conformance/composition-card.md) |
| How does a child stay attached to a changing contour? | [Locator](../docs/reference/locator.md) | [Attachment hosts and locators](attached-drawables.md#hosts) | [Attachment conformance](../conformance/README.md#running-the-wider-conformance-cases) |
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
  positive value. Attributes without a key annotation are static.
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
  child slots. Members declared on a trial element inherit that status.
- `[Title="…"]` names an entry. Concrete reference headings use the XML
  tag. `[Summary="…"]` supplies a short page description.
  `[Meaning="…"]` and `[Constraint="…"]` explain the role and restrictions.
  `[Spec="chapter.md#section"]` links to the governing rule. When a member
  gives no rule of its own, it uses its declaring interface or mixin's link.

## Keeping the reference current

The generated reference keeps existing element and owner heading links
stable. A page's ID is the XML spelling for an element and the kebab-case
type or mixin name for a shared definition.

From [the format reference tool](../tools/reference/), run `npm ci`,
`npm run generate`, `npm run check`, and `npm test`. Parity compares every
expanded element context, attribute owner and enum value set, and
animation-only target with the vocabulary. It requires matching
incoming and outgoing child slots. The freshness check reports missing,
stale, and orphan pages. Cardinality, conditional rules, and interpolation
live in the type model and the linked chapters.
