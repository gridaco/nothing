# Agent readiness

| Task                                | Evidence in this draft                                                                                                                                                                                                  |
| ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Author a scene from a compact guide | The [guide](llms.txt) covers the document, graphics, property tracks and sequences. The [generated vocabulary](docs/vocabulary.md) lists spellings by owner.                                                            |
| Find a property to patch            | The [fixed-viewport rectangle](conformance/rectangle.md) identifies the exact source bytes for a width edit. The [gradient and stroke cases](conformance/README.md) identify a key and expected samples after its edit. |
| Check example spellings             | Run `python3 ncf/tools/vocabulary.py --check` from the repository root. It checks example vocabulary and table freshness.                                                                                         |
| Check expected meaning              | The [graphics and timing cases](conformance/README.md) and [SVG exchange pair](conformance/rectangle.md) supply acceptance criteria.                                                                                    |

For a rectangle, circle or ellipse, the compact guide shows how to register and offset its geometry within the drawable. The centered-rectangle case isolates rotation, a width change and each omitted registration axis. The clearance and rotated-ellipse cases give hand-calculated edge and center positions for checking animation, attachment and a single-key edit. Both readers implement the geometry contract. The vocabulary check covers spellings and ownership. [Boxed geometry](spec/boxed-geometry.md) · [Scenes and expected samples](conformance/boxed-geometry/)

The [compound-trim case](conformance/compound-trim.nothing) checks a pen lift, round caps and the completed join of a closed loop.

The [compound-path case](conformance/compound-path.nothing) exercises a discrete `fill-rule` edit across painted geometry, a mask and a boolean operand in both renderers.

The [font resolution cases](conformance/fonts/README.md) compare a mixed-script caption to explicitly styled copy. The SVG preview and native N4 CLI exercise family substitution and coverage fallback. The native editor also checks byte-preserving save and reopen with a missing family, followed by exact pixel recovery when its binding returns.

Four independent authors used the compact attachment rules to build a progress bar, route, price label and dial. Across the four trials they answered 36 placement questions. Reproduce the 22 executable checks on their four scenes alongside the 235 assertions on the original 21 cases with `python3 ncf/conformance/check_attached_drawables.py ncf/target/debug/ncf-preview` after building the preview. The trials exercised the original guide entry. Future revisions can repeat the same briefs against the current guide. [Briefs, questions and authored scenes](rfcs/attached-drawables/authors/) · [Original trial record](rfcs/attached-drawables/README.md) · [Current guide](llms.txt)

Run `python3 ncf/conformance/check_composition.py` to check both XML
files in the [moving-card case](conformance/composition-card.md), including
frame-addressed placements, the independent source slip and held copy edit. The script samples the
fixture's values and checks the expected arithmetic.

The [camera fixtures](conformance/cameras/) give interior pixel witnesses for
named cuts, pan, zoom, roll, and a referenced scene with its own camera. The standalone preview tests the perspective trial at frames 0, 12, and 24. Each frame sharpens a different mark, with all three projected centers held in place. N4 also tests focus-key insertion, save and reopen, projected picking, and the change in defocus diameter at a different f-number. [Editor checks](../n4/engine/tests/ncf_properties.rs) · [Optical measurements](../n4/format/tests/perspective_optics.rs) · [Focus trial and checks](conformance/README.md#perspective-focus-pull)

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
Editor save/reopen, full canonical-specimen rendering, and round-trip SVG
conversion still need implementation evidence.

The [layer blend fixtures](conformance/README.md#drawable-blending) distinguish isolated and pass-through artwork, once-only coverage and a source blur animated from zero.
