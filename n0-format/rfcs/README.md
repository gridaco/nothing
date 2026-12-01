# RFCs

This directory holds ideas under discussion. Accepted behavior belongs in the [specification](../spec/README.md).

- [Geometry modifiers and branches](geometry-modifiers.md) compares shape-wide modifiers (B) with explicit geometry branches (C). Both proposals are deferred.
- [Choreography over editable text](text-animator.md) records the deferred text animator proposal and the editing case needed to reconsider it.
- [Native-size image placement](native-size-images.md) records the deferred drawable proposal, its sizing precedents and open questions.
- [Attached drawables](attached-drawables/README.md) proposes the layout primitive for N0A: a drawable written inside a shape sits on a point of that shape's geometry, named by bounds, distance along the contour or an authored vertex. It is ready for review, with cases, a reference resolver and author tests. [gridaco/nothing#146](https://github.com/gridaco/nothing/issues/146)
- [Pins](pins/README.md) records the deferred proposal that places a box against its parent or a named sibling, with its cases. It was set aside when attached drawables was chosen. [gridaco/nothing#147](https://github.com/gridaco/nothing/issues/147)
