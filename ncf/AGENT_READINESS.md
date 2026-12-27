# Implementation support

The specification defines the 0.9.0 Level 1 rehearsal and the first Level 2
rules. This page records
what has been exercised in the standalone preview and the Nothing runtime. A successful
vocabulary check establishes recognized spelling and ownership. Pixel and
round-trip checks establish behavior for their specific samples and edits.
[Level 1 specification](spec/README.md) · [Conformance cases](conformance/README.md)

| Task                                | Evidence                                                                                                                                                                                                  |
| ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Author a scene from a compact guide | The [compact guide](llms.txt), [runnable first scene](docs/guides/first-scene.md) and [worked guides](docs/guides/index.md) cover authoring and predicted results.                                                            |
| Find a property to patch            | The [fixed-viewport rectangle](conformance/rectangle.md) identifies the exact source bytes for a width edit. The [gradient and stroke cases](conformance/README.md) identify a key and expected samples after its edit. |
| Check example spellings             | Run `python3 ncf/tools/vocabulary.py --check` from the repository root. It checks example vocabulary and table freshness. Run `npm --prefix ncf/tools/reference run check` after installing the reference tool’s pinned dependencies to check the generated reference and model coverage.                                                                                         |
| Check expected meaning              | Start with the [element and attribute reference](docs/reference/index.md) and the owning contract. The [graphics and timing cases](conformance/README.md) and [SVG exchange pair](conformance/rectangle.md) supply acceptance criteria.                                                                                    |

## Level 2 brushes

