---
title: Frame a scene with cameras
description: Reframe the whole scene and cut between named views without editing the artwork.
referenceExample: camera-cuts
---

Declare a 2D `camera` at the scene root and select its `id` with the scene’s `camera` attribute. Put your point of interest at `center-x` and `center-y` to bring it to the viewport center. Set `zoom` greater than 1 for a tighter view. `roll` rotates the camera axes clockwise, so artwork to the right of the center moves up at +90°. Camera framing follows the drawable transforms. The background still fills the fixed viewport. [Camera defaults and projection](../../spec/spatial.md#cameras)

## Cut between named views

Put a held `camera` track on the scene to choose the view. Put continuous numeric tracks on the individual camera to pan or zoom within that view. In the [runnable camera scene](../../conformance/cameras/index.nothing), a red marker centered at scene coordinates (32, 22) appears at the following picture coordinates.

| Frame at 24 fps | Selected view | Marker position |
| --- | --- | --- |
| 11 | Wide, the default view | (32, 22) |
| 12 | Tracking, center (35, 20) and zoom 2 | (44, 44) |
| 24 | Rolled +90° around viewport center (50, 40) | (32, 58) |
| 36 | Wide again | (32, 22) |

The tracking view has already sampled half of its center-X track by frame 12. Move the selector’s frame-12 cut to frame 18 and the camera’s center at the new cut becomes (37.5, 20). The marker then appears at (39, 44). The camera’s numeric track remains on the scene clock, independent of when it is selected. [Camera-cut observations](../../conformance/README.md#camera-cuts)

A referenced scene frames and clips its own picture before the parent places it. This sample also places a [child scene with a close camera](../../conformance/cameras/child.nothing). A parent view can reframe the result of that placement, including the child’s background. The 2D framing above is Level 1. Perspective optics are specified separately, and spatial authoring with planes is a trial. [Perspective optics](../../spec/perspective-camera-optics.md) · [Spatial camera trial](../../rfcs/spatial-cameras.md)

<!-- ncf-example -->

![A held key cuts to the 2× zoom of the tracking camera. The red marker moves to (44, 44).](../media/camera-cuts/12.webp)

**Frame 12 · Tracking**

[Complete .nothing scene](../../conformance/cameras/index.nothing) · [child.nothing](../../conformance/cameras/child.nothing)

<!-- /ncf-example -->
