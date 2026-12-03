# RFC — Scene cameras

**Status — Partially ratified, 2026-12-02.** The perspective lens quantities and depth-of-field behavior are accepted. The runnable trial exercises perspective-only scenes with plane artwork, camera selection, pose and clipping. The broader spatial view, including orthographic projection and mixed-projection cuts, remains proposed. Source spellings, defaults and composition rules are still under review. [Ratified optics](../spec/perspective-camera-optics.md) · [Perspective trial](../conformance/README.md#perspective-focus-pull) · [Level 1 cameras](../spec/spatial.md#cameras)

## What the camera supplies

At a scene time and a resolved viewport size, the active spatial camera supplies a pose, a projection and a clipping interval. For any world point it gives a signed axial depth. For points inside the depth interval it also gives a continuous picture position. Conversely, for any picture position it defines a viewing ray. These quantities can be evaluated from the camera alone.

A renderer uses the view to frame geometry. An editor uses the same ray to pick artwork under the pointer. A lateral camera move produces parallax, and a camera cut can switch to an orthographic overview. A lens effect can also consume this view. Each use supplies its own geometry, visibility or optical rules. Projecting a point alone says nothing about what covers it.

## Example — from a tracking shot to an overview

Two marks are aligned at different depths. During a lateral camera move the nearer mark travels farther across the picture. At frame 12 a cut shows both in an orthographic overview. The proposed plane element places the editable marks in world space.

```xml
<scene width="800" height="400" frame-rate="24" camera="travel">
  <animate attributeName="camera" fill="freeze">
    <key frame="0" value="travel" ease="hold"/>
    <key frame="12" value="overview"/>
  </animate>
  <camera id="travel" projection="perspective"
          position-x="0" position-y="0" position-z="0"
          focal-length-mm="36" sensor-width-mm="36">
    <animate attributeName="position-x" fill="freeze">
      <key frame="0" value="0" ease="linear"/>
      <key frame="10" value="50"/>
    </animate>
  </camera>
  <camera id="overview" projection="orthographic" view-width="800"
          position-x="0" position-y="0" position-z="0"/>
  <plane translate-x="100" translate-z="-500">
    <shape>
      <rect offset-x="-4" offset-y="-4" width="8" height="8"/>
      <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
    </shape>
  </plane>
  <plane translate-x="100" translate-z="-1000">
    <shape>
      <rect offset-x="-8" offset-y="-8" width="16" height="16"/>
      <fill><paint><solid color="#799FEAFF"/></paint></fill>
    </shape>
  </plane>
</scene>
```

At frame 0 the marks project to x = 560 and 480. At frame 10 they project to 480 and 440. At the cut both centers project to x = 500, where the smaller near mark covers the center of the larger far mark. The checks use only scene coordinates and the viewport.

## Scene and camera selection

A camera with omitted `projection` or `projection="2d"` uses the Level 1 contract. A scene containing only these cameras, or no camera, evaluates under the existing rules. A spatial scene declares one or more cameras, each with `projection="perspective"` or `projection="orthographic"`. Either projection can be selected at a cut. The draft keeps each scene in a single coordinate model so that changing the view preserves the meaning of every artwork position.

A spatial scene requires positive resolved viewport dimensions. Camera IDs, base selection, held cuts, exact cut instants and clocks follow Level 1. Groups and inline sequences share the active view. A referenced scene resolves its own view at its own sampled time. Placing the result in a parent composition permits a cut between 2D and spatial shots. [Scene selection](../spec/spatial.md#cameras) · [Sequence timing](../spec/sequences.md)

## Camera fields

Numeric values must be finite. Lengths other than positions are positive. The legacy framing fields `center-x`, `center-y` and `zoom` belong to the 2D projection. For perspective framing, the lens and sensor lengths occur only as a ratio. A perspective or orthographic view can therefore be evaluated in arbitrary consistent scene units. A physical effect can give those units a metric scale when it needs one.

| Owner | Field | Default | Meaning |
| --- | --- | --- | --- |
| Spatial camera | `position-x`, `position-y`, `position-z` | W/2, H/2, 1000 | Optical center in scene units. W and H are the resolved scene viewport dimensions. Signed values allowed. |
| Spatial camera | `rotate-x`, `rotate-y`, `roll` | 0° each | Rigid orientation in degrees, with signed angles and the order below. |
| Spatial camera | `clip-near`, `clip-far` | 0.1, 100000 | Inclusive camera-space depth interval in scene units. Far must exceed near. |
| Perspective camera | `focal-length-mm` | 50 | Effective focal length in millimeters for a rectilinear lens. |
| Perspective camera | `sensor-width-mm` | 36 | Active horizontal film or sensor width in millimeters. |
| Orthographic camera | `view-width` | W | Width of the visible field in scene units at every depth. |

## Coordinates, projection and clipping

Use column vectors, with x right, y down, and positive z toward the viewer in the neutral pose. The following rotations define the signs without relying on host handedness. In these equations c and s are the cosine and sine of the corresponding angle.

```text
Rx(x,y,z) = (x, c*y - s*z, s*y + c*z)
Ry(x,y,z) = (c*x + s*z, y, -s*x + c*z)
Rz(x,y,z) = (c*x - s*y, s*x + c*y, z)
R = Rz · Ry · Rx
```

For a camera at C with camera-to-world rotation Q given by the same product (using roll for Z), its view of world point P is (x,y,z) = Qᵀ·(P−C). The axial depth d is −z. A +90° camera roll moves a point right of center above center, matching the existing 2D camera.

Clip at near and far in axial depth. Preserve the visible portion when a stroke or a plane crosses either boundary. Points behind the camera contribute nothing. The viewport is [0,W] × [0,H] in continuous scene-picture coordinates with origin at the upper left. For a point within the clip interval the pinhole image is

```text
perspective:   g = W * focal-length-mm / sensor-width-mm
               (U,V) = (W/2 + g*x/d, H/2 + g*y/d)
orthographic:  k = W / view-width
               (U,V) = (W/2 + k*x,   H/2 + k*y)
```

The sensor fits horizontally with square pixels and a centered principal point. The active sensor height is sensor width × H/W. Changing the viewport aspect ratio at constant width changes vertical coverage. Rendering the same viewport at twice the pixel density doubles lengths in output pixels, including a projected stroke width. A principal-point offset, anamorphic squeeze, optical distortion or stereo pair would require further fields.

## From picture coordinates to a ray

For a viewport position (U,V) construct the following origin and direction in camera coordinates. Scale of the direction vector is arbitrary. With the vectors below the ray parameter equals axial depth d.

```text
perspective:   origin = (0,0,0)
               direction = ((U-W/2)/g, (V-H/2)/g, -1)
orthographic:  origin = ((U-W/2)/k, (V-H/2)/k, 0)
               direction = (0,0,-1)
world point at depth d = C + Q · (origin + d * direction)
```

Use the interval [clip-near, clip-far] for the visible ray segment. Projecting the world point back through the same view returns (U,V). This round trip defines a common reference for hit testing and label placement. A hit tester chooses among intersections. An attachment chooses its facing and apparent size. [Attachment alignment discussion](https://github.com/gridaco/nothing/issues/159)

## Scene integration — editable 2D artwork

The view equations accept world points from any geometry. For the first NCF authoring case this RFC proposes a `plane` as a root drawable of a spatial scene. In this planar scene vocabulary each root drawable is a plane. It has signed `translate-x`, `translate-y`, `translate-z` and `rotate-x`, `rotate-y`, `rotate` attributes, all defaulting to zero. Translation is in scene units and angles are in degrees. A local point (u,v) maps to T + R·(u,v,0) using the rotation product above and the existing clockwise sign for in-plane rotation. Other spatial representations could supply world coordinates to the same view.

A plane is a double-sided, zero-thickness surface carrying a 2D paint scope. Its children are Level 1 shapes, groups and sequences, in document order, plus tracks on the plane's pose. Evaluate the children over transparent black in plane-local coordinates. Masks, blend modes, filter kernels and attached drawables follow their current rules inside that scope. A backdrop filter reads earlier paint on its own plane. A source filter can extend the painted area beyond its original shape. Each visible local sample, including a shadow or a filtered edge, receives depth at its intersection with the plane. Exactly edge-on rays parallel to a plane receive no hit from it. Viewed from behind, the artwork appears mirrored.

The plane has no intrinsic rectangle or border. An author can group or mask content to give it one. Coplanar artwork needing a shared blend destination belongs on the same plane. Intersecting planes resolve visibility per ray and may exchange depth order within a single picture. This gives a crossing of two thin strands an observable result without assigning one depth to a whole route.

A referenced scene first resolves its own camera, viewport, time and alpha. Placing its picture on a parent plane gives that picture the plane's depth. The child scene's internal depths end at its viewport. To add a sharp screen-space title, place the spatial shot into a 2D parent and paint the title above it. Both arrangements use existing scene ownership and preserve the child's independent clock. Plane transforms and clipping affect picture only. Audio in a plane follows ordinary sequence timing and mixes once. [Spatial composition](../spec/spatial.md) · [Sequences](../spec/sequences.md)

For each viewing ray, composite intersections within the clip interval from far to near by normal source-over. At equal depth the later plane paints over the earlier one. Uncovered samples show the scene background. These visibility rules belong to the planar scene composition.

## Animation, editing and compatibility

Numeric camera and plane fields use existing scalar hold, linear and spline rules. Angles interpolate as written, so 350° to 370° passes through 360°. Projection type is static. Use a held change of active camera for a projection switch. Resolve the selector and evaluate the selected pose and projection at the requested instant. Seeking directly to a frame must give the same view as playback. Editing a camera key must preserve other cameras and the artwork. [Animation rules](../spec/animation.md)

Report an invalid field owner, a mixed 2D/spatial camera set, an unresolved camera, a nonpositive projection length or a reversed clip interval at its source. Validate ranges at the sampled time, including spline overshoot. A strict reader refuses the affected result. A Level 1 reader already diagnoses an unknown element such as `plane`. Unknown attributes alone are opaque to it. Source-preserving editors retain unsupported constructs on unrelated edits. [Source and diagnostics](../spec/README.md#diagnostics-and-evidence)

## Camera conformance cases

| Case | Expected observation |
| --- | --- |
| Existing scene | Sample a Level 1 pan/zoom/roll scene at a cut and between keys. Existing image and edit expectations still apply. |
| Parallax and cut | Reproduce the three pairs of coordinates in the tracking shot. Frame 11 uses the final travel pose. Seeking directly to frame 12 uses the overview. |
| Ray round trip | At frame 10, the ray through (480,200) reaches world (100,0,−500) at depth 500. In the overview, the ray through (500,200) reaches both marks. |
| Framing | At frame 0 halve focal length. Offsets from picture center halve. Halving sensor width as well restores the original view. |
| Roll and clipping | At +90° roll a point formerly 100 units right of center moves 100 units above it. A surface crossing the near plane retains its in-range portion. A point behind the camera is invisible. |
| Viewport | Double viewport height at constant width and explicit camera pose. Horizontal coordinates hold and center y moves by half the height change. |
| Scene integration | Crossing opaque planes exchange paint order where their depths cross. Coincident planes use document order. A cut in a referenced scene follows its mapped time while the parent camera continues on the parent clock. |
| Invalid input | Diagnose zero view-width, equal clip bounds, a perspective lens field on an orthographic camera and a plane under a 2D view. |

## Decision record and open questions

- **Ratified framing quantities.** Focal length and sensor width retain the information needed to reproduce both framing and defocus. With the proposed horizontal fit, an editor can derive horizontal field of view as 2·atan(sensor width / (2·focal length)). [Ratified optics](../spec/perspective-camera-optics.md) · [OpenUSD camera schema](https://openusd.org/release/api/class_usd_geom_camera.html)
- **Composition boundary.** Is an explicit plane the right way to place editable 2D artwork? The choice determines which shapes share a mask or backdrop and where depth ordering applies. It can be reviewed using the two marks at the cut.
- **Optional optical use.** The UI Assembly focus pull exercises the same pose, projection and axial depth. Its companion study defines the additional inputs and an image oracle. Camera conformance can be evaluated independently of that study. [Worked example — depth of field](spatial-camera-focus.md)
