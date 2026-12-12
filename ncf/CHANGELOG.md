# Changelog

Records changes to the format and its public tooling. Version 0.9.0 names the
ratified internal Level 1 rehearsal. Unreleased collects decisions since
the first review draft. The rehearsal and its manual have no format release
tag, XML version attribute, or file migration. [Level 1 specification](spec/README.md)

## [Unreleased]

- 2026-12-13. ncf-preview reads a track's key times once per document and parses only the keys a sample blends. A cold seek to frame 2000 of a 2400-key weight that a spring reads went from 55 s to 0.2 s, with the same picture.
- 2026-12-13. Drafted physics, outside Level 1. A `spring` with `morphs` instead of `bones` swings a chain of virtual pendulums whose first link `<input>` weights move (`x`, `y`) and turn (`angle`), and writes each link's swing times `scale` into a morph, whose targets may set what a keyed morph's set. Written angles equal a bone chain's. `scale` also multiplies a bone spring's swing. [Physics](spec/physics.md) · [Cases](conformance/physics/)
- 2026-12-13. Drafted parameters, outside Level 1. A morph with `min` and `max` is a parameter: its weight, keyed or set by a host over time, is clamped to the range, and a host value replaces the keys at every instant. The preview takes host values with `--set ID=VALUE` or `--set ID=VALUE@TIME,…`, and the expectation runner passes them with an `args:` line. [Parameters](spec/parameters.md) · [Case](conformance/parameters/)
- 2026-12-13. Drafted clips, outside Level 1. A `clip` on a shape, group or mesh names meshes by `by`; the drawable shows only where their texture alpha covers, each where its morphs, skin and warps put it at the sample, whatever its opacity or order. `invert` shows it outside. Meshes take an `id` in the shared ID space. [Clips](spec/clips.md) · [Case](conformance/clips/)
- 2026-12-13. Drafted poses, outside Level 1. A `pose` in a group names two or more parts, each one or more group IDs, and a keyed morph whose rounded weight selects the part to show. On the springs' steps the shown part fades in over `fade` (0.5 s by default) and the others fall under Live2D's background-preserving cap. A part's opacity multiplies its groups' opacity, so they composite. [Poses](spec/poses.md) · [Case](conformance/poses/)
- 2026-12-13. Drafted draw order, outside Level 1. `order` on a shape, mesh, sequence or a group that composites sorts the members of its scope: the scene, an inline sequence's content or a group that composites. Open groups and warps pass their drawables to the scope, so a part can paint above parts in other branches. Ties keep document order, so a document without `order` paints as before. Targets may set `order`, a corrective's included. `order` on an open group is refused. [Draw order](spec/draw-order.md) · [Case](conformance/draw-order/)
- 2026-12-09. Added live springs to the Level 1 draft. A `spring`, a direct child of its first bone's parent, names one group or a chain of nested groups, with `frequency` in hertz, a `damping` ratio and a `reach` in root units, each one value or one per bone, and optional `resets`. Each bone swings as a damped mass hanging along its local +y axis, driven by the turn of its kinematic angle and the acceleration of its pivot, and adds the swing to its `rotate`. The recurrence is written out: semi-implicit Euler in binary64 on fixed steps of 1/240 s of the spring's own timeline, settled at time 0 and at each reset, with inputs held before the start and linear interpolation between steps. A placement's `begin`, repeats, fills and held keys never restart a spring, and neither a camera move nor a placement's own motion swings one. Springs run after IK and before driven weights, so drives read the swing and skins follow it; spring bones and their ancestors are read groups for correctives. Base shows no swing, so springs do not enter the rest. A frequency of 120/π Hz or more, damping of 0, a bone in two springs or in an IK chain are refused, and a singular map at a step refuses the samples that read it. Readers agree within 1e-6°. A `spring` element was refused before, so no document changes meaning. The chapter has cases with derived expectations, which add an `angle` line to the shape-key expectation format. The standalone preview implements the chapter and passes its cases. N4 does not read it yet. [Springs](spec/springs.md) · [Cases](conformance/springs/)
- 2026-12-08. Added two-bone inverse kinematics to the Level 1 draft. An `ik`, a direct child of its first bone's parent, names a group and its child group as bones, a tip in the child's coordinates, a target group whose pivot is the goal, and `bend="cw|ccw"`. Each sample solves the triangle exactly in the first bone's parent space and writes only the two bones' `rotate`. Out of reach the chain points straight at the goal. A keyable `mix` in [0, 1] turns each bone from its keyed angle the shorter way. Chains solve in document order after keys and keyed morphs and before driven weights, so drives read the solved angles and skins follow the solved bones. A chain's bones and target are read groups for correctives. Base solves each chain, so a solved pose at Base is part of the rest. Targets inside their own chain, a bone in two chains, forward dependencies between chains, and a first bone that scales unevenly or skews are refused. An `ik` element was refused before, so no document changes meaning. The chapter has hand-derived cases. The standalone preview implements the chapter and passes its cases. N4 does not read it yet. [Inverse kinematics](spec/inverse-kinematics.md) · [Cases](conformance/ik/)
- 2026-12-08. Added correctives to the Level 1 draft. A `drive` inside a `morph` sets its weight from the angle between two groups, wrapped into (−180, 180], or from another morph's weight, through a piecewise-linear curve that clamps at both ends. A `combine` gives the product or minimum of other weights. A morph's weight has one source: its keys, one drive or one combine. Driven and combined weights resolve after keys and before skinning, and their targets set only contour geometry, opacity and the transforms of groups that no drive reads. Reference cycles are refused. A morph that holds a drive or combine was refused before, so no document changes meaning. The standalone preview implements the chapter and passes its cases. N4 does not read it yet. [Correctives](spec/correctives.md) · [Cases](conformance/correctives/)
- 2026-12-08. Added shape keys and skinning to the Level 1 draft. Groups, cameras and morphs share one ID space per document, and a skin or target that names the wrong kind is refused with its own report. Shape keys blend a skinned contour's points in rest space, then skinning moves the blended points. A `morph-target` may set a skinned contour's `d` or `points`. [Shape keys](spec/shape-keys.md#skinned-contours) · [Skinning](spec/skinning.md#shape-keys) · [Case](conformance/skinning/12-key-then-skin.nothing)
- 2026-12-08. Added skinning to the Level 1 draft. A `skin` inside a `path`, `polyline` or `polygon` moves each point by the weighted motion of named groups, its bones, since their authored rest pose. Groups accept an optional static `id`. Group, camera and morph IDs share one space per document. An unqualified `id` on a group now has core meaning, so hosts that used it for metadata can namespace it. The standalone preview implements the chapter and passes its cases. N4 does not read it yet. [Skinning](spec/skinning.md) · [Cases](conformance/skinning/)
- 2026-12-08. Added shape keys to the Level 1 draft. A `morph` declared on a group is a named, keyable weight. A `morph-target` inside an element of that group gives absolute values for the element's continuous properties, reached at weight 1, with optional in-betweens. Offsets from several morphs add, closed ranges clamp after blending, and an open bound refuses the sample that reaches it. Morph, group and camera IDs share one space per document. The standalone preview implements the chapter and passes its cases. N4 does not read it yet. [Shape keys](spec/shape-keys.md) · [Cases](conformance/shape-keys/)

- 2026-12-03 14:30 UTC. Ratified center registration on both axes for rectangles. Set either registration axis to zero to grow from that edge. [Decision](rfcs/centered-rectangles.md) · [Source migration](migrations/README.md)
- 2026-12-03. Ratified box-relative registration and geometry-local offsets for rectangles, circles and ellipses. Drawable translation and absolute pivot keep their existing meanings. N4 and the standalone preview implement the contract. The canonical corpus uses the new spellings. [Source migration](migrations/README.md) [Contract](spec/boxed-geometry.md) · [Cases](conformance/boxed-geometry/)

- 2026-12-02. Ratified the lens settings and circular-aperture depth-of-field model for perspective cameras. Spatial camera syntax remains under review. [Optical contract](spec/perspective-camera-optics.md)

- 2026-12-02. Added a runnable perspective focus trial with tilted planes and animated focus. The standalone preview embeds the resolved spatial picture in its SVG output. The native N4 editor can select the perspective camera and edit its optics. The trial gives new unqualified spellings such as `projection` and `focus-distance` format meaning. Hosts using these names as metadata can namespace those attributes. [Focus trial and checks](conformance/README.md#perspective-focus-pull)

- 2026-12-02. A stroke can reveal a compound path in authored order with one pair of trim keys. [Contour trim](spec/contour-trim.md#paths-with-several-subpaths)

- 2026-12-02. Level 1 paths accept the SVG winding rules for paints, geometry masks and boolean operands. Unqualified `fill-rule` now has a core meaning on paths. [Path contract](spec/graphics.md#path-data)

- 2026-12-02. Promoted host font resolution and cluster fallback for Level 1. Existing family and weight requests retain their spelling. [Fonts](spec/fonts.md)

- 2026-12-02. Promoted drawable multiply, screen and pass-through scopes with stable isolation during source-filter animation. [Compositing](spec/spatial.md#compositing-and-coverage)

- 2026-12-02. A shape, group, or sequence can own a [backdrop blur](spec/filters.md#backdrop-blur) alongside its source filter.

- Sequence starts and durations accept integer frames such as `48f` and `12f` at the enclosing scene’s authored rate. Existing seconds values keep their meaning. Source in-points continue to use exact seconds. [Sequence timing](spec/sequences.md#sequence)

- Adopted `.nothing` as the canonical text extension. The preview tool is now `ncf-preview`. The [legacy XML corpus](docs/n0-xml-migration.md#fixture-provenance) retains the originals of the duplicate migration examples.

- Promoted [attached drawables](spec/attached-drawables.md) to the Level 1 draft. `u`, `v`, `along`, `vertex` and `orient` now have core meanings on `shape`, `group` and `sequence`. Hosts that used these unqualified spellings for render-neutral metadata can move their fields into their own XML namespace. Rectangles, circles, ellipses and text can omit their origin coordinates, which default to zero per axis. The chapter binds text bounds to horizontal font metrics and resolves point-list and path-data animation before locating children. [Animation](spec/animation.md#property-types-and-exceptions)

- Clarified text as an editable geometry operand in all four boolean operations. The preview uses the bound font outlines and preserves glyph counters. [Boolean cutouts](conformance/cutout.nothing)

- Added `inner-shadow` to source filters and `inset="true"` to rectangle box shadows. Previously unqualified `inset` metadata was render-neutral. It is now a core boolean on `box-shadow`; hosts can namespace unrelated metadata. [Inner shadows example](examples/inner-shadows.nothing)

- Shapes, groups and placements accept ordered source filters. Rectangles can cast independent outer box shadows. All Gaussian blur amounts use `sigma` in local units. The new core attribute names `sigma`, `dx`, `dy` and `spread` are reserved on their defined owners. Existing host metadata using these spellings elsewhere can be namespaced. [Effects](spec/filters.md)

- Paths accept SVG 2 XML path data, including relative commands, shorthand curves, implicit repeats and elliptical arcs. Invalid data produces a diagnostic for the entire value. [Path contract](spec/graphics.md#path-data) · [Runnable example](examples/path-syntax.nothing)

- Image paint now accepts a linked still SVG with the same centered crop and painted alpha as a PNG. Existing image references keep their spelling and fit. [Linked artwork](examples/linked-artwork/scene.nothing)

- Adopted the optional, animatable `scene.background` color. Scenes that omit it retain transparency. This spelling is now a core attribute. Hosts that previously used an unqualified `background` for metadata can move it into their own XML namespace.

- Allowed render-neutral host attributes. The vocabulary checker accepts an optional host spelling list. [Runnable example](examples/host-labels/README.md)

- Rectangles accept a shared circular radius and independently keyable corner radii. The [moving-card aperture](examples/composition-card.nothing) animates one corner of a mask.

- Added optional [horizontal skew](spec/spatial.md#local-to-parent) to shapes, groups, and sequence placements. Existing scenes default to zero skew.

- Closed [stroke trims](spec/contour-trim.md#coverage) accept unwrapped
  endpoints. A single stroke can now travel across the seam.
- Added the [Rust SVG preview CLI](tools/ncf-preview/README.md) and
  [rendered edit checks](conformance/check_preview.py) for the Level 1 draft.

- Added editable text and span keys, spatial groups, masks on composed
  visuals, a common transform for artwork and media, continuous RGBA keys,
  and stroke-local contour trim. The [moving card](conformance/composition-card.md)
  exercises these contracts together.
- First [Level 1 review draft](spec/README.md), with a fixed-canvas SVG
  exchange case and source-preserving edit expectations. [Rectangle case](conformance/rectangle.md)


## Documentation

- 2026-12-04. Added authoring guides, a structural reference, exact XML
  lookup, and checked visual examples for the rehearsal. This changes the
  authoring documentation. Format behavior follows the decisions above and
  the specification. [Guides](docs/guides/index.md) · [Reference](docs/reference/index.md)
