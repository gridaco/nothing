# .nothing

`.nothing` is Nothing’s canonical editable scene format. A scene can stand
alone as a still graphic or an animation. A film’s separate `.timeline` index
places the same editable scenes alongside media. NCF stands for Nothing
Canonical Format. [Nothing quickstart](https://nothing.graphics/docs/quickstart) · [Timeline specification](../timeline/spec/README.md)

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

Level 1 represents visual instructions with styles and component instances
already flattened into editable elements. Agents can patch those elements
directly in text, and designers can reach the same properties through a
visual editor. The [Level 1 design doctrine](DOCTRINE.md) guides Level 1.

Two uses of one scene can still carry different [saved performances](spec/performances.md#saved-performances).
The [station signs](rfcs/placement-inputs/README.md) demonstrate a choice
between prepared names. Supplying new copy through a placement remains
a deferred question.

Level 1 lets you use the same [still image](spec/still-images.md) to fill
a shape or bend the artwork with a mesh. Nothing and the standalone preview read PNG, JPEG,
static WebP, single-image GIF and static SVG. Try the [picture and mask](examples/linked-artwork/scene.nothing)
or compare the [five formats](conformance/still-images/README.md).

One stroke can reveal all contours of a path in drawing order. [Compound trim](spec/contour-trim.md#paths-with-several-subpaths)

A stroke's `brush` places artwork along a contour and the stroke's paints color the ink. Nothing and the standalone preview draw the Level 1 `type="stretch"` brush with opaque SVG ink. It refits the artwork to each piece that the trim keeps. [Brush strokes](spec/brush-strokes.md) · [Runnable case](conformance/brush-strokes/01-refit.nothing)

Both readers also draw [Level 2](spec/README.md#level-2) brushes. A PNG supplies tone through its alpha, a width profile shapes the mark, protected ends keep their proportions and a longer trim lets a refitted tail run over the head to close a loop. The required `type` also accepts two more values.

- [`stretch-progressive`](spec/brush-strokes.md#progressive-reveal) keeps the grain in place while a trim reveals the mark. A protected end gives the moving front its bristles. [Compare three fronts](examples/brush-strokes/progressive/progressive.nothing)
- [`scatter`](spec/brush-strokes.md#scattered-copies) places whole copies. Trim selects them and phase moves them along the original contour. PNG copies build up by default. Set `overlap="max"` to keep the strongest tone. [Edit the willow trail](examples/brush-strokes/scatter/willow.nothing) · [Compare overlap rules](examples/brush-strokes/scatter/overlap.nothing) · [Move leaves with seeded sizes and angles](examples/brush-strokes/scatter/seeded.nothing)

Check [reader support and host metadata](spec/README.md#brush-compatibility) before exchanging files. Older strict readers reject the new brush types.

A compound path can use the same authored winding rule for its paint, a geometry mask, or a boolean operand. [Path data](spec/graphics.md#path-data)

Level 1 text requests a family and weight. The host resolves those requests and supplies fallback faces. [Fonts](spec/fonts.md) · [Editable text](spec/text.md)

**Source-preserving round-trip editing** is a primary design goal. Authors
can work directly in the text or through a visual editor. The editor should
trace a selected property back to its original source and patch it in place.
Opening and saving a file without edits should preserve every byte. Entering a rectangle’s width patches the value on its geometry or its active width key. A handle that pins the opposite edge may also need to update drawable translation. Reopening reproduces the edited pose.

Rectangles, circles and ellipses default to center registration. A plain rectangle turns around its center and a width edit grows it equally to the left and right. Use `anchor-u="0"` for a fixed left edge. Nothing and the standalone preview implement these rules. [Ratification](rfcs/centered-rectangles.md) · [Boxed geometry](spec/boxed-geometry.md) · [Conformance cases](conformance/boxed-geometry/)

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

**An author can write the effect that is missing.** A shader is one more operation in the same list. A scene links a small WGSL file and keys its controls like any other value, on a drawable or on the camera for the whole frame. The rules are provisional. [Shaders](spec/filters.md#shaders) · [Example](examples/shaders/README.md)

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
document, support 3D scenes, and let authors reuse shaders across drawable
primitives. [Working draft](spec/README.md)

Paths use the same `d` command strings as SVG 2, including compact syntax, relative commands, and elliptical arcs. [Path contract](spec/graphics.md#path-data) · [Runnable example](examples/path-syntax.nothing)

Scenes can declare named 2D cameras. Hold keys switch between views, and
scalar keys animate camera framing on the scene clock. A perspective camera trial uses transformed planes carrying editable 2D artwork and supports animated lens focus. The optical behavior is ratified. Spatial authoring syntax, units and defaults remain under review. [2D camera contract](spec/spatial.md#cameras) · [Perspective optics](spec/perspective-camera-optics.md) · [Run the focus trial](conformance/README.md#perspective-focus-pull)

**Character and rig motion.** The standalone preview and [Nothing](../runtime/docs/tests.md#character-and-rig-motion)
read all twelve Level 1 rig chapters by default. The [character studies](rfcs/rig-primitives/studies.md)
show which edits the rig handles and where authors still need keys.
[Character performances](spec/performances.md) let a character repeat
a gesture while other motion continues. Try [two hopping birds](docs/reference/performance.md)
to direct two placements of the same drawing independently.
Start with [Turn and blink](docs/reference/morph.md).
Move the last `turn` key from frame 12 to frame 24 in the [cat scene](conformance/shape-keys/24-turn-and-blink.nothing).
At frame 12 the nose now sits above the bell. The eyes still close at frame 18.

- [Shape keys](spec/shape-keys.md) let one weight change several properties at once. [Skinning](spec/skinning.md) moves weighted points with groups acting as bones. [Correctives](spec/correctives.md) reshape the art as a joint bends.
- [Inverse kinematics](spec/inverse-kinematics.md) turns two bones to reach a target. [Springs](spec/springs.md) let hair or clothing trail the movement and settle.
- [Painted meshes and warps](spec/painted-meshes.md) bend [still artwork](spec/still-images.md). [Draw order](spec/draw-order.md) lets a lock of hair cross in front of the face. [Poses](spec/poses.md) fade between parts. [Clips](spec/clips.md) keep an iris inside the eye.
- [Parameters](spec/parameters.md) let a host control a weight. [Physics](spec/physics.md) uses weights as spring inputs and writes the swing back to other weights. See the [painted head study](rfcs/rig-primitives/README.md).
- [Actions](docs/reference/action.md) schedule a shared gesture with [plays](docs/reference/play.md). [Follow](docs/reference/follow.md) moves selected pivot coordinates. [Aim](docs/reference/aim.md) points a group at a moving target.

A rig element, an `id` on a group or a track on `order` activates the rig
vocabulary for that document. A static `order` alone remains host metadata.
A saved `performance` does not activate rig syntax in the enclosing scene.
A track's `action` label stays opaque until its scene declares an action.
[Rig syntax and host attributes](spec/README.md#rig-syntax-and-host-attributes)

The [two-axis grid study](rfcs/parameter-grids/README.md) uses Level 1
drives, products and targets to turn a head and fold a map. Grid editing
is deferred until a Python authoring SDK is available on PyPI.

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
The next open design question is text choreography that follows the layout.
An author's own [shaders](spec/filters.md#shaders) stay provisional until the
format owner ratifies them. [Milestone checklist](TODO.md#planned-milestones)

## File names

`.nothing` names the Level 1 text form. Naming for binary and packaged forms
is deferred. The legacy `.n2.xml` dialect has its own tools and fixtures.
[Dated NCF migrations](migrations/README.md) · [Earlier fixture provenance](docs/n2-xml-migration.md)

## Layout

| Location | What contributors maintain there |
| --- | --- |
| [Format specification](spec/README.md) | Normative Level 1 behavior lives in the chapters. The [structural model](spec/scene.webidl) describes XML ownership, types, defaults, and keyability. The [shared inventory](spec/vocabulary.tsv) records spellings by owner. |
| [Format documentation](docs/README.md) | Author guides, supporting rationale, and migration notes are authored. The XML reference and keyword table are generated from format-owned inputs. |
| [Format RFCs](rfcs/README.md) and [repository working groups](../docs/wg/index.md) | Format proposals and their decision history live in `ncf/rfcs/`. Repository-wide research and working-group records live in `docs/wg/`. Accepted format behavior belongs in the specification. |
| [Conformance](conformance/README.md) and [format fixtures](fixtures/README.md) | Case-specific scenes and independently prescribed observations stay with their cases. Reusable format test inputs stay in `ncf/fixtures/`. Shared fonts come from the pinned [repository fixtures](../fixtures/), with the synthetic arithmetic font beside its conformance case. |
| [Format examples](examples/README.md) and [Nothing examples](../runtime/examples/) | `ncf/examples/` owns canonical format authoring specimens. A documentation example may also originate in conformance. Nothing owns product and engine examples under `runtime/examples/`. |
| Shared readers | The [still-image layer](shared/image/README.md) and [motion evaluator](shared/motion/README.md) serve both the standalone preview and Nothing. |
| [Format tools](tools/) | `ncf/tools/` owns the reference generator, vocabulary tooling, and standalone Rust SVG preview. |
| [Checked documentation media](docs/media/) | The generated bundle holds manifests, sampled lossless WebPs, and downloadable source copies. The format CI verifies the bundle against authored scenes and independent expectations. |
| [Website publishing](../www/README.md) | `www/` adapts format-owned content for the public manual, search, and text exports. Development and builds stage checked media at `/format/`. |
| [Changelog](CHANGELOG.md) and [source migrations](migrations/README.md) | The changelog records format and tooling decisions. `ncf/migrations/` owns dated source rewrites for scenes authored under earlier contracts. [Release status](RELEASING.md) |

## Start here

- Contributor workflow and repository instructions. [CONTRIBUTING.md](CONTRIBUTING.md) · [AGENTS.md](AGENTS.md)
- Compact authoring guide, full-text manual, and implementation evidence. [llms.txt](llms.txt) · [llms-full.txt](llms-full.txt) · [Implementation support](AGENT_READINESS.md)
- Issue tracking, change history, and release status. [ISSUES.md](ISSUES.md) · [CHANGELOG.md](CHANGELOG.md) · [RELEASING.md](RELEASING.md)
