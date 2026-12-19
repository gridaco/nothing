# RFCs

This directory holds ideas under discussion. Accepted behavior belongs in the [specification](../spec/README.md).

- [Centered rectangles](centered-rectangles.md) records the ratified rectangle registration default, the one-property rotation and width edits, and the separate bounds-relative pivot proposal. [Boxed geometry](../spec/boxed-geometry.md)
- [Scene cameras](spatial-cameras.md) proposes camera selection, pose, projection, clipping and viewing rays. The focus-pull study exercises ratified perspective optics through the runnable perspective-only subset. [Optical behavior](../spec/perspective-camera-optics.md) · [Focus-pull study](spatial-camera-focus.md) · [Runnable fixture](../conformance/README.md#perspective-focus-pull)
- [Geometry modifiers and branches](geometry-modifiers.md) compares shape-wide modifiers (B) with explicit geometry branches (C). Both proposals are deferred.
- [Choreography over editable text](text-animator.md) records the deferred text animator proposal and the editing case needed to reconsider it.
- [Native-size image placement](native-size-images.md) records the deferred drawable proposal, its sizing precedents and open questions.
- [Attached drawables](attached-drawables/README.md) records the proposal promoted into the [Level 1 specification](../spec/attached-drawables.md), including its author trials and independent resolver. [gridaco/nothing#146](https://github.com/gridaco/nothing/issues/146)
- [Brushed strokes](artistic-strokes/README.md) records the proposal behind the [brush chapter](../spec/brush-strokes.md), whose stretch rules joined Level 1 on 2026-12-12 and whose four further rules began Level 2 the same day: one reference written three ways, three spellings rendered through adapters, the author trial, the published standards read against the rules, and the scatter trial that was withdrawn to [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184). [gridaco/nothing#167](https://github.com/gridaco/nothing/issues/167)
- [Pins](pins/README.md) records the deferred proposal that places a box against its parent or a named sibling, with its cases. It was set aside when attached drawables was chosen. [gridaco/nothing#147](https://github.com/gridaco/nothing/issues/147)
- [Rig primitives](rig-primitives/README.md) shows [Level 1 character and rig motion](../spec/README.md#character-and-rig-motion) on a small painted head.
- [Two-axis pose grids](parameter-grids/README.md) records the Arcade and folding map handoff. Implementation is [deferred until the Python authoring SDK is distributed](parameter-grids/README.md#when-to-resume). Both scenes use ordinary Level 1. [RFC #198](https://github.com/gridaco/nothing/issues/198)
- [Performing a shared character](rig-primitives/performance.md) compares action timing, placement inputs, one-way constraints and existing portrait controls. The [approval record](rig-primitives/review/README.md) identifies the Level 1 rules.
- [Authored shader sketches](authored-shaders/README.md) compares thirteen editing tasks and the inputs a renderer might need. The trial syntax is provisional.
