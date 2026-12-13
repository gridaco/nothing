# .nothing

**[Read The .nothing scene format](https://nothing.graphics/docs/format)** for
the authoring guides, XML reference, and normative chapters. In this checkout,
start with the [compact authoring guide](llms.txt) or the
[Level 1 specification](spec/README.md).

Version 0.9.0 is the ratified internal rehearsal. Level 1 names the contract
that began as the first review draft, and [Level 2](spec/README.md#level-2) adds to it. The changelog tracks its contract and
tooling changes under Unreleased. The XML has no version field. [Changelog](CHANGELOG.md)

To see an authored frame, run the [Rust SVG preview CLI](tools/ncf-preview/README.md).
It samples a scene at an explicit time and emits a standalone SVG. The
[moving card](examples/composition-card.nothing) exercises editable text,
mask ownership, source timing and group opacity in one preview. In the [animated route](conformance/attached-drawables/02-markers.nothing), each marker stays on its authored vertex as the line changes shape. [Attached drawables](spec/attached-drawables.md)

`.nothing` (dot-nothing) is the canonical text scene format for the Nothing
graphics engine. Internally, NCF stands for Nothing Canonical Format.
The format aims to serve 2D animation and video production in the way
OpenUSD serves 3D scene description. Authors should be able to animate a
scene and apply the same shader to any primitive.

Level 1 represents visual instructions with styles and component instances
already flattened into editable elements. Agents can patch those elements
directly in text, and designers can reach the same properties through a
visual editor. The [Level 1 design doctrine](DOCTRINE.md) guides Level 1.

One stroke can reveal all contours of a path in drawing order. [Compound trim](spec/contour-trim.md#paths-with-several-subpaths)

A stroke can draw its contour with brush artwork. The artwork is fitted to whatever the stroke's trim keeps, so one trim key writes a brush mark on, and the stroke's own paint colors it. N4 and the standalone preview implement the stretched brush, which is part of Level 1 for opaque ink artwork. N4 also draws tonal artwork, a PNG image read by its alpha, a width profile along each piece, protected ends for the artwork and a mark that runs on past its start to close a loop. These four are [Level 2](spec/README.md#level-2), and the standalone preview reports them. [Brush strokes](spec/brush-strokes.md) · [Runnable case](conformance/brush-strokes/01-refit.nothing)

A compound path can use the same authored winding rule for its paint, a geometry mask, or a boolean operand. [Path data](spec/graphics.md#path-data)

Level 1 text requests a family and weight. The host resolves those requests and supplies fallback faces. [Fonts](spec/fonts.md) · [Editable text](spec/text.md)

**Source-preserving round-trip editing** is a primary design goal. Authors
can work directly in the text or through a visual editor. The editor should
trace a selected property back to its original source and patch it in place.
Opening and saving a file without edits should preserve every byte. Entering a rectangle’s width patches the value on its geometry or its active width key. A handle that pins the opposite edge may also need to update drawable translation. Reopening reproduces the edited pose.

Rectangles, circles and ellipses default to center registration. A plain rectangle turns around its center and a width edit grows it equally to the left and right. Use `anchor-u="0"` for a fixed left edge. N4 and the standalone preview implement these rules. [Ratification](rfcs/centered-rectangles.md) · [Boxed geometry](spec/boxed-geometry.md) · [Conformance cases](conformance/boxed-geometry/)

**Authoring intent lives physically beside the property it describes.**
This is why the format favors flat, explicit syntax. A gradient stop carries
its base offset on `<stop>` and its offset animation directly inside that same
`<stop>`. Dragging the stop at an existing key changes that key's value.
We will review the draft for constructs that make it difficult to
locate an authored value or that force a local edit to rewrite unrelated text.

The text exposes the visual intermediate representation directly. A shape owns
one geometry, an optional fill, and any number of strokes. Each fill or stroke can contain multiple paints
in drawing order. [Paint and mask semantics](spec/graphics.md#paint)

**Authoring is non-destructive.** A shape owns its geometry
and paint. An artist can turn a rectangle into an ellipse by changing the
geometry of the same shape. To add a gradient, the artist authors it directly
inside the fill or stroke that uses it. Its stops stay editable on that shape.
Boolean geometry also retains its operands. An artist can move a circular
cutout by editing the circle inside the subtraction. Nesting also identifies
what a mask affects. A group owns its mask, so an editor can reorder the
group's layers and keep the same mask on the group. [Boolean geometry](spec/graphics.md#boolean-geometry) · [Mask ownership](spec/spatial.md#compositing-and-coverage)

This ownership matters in animation and video production. A shot can keep
following the same shape as its geometry changes, and a color edit can stay
local to that shot's artwork. Managing shared design-system styles belongs
at a higher layer.

For video production, the working draft uses `sequence` to place footage, audio,
and editable graphics on a shared timeline. A shot can itself be placed inside another
scene as a compound clip. Author cuts in scene frames or exact seconds and source in-points in exact seconds. Sampling the parent at an explicit time determines
the local time for each nested composition, its animations, and its sound.
[Audio, video, and nested sequences](spec/sequences.md)

Appearance, geometry, and sound properties are animatable by default.
The property type determines how its values change between keys. Authors can place
keys on frames at the scene's declared rate or at exact instants in seconds.
Picture and audio use the same interpolation rules, so an audio fade can be
sampled between picture frames. [Property animation](spec/animation.md)

Review each primitive against the animation model. Identify which element
owns each property, what a key can store, and what value a sample between
keys should produce. Test an edit to the primitive itself as well as a
change to its enclosing shape. [Gradient animation cases](conformance/README.md#gradient-animation)

**Layer blending.** Groups pass through by default. Shapes and placements default to normal. Multiply and screen combine an assembled picture with its destination. [Layer blend modes](spec/spatial.md#compositing-and-coverage)

**Common image effects have editable owners.** A drawable can run blur, drop shadows and inner shadows in sequence. A backdrop blur on the same drawable samples earlier paint through its geometry or mask. A rectangle can draw independent outer and inset shadows from its geometry. [Effects contract](spec/filters.md) · [Runnable example](examples/layer-filters.nothing)

Other production techniques
give us cases to test. An editor might offer a typewriter preset, while the
document records the editable text, the affected units, and how their
properties change over time. A new core operation should have a meaning
that can be specified independently of any particular effect.

The first milestone is conversion in both directions between SVG and `.nothing`,
starting with a [fixed-viewport rectangle and its expected edit](conformance/rectangle.md). Variants share an element when their
structure, meaning, and rules agree and the shared form is practical to edit.
For example, every gradient uses `<gradient>`, with its geometry selected by
`type`. Within that structure, the format uses SVG spellings wherever the
semantics match. In the long term, the format aims to represent any SVG
document and to support 3D scenes. [Working draft](spec/README.md)

Paths use the same `d` command strings as SVG 2, including compact syntax, relative commands, and elliptical arcs. [Path contract](spec/graphics.md#path-data) · [Runnable example](examples/path-syntax.nothing)

Scenes can declare named 2D cameras. Hold keys switch between views, and
scalar keys animate camera framing on the scene clock. A perspective camera trial uses transformed planes carrying editable 2D artwork and supports animated lens focus. The optical behavior is ratified. Spatial authoring syntax, units and defaults remain under review. [2D camera contract](spec/spatial.md#cameras) · [Perspective optics](spec/perspective-camera-optics.md) · [Run the focus trial](conformance/README.md#perspective-focus-pull)

**Character and rig motion is a draft.** The standalone preview reads the
[proposed chapters](spec/README.md). These extensions are outside Level 1 and Level 2.
N4 does not read live rigs. The [painted head](rfcs/rig-primitives/README.md)
uses [painted meshes and warps](spec/painted-meshes.md) to show draw order, poses, clips, parameters and physics.

A path, polyline or polygon can bend with groups used as bones. The art is drawn once at rest, and keyed bones move its weighted points. The standalone preview implements the chapter and passes its hand-derived cases. N4 does not implement it yet. [Skinning](spec/skinning.md) · [Cases](conformance/README.md#skinning)

A group can declare named weights, and targets inside it give values that paths, transforms, opacity and other continuous properties reach at each weight. One keyed weight then drives a whole pose. Targets can reshape a skinned contour at rest before its bones move it. The standalone preview implements the chapter and passes its hand-derived cases. N4 does not implement it yet. [Shape keys](spec/shape-keys.md) · [Cases](conformance/README.md#shape-keys)

A morph's weight can follow the angle between two bones or other weights instead of keys, so a corrective drawn at rest comes in as a joint bends. The chapter has hand-derived cases. The standalone preview implements it and passes them. N4 does not read it yet. [Correctives](spec/correctives.md) · [Cases](conformance/README.md#correctives)

A group, or a chain of nested groups, can swing behind the motion that carries it and settle, such as hair behind a turning head, on a fixed step that makes seeking equal playing. The chapter has cases with derived expectations. The standalone preview implements it and passes them. N4 does not read it yet. [Springs](spec/springs.md) · [Cases](conformance/README.md#springs)

Two groups can turn so that the end of the second reaches a keyed target, such as a leg reaching a foot, with a chosen bend side and a mix with the keyed pose. The chapter has hand-derived cases. The standalone preview implements it and passes them. N4 does not read it yet. [Inverse kinematics](spec/inverse-kinematics.md) · [Cases](conformance/README.md#ik)

The [SVG ↔ .nothing crosswalk](docs/svg-crosswalk.md) maps each SVG 2 element
to the draft and tracks property-level gaps and round-trip losses.

**The format describes the shot an editor consumes.** An editor can derive
caption timing from speech or offer a pan preset. The saved document carries
the copy, span keys, source timing, transforms, and coverage needed to
reproduce the authored shot at any requested instant. Prepared footage is
a valid source when the artist's edit concerns its placement.

The [linked artwork example](examples/linked-artwork/scene.nothing) uses one external SVG for a moving picture and an alpha mask. Both placements use ordinary image paint.

The [moving card](examples/composition-card.nothing) is the review example. Its shared picture source has an animated scene background that follows its viewport. Its left aperture rounds one corner while three others retain their shared radius.
Slip one panel by six frames, replace a word in the caption, or reveal one
of two strokes. Then scale and fade them together. Each edit has a distinct
source owner and an [expected result](conformance/composition-card.md).
The next open design questions include layout-derived text choreography and
portable host-defined effects. [Milestone checklist](TODO.md#planned-milestones)

## File names

`.nothing` names the Level 1 text form. Naming for binary and packaged forms
is deferred. The earlier `.n0.xml` dialect has its own tools and fixtures.
[Dated NCF migrations](migrations/README.md) · [Earlier fixture provenance](docs/n0-xml-migration.md)

## Layout

| Location | What contributors maintain there |
| --- | --- |
| [Format specification](spec/README.md) | Normative Level 1 behavior lives in the chapters. The [structural model](spec/scene.webidl) describes XML ownership, types, defaults, and keyability. The [shared inventory](spec/vocabulary.tsv) records spellings by owner. [General rig drafts](spec/rig-draft-vocabulary.tsv) and [painted rig drafts](tools/ncf-preview/src/draft-vocabulary.tsv) extend it for readers that implement them. |
| [Format documentation](docs/README.md) | Author guides, supporting rationale, and migration notes are authored. The XML reference and keyword table are generated from format-owned inputs. |
| [Format RFCs](rfcs/README.md) and [repository working groups](../docs/wg/index.md) | Format proposals and their decision history live in `ncf/rfcs/`. Repository-wide research and working-group records live in `docs/wg/`. Accepted format behavior belongs in the specification. |
| [Conformance](conformance/README.md) and [format fixtures](fixtures/README.md) | Case-specific scenes and independently prescribed observations stay with their cases. Reusable format test inputs stay in `ncf/fixtures/`. Shared fonts come from the pinned [repository fixtures](../fixtures/), with the synthetic arithmetic font beside its conformance case. |
| [Format examples](examples/README.md) and [N4 examples](../n4/examples/) | `ncf/examples/` owns canonical format authoring specimens. A documentation example may also originate in conformance. N4 owns product and engine examples under `n4/examples/`. |
| [Format tools](tools/) | `ncf/tools/` owns the reference generator, vocabulary tooling, and standalone Rust SVG preview. |
| [Checked documentation media](docs/media/) | The generated bundle holds manifests, sampled lossless WebPs, and downloadable source copies. The format CI verifies the bundle against authored scenes and independent expectations. |
| [Website publishing](../www/README.md) | `www/` adapts format-owned content for the public manual, search, and text exports. Development and builds stage checked media at `/format/`. |
| [Changelog](CHANGELOG.md) and [source migrations](migrations/README.md) | The changelog records format and tooling decisions. `ncf/migrations/` owns dated source rewrites for scenes authored under earlier contracts. [Release status](RELEASING.md) |

## Start here

- Contributor workflow and repository instructions. [CONTRIBUTING.md](CONTRIBUTING.md) · [AGENTS.md](AGENTS.md)
- Compact authoring guide, full-text manual, and implementation evidence. [llms.txt](llms.txt) · [llms-full.txt](llms-full.txt) · [Implementation support](AGENT_READINESS.md)
- Issue tracking, change history, and release status. [ISSUES.md](ISSUES.md) · [CHANGELOG.md](CHANGELOG.md) · [RELEASING.md](RELEASING.md)
