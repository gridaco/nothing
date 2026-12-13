# TODO

Open topics for the canonical draft. [Current vocabulary](spec/graphics.md)

## Planned milestones

- [x] **Group and shared transforms.** Ordered children, parent-local scale, X-skew, rotation, pivot, placement and isolated opacity. [Spatial contract](spec/spatial.md)
- [x] **Editable text.** Mixed literal copy, nested spans, exact font inputs, wrapping and held replacements. [Text contract](spec/text.md)
- [ ] **Host-defined shaders or custom effects.** Define how a document references a host-provided shader or effect, authors and animates its parameters, and reports an unavailable effect.

## Geometry and drawable content

- [x] **Centered boxed primitives.** Rectangles, circles and ellipses default to center registration. Either axis can select a fixed edge. [Ratified decision](rfcs/centered-rectangles.md)
- [ ] **Bounds-relative pivots (deferred).** Decide which local box a percentage would measure and how that reference changes over time. [Pivot proposal #161](https://github.com/gridaco/nothing/issues/161)
- [ ] **Text choreography.** Decide how to select generated graphemes, words or lines after reflow. Authored spans already follow their copy. Test complex shaping, SVG interchange and actual editor saves. [Deferred RFC](rfcs/text-animator.md) · [Text study](docs/text.md)
- [ ] **Text on a path (later).** Define a curved baseline and animatable offset for a text object. Track SVG inline path switching as an interchange case. [Layout questions](docs/text.md#future-layout-on-a-path)
- [ ] **Native-size image placement (deferred).** Study asset replacement and intrinsic sizing before revisiting a standalone image drawable. [Deferred RFC](rfcs/native-size-images.md)
- [x] Circular [rectangle corners](spec/graphics.md#rectangle-corners) with independently editable radii. Elliptical radii remain open.
- [ ] Parametric arcs, sectors, and rings with editable radii and angles.
- [ ] Regular polygons and stars with editable side or point counts.
- [ ] Define how open contours and expanded strokes contribute to boolean geometry. [Boolean geometry](spec/graphics.md#boolean-geometry)

## Fill and stroke

- [ ] Dash lengths and offset, and joins beyond miter, round and bevel.
- [ ] Multi-contour alignment, per-side widths and variable-width profiles.
- [x] Compound and self-intersecting paths use `nonzero` or `evenodd` for fill, mask and boolean coverage. [Path contract](spec/graphics.md#path-data)
- [x] Stroke trim follows total drawn length across disconnected subpaths in authored order. [Contour trim](spec/contour-trim.md)
- [x] **Brushed strokes.** A stroke can lay artwork along each piece of contour its trim keeps, colored by its own paint. Both readers implement the stretch rules, and the format owner approved them for Level 1 on 2026-12-12 for opaque ink artwork. [Brush strokes](spec/brush-strokes.md) · [Decision record](rfcs/artistic-strokes/README.md) · [gridaco/nothing#167](https://github.com/gridaco/nothing/issues/167)
- [ ] **Scattered brush copies (deferred).** Copies of the artwork placed along each piece. A trial ran in both readers and was withdrawn from the chapter on 2026-12-13. Decide whether copies stay on the contour or move with a trimmed piece, whether spacing is a distance or a count of tip sizes, how translucent tips build up and how placement varies. Mirror a scattered reference first: none has been. [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184) · [Outside the chapter](spec/brush-strokes.md#outside-this-chapter)
- [x] **Tonal brush artwork.** Level 2 since 2026-12-12: a PNG image read by its alpha, colored by the stroke's paint, with the largest tone counting where parts meet. N4 draws it and six cases hold it. The format owner approved it from [the wash](examples/brush-strokes/wash.nothing). [Tonal artwork](spec/brush-strokes.md#tonal-artwork)
- [x] **Brush width profile.** Level 2 since 2026-12-12: `stroke-profile-widths` and `stroke-profile-positions` set the width of a brushed mark along each piece, by the rules gradient stops use. N4 draws it and five cases hold it. The format owner approved it from [the bamboo](examples/brush-strokes/bamboo.nothing), with the names as written. [Width along a piece](spec/brush-strokes.md#width-along-a-piece)
- [x] **Brush protected ends.** Level 2 since 2026-12-12: `slice` on the brush keeps the head and the tail of the artwork in proportion while its middle stretches, and shrinks both by one factor on a short piece, as CSS border images do. N4 draws it and six cases hold it. The format owner approved it from [the bars](examples/brush-strokes/bars.nothing), with the name as written. [Protected ends](spec/brush-strokes.md#protected-ends)
- [x] **Brush loop closing.** Level 2 since 2026-12-12: a brushed trim that spans more than one lap of a single closed contour runs on past its start, so the tail lies over the head. It narrowed the Level 1 rule under which such a span drew one lap. N4 draws it and four cases hold it. The format owner approved it from [the circled spot](examples/brush-strokes/circled.nothing). [Closing a loop](spec/brush-strokes.md#closing-a-loop)
- [ ] **Level 2 in the standalone preview.** The preview reads Level 1 and reports the four Level 2 brush rules by name, so N4 is their one reader. Draw them in the preview, so the tonal, profile, slice and loop cases run in a second reader, and allow at least the 64 laps N4 allows. [gridaco/nothing#188](https://github.com/gridaco/nothing/issues/188) · [Level 2](spec/README.md#level-2) · [Cases](conformance/README.md#brushed-strokes)
- [ ] **Brush cases and limits.** Let a `diag` line name the element it is reported at, and check it in both runners. Add cases for a missing `type`, outside alignment, artwork that is not well-formed and a held key that switches alignment. Bound how deeply artwork may nest groups. [gridaco/nothing#190](https://github.com/gridaco/nothing/issues/190) · [What is reported](spec/brush-strokes.md#what-is-reported)
- [ ] **Further brush controls.** Fourteen open items: protected ends anchored inside the artwork, tiled artwork, a width profile beyond brushed strokes, colored artwork, scattered copies, image types beyond PNG and other artwork sources, aligned brushes, brushes on text or boolean contours, artwork that changes over time, a starting offset, whole copies fitted to the ends, a seed, a tint and a shaped tip. [gridaco/nothing#191](https://github.com/gridaco/nothing/issues/191) · [Outside the chapter](spec/brush-strokes.md#outside-this-chapter)
- [ ] **A brush end that fits its pull.** One painting whose dry end is short on a short pull and long on a long one, as a mark painted afresh at each step of its growth has. A protected end keeps one length at every step, and a painting for each step takes a copy of the stroke for each. [gridaco/nothing#185](https://github.com/gridaco/nothing/issues/185) · [Three passages rebuilt](rfcs/artistic-strokes/precedents.md#three-passages-rebuilt)
- [ ] **A brushed mark uncovered as it grows.** Artwork and width laid along the contour at their own length from the head and uncovered by the trim, with a protected front at the growing end, so the painted part keeps its grain and swell where they were laid. Refitted artwork is squeezed while a mark is short and slides as it grows. All three passages rebuilt with the Level 2 brush rules ran into it. Uncovering is written as a mask today. [gridaco/nothing#185](https://github.com/gridaco/nothing/issues/185) · [Three passages rebuilt](rfcs/artistic-strokes/precedents.md#three-passages-rebuilt)
- [ ] **A width profile that changes over time.** Widths along a brushed piece that change smoothly from key to key, for strokes that widen more than their route grows. The profile's lists take held keys, and a keyed `stroke-width` scales the whole swell. [gridaco/nothing#185](https://github.com/gridaco/nothing/issues/185) · [Three passages rebuilt](rfcs/artistic-strokes/precedents.md#three-passages-rebuilt)
- [ ] Alternate ordering of fill and stroke beyond fill-first compositing.
- [x] Place a drawable at an authored vertex and orient it to the path. [Attached drawables](spec/attached-drawables.md) · [Marker interchange](docs/svg-crosswalk.md)
- [ ] **A rough edge on a shape.** A filled shape whose edge wobbles, dries or tears at a small scale, the same in every reader, and varies from step to step without a new outline. Four of five passages of brush-heavy animation needed it, and a stand-in took three elements for each shape. [gridaco/nothing#186](https://github.com/gridaco/nothing/issues/186) · [Five passages in motion](rfcs/artistic-strokes/precedents.md#five-passages-in-motion)
- [ ] Tiled pattern paint.
- [ ] **Texture placement.** Place a texture picture inside a shape at its own scale and position, so a shape whose outline is keyed uncovers more of the texture instead of stretching it. [Five passages in motion](rfcs/artistic-strokes/precedents.md#five-passages-in-motion)
- [ ] User-authored shader paint across primitives.

## Composition

- [ ] Responsive viewport sizing, view boxes, and fitting across unequal viewports. The review draft covers a fixed canvas or a caller-supplied viewport.
- [ ] Compound mask sources and explicit mask regions.
- [x] Drawable blend modes and pass-through groups and shapes. [Compositing contract](spec/spatial.md#compositing-and-coverage)
- [x] Ordered source filters with editable Gaussian blur, alpha drop and inner shadows, and independent outer and inset box shadows. [Effects](spec/filters.md)
- [x] Drawable-owned Gaussian backdrop blur, including isolated groups and referenced scenes. [Contract](spec/filters.md#backdrop-blur) · [Conformance cases](conformance/README.md#layer-effects)
- [ ] RGB grading.
- [ ] **Levels.** Set the black point, the white point and the midtones of a finished picture or group, as a levels control does. [Five passages in motion](rfcs/artistic-strokes/precedents.md#five-passages-in-motion)

## Layout

- [x] **Attached drawables.** A nested shape, group or placement can follow bounds, a directed contour or an authored vertex. [Specification](spec/attached-drawables.md) · [Decision record](rfcs/attached-drawables/README.md) · [gridaco/nothing#146](https://github.com/gridaco/nothing/issues/146)
- [ ] **Size from a host.** A plate behind a word and an underline as wide as it need two points of the host, and a locator gives one. [Outside the chapter](spec/attached-drawables.md#outside-this-chapter) · [Pins, deferred](rfcs/pins/README.md) · [gridaco/nothing#147](https://github.com/gridaco/nothing/issues/147)
- [ ] **Words that run without nesting.** Chained attachments carry a transform or an opacity down the chain.
- [ ] **Upright attachment.** Following a point without taking the host's rotation would let one key on a host spin an orbit.
- [ ] **The end of a text's last line.** A unit after a wrapped number needs it. Only the first baseline is reachable, as the shape's origin.
- [x] **Text attachment metrics.** Measure the root face’s horizontal ascent and descent and the laid-out line advances. [Text bounds](spec/text.md#attachment-bounds)
- [x] **Preview attachments.** Exercise the sampled SVG and source diagnostics against the [original scenes and expectations](conformance/attached-drawables/).

## Animation

- [ ] **Skinning in N4.** N4 implements the [skinning chapter](spec/skinning.md) and passes its [cases](conformance/README.md#skinning), as the standalone preview does. The `<skin>` reference page then gains rendered media.
- [ ] **Shape keys in N4.** N4 implements the [shape-key chapter](spec/shape-keys.md) and passes its [cases](conformance/README.md#shape-keys), as the standalone preview does. The `<morph>` and `<morph-target>` reference pages then gain rendered media.
- [ ] **Correctives in N4.** The standalone preview implements the [corrective chapter](spec/correctives.md), passes its [cases](conformance/README.md#correctives), and the ncf workflow runs `check_correctives.py`. N4 implements it next, and the `<drive>` and `<combine>` reference pages gain rendered media.
- [ ] **IK in N4.** N4 implements the [inverse kinematics chapter](spec/inverse-kinematics.md) and passes its [cases](conformance/README.md#ik), as the standalone preview does, and the `<ik>` reference page gains rendered media.
- [ ] **Springs in N4.** N4 implements the [springs chapter](spec/springs.md) and passes its [cases](conformance/README.md#springs), as the standalone preview does, and the `<spring>` reference page gains rendered media.
- [ ] **Shape-key limits.** In-betweens outside (0, 1], relative in-betweens and reusable rigs. [Outside the chapter](spec/shape-keys.md#outside-this-chapter)
- [ ] **Corrective limits.** Translation and speed inputs, `max`, angles since rest and wider corrective targets. [Outside the chapter](spec/correctives.md#outside-this-chapter)
- [ ] **IK limits.** Longer chains, stretch and softness, joint limits and pole targets. [Outside the chapter](spec/inverse-kinematics.md#outside-this-chapter)
- [ ] **Spring limits.** A rest angle or hang, stops, a hang direction other than local +y, the full pendulum, swings from a moving placement, and off-step resets. [Outside the chapter](spec/springs.md#outside-this-chapter)
- [ ] Consider reusable animation definitions and splitting animation data into separate files. [Inline property animation](spec/animation.md)
- [ ] **Stepped time.** Hold a group, or a whole scene, on a step of two to five frames, so that every value animated inside it changes only on the step. All five passages of brush-heavy animation were drawn on steps, and writing the steps by hand turned 678 keys into 1,262 in one of them. [gridaco/nothing#187](https://github.com/gridaco/nothing/issues/187) · [Five passages in motion](rfcs/artistic-strokes/precedents.md#five-passages-in-motion)
- [ ] **Reuse.** Use one moving shape or one animated value in several places, each with its own offset in time or space. Four of five passages needed it, and copying by hand turned 177 keys into 715 in one of them. [Five passages in motion](rfcs/artistic-strokes/precedents.md#five-passages-in-motion)

Existing renderer mechanisms and the design work still specific to this format are tracked in [Renderer precedents](docs/renderer-precedents.md).
