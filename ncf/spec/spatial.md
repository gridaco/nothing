# Level 1 spatial composition

A `shape`, `group`, or `sequence` can place its visual result in the
coordinates of its parent. A single drawable owns its own transform. When
several children move together, a group can own the shared transform and
leave the children's coordinates editable.

## Cameras

A `scene` can declare one or more named `camera` children. Cameras consume no
paint slot. Each `id` is nonempty, case-sensitive, and uses only ASCII
letters, digits, underscores or hyphens. IDs are unique within the scene.
Cameras share this ID space with [groups](skinning.md#group-ids),
[morphs](shape-keys.md#morph-ids) and [meshes](clips.md#the-clip-element).
With cameras present, the scene supplies a `camera` attribute naming its base
view. A scene without cameras uses the identity view. Diagnose a missing
base selector, a duplicate ID or a selector value that names no camera in
the same scene. [Scene vocabulary](../docs/vocabulary.md)

| Camera attribute | Default | Meaning |
| --- | --- | --- |
| `center-x`, `center-y` | Corresponding coordinate of viewport center | Point in scene coordinates framed at viewport center. |
| `zoom` | `1` | Strictly positive magnification from scene units to viewport units. |
| `roll` | `0` | Clockwise rotation of the camera axes in degrees. |

The camera's numeric attributes take scalar property tracks on the scene's
clock. Changing `scene.camera` takes held key segments with camera IDs as
values. At an exact cut instant use the new camera. A track that releases its
value returns to the next contributing track or the base selector. Moving
the cut changes the selected view without retiming the scene's artwork or
the cameras' own tracks. [Track evaluation](animation.md#evaluation)

If `m` is the resolved viewport center, `c` is the sampled camera center,
`z` is its zoom, and `R` is the clockwise y-down rotation defined below, a
point `p` in scene coordinates is shown at `m + z × R(−roll) × (p − c)`.
At +90 degrees of camera roll, a point right of the camera center appears
above viewport center. Apply this map after local drawable transforms. The
viewport clips the resulting artwork. An object beyond the untransformed
viewport may come into view. The scene background fills the fixed viewport
beneath the transformed artwork. Audio and scene time follow their existing
rules. [Canvas and clock](README.md#canvas-and-clock)

At Level 2 a camera may own one [`filter`](filters.md#on-a-camera), provisional
until the format owner has reviewed it. It takes the same operations as a
drawable's, works on the scene's finished picture and repeats the edge of the
frame beyond it.

A referenced scene resolves its own viewport and camera at its mapped source
time. Its placement transforms and masks that projected picture in the
enclosing scene, which may have a camera of its own. Groups and inline
sequences share the enclosing scene's view. This camera model covers 2D
framing, pan, zoom and roll. Perspective and depth use the projection proposed
in the scene camera RFC and the separately ratified optical behavior. [Scene camera RFC](../rfcs/spatial-cameras.md) · [Perspective camera optics](perspective-camera-optics.md) · [Source coordinates](sequences.md#source-coordinates)

## Groups

A `group` can hold shapes, groups, sequences, meshes and warps. It can occur
under a scene, another group, a host shape, an inline sequence or a warp.
Inside a [warp](painted-meshes.md#the-warp-element), its drawable children
are limited to meshes, groups and warps. [Draw order](draw-order.md)
determines how its children paint with the rest of the scene.

A group also admits property animations, rig declarations and at most one
each of a source filter, backdrop filter, mask and [clip](clips.md).
A backdrop filter on a group requires a mask. These declarations occupy
no drawing slots.

**Group IDs.** A group may carry an `id`. A skin names groups by it and moves contour points with them. [Skinning](skinning.md)
A group may [follow another group’s pivot](performances.md#following) or [aim its local x axis](performances.md#aiming) toward it. These one-way helpers resolve in timeline space before the camera. A group may also declare morphs, named weights that targets inside it follow. A morph occupies no drawing slot. [Shape keys](shape-keys.md)

Grouping introduces local coordinates. By default, wrapping adjacent siblings in a group preserves their composite.
A group's coordinate plane extends beyond its children's bounds. Its visible
extent follows the content and any explicit mask. A group uses its enclosing
composition's time, frame rate, and viewport. A key at frame 12 keeps the
same frame address when its owner is put in a group on that timeline. A
sequence placement introduces the mapping from parent time to source time.
[Sequence sampling](sequences.md#resolving-a-composition-at-time-t)

## Local to parent

A boxed primitive establishes its contour in these local coordinates before its drawable applies the transform. Its registration defaults to its center on each axis. The drawable owns the rotation pivot in local units. [Boxed geometry](boxed-geometry.md)

The following attributes apply to `shape`, `group`, and `sequence`. Each
is an independently keyable finite scalar. Missing attributes take their
defaults.

| Attributes                   | Default | Meaning                                                                                  |
| ---------------------------- | ------- | ---------------------------------------------------------------------------------------- |
| `translate-x`, `translate-y` | 0 each  | Move the result along the parent's x and y axes, in parent units.                        |
| `pivot-x`, `pivot-y`         | 0 each  | Center for scaling, skew and rotation, in the owner's local units.                             |
| `scale-x`, `scale-y`         | 1 each  | Dimensionless factors along the owner's local axes. A negative factor reflects its axis. |
| `skew-x`                     | 0       | Horizontal shear angle in degrees, strictly between −90 and 90.                         |
| `rotate`                     | 0       | Angle in degrees, positive clockwise in the default y-down coordinate system.            |
| `opacity`                    | 1       | Multiplier in [0, 1] on the completed visual result.                                     |

A locator places this local map at the sampled point of the nearest host. With `orient="auto"` the host tangent turns the entire map, including its translation. [Attached drawable placement](attached-drawables.md#placing-an-attached-drawable)

For an ordinary local transform with local point `v`, pivot `p`, translation `d`, diagonal scale `S`,
horizontal shear `K`, and rotation `R`, the point in the parent is
`d + p + R × K × S × (v − p)`. For angle θ, K maps (x, y) to
(x + tan(θ) × y, y), with θ converted from degrees. Apply scale, then
shear, then rotation about the local pivot. Omitted skew is the identity.
For example, with pivot (2, 3), scale (2, 3), skew 45°, rotation 90°
and translation (10, 20), local (3, 4) maps to parent (9, 28).
At +90 degrees, `R` maps (1, 0) to (0, 1). Apply the child's map first,
then each ancestor's map out to the scene. A zero on either scale axis
collapses the visual result to zero area and contributes transparent pixels.
Angle keys interpolate as ordinary numbers: a linear segment from 350 to
370 passes through 360. An edit to geometry, a mask, or a group's child list
preserves the authored pivot coordinates.

For example, with pivot (4, 6), scale (2, 3), rotation 90, and translation
(10, 20), the local pivot lands at (14, 26). A local point (5, 6) lands
at (14, 28). If the parent then translates by (3, −2), the latter point
lands at (17, 26) in the grandparent's coordinates. Stroke outlines, paint
and coverage move with their owners, including under nonuniform scaling.

A rotated child under a nonuniformly scaled parent can have nonperpendicular
axes in the scene. When ungrouping, a single local shear lets a writer keep
the child's geometry and all four corners for any invertible 2D affine pose.
Rotation and signed scale can give several equivalent decompositions.
Preserve the existing authored components when the operation permits it.
The zero-scale rule also permits collapsed artwork. Some singular matrices
cannot be expressed on one drawable with a finite shear.

## Compositing and coverage

The `blend-mode` of a drawable selects how it paints into its parent at its position in the [paint scope](draw-order.md#painting-a-scope). Sample a mode change as a held enumerated property on the owner's clock.

| Owner | Default | Accepted modes |
| --- | --- | --- |
| Shape | `normal` | normal, multiply, screen, pass-through |
| Group | `pass-through` | normal, multiply, screen, pass-through |
| Sequence | `normal` | normal, multiply, screen |
| Mesh | `normal` | normal, multiply, screen |
| Paint | `normal` | normal, multiply, screen |

Let **D** be the premultiplied encoded-sRGB destination before the drawable. Its own backdrop filter, when present, produces **A** by the [backdrop blur rule](filters.md#backdrop-blur). Otherwise **A = D**. Apply the owner's transform to locate all samples. Resolve the parent's earlier pixels only as far as the nearest enclosing paint scope.

- With **normal, multiply or screen**, first assemble the contents on transparent black in local coordinates. Run the owner's source filter on that image. Blend the resulting source onto A using the selected mode to produce **C**. For straight encoded-sRGB channels s and d with alphas u and v, the premultiplied output channel is `u(1−v)s + v(1−u)d + uv B(s,d)`. Output alpha is `u + v − uv`. B is s for normal, sd for multiply and s+d−sd for screen. Transparent pixels contribute zero premultiplied color.
- With **pass-through**, begin with A. Paint the group's children, or the shape's attachments and appearance, in their ordinary order into that destination to obtain C. Each fill or stroke keeps its own paint stack. Its bottom paint's mode places the assembled stack into this destination. [Paint stacks](graphics.md#paint)
- A **nonempty source filter** on a pass-through owner establishes an isolated source for the entire lifetime of the declaration. Assemble the contents on transparency, filter them, then use normal source-over onto A. This structural boundary applies at every sampled sigma, including zero. An absent or empty filter preserves pass-through. Inserting the first operation can therefore change a child's Multiply result before any blur is visible. Animating that operation through zero preserves the child's blend destination. This lets artists filter the group as a unit while keeping earlier artwork sharp. [Animated filter case](../conformance/blending/source-filter.nothing)
- For every mode, return **mix(D, C, w)** on all four premultiplied encoded channels. **w** is the owner's mask coverage times opacity, with each defaulting to one. The parent backdrop therefore contributes once. Fractional opacity and masks preserve the child's chosen blend destination. A visual mask source starts on transparency. Referenced scenes retain their own initial background and inline sequences start on transparency.

Two overlapping opaque children in a group at opacity 0.5 yield alpha 0.5
throughout their union on a transparent destination. At a point admitted
at half coverage by an alpha mask on that group, the resulting alpha is
0.25, including in the overlap. Moving the group moves both children and
the mask. Moving one child leaves the group's mask in place.
[Mask sources](graphics.md#mask-on-a-shape)

To mask several drawables together, place them in a group and attach the
mask directly to that group. Moving a drawable across the mask declaration
within the group keeps it masked. Moving it outside the group removes
that group's coverage from it. Reordering drawables can still change which
one is visible in an overlap. Two independently masked drawables each own
their source shape in Level 1.

Spatial attributes and masks act on the visual contribution. Sound from
children passes through the group at the same time and amplitude. A
placement's `gain` scales its audio mix. Setting visual opacity to zero or
moving an object outside the viewport preserves its audible contribution.

## Footage behind a stationary window

This example assumes a square-pixel 1920 × 1080 movie with at least 13
seconds available. The mask's rectangle is local to the group. The movie
plays behind it, and the horizontal pan belongs to that placement.

```xml
<scene width="640" height="360" frame-rate="24">
  <group translate-x="64" translate-y="36">
    <sequence href="./take.mp4" begin="0s" dur="3s" source-start="10s"
              scale-x="0.4" scale-y="0.4" translate-x="-96" translate-y="-72">
      <animate attributeName="translate-x" fill="freeze">
        <key frame="0" value="-96" ease="linear"/>
        <key frame="48" value="-120"/>
      </animate>
    </sequence>
    <mask type="geometry">
      <shape><rect width="512" height="288" anchor-u="0" anchor-v="0"/></shape>
    </mask>
  </group>
</scene>
```

At frame 0 the 512 × 288 window shows a 1280 × 720 source region starting
at (240, 180). At frame 48 its source origin is (300, 180). In both cases
the window starts at scene point (64, 36). Changing the mask width to
480 keeps the source origin and narrows the visible source region to
1200 units. Moving the group shifts the entire framed picture. A second
shot placed later in the same group uses the same window with its own
source in-point and pan. No fit to the new bounds occurs on resize.

An ordinary still can use image paint on a rectangular shape. To position
the still at native size inside the same window, use a rectangle matching
the image's dimensions, then transform its shape. The image-paint fitting
rule continues to apply inside the painted rectangle. [Image paint](graphics.md#paint)

## Design evidence

SVG groups and nested coordinate transformations establish the group as a
spatial scope. CSS Transforms defines applying a transform relative to an
origin by translating to the origin and translating back. Explicit components
on the owner give an editor a separate patch target for a pan, scale axis,
angle, or pivot coordinate. [SVG coordinate systems](https://www.w3.org/TR/SVG2/coords.html) · [CSS transform rendering model](https://www.w3.org/TR/css-transforms-1/#transform-rendering)

Lottie specifies group-scoped transforms and opacity on the composited
group. W3C Compositing defines an isolated group's initial transparent
backdrop, and CSS Masking applies coverage to a composed image. These
precedents give a single opacity and mask rule for an individual drawable
or several children assembled into one result. [Lottie shape groups](https://lottie.github.io/lottie-spec/latest/specs/shapes/) · [Isolated groups](https://www.w3.org/TR/compositing-1/#isolatedgroups) · [CSS Masking](https://www.w3.org/TR/css-masking-1/)
