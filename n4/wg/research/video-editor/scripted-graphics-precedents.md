# What survives a scripted animation?

This survey follows a drawing from construction to playback. It asks
which relationships remain editable, what determines a sample after a
seek, and how a host can run a user effect. Each link points to the
upstream specification, manual or implementation for that mechanism.

The companion [study of Blender and scene authoring models](scene-authoring-models.md)
examines the difference between a reference, a measurement and an edit
through concrete operations in production tools and graphics libraries.

## Drawing commands, targets and computed values

Consider a pointer on a number line with a label above it. These systems
put the relationship between the two objects in different places.

| System | Where the relationship lives | What happens on the next sample |
| --- | --- | --- |
| [p5.js draw](https://p5js.org/reference/p5/draw/) and [push](https://p5js.org/reference/p5/push/) | The sketch can calculate a coordinate and draw both items inside the same scoped transform. | The sketch runs again. The default target is 60 calls per second. Actual cadence varies. Counting calls measures work performed. |
| [GSAP targets](https://gsap.com/docs/v3/GSAP/gsap.to%28%29/) and [Timeline](https://gsap.com/docs/v3/GSAP/Timeline/) | A tween can address properties on a DOM element or an ordinary object. A timeline schedules tweens and nested timelines at offsets and labels. | A tween can capture the current start value. [Invalidation](https://gsap.com/docs/v3/GSAP/Timeline/invalidate%28%29/) clears recorded values for initialization on the next render. [Seeking](https://gsap.com/docs/v3/GSAP/Timeline/seek%28%29/) suppresses crossed callbacks by default. |
| [Manim Community ValueTracker](https://docs.manim.community/en/stable/reference/manim.mobject.value_tracker.ValueTracker.html) | A tracker holds an animated scalar. A pointer reads it and a label updater reads the pointer's position. | [Updater source](https://docs.manim.community/en/stable/_modules/manim/animation/updaters/mobject_update_utils.html) shows both rebuilding an object from a function and accumulating displacement from elapsed time. These forms need different state to reproduce a frame. |
| [Motion Canvas signals](https://motioncanvas.io/docs/signals/) | A node property can be a function of other signals. The example computes area from radius. | A read computes the value lazily and remembers dependencies. Changing radius invalidates the cached area. The next read recomputes it once. |
| [React rendering and commit](https://react.dev/learn/render-and-commit) | A render computes a description, then a separate commit updates the host tree. | React uses the current description to update the DOM. Component state depends on [position and identity in the render tree](https://react.dev/learn/preserving-and-resetting-state). |

An imperative API does not imply ownership of the host document. GSAP
can target a number on a script object. Manim can keep an object alive
while replacing its geometry. Nor does a retained object imply an
order-independent evaluator. In Manim an updater can add a displacement
to the previous position. A different updater can set the position from
an absolute tracker value on each call.

## Sharing, flattening and handed-off edits

- [SVG 2 use-element shadow trees](https://www.w3.org/TR/SVG2/struct.html)
  distinguish the authored reference from the rendered instances. The
  instances appear under the use when rendered. They are absent from
  its ordinary list of DOM children.
- [OpenUSD stage flattening](https://openusd.org/release/api/class_usd_stage.html)
  writes resolved values into one layer and removes most composition
  metadata. Inheritance is resolved into each child. Scene graph instances
  retain internal references to prototypes. An editable value and the
  relationship that generated it can have different lifetimes.
- [Live2D Cubism's XY lesson](https://docs.live2d.com/en/cubism-editor-tutorials/xy/)
  sets up three stops per direction and generates diagonal forms for
  refinement. [Harmony's Grid Wizard](https://docs.toonboom.com/help/harmony-27/premium/reference/dialog-box/grid-wizard-dialog-box.html)
  associates chosen frames with cells, stores poses in a database and
  creates a point controller over selected layers. Both provide a
  two-axis authoring workflow. The workflow alone specifies neither a
  common interpolation algorithm nor an exchange format.

## Time, requests and publication

```text
parent time → active use → local time → requested sample
                                           ↓
                            direct evaluation or replay
                                           ↓
                           timed output → accepted version
```

The diagram separates concerns covered by several systems. No single
API in this survey implements all five steps in this form.

| Question | Mechanism and constraint |
| --- | --- |
| Where does the trim live? | [OpenTimelineIO time ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html) distinguishes parent position, requested clip range and available media. A requested range may even commission missing footage. [ImageSequenceReference](https://opentimelineio.readthedocs.io/en/v0.18.0/tutorials/otio-serialized-schema.html) records file origin, step, rate and missing-frame policy separately. |
| What time does a child see? | [Web Animations §4.1](https://www.w3.org/TR/web-animations-1/) derives progress hierarchically from input time for fixed timing properties. [Remotion](https://www.remotion.dev/docs/use-current-frame) supplies a sequence-relative frame. Its [parallel rendering guidance](https://www.remotion.dev/docs/flickering) explains why tab-local state can make adjacent frames disagree. |
| Does a time argument guarantee seeking? | [MoviePy VideoClip](https://zulko.github.io/moviepy/_modules/moviepy/video/VideoClip.html) accepts a frame function. Its UpdatedVideoClip example can advance a world until it reaches the requested time. That loop alone cannot rewind a world already past the target. |
| Can generation be sequential? | [Blender simulation zones](https://docs.blender.org/manual/en/5.2/modeling/geometry_nodes/simulation/simulation_zone.html) carry state between frames and support disk baking for out-of-order rendering. [OpenFX rendering](https://openfx.readthedocs.io/en/latest/Reference/ofxRendering.html) distinguishes sequential work and interactive approximations. Out-of-order approximations cannot supply the final sequential result. |
| Which edits remain available? | [Premiere Render and Replace](https://helpx.adobe.com/premiere/desktop/render-and-export/render-sequences-for-playback/render-and-replace-media-in-a-sequence.html) allows extra frames at each end and restoration of the original. Baked effects lose direct editability on the replacement. |
| Which version does a long render see? | [OpenAssetIO manager state and publishing](https://docs.openassetio.org/OpenAssetIO/glossary.html) distinguish a moving reference such as latest from resolution held stable across related calls. Preflight and registration bracket generation when the manager supplies the destination. |
| How can reuse go wrong? | [Gaffer's cache investigation](https://blog.gafferhq.org/gaffer-0-58-0-were-going-on-a-bug-hunt/) describes stale values when a node omits dependencies from invalidation. [Bazel's cache](https://bazel.build/remote/caching) indexes action results separately from output bytes. Untracked tools and inputs changing mid-build threaten reuse. |

## Python and native code

[OpenTimelineIO's language bridge](https://opentimelineio.readthedocs.io/en/latest/cxx/bridges.html)
projects a native object model into Python through pybind11. Preserving
existing Python behavior was a design goal during the C++ rewrite.
[Pydantic's architecture](https://docs.pydantic.dev/latest/internals/architecture/)
divides Python model definition from Rust validation and serialization,
passing a structured core schema between them. [Polars lazy queries](https://docs.pola.rs/user-guide/concepts/lazy-api/)
illustrate a separate choice about when work executes. Collecting a
description before execution exposes optimizations across several steps.

These choices are independent. A Python-facing object can be native,
and a native operation can still take a whole batch. [PyO3's distribution
guide](https://pyo3.rs/main/building-and-distribution.html) describes how
the limited Python API reduces the number of interpreter-specific builds.
Operating system and architecture still matter. [Blender's Python API](https://docs.blender.org/api/5.0/info_overview.html)
runs in an embedded interpreter with its own application modules.

## Shading within a larger renderer

| Boundary | Precedent |
| --- | --- |
| Function inside a pipeline | [Skia runtime effects](https://skia.org/docs/user/sksl/) contribute functions to a larger program. Shader, color filter and blender have distinct roles. The pipeline also handles geometry, clipping and color management. Shader coordinates are local. |
| Discoverable properties | [Interactive Shader Format](https://docs.isf.video/ref_json.html) describes typed inputs, ranges, defaults, passes and persistent targets. Its [frame variables](https://docs.isf.video/ref_variables.html) include elapsed time since the preceding render and a counter. Both can depend on invocation history. |
| Dependencies | [OpenFX image effect actions](https://openfx.readthedocs.io/en/latest/Reference/ofxImageEffectActions.html) distinguish output bounds, input regions of interest, required frames and identity. A tile may require a larger input than the area it writes. |
| Validation | [WGSL](https://www.w3.org/TR/WGSL/) distinguishes shader creation, pipeline creation and dynamic errors. Module validity alone cannot establish that a program works in a particular pipeline. |
| Geometry | [Vello architecture](https://github.com/linebender/vello/blob/main/ARCHITECTURE.md) describes a shared path preprocessing stage for its sparse strip renderers. Flattening and binning prepare coverage. CPU and GPU implementations consume that work differently. |
