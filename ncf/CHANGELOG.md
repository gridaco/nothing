# Changelog

Records changes to the format and its public tooling. Version 0.9.0 names the
ratified internal Level 1 rehearsal. Unreleased collects decisions since
the first review draft. The rehearsal and its manual have no format release
tag, XML version attribute, or file migration. [Level 1 specification](spec/README.md)

## [Unreleased]

- 2026-12-28. The shared [SVG reader](shared/image/src/svg.rs) and the standalone preview now use resvg 0.51.0. Linked artwork can look different, particularly where it uses filters, a radial gradient with a start radius or interpolation in linear light. Displacement now moves a source by the signed scale once. The reader reports excessive arc expansion, and the CPU preview reports strokes beyond its coordinate range. [Still-image rules](spec/still-images.md#static-svg) and file syntax are unchanged.

- 2026-12-27. A [shader](spec/filters.md#shaders) finds the box around the picture that it receives. `bounds()` returns its left edge, its top edge, its width and its height, so one file fits artwork of any size. Like `source`, the name is taken now. All names that begin with `nothing_` are reserved, so what comes later never clashes with a file. The text also says that artwork without any width or height has no box, and it speaks of shaders in a `filter` only, because other kinds may follow. The rules stay provisional, and no release has run a shader yet, so no published file breaks. [Numbers of the box](conformance/shaders/11-bounds.expect)

- 2026-12-27. On Windows both readers now reject a reference that begins at the root of a drive, such as `/shaders/mix.wgsl`, as they do on other systems. No valid scene changes. [Refusals](conformance/shaders/09-refusals.expect)

- 2026-12-26. Cleared up the provisional [shaders](spec/filters.md#shaders). `reach` takes the controls in any order. An inset box shadow adds its geometry to the box that a shader paints in. `source` finds no color at a point that isn't a number. A reader may refuse a shader that takes too much memory. Both readers now reject a reference that ends in a slash. No other scene changes. The text also says where the point zero lies and why a glow needs `blend-mode="screen"`, and six recipes show usual effects. [Recipes](examples/shaders/README.md#recipes) · [Box case](conformance/shaders/04-box.expect) · [Refusals](conformance/shaders/09-refusals.expect)

- 2026-12-24. Added [shaders](spec/filters.md#shaders) to Level 2, provisional until the format owner has seen them work. A `shader` in a `filter` links a WGSL file with one function that repaints the picture. Each `param` gives one of its controls a number or a color, which can be keyed. A `camera` may own a `filter`, which works on the scene's finished picture and repeats the edge of the frame. Older strict readers reject the new elements. No saved scene changes. `name` is a core attribute on `param` only. The standalone preview writes SVG, which can't hold a shader, so it refuses one and leaves it out in its best-effort mode. [Example](examples/shaders/README.md) · [Compatibility](spec/README.md#shaders)

- 2026-12-15. When a shot enlarges a referenced scene, the standalone preview now samples mesh coverage and clipping at the shot's resolution. A one-unit line at 4× stays four pixels wide, including when drawn as an SVG fill using Multiply. [Line widths at 2× and 4×](conformance/still-images/05-lines.expect)

- 2026-12-15. Fixed two rendering differences under the existing Level 1 rules. [Clipped pass-through layers](conformance/clips/03-pass-through.expect) in Nothing keep the original backdrop for Multiply and Screen. In the standalone PNG preview, [SVG image paints](conformance/still-images/04-placed.expect) keep their detail when enlarged through referenced scenes. Mesh textures keep their fixed grid.

- 2026-12-14. Ratified the [shared still-image contract](spec/still-images.md) for Level 1. Image paints and mesh textures accept PNG, JPEG, static WebP, single-image GIF and static SVG. A mesh SVG needs a `viewBox` or explicit dimensions. The readers check file suffixes against contents and reject animation, including APNG. Texture coordinates and XML names stay unchanged. Both readers now use an [8,192-pixel limit per axis](spec/still-images.md#reader-limits-and-compatibility), down from 16,384 for WebP in the standalone preview. [Decision and evidence](conformance/still-images/README.md#level-1-ratification)

- 2026-12-14. [Painted meshes](spec/painted-meshes.md#texture-files) accept static WebP with optional alpha and an RGB ICC profile. Both readers reject animated WebP textures. PNG artwork, coordinates and saved files keep their meaning. [Conformance case](conformance/painted-meshes/10-webp.nothing)

- 2026-12-14. Ratified [character performances](spec/performances.md) for Level 1. Reuse tracks with `action` and `play`, keep cuts as the default and set fade lengths explicitly. Save a `performance` on one referenced placement. Use `follow` or `aim` to move a drawing from a solved pivot. The preview and Nothing read all four additions. Older strict readers reject the new elements. No existing Level 1 file needs conversion. Only [earlier trial scenes](rfcs/rig-primitives/performers/README.md#migrate-the-earlier-trial) used namespaced inputs. [Approval record](rfcs/rig-primitives/review/README.md) · [Conformance](conformance/README.md#performances)

- 2026-12-14. Fixed a standalone preview crop that could hide visible artwork inside nested pass-through groups and reduced edge differences when rendering placed scenes. [Reproducer and limits](rfcs/rig-primitives/acting/constraints_review.md)

- 2026-12-14. Ratified [character and rig motion](spec/README.md#character-and-rig-motion) as one Level 1 addition. Shape keys, skinning, correctives, two-bone IK and springs work with painted meshes and warps, draw order, poses, clips, parameters and physics. Both Nothing and the preview read the [shared vocabulary](spec/vocabulary.tsv) by default. [Rig syntax](spec/README.md#rig-syntax-and-host-attributes) preserves opaque host fields in older files. No version change or migration is needed. [Turn and blink](docs/reference/morph.md)

- 2026-12-14. Added [native rig review](../runtime/docs/tests.md#character-and-rig-motion) behind Nothing’s `rig-drafts` feature. The preview and Nothing share [sampling math](shared/motion/README.md) and draw the scene independently. This initial implementation left the stable vocabulary unchanged. The preview now accepts `-o -` for a single sample as well as for a frame range.

- 2026-12-14. Documented [painted meshes and warps](spec/painted-meshes.md) as a draft. The [four cases](conformance/README.md#painted-meshes-and-warps) cover texture sampling, lattice boundaries, nested deformations and masks. At that point all eleven character and rig chapters were drafts. The preview checks animated point counts and refuses unstable combinations of spring frequency and damping.

- 2026-12-14. The format owner approved [scattered copies](spec/brush-strokes.md#scattered-copies) and [progressive reveal](spec/brush-strokes.md#progressive-reveal) for Level 2. The required `brush` attribute `type` takes `stretch`, `stretch-progressive` or `scatter`, with held keys. Existing `stretch` still refits. Older strict readers reject the two new values. Review [reader compatibility and the six newly reserved names](spec/README.md#brush-compatibility) before exchanging scenes.

- 2026-12-14. [Progressive reveal](examples/brush-strokes/progressive/progressive.nothing) keeps the painting and width profile fixed as trim advances. A protected end shapes the moving edge and limits the original alpha. A positive interval on a single closed contour stays inside its authored lap. The local trial used a separate `trim-mode` attribute that older readers could silently ignore. That spelling never became part of the vocabulary. [Decision](rfcs/artistic-strokes/README.md#level-2-decisions-of-2026-12-14)

- 2026-12-14. Both readers check measured endpoints, pen lifts, corner facing and exact spline crossings. The endpoint tolerance applies across a closed seam in both directions. A whole number of spacings around a ring gives the same number of slots at every phase. The [seeded algorithm](spec/brush-strokes.md#seeded-variation) fixes the size and angle draws for each traveling copy. Nested SVG artwork groups have no depth limit in the format. Reader work limits still apply.

- 2026-12-13. The revised [scatter trial](spec/brush-strokes.md#scattered-copies) for [#184](https://github.com/gridaco/nothing/issues/184) kept centers on the original contour as trim moved. Both readers sampled local `spacing` and `phase` independently of width. PNG copies accumulated by default. With `overlap="max"` only the strongest tone counted. [Seeded size and rotation](spec/brush-strokes.md#seeded-variation) traveled with each copy. [Decisions](rfcs/artistic-strokes/README.md#overlapping-copies)

- 2026-12-13. The standalone preview now supports the first four Level 2 brush rules. Both readers check the same 369 expectations across 33 scenes, including the element responsible for each diagnostic. [Brush examples](examples/brush-strokes/README.md#level-2) · [Conformance](conformance/README.md#brushed-strokes)

- 2026-12-13. Nothing and the standalone preview now read deeply nested scene groups iteratively. Attributes in a host namespace remain distinct from core attributes with the same local name. [Source and names](spec/README.md#source-and-names)

- 2026-12-13. Withdrew the scatter trial from brushed strokes, so the brush chapter holds only the rules the format owner ratified. `type` takes one value, `stretch`. `spacing` and `orient` on a brush, the limit on scattered copies and the trial's 45 observations are gone, and `spacing` is no longer reserved. A `type` key that is not held keeps a case, now in the diagnostics case. Copies placed along a piece are open item 5 of the chapter. The trial's rules, cases and open questions are recorded in [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184). [Outside this chapter](spec/brush-strokes.md#outside-this-chapter)

- 2026-12-13. ncf-preview reads a track's key times once per document and parses only the keys a sample blends. A cold seek to frame 2000 of a 2400-key weight that a spring reads went from 55 s to 0.2 s, with the same picture.

- 2026-12-13. Drafted physics, outside Level 1. A `spring` with `morphs` instead of `bones` swings a chain of virtual pendulums whose first link `<input>` weights move (`x`, `y`) and turn (`angle`), and writes each link's swing times `scale` into a morph, whose targets may set what a keyed morph's set. Written angles equal a bone chain's. `scale` also multiplies a bone spring's swing. [Physics](spec/physics.md) · [Cases](conformance/physics/)

- 2026-12-13. Drafted parameters, outside Level 1. A morph with `min` and `max` is a parameter: its weight, keyed or set by a host over time, is clamped to the range, and a host value replaces the keys at every instant. The preview takes host values with `--set ID=VALUE` or `--set ID=VALUE@TIME,…`, and the expectation runner passes them with an `args:` line. [Parameters](spec/parameters.md) · [Case](conformance/parameters/)

- 2026-12-13. Drafted clips, outside Level 1. A `clip` on a shape, group or mesh names meshes by `by`; the drawable shows only where their texture alpha covers, each where its morphs, skin and warps put it at the sample, whatever its opacity or order. `invert` shows it outside. Meshes take an `id` in the shared ID space. [Clips](spec/clips.md) · [Case](conformance/clips/)

- 2026-12-13. Drafted poses, outside Level 1. A `pose` in a group names two or more parts, each one or more group IDs, and a keyed morph whose rounded weight selects the part to show. On the springs' steps the shown part fades in over `fade` (0.5 s by default) and the others fall under Live2D's background-preserving cap. A part's opacity multiplies its groups' opacity, so they composite. [Poses](spec/poses.md) · [Case](conformance/poses/)

- 2026-12-13. Drafted draw order, outside Level 1. `order` on a shape, mesh, sequence or a group that composites sorts the members of its scope: the scene, an inline sequence's content or a group that composites. Open groups and warps pass their drawables to the scope, so a part can paint above parts in other branches. Ties keep document order, so a document without `order` paints as before. Targets may set `order`, a corrective's included. `order` on an open group is refused. [Draw order](spec/draw-order.md) · [Case](conformance/draw-order/)

- 2026-12-13. Named where a reader reports a brushed stroke beyond its limits: laps at the trim and the work of one stroke at the brush. A reader may now limit that work. Both readers build at most 16,777,216 points for one stroke. [What is reported](spec/brush-strokes.md#what-is-reported)

- 2026-12-12. Added Level 2, the next level, with four brush rules: tonal artwork read from a PNG image's alpha, a width profile along each piece, protected ends and a brushed span that closes a loop. A reader of Level 1 alone reports each Level 2 construct it meets. Adding Level 2 changed Level 1 in two ways. A brushed span of more than one lap, which Level 1 drew as one lap, runs on past its start at Level 2, and a reader of Level 1 alone reports it. `stroke-profile-widths`, `stroke-profile-positions` and `slice` became core names, so a host that used one of them unqualified for its own metadata moves it into its own XML namespace. The format owner approved the four rendered [examples](examples/brush-strokes/README.md#level-2) and the rules as proposed, and kept the three names as written, so they are no longer provisional. Nothing reads Level 2. The standalone preview reads Level 1 and reports each of the four by name. [Level 2](spec/README.md#level-2) · [Status](spec/brush-strokes.md)

- 2026-12-12. Proposed closing a loop for brushed strokes beyond Level 1. On a single closed contour, a brushed trim that spans more than one lap runs on past its start as one piece, so the tail of the artwork lies over its head and a ring closes the way a hand closes it. The passes are parts of one mark and are laid once. A span of exactly one lap stays a lap with two ends, and plain strokes are unchanged. No name is added, and the proposal narrows the Level 1 rule under which such a span drew one lap. Nothing draws it and allows 64 laps on one piece. The standalone preview reports it. Four Nothing cases with 33 observations hold it. [Closing a loop](spec/brush-strokes.md#closing-a-loop) · [The circled spot](examples/brush-strokes/circled.nothing)

- 2026-12-12. Proposed protected ends for brush artwork beyond Level 1. `slice` on a brush gives the lengths of artwork at its start and its end, in the artwork's own units, that keep their proportions at the stroke width while the middle stretches. One value slices both ends. On a piece too short for both, the two shrink by one factor, as CSS border image widths do. Slices that leave no artwork between them are diagnosed, and `slice` has no effect on scattered copies. The name follows CSS's `border-image-slice` and is provisional. Nothing draws it, the standalone preview reports it, and six Nothing cases with 67 observations hold it. [Protected ends](spec/brush-strokes.md#protected-ends) · [The bars](examples/brush-strokes/bars.nothing)

- 2026-12-12. Proposed a width profile for brushed strokes beyond Level 1. `stroke-profile-widths` lists widths as multiples of `stroke-width`, and `stroke-profile-positions` the fraction of each piece at which each applies. The width is linear between positions, held beyond the first and the last, and stepped where two are equal, as gradient stops are. The profile is fitted to each piece, as the artwork is, and takes held keys. It is diagnosed on a plain stroke and on a scatter brush. The two names come from the SVG working group's proposal of 2014 and are provisional. Nothing draws it, the standalone preview reports it, and five Nothing cases with 54 observations hold it. [Width along a piece](spec/brush-strokes.md#width-along-a-piece) · [The bamboo](examples/brush-strokes/bamboo.nothing)

- 2026-12-12. Proposed tonal brush artwork beyond Level 1. A brush whose `href` names a PNG image reads its alpha as a tone from 0 to 1 at each point of its pixel grid, and never its colors. The stroke's paint is laid through the tones, and where parts of the mark meet the largest tone counts once. Scattered copies take SVG artwork only. No attribute is added. Nothing draws it, the standalone preview reports PNG artwork, and six Nothing cases with 57 observations hold it. [Tonal artwork](spec/brush-strokes.md#tonal-artwork) · [The wash](examples/brush-strokes/wash.nothing)

- 2026-12-12. Ratified the stretch brush for Level 1 with opaque ink artwork: a box and the set of its points that mark, read from the SVG profile. The format owner approved the five rendered [examples](examples/brush-strokes/README.md). The names `brush`, `type`, `stretch` and `href` are kept as written and are no longer provisional. Scatter remains a trial. No rule changed. [Status](spec/brush-strokes.md)

- 2026-12-11. Brushed strokes are a proposal for Level 1 and await the format owner's approval of rendered examples. The entry of 2026-12-06 called them ratified before that approval, and now says proposed. The names `brush`, `type`, `stretch` and `href` are provisional. Artwork is now defined as a box and its ink, and the SVG profile is the one file type Level 1 accepts for it. `spacing` and the anchoring of scattered copies are trial rules, where the first pass listed them as decisions. The corner, fold and refit rules are recorded as choices among published answers, and five rendered [examples](examples/brush-strokes/README.md) carry the review. No rule changed. One Nothing fault, found on a fold far tighter than the stroke's width, was fixed. [Review](rfcs/artistic-strokes/README.md#the-review-of-2026-12-11)

- 2026-12-09. Drafted live springs outside Level 1. A `spring`, a direct child of its first bone's parent, names one group or a chain of nested groups, with `frequency` in hertz, a `damping` ratio and a `reach` in root units, each one value or one per bone, and optional `resets`. Each bone swings as a damped mass hanging along its local +y axis, driven by the turn of its kinematic angle and the acceleration of its pivot, and adds the swing to its `rotate`. The recurrence is written out: semi-implicit Euler in binary64 on fixed steps of 1/240 s of the spring's own timeline, settled at time 0 and at each reset, with inputs held before the start and linear interpolation between steps. A placement's `begin`, repeats, fills and held keys never restart a spring, and neither a camera move nor a placement's own motion swings one. Springs run after IK and before driven weights, so drives read the swing and skins follow it; spring bones and their ancestors are read groups for correctives. Base shows no swing, so springs do not enter the rest. A frequency of 120/π Hz or more, damping of 0, a bone in two springs or in an IK chain are refused, and a singular map at a step refuses the samples that read it. Readers agree within 1e-6°. A `spring` element was refused before, so no document changes meaning. The chapter has cases with derived expectations, which add an `angle` line to the shape-key expectation format. The standalone preview implements the chapter and passes its cases. Nothing does not read it yet. [Springs](spec/springs.md) · [Cases](conformance/springs/)

- 2026-12-08. Drafted two-bone inverse kinematics outside Level 1. An `ik`, a direct child of its first bone's parent, names a group and its child group as bones, a tip in the child's coordinates, a target group whose pivot is the goal, and `bend="cw|ccw"`. Each sample solves the triangle exactly in the first bone's parent space and writes only the two bones' `rotate`. Out of reach the chain points straight at the goal. A keyable `mix` in [0, 1] turns each bone from its keyed angle the shorter way. Chains solve in document order after keys and keyed morphs and before driven weights, so drives read the solved angles and skins follow the solved bones. A chain's bones and target are read groups for correctives. Base solves each chain, so a solved pose at Base is part of the rest. Targets inside their own chain, a bone in two chains, forward dependencies between chains, and a first bone that scales unevenly or skews are refused. An `ik` element was refused before, so no document changes meaning. The chapter has hand-derived cases. The standalone preview implements the chapter and passes its cases. Nothing does not read it yet. [Inverse kinematics](spec/inverse-kinematics.md) · [Cases](conformance/ik/)

- 2026-12-08. Drafted correctives outside Level 1. A `drive` inside a `morph` sets its weight from the angle between two groups, wrapped into (−180, 180], or from another morph's weight, through a piecewise-linear curve that clamps at both ends. A `combine` gives the product or minimum of other weights. A morph's weight has one source: its keys, one drive or one combine. Driven and combined weights resolve after keys and before skinning, and their targets set only contour geometry, opacity and the transforms of groups that no drive reads. Reference cycles are refused. A morph that holds a drive or combine was refused before, so no document changes meaning. The standalone preview implements the chapter and passes its cases. Nothing does not read it yet. [Correctives](spec/correctives.md) · [Cases](conformance/correctives/)

- 2026-12-08. Drafted shape keys and skinning outside Level 1. Groups, cameras and morphs share one ID space per document, and a skin or target that names the wrong kind is refused with its own report. Shape keys blend a skinned contour's points in rest space, then skinning moves the blended points. A `morph-target` may set a skinned contour's `d` or `points`. [Shape keys](spec/shape-keys.md#skinned-contours) · [Skinning](spec/skinning.md#shape-keys) · [Case](conformance/skinning/12-key-then-skin.nothing)

- 2026-12-08. Drafted skinning outside Level 1. A `skin` inside a `path`, `polyline` or `polygon` moves each point by the weighted motion of named groups, its bones, since their authored rest pose. Groups accept an optional static `id`. Group, camera and morph IDs share one space per document. An unqualified `id` on a group now has core meaning, so hosts that used it for metadata can namespace it. The standalone preview implements the chapter and passes its cases. Nothing does not read it yet. [Skinning](spec/skinning.md) · [Cases](conformance/skinning/)

- 2026-12-08. Drafted shape keys outside Level 1. A `morph` declared on a group is a named, keyable weight. A `morph-target` inside an element of that group gives absolute values for the element's continuous properties, reached at weight 1, with optional in-betweens. Offsets from several morphs add, closed ranges clamp after blending, and an open bound refuses the sample that reaches it. Morph, group and camera IDs share one space per document. The standalone preview implements the chapter and passes its cases. Nothing does not read it yet. [Shape keys](spec/shape-keys.md) · [Cases](conformance/shape-keys/)

- 2026-12-06. Proposed brushed strokes for Level 1. A stroke can own one `brush` that fits artwork from an SVG file to each piece of contour the stroke's trim keeps. The stroke's width sets how far the artwork reaches across the contour and its paint stack colors the mark. Nothing and the standalone preview implement the contract. `brush` is a new element under `stroke`. [Contract](spec/brush-strokes.md) · [Cases](conformance/brush-strokes/) · [Decision](rfcs/artistic-strokes/README.md)

- 2026-12-06. Added a runnable brush trial. `type="scatter"` places copies of the artwork every `spacing` units along each piece, turned by `orient`. Both readers run it. Its placement rules remain under review. The trial reserves `spacing` as a core attribute name while it runs. Hosts that used an unqualified `spacing` attribute for metadata can move it into their own XML namespace. The trial was withdrawn on 2026-12-13. [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184)

- 2026-12-06. The standalone preview keeps `orient="auto"` facing along a curved stretch a rounding step before its end. It previously faced along +x there.

- 2026-12-03 14:30 UTC. Ratified center registration on both axes for rectangles. Set either registration axis to zero to grow from that edge. [Decision](rfcs/centered-rectangles.md) · [Source migration](migrations/README.md)
- 2026-12-03. Ratified box-relative registration and geometry-local offsets for rectangles, circles and ellipses. Drawable translation and absolute pivot keep their existing meanings. Nothing and the standalone preview implement the contract. The canonical corpus uses the new spellings. [Source migration](migrations/README.md) [Contract](spec/boxed-geometry.md) · [Cases](conformance/boxed-geometry/)

- 2026-12-02. Ratified the lens settings and circular-aperture depth-of-field model for perspective cameras. Spatial camera syntax remains under review. [Optical contract](spec/perspective-camera-optics.md)

- 2026-12-02. Added a runnable perspective focus trial with tilted planes and animated focus. The standalone preview embeds the resolved spatial picture in its SVG output. The native Nothing editor can select the perspective camera and edit its optics. The trial gives new unqualified spellings such as `projection` and `focus-distance` format meaning. Hosts using these names as metadata can namespace those attributes. [Focus trial and checks](conformance/README.md#perspective-focus-pull)

- 2026-12-02. A stroke can reveal a compound path in authored order with one pair of trim keys. [Contour trim](spec/contour-trim.md#paths-with-several-subpaths)

- 2026-12-02. Level 1 paths accept the SVG winding rules for paints, geometry masks and boolean operands. Unqualified `fill-rule` now has a core meaning on paths. [Path contract](spec/graphics.md#path-data)

- 2026-12-02. Promoted host font resolution and cluster fallback for Level 1. Existing family and weight requests retain their spelling. [Fonts](spec/fonts.md)

- 2026-12-02. Promoted drawable multiply, screen and pass-through scopes with stable isolation during source-filter animation. [Compositing](spec/spatial.md#compositing-and-coverage)

- 2026-12-02. A shape, group, or sequence can own a [backdrop blur](spec/filters.md#backdrop-blur) alongside its source filter.

- Sequence starts and durations accept integer frames such as `48f` and `12f` at the enclosing scene’s authored rate. Existing seconds values keep their meaning. Source in-points continue to use exact seconds. [Sequence timing](spec/sequences.md#sequence)

- Adopted `.nothing` as the canonical text extension. The preview tool is now `ncf-preview`. The [legacy XML corpus](docs/n2-xml-migration.md#fixture-provenance) retains the originals of the duplicate migration examples.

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
