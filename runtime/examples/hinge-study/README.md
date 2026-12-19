# Hinge Study

An animated reference to the NCF transform model. Each chapter places a native rendering beside the XML that drives it. Blue marks the point, mount or part to follow. Gray outlines and ticks give you a fixed reference while the white artwork moves.

From `runtime/`, open the film and press Space to play.

```sh
just editor examples/hinge-study
```

The film runs **3:50 at 24 fps**, at 1280 × 720. Each ten-second chapter has a named ruler marker. Scrub to compare the poses, or open straight at a frame with `just editor examples/hinge-study --frame=798`. That frame catches the two mounts halfway through the same rotation. [Timeline](composition.timeline) · [Chapter pages](pages/)

## Chapter index

| Time | Editable lesson | What to watch |
| --- | --- | --- |
| 0:00 | [Move in parent space](lessons/place.nothing) | The bolt and slot travel with the plate as X and Y change independently. |
| 0:10 | [Turn about the center](lessons/turn.nothing) | A plain rectangle rotates about its center with a single angle track. |
| 0:20 | [Choose the long or short turn](lessons/angles.nothing) | Two dials reach the same heading. One travels +20°, the other −340°. |
| 0:30 | [Use the edge as a hinge](lessons/mount.nothing) | Change rectangle registration to swing a plate from its end under the same angle keys. |
| 0:40 | [Choose which edge stays put](lessons/register.nothing) | Both plates grow by the same amount. Only the lower one keeps its left edge fixed. |
| 0:50 | [Keep the left edge fixed](lessons/resize.nothing) | Double a centered rectangle’s width and translate it by half the increase. |
| 1:00 | [Register by height](lessons/round.nothing) | A circle and an ellipse keep their top edges pinned as their radii change. |
| 1:10 | [Slide the contour](lessons/offset.nothing) | The edge-mounted slot follows the box. A child at the local origin stays put. |
| 1:20 | [Put the mount outside the plate](lessons/registration-track.nothing) | A keyed fraction of the sampled width and a fixed local offset give different clearances. |
| 1:30 | [Locate a path and a label](lessons/coordinates.nothing) | A centered box, authored path points and an end-aligned baseline share one origin. |
| 1:40 | [Turn about a hinge](lessons/pivot.nothing) | An explicit local pivot stays fixed while the origin orbits it. |
| 1:50 | [Animate the pivot](lessons/pivot-track.nothing) | At a half-turn, moving the pivot 80 units moves the plate’s center 160. |
| 2:00 | [Stretch along local axes](lessons/scale.nothing) | Scaling the assembled plate turns the round insert into an ellipse. |
| 2:10 | [Pass through zero](lessons/reflect.nothing) | The arrow disappears, then reappears reflected. |
| 2:20 | [Shear before rotating](lessons/skew.nothing) | The blue crossbar reveals the direction of a local shear on a rotated shape. |
| 2:30 | [Read a combined transform](lessons/compose.nothing) | Follow a single point through scale, shear, rotation and placement. |
| 2:40 | [Spin while orbiting](lessons/hierarchy.nothing) | A child turns on its own spindle while its parent carries the spindle around a bearing. |
| 2:50 | [Pin to a vertex or to bounds](lessons/vertices.nothing) | The elbow steps through three poses. The bounds center stays fixed. |
| 3:00 | [Follow a contour](lessons/attach.nothing) | A tangent-oriented pointer keeps its normal offset through a bend. |
| 3:10 | [Place the same scene twice](lessons/instance.nothing) | Two occurrences of the [same part](lessons/part.nothing) have independent transforms and source times. |
| 3:20 | [Fade a whole assembly](lessons/opacity.nothing) | The overlap reveals whether group opacity or per-shape opacity was keyed. |
| 3:30 | [Frame the scene](lessons/camera.nothing) | A view cut, zoom and camera roll reframe stationary artwork. |
| 3:40 | [Tilt a plane in depth](lessons/plane.nothing) | The spatial trial projects a yawing plane. The near edge appears taller than the far edge. |

## Try an edit

In a copy, open the two-mount chapter at frame 852. Change the right rectangle’s `anchor-u="0"` to `anchor-u="0.5"`. Its blue pin stays in place and the plate now turns about its center. Both plates keep their original rotation keys. [Mount lesson](lessons/mount.nothing) · [Boxed geometry](../../../ncf/spec/boxed-geometry.md)

For the combined transform, the blue dot starts at local (36, 22). Subtract the pivot (12, 8), scale by (2, 1), then shear by 45°. That gives (62, 14) relative to the pivot. A +90° turn gives (−14, 62). Adding the pivot and the shape’s translation (244, 158) places the dot at **(242, 228)** on the lesson canvas. [Combined transform](lessons/compose.nothing) · [Local-to-parent rule](../../../ncf/spec/spatial.md#local-to-parent)

## How the film is authored

Each lesson is an editable, independently renderable NCF scene. The timeline cuts between chapter pages. Each page places its static type first, so Nothing can cache it while the referenced lesson plays. The source panel quotes the lines between `<!-- excerpt -->` and `<!-- /excerpt -->` in that same scene. An ellipsis between fragments marks skipped lines. Keys in a panel use the lesson’s local clock. [Attachment frames](../../../ncf/spec/attached-drawables.md) · [Sequence clocks](../../../ncf/spec/sequences.md) · [Spatial camera trial](../../../ncf/rfcs/spatial-cameras.md)

The checked-in project opens directly. After changing quoted XML, run the first command below from `runtime/` to refresh the on-screen text. The second checks that every excerpt and timeline marker is current. [Page builder](build.py)

```sh
python3 examples/hinge-study/build.py
python3 examples/hinge-study/build.py --check
```

All artwork and animation are original to this repository and dedicated under [CC0 1.0](../../LICENSES/CC0-1.0.txt). Text requests installed Helvetica Neue and Menlo. The film consists entirely of source files.
