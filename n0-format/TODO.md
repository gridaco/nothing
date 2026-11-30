# TODO

Open topics for the canonical draft. [Current vocabulary](spec/n0a.md)

## Planned milestones

- [x] **Group and shared transforms.** Ordered children, parent-local scale, X-skew, rotation, pivot, placement and isolated opacity. [Spatial contract](spec/spatial.md)
- [x] **Editable text.** Mixed literal copy, nested spans, exact font inputs, wrapping and held replacements. [Text contract](spec/text.md)
- [ ] **Host-defined shaders or custom effects.** Define how a document references a host-provided shader or effect, authors and animates its parameters, and reports an unavailable effect.

## Geometry and drawable content

- [ ] **Text choreography.** Decide how to select generated graphemes, words or lines after reflow. Authored spans already follow their copy. Test complex shaping, SVG interchange and actual editor saves. [Deferred RFC](rfcs/text-animator.md) · [Text study](docs/text.md)
- [ ] **Text on a path (later).** Define a curved baseline and animatable offset for a text object. Track SVG inline path switching as an interchange case. [Layout questions](docs/text.md#future-layout-on-a-path)
- [ ] **Native-size image placement (deferred).** Study asset replacement and intrinsic sizing before revisiting a standalone image drawable. [Deferred RFC](rfcs/native-size-images.md)
- [x] Circular [rectangle corners](spec/n0a.md#rectangle-corners) with independently editable radii. Elliptical radii remain open.
- [ ] Parametric arcs, sectors, and rings with editable radii and angles.
- [ ] Regular polygons and stars with editable side or point counts.
- [ ] Define how open contours and expanded strokes contribute to boolean geometry. [Boolean geometry](spec/n0a.md#boolean-geometry)

## Fill and stroke

- [ ] Dash lengths and offset, and joins beyond miter, round and bevel.
- [ ] Multi-contour alignment, per-side widths and variable-width profiles.
- [ ] Fill rules for compound and self-intersecting paths (nonzero and even-odd).
- [ ] Alternate ordering of fill and stroke beyond fill-first compositing.
- [ ] Path markers at the start, intermediate vertices, and end of a path.
- [ ] Tiled pattern paint.
- [ ] User-authored shader paint across primitives.

## Composition

- [ ] Responsive viewport sizing, view boxes, and fitting across unequal viewports. The review draft covers a fixed canvas or a caller-supplied viewport.
- [ ] Compound mask sources and explicit mask regions.
- [ ] Layer blend modes and pass-through groups. The draft defines isolated groups and blending within a paint stack.
- [x] Ordered source filters with editable Gaussian blur, alpha drop and inner shadows, and independent outer and inset box shadows. [Effects](spec/filters.md)
- [ ] RGB grading and backdrop effects. Define backdrop inputs and their interaction with group isolation.

## Animation

- [ ] Consider reusable animation definitions and splitting animation data into separate files. [Inline property animation](spec/animation.md)

Existing renderer mechanisms and the design work still specific to this format are tracked in [Renderer precedents](docs/renderer-precedents.md).
