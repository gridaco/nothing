# NCF Level 1 specification

**Ratified internal rehearsal · 0.9.0.** A `.nothing` file describes an editable 2D scene. The same
source can be opened as artwork, sampled at a time, or placed in another
composition. Level 1 defines the meaning of the source independently of any
renderer, editor, or conversion tool. “Level 1” names this specification, and
the rules it marks [Level 2](#level-2) extend it. Neither introduces a version
attribute. See [brush compatibility](#brush-compatibility) for host metadata. The first review draft and
subsequent contract decisions are listed under Unreleased. [Changelog](../CHANGELOG.md)

Start here for the document contract. The chapters below define how its
contents evaluate. A rule marked open identifies a limit of Level 1.

| Chapter                           | What it defines                                                                                                   |
| --------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| [Graphics](graphics.md)                | Shape geometry, editable boolean operands, multiple paints and strokes, gradients, images, masks, and compositing |
| [Still images](still-images.md) | Image paints and mesh textures share PNG, JPEG, static WebP, single-image GIF and static SVG, including `viewBox` sizing, color and alpha. [Level 1 decision](../conformance/still-images/README.md#level-1-ratification) |
| [Boxed geometry](boxed-geometry.md) | Registration, contour displacement and resize behavior for rectangles, circles and ellipses |
| [Image effects](filters.md) | Drawable-owned backdrop blur, ordered source filters, Gaussian blur, alpha-based drop and inner shadows, outer and inset rectangle shadows, and an author's own shaders |
| [Animation](animation.md)         | Property ownership, base values, key addresses, interpolation, repetition, and seeking                            |
| [Sequences](sequences.md)         | Placement of picture, sound, and nested compositions, local clocks, and audio mixing                              |
| [Attached drawables](attached-drawables.md) | Placement on bounds, a contour or a vertex, host ownership, facing and paint order |
| [Spatial composition](spatial.md) | Groups, local coordinates, pivots, cameras, mask ownership, and composited opacity                                |
| [Fonts](fonts.md) | Family and weight requests, host font sources, coverage fallback and reproducible layout |
| [Text](text.md)                   | Editable copy, styled spans, font input, line layout, and replacement keys                                        |
| [Contour trim](contour-trim.md)   | Select a distance interval for one stroke while retaining its source geometry                                     |
| [Brush strokes](brush-strokes.md) | Lay artwork along the pieces of contour a stroke keeps, colored by the stroke's paint                             |

## Character and rig motion

All twelve chapters entered Level 1 on 2026-12-14. The standalone
[preview](../tools/ncf-preview/README.md) and [Nothing](../../runtime/docs/tests.md#character-and-rig-motion)
read the same source. Start with [Turn and blink](../docs/reference/morph.md)
for a shape key or the [painted head](../rfcs/rig-primitives/README.md) for a rig.

| Chapter | What it defines |
| --- | --- |
| [Shape keys](shape-keys.md) | Named weights, morph targets and in-betweens, how offsets add, and the range rule for blended values |
| [Skinning](skinning.md) | Group IDs, bones, weighted contour points, the rest pose and what reads the moved contour |
| [Correctives](correctives.md) | Morph weights driven by a joint angle or another weight, combined weights, the stage order and what a corrective may set |
| [Inverse kinematics](inverse-kinematics.md) | Two-bone chains that turn toward a target group, the bend side, mixing with keys, and where chains sit in the stage order |
| [Springs](springs.md) | Bones that lag the motion carrying them, the fixed step and its start, resets, the clock under placements, and where springs sit in the stage order |
| [Painted meshes and warps](painted-meshes.md) | Still artwork cut into triangles, skinning and deformation through nested lattices, texture sampling and masks |
| [Draw order](draw-order.md) | Paint order apart from the tree, keyable and set by targets, within scopes that composite |
| [Poses](poses.md) | Parts that take turns showing, selected by a keyed weight and faded by time |
| [Clips](clips.md) | Drawables shown only where named meshes have paint, each where it is at the sample |
| [Parameters](parameters.md) | Keyed morphs with a range that a host may set over time |
| [Physics](physics.md) | Springs that write morphs from weighted inputs, and a scale on every spring |
| [Character performances](performances.md) | Reusable actions and transitions, saved inputs per placement, selective following and one-bone aim |

### Related chapters

Level 1 defines the 2D camera. A separate perspective trial exercises the ratified optical behavior with proposed spatial authoring syntax. [Perspective optics](perspective-camera-optics.md) · [Scene camera RFC](../rfcs/spatial-cameras.md)

A Level 1 brush stretches opaque artwork to fit each trimmed piece.
[Level 2](#level-2) adds tonal PNG artwork, width profiles, protected ends,
closing loops, progressive reveal and scattered copies. [Brush strokes](brush-strokes.md)
An author's own [shaders](filters.md#shaders) are provisional there.

The [scene format type model](type-model.md) describes the 50 Level 1
elements and the spatial trial. The [shared inventory](vocabulary.tsv)
lists their spellings, including the Level 2 extensions.

## A complete document

```xml
<scene width="64" height="64">
  <shape translate-x="28" translate-y="28">
    <rect width="40" height="40"/>
    <fill><paint><solid color="#CD6843FF"/></paint></fill>
  </shape>
</scene>
```

This still has a transparent 64 × 64 canvas. The rectangle is centered at (28, 28), with its upper-left corner at (8, 8). A second fill paint would cover the same rectangle.
A sibling stroke would follow its contour. Changing the canvas width and
changing the rectangle width are distinct edits. To move the entire shape
by a further (4, 8), set `translate-x="32" translate-y="36"` on the shape. Its paints
and mask follow it. Each axis is an independently keyable scalar, with the
same translation semantics as the two components of SVG translation.
[SVG coordinate systems](https://www.w3.org/TR/SVG2/coords.html#TransformProperty)

### Source and names

Use UTF-8 XML 1.0 with one unnamespaced `scene` root. The ASCII vocabulary
is case-sensitive. UTF-8 also accommodates literal copy, filenames and comments.
An XML declaration is optional. XML quoting, numeric character references,
and the five predefined entity references have their XML meanings. The
document grammar admits comments and whitespace between elements. Character
data is significant inside `text` and `span`; elsewhere only inter-element
whitespace is permitted. See [text content](text.md) before indenting mixed
content. A DTD, processing instruction, or unknown element requires a diagnostic. [XML 1.0](https://www.w3.org/TR/xml/)

Hosts can add namespaced metadata to any element. A namespaced attribute
has a distinct expanded name even when its local spelling matches a core
field. On `action`, `play`, `performance`, `follow`, `aim`, `shader` and
`param`, every unqualified attribute must be defined for that element.
Other elements also permit unqualified metadata outside the vocabulary of
Level 1 and [Level 2](#level-2). Apply the [rig activation rules](#rig-syntax-and-host-attributes)
and [owner-specific exceptions](performances.md#compatibility) before
checking core attribute owners and values.

Metadata has no effect on the sampled picture, audio mix or animation.
Source-preserving editors retain it on unrelated edits. A host can supply a list of
well-known attribute names to a spelling checker. That list affects lint
diagnostics only. [Host vocabulary example](../examples/host-labels/README.md)

Read a scalar number as a finite signed decimal in local units unless its
property gives another unit. The lexical form is an optional sign, decimal
digits with an optional fractional part (or a leading dot followed by
digits), and an optional decimal exponent with sign. For example, `8`,
`0.5`, `.5`, and `5e-1` are numbers. Property ranges still apply. Clock
values, frame rates, colors, point lists, and path data have their own
grammars. Resolve names on their owning element. For example, `fill` on
`animate` is an end-of-animation policy. Its spelling as a child of
`shape` introduces a paint operation. [Keyword table](../docs/vocabulary.md)

### Rig syntax and host attributes

Earlier scenes could use names such as `order` or `weight` for opaque
host data. Apply the new rig vocabulary to a document if it contains
any of the following unqualified syntax.

- A `morph`, `morph-target`, `skin`, `drive`, `combine`, `ik`, `spring`,
  `mesh`, `warp`, `pose`, `clip`, `input`, `action`, `play`, `follow` or `aim` element.
- An `id` on a `group`.
- An `animate` with `attributeName="order"`.

These constructs were unavailable to older scenes. Any one activates
the new names throughout the document, including inline sequences.
Each scene placed by `href` makes this choice independently. Previously
reserved attributes keep their owner and value rules in every document.

Without such syntax, the newly introduced attribute names remain opaque.
A static `order` alone leaves paint order unchanged. Give a containing group
an `id` to use static [draw order](draw-order.md) by itself. When adding
a rig, qualify any conflicting host labels first. For example, `host:order`
with a declared namespace remains metadata in either case.
[Compatibility case](../conformance/draw-order/03-host-fields.expect)

A `performance` child records inputs for a referenced scene without
activating the rig vocabulary in its parent. A host label named `action`
on `animate` has meaning for playback only in a document that declares
an action. See [performance compatibility](performances.md#compatibility)
for the owner-specific rules, including in older rigs.

### Canvas and clock

- Supply `width` and `height` together as positive finite numbers to give
  the scene a fixed canvas. Its origin is the top left, x increases right,
  and y increases down. The visible region spans zero to the declared
  width and height. Geometry can extend beyond those boundaries.
- With both dimensions omitted, the caller supplies the viewport for visual
  sampling. A referenced scene without dimensions uses its enclosing
  viewport. Rendering needs a known extent. A lone dimension is an error.
  Changing an object's bounds never implicitly resizes the canvas.
- The first SVG exchange case uses a matching viewport at one local unit per
  CSS pixel. Export resolution is a separate input. Responsive sizing,
  automatic fit on resize, and authored `viewBox` transforms remain open.
  Sources with different dimensions can already be placed at their native
  size and scaled explicitly. [Source coordinates](sequences.md#source-coordinates)
  SVG distinguishes viewport establishment from
  the transform into user coordinates. [SVG coordinate systems](https://www.w3.org/TR/SVG2/coords.html)
- Optional `background="#RRGGBBAA"` fills the resolved scene viewport once,
  beneath all drawable children. The default is transparent black
  (`#00000000`). Background alpha participates in ordinary compositing.
  On resize the fill follows the viewport. A referenced scene uses its own
  resolved viewport and local time. Its placement transforms, clips, masks,
  and fades the entire picture, background included. Inline sequences and
  groups start transparent. The scene owns its background color track.
  [Color sampling](animation.md#property-types-and-exceptions)
- A scene containing a placement, an action or a property track declares `frame-rate`.
  A still containing none of these can omit it. Canvas dimensions
  and frame rate are document settings. Moving a key and changing the rate
  have distinct meanings. [Frame and time addresses](animation.md#key-addresses)

### From source to a sample

A scene can hold shapes, groups, meshes, warps and sequence placements.
The [paint scope](draw-order.md) determines their drawing order.
An optional named 2D camera frames their combined scene coordinates in the
viewport. Camera and action declarations consume no paint slots. [Cameras](spatial.md#cameras)
Start with the sampled scene background and silence. Resolve at Base to inspect
authored properties, or at an explicit instant to obtain animated values.
A nested drawable can take its position from its host’s sampled geometry. Each group passes the enclosing time to its children. For each active
placement, map parent time to source time before resolving its contents.
Resolve [rig motion](shape-keys.md#order) before reading the moved geometry.
Resolve text and its font inputs before using glyph geometry. Each stroke
can select part of the shared contour and can draw it with brush artwork. Apply each drawable's mask, [clip](clips.md)
and opacity to its assembled picture, then place that result in the parent.
Spatial operations preserve the audio mix. A composition
contributes its composited picture and audio mix to its parent. The same
document, resources, viewport, and sampling environment must give the same
result when seeking back to an instant. [Shape evaluation](graphics.md) ·
[Sampling sequences](sequences.md#resolving-a-composition-at-time-t)

### Source-preserving editing

An editor must be able to locate an authored element, property, or key in
the specific source file that owns it. Syntax positions belong to a revision
of that file. Two equal paint values on different strokes are distinct
targets. A nested scene's placement belongs to the parent file, and an edit
to the referenced artwork belongs to the referenced file.

For a save without edits, preserve every byte. For a value change on an
existing attribute, replace only the bytes of the selected value. Preserve
the surrounding quotes, indentation, comments, sibling order, line endings,
and the other occurrences of that value. A literal-copy edit targets the
selected character-data range or held key in its owning text or span. Adding an absent property or a new
key is a structural edit at its owner. Reopening the file must reproduce the
edit. Full-fidelity syntax trees are one precedent for retaining tokens,
trivia, and source locations. The format specifies the observable edit.
[Roslyn syntax model](https://learn.microsoft.com/en-us/dotnet/csharp/roslyn-sdk/work-with-syntax)

### Diagnostics and evidence

A reader can recognize syntax that its renderer cannot evaluate. When a
requested operation encounters malformed source, an invalid owner or value,
a missing resource, or an unsupported construct, a strict reader reports the
reason and refuses that result. A best-effort renderer identifies any
degradation at its source. Include the file and an element or attribute
location. For malformed XML, a byte position or line and column suffices.
Source-preserving tools retain unedited source even when a construct is
unavailable for rendering.

The [rectangle exchange case](../conformance/rectangle.md) supplies a
complete SVG input, native counterpart, expected samples, and a byte-local
edit. The [composition cases](../conformance/README.md) exercise graphics and
timing together. These are expectations for implementations. The
[vocabulary check](../tools/vocabulary.py) checks the authoring examples
against the inventory. The [moving card](../conformance/composition-card.md)
exercises copy replacement, source slip, framing, stroke trim, and group opacity together.

## Level 2

Level 2 is the next level. A rule marked Level 2 adds to Level 1. A reader of
Level 1 alone reports each Level 2 construct it meets at its source, as it
reports any construct it cannot evaluate, and it does not read a Level 2
attribute as host metadata. [Diagnostics and evidence](#diagnostics-and-evidence)

The format owner approved four brush rules on 2026-12-12. These cover
[tonal artwork](brush-strokes.md#tonal-artwork) read from a PNG image's alpha,
a [width profile](brush-strokes.md#width-along-a-piece), [protected ends](brush-strokes.md#protected-ends)
and a stretched mark that [closes a loop](brush-strokes.md#closing-a-loop).
A `stretch` span longer than one lap now continues past its start.
A Level 1 reader reports that span at the trim. [First Level 2 decision](../rfcs/artistic-strokes/README.md#the-approval-for-level-2)

On 2026-12-14 the format owner approved two more brush types for Level 2.
[Progressive reveal](brush-strokes.md#progressive-reveal) keeps the artwork
fixed as trim moves. [Scatter](brush-strokes.md#scattered-copies) selects
whole copies, with [overlap](brush-strokes.md#overlap-of-scattered-copies)
and reproducible [seeded variation](brush-strokes.md#seeded-variation).
Nothing and the standalone preview implement the six rules.
[Conformance cases](../conformance/README.md#brushed-strokes)

### Brush compatibility

A brush requires `type`. Existing `type="stretch"` keeps fitting artwork
to each trimmed piece. Level 2 adds `type="stretch-progressive"` and
`type="scatter"`. A strict reader must report an unsupported type at the brush
or its key. This lets older readers detect an effect that would otherwise
change the animation silently. Both trim endpoints remain independently
animatable. Upgrade consuming readers before exchanging files that use the
new types. A file for an older reader can still use the original stretch
rules or carry a rendered picture of the new appearance.

The first Level 2 rules made `stroke-profile-widths`, `stroke-profile-positions`
and `slice` core names. The new types reserve six more unqualified names
across the vocabulary. They belong to `brush` only. The names are `spacing`,
`phase`, `overlap`, `seed`, `size-variation` and `angle-variation`.
The existing core name `orient` gains a brush owner.

Check host metadata on every element, even when a value also happens to
be valid brush syntax. Move each host use of a reserved name into a host
namespace. For example, declare `xmlns:editor="urn:example:editor"` and write
`editor:seed="blue"`. [Namespace case](../conformance/brush-strokes/20-scatter-boundaries.nothing)

The earlier local experiment used an optional `trim-mode` attribute.
It remains outside the core vocabulary. Readers preserve it as host data
under the [ordinary rules](#source-and-names). Only a producer that knows
it wrote the experiment should convert its progressive values to
`type="stretch-progressive"`, combining any held changes on the `type` track.

### Shaders

**Provisional.** On 2026-12-23 the format owner approved two additions for
building: an author's own [shader](filters.md#shaders) as an operation in a
`filter`, and a `filter` [on a camera](filters.md#on-a-camera). On 2026-12-27
they reviewed the rules and approved two more: a shader finds
[its box](filters.md#what-the-function-works-with) under `bounds()`, and names
that begin with `nothing_` are [reserved](filters.md#the-shader-file). The rule
that a shader never moves shapes now holds for those in a `filter` only, because
[other kinds](filters.md#what-a-shader-cannot-do) may follow. All of it stays
provisional, and they may still change it.

An older strict reader reports the `shader` or the camera's `filter` as an
unexpected element. No saved scene changes its meaning. `name` becomes a core
name on `param` only, so a host label of that name stays metadata everywhere
else. A picture of the result carries the look to a reader without shaders.

## Scope under review

| Area                       | Defined here                                                                          | Decision still needed                                                                    |
| -------------------------- | ------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Content and geometry       | Basic shapes, per-corner rectangle radii, paths and editable boolean geometry                                     | Standalone images, further path and shape coverage                                       |
| Text and layout            | Horizontal text layout, literal mixed content, stable styled spans and held copy      | Selection by laid-out unit, path baselines, inline objects and container layout          |
| Structure and placement    | Geometry attachments, spatial groups, pivoted scale, X-skew and rotation, independent parent and source clocks      | Arbitrary matrices and automatic fitting on resize                                 |
| Appearance and compositing | Local masks, isolated opacity, ordered paints, drawable blend modes, pass-through scopes, source filters, backdrop blur and shadows, and [shaders](filters.md#shaders) at Level 2, provisional     | Additional blend modes and general filters                              |
| Geometry modifiers | Independent strokes, contour trim and [brush artwork](brush-strokes.md), including progressive reveal and scattered copies at Level 2 | [Shape-wide modifiers and derived geometry branches](../rfcs/geometry-modifiers.md) and [further brush controls](brush-strokes.md#outside-this-chapter) |
| Time and exchange          | Local property tracks, [reusable actions](performances.md#actions), unit-speed nested sequences, fixed-viewport rectangle exchange | Cross-rig motion libraries, keyed time remapping and the remaining [SVG crosswalk](../docs/svg-crosswalk.md) |
| Character rigs | Shape keys, skinned contours, correctives, two-bone IK, fixed-step springs, following, aiming and per-placement performances | Multi-parameter grids, [corrective targets](correctives.md#outside-this-chapter), [longer chains](inverse-kinematics.md#outside-this-chapter) and [spring limits](springs.md#outside-this-chapter) |
| Painted rigs | Textured meshes, nested warps, draw order, timed poses, clips, host parameters and spring outputs | Expression presets, parameter defaults, gravity, wind and screen-fixed layers |

The [design doctrine](../DOCTRINE.md) gives the criteria for reviewing these
decisions. The [authoring guide](../llms.txt) teaches the current vocabulary.
