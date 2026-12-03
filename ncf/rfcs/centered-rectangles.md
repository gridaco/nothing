# Center registration for rectangles

**Ratified for Level 1, 2026-12-03 14:30 UTC.** An omitted registration axis is 0.5 for a rectangle, circle or ellipse. The drawable’s omitted pivot is local zero. The normative equations and interchange rules live in [Boxed geometry](../spec/boxed-geometry.md).

## The authoring decision

Place a sign at (100, 60). An author wants to turn it in place by editing its angle, then independently change its width. The placement belongs to the shape and the size belongs to the rectangle.

```xml
<shape translate-x="100" translate-y="60" rotate="0">
  <rect width="80" height="20"/>
  <fill><paint><solid color="#47CEBCFF"/></paint></fill>
</shape>
```

| Single edit to this source | Expected picture |
| --- | --- |
| Change `rotate="0"` to `rotate="90"` | The 80 × 20 sign turns through its center at (100, 60). |
| Change `width="80"` to `width="120"` | The left and right edges each move outward by 20. The center stays at (100, 60). |
| Add `anchor-u="0"` to the rectangle | The left midpoint sits at (100, 60). A subsequent width edit extends the right edge. |

A top-left default makes an ordinary width edit extend the right edge and a height edit extend the bottom. A centered default makes an ordinary turn spin the sign in place and a dimension edit extend both sides equally. We chose center across the three boxed primitives. A left-registered progress bar needs one explicit axis. An SVG-style rectangle with a fixed upper-left corner needs both axes set to zero.

## Origin, registration and pivot

The drawable’s origin is its local (0, 0). Geometry registration places the primitive relative to that point. The pivot is the local point about which the drawable rotates, scales or skews. With default registration, zero offsets and an omitted pivot, the geometric center, origin and pivot coincide. A child, stroke or mask can extend beyond the rectangle without moving its pivot. Groups, freeform paths and text keep their authored coordinates. Artwork on a spatial plane resolves locally before the plane pose and camera projection. [Spatial contract](../spec/spatial.md#local-to-parent) · [Plane proposal](spatial-cameras.md#coordinates-projection-and-clipping)

Blender’s cube illustrates the distinction. Its geometry surrounds its object origin. Moving the object carries that origin with it. Translating the vertices in Edit Mode can separate the geometry’s center from the object origin. SVG’s rectangle expresses growth from a corner. Its x and y designate the upper-left corner as width and height change. [Blender object origins](https://docs.blender.org/manual/en/5.0/scene_layout/object/origin.html) · [SVG rectangles](https://www.w3.org/TR/SVG2/shapes.html#RectElement)

The conformance scene isolates an angle change from a width change after translation and gives each registration axis its own omission case. A pivot that follows a changing reference box would be a separate operation. Its spelling, reference box and evaluation remain deferred. Resize gestures and hotkeys belong to the host. [Conformance expectations](../conformance/boxed-geometry/README.md) · [Transform review #157](https://github.com/gridaco/nothing/issues/157) · [Bounds-relative pivot proposal #161](https://github.com/gridaco/nothing/issues/161)
