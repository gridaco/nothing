# Perspective camera optics

**Ratified 2026-12-02.** This decision specifies the optical behavior of an NCF perspective camera. The spatial camera's source syntax, units and defaults remain under review. The NCF preview and Nothing implement a perspective trial alongside the Level 1 2D camera. [Camera RFC](../rfcs/spatial-cameras.md) · [Level 1 cameras](spatial.md#cameras)

A perspective camera uses focal length, sensor width, f-number and focus distance. When depth of field is enabled, its reference model has an ideal circular aperture. The focus plane is perpendicular to the optical axis at the focus distance. Changing only focus distance moves that plane while preserving framing. Lens settings and a point's axial depth relative to the focus plane determine its defocus.

Two points on the focus plane are equally sharp, even when one is at the edge of the frame. For an isolated point away from the focus plane, doubling the f-number halves the aperture diameter and hence the diameter of its defocus circle, with all other settings fixed. A renderer may choose its method for reproducing these optical results.

## Acceptance case

Hold the camera and a tilted route stationary. Place its endpoints at axial depths of 1 m and 1.3 m. At a focus distance of 1 m the near endpoint is sharp and the far endpoint is defocused. At 1.3 m the far endpoint is sharp and the near endpoint is defocused. At 1.15 m the point halfway along the straight route is sharp. The projected centers of all three points stay fixed throughout the pull. [Worked route and numerical checks](../rfcs/spatial-camera-focus.md#checks-for-this-example)

## Implementation evidence

The Nothing and standalone preview trials use 32 deterministic aperture samples per pixel. A small highlight with a large defocus diameter can resolve into separate copies of the highlight. The optical tests measure the center and size of the footprint. Smooth bokeh at large blur diameters is still an open quality target. [Optical measurements](../../runtime/format/tests/perspective_optics.rs)

UI Assembly applies these optics to editable paths and labels in three shots linked by two cuts. In the final shot the view holds steady as the sharp region moves along a tilted plane. [Open the demo](../../runtime/examples/ui-assembly/README.md)
