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
- [ ] Alternate ordering of fill and stroke beyond fill-first compositing.
- [x] Place a drawable at an authored vertex and orient it to the path. [Attached drawables](spec/attached-drawables.md) · [Marker interchange](docs/svg-crosswalk.md)
- [ ] Tiled pattern paint.
- [ ] User-authored shader paint across primitives.

## Composition

- [ ] Responsive viewport sizing, view boxes, and fitting across unequal viewports. The review draft covers a fixed canvas or a caller-supplied viewport.
- [ ] Compound mask sources and explicit mask regions.
- [x] Drawable blend modes and pass-through groups and shapes. [Compositing contract](spec/spatial.md#compositing-and-coverage)
- [x] Ordered source filters with editable Gaussian blur, alpha drop and inner shadows, and independent outer and inset box shadows. [Effects](spec/filters.md)
- [x] Drawable-owned Gaussian backdrop blur, including isolated groups and referenced scenes. [Contract](spec/filters.md#backdrop-blur) · [Conformance cases](conformance/README.md#layer-effects)
- [ ] RGB grading.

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

Existing renderer mechanisms and the design work still specific to this format are tracked in [Renderer precedents](docs/renderer-precedents.md).
