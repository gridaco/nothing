# Visual rendering precedents

The WASM package depends on the Rust `grida` crate with its web feature.
For format design, follow the node and graphics types into the painter.
The flat text document describes geometry, paint, coverage, and composition
directly. Its element names and nesting express what the artist edits.
[WASM dependency](../../n2/crates/grida-canvas-wasm/Cargo.toml) · [Node model](../../n2/crates/grida/src/node/schema.rs) · [Renderer capability inventory](../../n2/crates/grida/README.md)

## Behavior carried into the working draft

| Operation | Evidence in the renderer | Decision for the document |
| --- | --- | --- |
| Paint stack | `Paints` orders entries bottom to top. `sk_paint_stack` folds upper shaders over the accumulated shader and uses the base paint's blend mode when drawing the result. [Paints](../../n2/crates/cg/src/types.rs) · [Paint assembly](../../n2/crates/grida/src/painter/paint.rs) | Repeat ordinary paint children on either fill or stroke. Preserve authored order. Fill and stroke share this rule. |
| Stroke outline | The painter draws fills and then strokes. Stroke construction sets cap, join and miter limit and expands closed contours for inside/outside placement. Open contours fall back to center. [Painter](../../n2/crates/grida/src/painter/painter.rs) · [Stroke expansion](../../n2/crates/grida/src/shape/stroke.rs) | Keep stroke geometry on the stroke and each paint on its own child. Sibling strokes share the shape's geometry. Each may select its own normalized distance interval across the authored contours and keep its own caps and paint stack. [Contour trim](../spec/contour-trim.md) |
| Coverage | The painter clips geometry masks to paths. For image masks it composites content through source alpha with destination-in, applying a luma filter for luminance. [Mask types](../../n2/crates/cg/src/types.rs) · [Mask grouping](../../n2/crates/grida/src/painter/compile.rs) · [Mask drawing](../../n2/crates/grida/src/painter/painter.rs) | Give the consumer a local mask source. This adapts the renderer's mask/content relationship to surgical source edits. One source shape can cover a shape, group, or visual placement. Its coverage applies once to the assembled result. [Coverage](../spec/spatial.md#compositing-and-coverage) |
| Group compositing | Compilation can place a container and its children in a render surface and apply opacity there. [Surface compilation](../../n2/crates/grida/src/painter/compile.rs) | Groups pass through by default. Explicit normal, multiply, screen or a nonempty source filter assembles children on transparency. Mask and opacity apply once to the group contribution. Shape, group and visual placement use the same transform order and pivot. [Spatial composition](../spec/spatial.md) |

## Rendering precedents with additional open behavior
- **Images and parametric geometry.** The model has standalone image nodes and fitting strategies. The text format can place an image-painted rectangle or a native-size sequence behind a stationary mask. The source transform controls the visible region during a pan. Persistent fit constraints on resize, rounded corners, arcs, rings, parametric polygons, stars and vector networks need further contracts. [Node model](../../n2/crates/grida/src/node/schema.rs) · [Image painter](../../n2/crates/grida/src/painter/image.rs)
- **Stroke detail.** Per-side rectangle widths, variable-width profiles, dashes and endpoint decorations have working precedents. Importing an arbitrary SVG marker scene adds viewport and orientation behavior beyond the renderer's preset markers. [Rectangle strokes](../../n2/crates/grida/src/shape/stroke_rect.rs) · [Variable width](../../n2/crates/grida/src/shape/stroke_varwidth.rs) · [Stroke and marker types](../../n2/crates/cg/src/types.rs)
- **Effects.** Layer blur, backdrop blur, inner and drop shadow, noise and glass have typed inputs. A portable description must specify where the input comes from, what extent it reads and when compositing occurs. Built-in runtime shaders provide implementation examples. A general host-extension contract or arbitrary SVG filter graph still needs design. [Effects model](../../n2/crates/cg/src/fe.rs) · [Effect implementation](../../n2/crates/grida/src/painter/effects.rs)

## Decisions the static renderer does not settle

- **Source-preserving editing.** Identify the original paint, key, mask or drawable for each edit and preserve unrelated source bytes through a real editor save.
- **Time.** The draft defines frame-addressed and exact-time tracks, including straight RGBA color interpolation, and sampling across nested audiovisual compositions. A styled span stays attached to copy through reflow. A held key can replace a leaf's copy. Choreography over layout-generated lines or words still requires a selector contract. [Property animation](../spec/animation.md) · [Sequences](../spec/sequences.md) · [Editable text](../spec/text.md)
- **An author's own effect.** Name its typed and animatable inputs, its coordinate and color spaces, and the diagnostic when a reader can't run it. The provisional [shaders](../spec/filters.md#shaders) settle this for a WGSL file that a scene links.
- **Interchange loss.** Track shared SVG resources localized to consumers, ordered paint stacks exported to SVG, and color/coverage behavior where inputs use different spaces.

The format chapters own these decisions and examples. [Working contract](../spec/graphics.md) · [Animation](../spec/animation.md) · [SVG crosswalk](svg-crosswalk.md)