Read the [compatibility notes](spec/README.md#brush-compatibility)
before exchanging scenes. The required brush `type` takes `stretch`,
`stretch-progressive` and `scatter`. Older strict readers reject the two new values.

Both readers place copies on the original contour and animate phase. The
[willow example](examples/brush-strokes/scatter/willow.nothing) separates
draw, erase and slide. The [overlap example](examples/brush-strokes/scatter/overlap.nothing)
compares the default buildup with `overlap="max"` before a group fade.
The [seeded example](examples/brush-strokes/scatter/seeded.nothing) follows
each moving leaf through a change in spacing, a trim and a deliberate seed change.
The [progressive example](examples/brush-strokes/progressive/progressive.nothing)
compares refitting with a straight cut and a protected bristle reveal.
The [shared cases](conformance/README.md#brushed-strokes) cover 829 expectations in 53 scenes, including selections within tolerance across the seam and metadata that must leave the brush type unchanged.

## Provisional shaders

An author can add a [shader](spec/filters.md#shaders) to a `filter` and give a
camera a `filter` of its own. The format owner has reviewed both and keeps them
provisional, so the rules may still change. Older strict readers reject the new
elements. [Compatibility](spec/README.md#shaders)

The standalone preview and Nothing check the link, the controls and their keys
alike, and report a mistake at its element. The preview writes SVG and can't
paint a shader. The Nothing runtime paints one once its user agrees, and meets
every [shared case](conformance/README.md#shaders) for a reader that runs shaders.

## What the hosts exercise

| Operation | Standalone preview | Nothing runtime |
| --- | --- | --- |
| Recognize or diagnose source | The CLI reports XML source locations for unsupported sampled operations. Best-effort attachment checks exercise documented degradations. [Preview profile](tools/ncf-preview/README.md#preview-coverage) | The native validator accepted the complete canonical specimen. The validator and Metal sample are distinct checks. [Review set](examples/README.md) |
| Sample pictures and animation | The CLI samples 2D scenes and nested local picture placements. Its coverage includes the checked examples below. Decoded audio and video, bidirectional text, sweep gradients, and diamond gradients are outside its current preview profile. [Preview profile](tools/ncf-preview/README.md#preview-coverage) | The native CLI rendered checked font, mask and nested-clock cases on Apple M2 Pro Metal. The 2026-12-04 sample of the complete specimen produced a diamond-gradient diagnostic at frame 0. [Moving card](conformance/composition-card.md) |
| Edit and reopen source | Edit the XML and resample. The CLI writes one picture as SVG. [Preview CLI](tools/ncf-preview/README.md) | Native tests exercise single-key edits and save/reopen, including a missing font and the perspective focus trial. [Editor checks](../runtime/engine/tests/ncf_properties.rs) · [Font tests](conformance/fonts/README.md) |
| Paint a shape or deform an image | The [standalone preview](tools/ncf-preview/README.md#preview-coverage) uses the [shared still-image reader](shared/image/README.md) for a single image fill and for mesh textures. | Nothing uses the shared reader for both. The [native checks](../runtime/docs/tests.md#still-images) exercise the file formats and both placements. |
| Brush a stroke | The CLI writes opaque ink as an SVG outline and tonal artwork as an embedded alpha mask. It checks all 829 shared expectations across Levels 1 and 2. [Brushed-stroke cases](conformance/README.md#brushed-strokes) | Nothing checks the same 829 expectations with its own painter. It also draws a masked reveal whose stroked mask source is outside the preview's profile. [Brush strokes](spec/brush-strokes.md) |
| Trial perspective optics | The perspective-only trial is sampled into a raster picture embedded in SVG. [Focus trial](conformance/README.md#perspective-focus-pull) | Native tests measure defocus and exercise selection, picking and focus-key edits. [Optical measurements](../runtime/format/tests/perspective_optics.rs) |

The [perspective optics](spec/perspective-camera-optics.md) are ratified.
Spatial authoring syntax, units and defaults remain under review, including
the trial `plane` element. [Spatial camera RFC](rfcs/spatial-cameras.md)

## Reproducible observations

For a rectangle, circle or ellipse, the compact guide shows how to register and offset its geometry within the drawable. The centered-rectangle case isolates rotation, a width change and each omitted registration axis. The clearance and rotated-ellipse cases give hand-calculated edge and center positions for checking animation, attachment and a single-key edit. Both readers implement the geometry contract. The vocabulary check covers spellings and ownership. [Boxed geometry](spec/boxed-geometry.md) · [Scenes and expected samples](conformance/boxed-geometry/)

The [compound-trim case](conformance/compound-trim.nothing) checks a pen lift, round caps and the completed join of a closed loop.

The [compound-path case](conformance/compound-path.nothing) exercises a discrete `fill-rule` edit across painted geometry, a mask and a boolean operand in both renderers.

The [font resolution cases](conformance/fonts/README.md) compare a mixed-script caption to explicitly styled copy. The SVG preview and the Nothing CLI exercise family substitution and coverage fallback. The native editor also checks byte-preserving save and reopen with a missing family, followed by exact pixel recovery when its binding returns.

Four independent authors used the compact attachment rules to build a progress bar, route, price label and dial. Across the four trials they answered 36 placement questions. Reproduce the 22 executable checks on their four scenes alongside the 235 assertions on the original 21 cases with `python3 ncf/conformance/check_attached_drawables.py ncf/target/debug/ncf-preview` after building the preview. The trials exercised the original guide entry. Future revisions can repeat the same briefs against the current guide. [Briefs, questions and authored scenes](rfcs/attached-drawables/authors/) · [Original trial record](rfcs/attached-drawables/README.md) · [Current guide](llms.txt)

**Still images.** The [Level 1 decision](conformance/still-images/README.md#level-1-ratification) covers image paints and mesh textures. The [five cases](conformance/still-images/README.md#what-to-look-for) add 179 checks outside the motion suites. Both readers exercise PNG, JPEG, static WebP, single-image GIF and static SVG. Compare the oriented photo, the offset GIF and the nonzero `viewBox` at rest and after the mesh stretches. The [line widths](conformance/still-images/05-lines.expect) check mesh coverage, clipping and SVG detail under magnification. Other checks cover mask alpha, source locations for invalid files and the [SVG viewport fallback](spec/still-images.md#static-svg).

**Character and rig motion.** The standalone preview and Nothing read all twelve Level 1 rig chapters by default. Both use the [motion evaluator](shared/motion/README.md) and the same [activation rule](spec/README.md#rig-syntax-and-host-attributes). The [native checks](../runtime/docs/tests.md#character-and-rig-motion) and preview check the same 107 cases with 1,929 expectations. Points, angles and diagnostics test the shared calculations. Pixel probes exercise separate painters. Nothing averages 64 samples for each pixel and the preview 16, so their silhouettes can differ slightly at triangle edges. Rig-aware picking and interactive authoring in Nothing remain open.

The [skinning cases](conformance/README.md#skinning) give hand-derived points, pixel probes and diagnostics. Reproduce all twelve with `python3 ncf/conformance/check_skinning.py ncf/target/debug/ncf-preview` after building the preview. [Skinning](spec/skinning.md)

The [performance cases](conformance/README.md#performances) contribute
four scenes and 109 expectations to that count. The [visual review](rfcs/rig-primitives/review/README.md)
established reusable actions, explicit fades, saved source inputs,
selective following and one-bone aim. On the M2 Pro the two-Wren sample
missed the 24 fps budget on 6 of 48 warm paints. Real-time playback
remains unproven for that shot. A second agent
working from Wren and a brief alone selected the same 63 times on ten
tracks as the independent reference. The [two-performer study](rfcs/rig-primitives/performers/README.md)
checks retained histories and input precedence. Both pre-trial readers
reject the explicit performance child. Use the [portrait recipe](rfcs/rig-primitives/portrait/README.md)
for a multidirectional drawing using current syntax.

Two fresh agents created and edited characters using only the public documentation served from a local production build. Both submitted their files and predictions before rendering. The native renderer reproduced all 28 changed owl frames and both tail arcs in the [owl and cat trials](../runtime/docs/authoring-trials/README.md). This establishes independent vector and skinning workflows for the two briefs. Neither trial involved painting or rigging a new layered portrait.

The 29 [shape-key cases](conformance/README.md#shape-keys) give hand-derived points, pixel probes and diagnostics. Run `python3 ncf/conformance/check_shape_keys.py ncf/target/debug/ncf-preview` after building the preview. The [evaluator tests](shared/motion/tests/shape_keys.rs) cover the 100 pairs in the [morph target table](spec/type-model.md#morph-targets). [Painted geometry and draw order](spec/type-model.md#painted-geometry-and-draw-order) add nine pairs. The [reference tests](tools/reference/inventory.test.mjs) check all 109 against the structural model. With skinning enabled, shape keys blend a contour's points at rest before the bones move them. [Shape keys](spec/shape-keys.md)

The [corrective cases](conformance/README.md#correctives) give hand-derived points, pixel probes and diagnostics, in the shape-key format. Reproduce all ten with `python3 ncf/conformance/check_correctives.py ncf/target/debug/ncf-preview` after building the preview. [Correctives](spec/correctives.md)

The [IK cases](conformance/README.md#ik) give hand-derived points, pixel probes and diagnostics, in the shape-key format. Reproduce all eleven with `python3 ncf/conformance/check_ik.py ncf/target/debug/ncf-preview` after building the preview. [Inverse kinematics](spec/inverse-kinematics.md)

The [spring cases](conformance/README.md#springs) give derived world angles at a tolerance of 1e-6°, points, pixel probes and diagnostics, in the shape-key format with its `angle` line. Reproduce all fifteen with `python3 ncf/conformance/check_springs.py ncf/target/debug/ncf-preview` after building the preview. [Springs](spec/springs.md)

The [painted mesh and warp chapter](spec/painted-meshes.md) has [ten cases](conformance/README.md#painted-meshes-and-warps). Run `python3 ncf/conformance/check_painted_meshes.py ncf/target/debug/ncf-preview` for 140 observations of PNG and static WebP texture coordinates, premultiplied interpolation, color profiles, animation refusal, triangle order, lattice mapping, nested groups, masks, skinning, animation, blending and diagnostics.

The [Arcade qualification](../runtime/docs/arcade-webp.md) compares all 96 frames from each reader. Lossless WebP matched the original PNG pixels throughout. The lossy comparison preserved alpha and changed color.

The remaining 15 cases exercise draw order, poses, clips, parameters and physics. Their cases use the shape-key format, with an `args:` line for host values. Reproduce them with `check_draw_order.py`, `check_poses.py`, `check_clips.py`, `check_parameters.py` and `check_physics.py` in `ncf/conformance/`. The physics cases reproduce the spring cases' angles to 1e-6° through written weights. [Draw order](spec/draw-order.md) · [Poses](spec/poses.md) · [Clips](spec/clips.md) · [Parameters](spec/parameters.md) · [Physics](spec/physics.md)

The [brushed-stroke cases](conformance/brush-strokes/) give 485 hand-derived observations in 26 top-level scenes, 168 for [tonal artwork](conformance/brush-strokes/tonal/), 64 for [width profiles](conformance/brush-strokes/profile/), 79 for [protected ends](conformance/brush-strokes/slice/) and 33 for [loop closing](conformance/brush-strokes/loop/). Nothing checks 10 additional observations with a stroked [mask source](conformance/brush-strokes/masked/taper-matte.nothing). Both runners check the source element for each diagnostic. Both readers also compare full-box artwork to a brute-force sweep on six contours. [Reproduce the checks](conformance/README.md#brushed-strokes)

**Author trials.** Six authors each wrote two scenes from a one-page guide to one of three candidate spellings. The native implementation accepted all twelve at the first attempt, and all 24 of their answers to reading questions were correct. On 2026-12-12 the format owner approved the stretch rules for Level 1, for opaque ink artwork, from five rendered examples, and the first four Level 2 rules from four more. On 2026-12-14 the owner approved scatter and progressive reveal. [Brush strokes](spec/brush-strokes.md) · [Decision record and author trials](rfcs/artistic-strokes/README.md)

Run `python3 ncf/conformance/check_composition.py` to check both XML
files in the [moving-card case](conformance/composition-card.md), including
frame-addressed placements, the independent source slip and held copy edit. The script samples the
fixture's values and checks the expected arithmetic.

The [camera fixtures](conformance/cameras/) give interior pixel witnesses for
named cuts, pan, zoom, roll, and a referenced scene with its own camera. The standalone preview tests the perspective trial at frames 0, 12, and 24. Each frame sharpens a different mark, with all three projected centers held in place. The native tests also cover focus-key insertion, save and reopen, projected picking, and the change in defocus diameter at a different f-number. [Editor checks](../runtime/engine/tests/ncf_properties.rs) · [Optical measurements](../runtime/format/tests/perspective_optics.rs) · [Focus trial and checks](conformance/README.md#perspective-focus-pull)

The [backdrop panel](conformance/backdrop/panel.nothing) pairs a geometry-bounded blur with a source shadow and independently editable tint.

The [layer filters case](examples/layer-filters.nothing) exercises changing a single blur key and reordering source-image operations. The [inner shadows example](examples/inner-shadows.nothing) distinguishes rectangle geometry from an image’s painted alpha. [Filter contract](spec/filters.md)

The [boolean cutout](conformance/cutout.nothing) keeps the word editable. Change its copy and compare the glyph holes, enclosed counters and overlaid line in the [pixel checks](conformance/check_preview.py).

The [preview CLI](tools/ncf-preview/README.md) renders the moving card,
rectangle and subtraction case to standalone SVG. The [pixel probes](conformance/check_preview.py)
exercise edits through the actual command and an external SVG rasterizer, including sampling and editing one animated mask corner in the moving card.
The [linked artwork case](examples/linked-artwork/scene.nothing) checks that replacing one external SVG updates both an animated placement and its use as an alpha mask.
The [path syntax example](examples/path-syntax.nothing) exercises compact SVG 2
commands in a geometry mask and an elliptical arc revealed by stroke trim.
The cubic trim probe checks the endpoint at half the contour length and
the change in coverage when an author switches from a butt cap to a round cap.
The closed-rail probe checks the join where a translucent band crosses the
seam and the butt caps at its two tips.

On 2026-12-04 the standalone preview produced SVGs for 14 of the 15 scenes
in the [Level 1 review set](examples/README.md). The smoke test used frame 0
for scenes with an authored frame rate, base values otherwise, and a
320 × 224 caller viewport for the nested graphic. It used the default font
environment and checked successful SVG export. The canonical specimen
stopped at its sweep gradient. The native validator accepted the same
scene, and the Metal render stopped at its diamond gradient on frame 0.
Full-specimen publication needs a renderer that supports both gradient
types and independent observations for the chosen samples.

The same day's moving-card preflight bound PT Serif Regular 400 and Bold 700
to the same fixture files in both renderers. On Apple M2 Pro, the standalone
preview and native Metal renderer matched the two expected panel colors at
frame 24 and alpha 128 in the panel at frame 60. Seeking from frame 60 back
to frame 12 in the native renderer reproduced its first frame-12 RGBA buffer.
[Moving-card sample contract](conformance/composition-card.md)

The [published reference manifest](conformance/reference-examples.json)
records exact sample times, viewports, bound resources, and independent
observations for the manual’s fourteen rendered examples, including the [hop](docs/reference/action.md), [two placements](docs/reference/performance.md) and [moving target](docs/reference/aim.md). It includes the centered
rectangle at frames 0, 4 and 8 and [Turn and blink](docs/reference/morph.md)
at frames 0, 6, 12 and 18. The checker verifies the expected geometry and
compares the decoded WebPs to fresh rasters. [Reference checks](conformance/README.md#published-reference-examples)

Editor save/reopen of the full canonical specimen and round-trip SVG
conversion still need implementation evidence.

The [layer blend fixtures](conformance/README.md#drawable-blending) distinguish isolated and pass-through artwork, once-only coverage and a source blur animated from zero.
