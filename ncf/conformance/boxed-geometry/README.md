# Boxed geometry cases

The tables give hand-calculated expectations on a transparent canvas at one
pixel per scene unit. Preview tests exercise the cases through the standalone CLI. The native CLI renders the same sources. [Boxed geometry contract](../../spec/boxed-geometry.md)

## A centered rectangle rotates and widens

A 12 × 8 rectangle is placed at (32, 24). The shape omits its pivot and the rectangle omits both registration axes. From frame 0 to frame 4 only the angle changes. From frame 4 to frame 8 only the width changes. The center stays at (32, 24) in every frame. [Scene](centered-rectangle.nothing)

| Sample | Clockwise rotation | Local width | Painted x interval | Painted y interval |
| --- | ---: | ---: | --- | --- |
| Base or frame 0 | 0° | 12 | [26, 38) | [20, 28) |
| Frame 4 | 90° | 12 | [28, 36) | [18, 30) |
| Frame 8 | 90° | 20 | [28, 36) | [14, 34) |

Three 10 × 6 rectangles exercise explicit registration. From top to bottom, both axes set to zero give [56, 66) × [8, 14), only `anchor-u="0"` gives [56, 66) × [21, 27), and only `anchor-v="0"` gives [51, 61) × [40, 46). These areas and the main rectangle are opaque white. Every other pixel on the 80 × 56 canvas is transparent.

## A clearance that grows with the plate

Both rectangles have their drawable origin at x = 96. The upper rectangle's
right edge falls one quarter of its width short of the origin. The lower
rectangle ends eight units short of it. Read the upper row at y = 12 and the
lower row at y = 36. [Scene](clearance.nothing)

| Sample | Width | Upper left and right edges | Lower left and right edges |
| --- | ---: | --- | --- |
| Base or frame 0 | 32 | 56, 88 | 56, 88 |
| Frame 4 | 48 | 36, 84 | 40, 88 |
| Frame 8 | 64 | 16, 80 | 24, 88 |

At frame 8, (20, 12) and (84, 36) are orange. The other two corners of
that sample grid, (20, 36) and (84, 12), are transparent. Seeking back to
frame 0 restores orange at both x = 84 samples.

## A rotated ellipse with two children

The white circle marks the drawable origin at (64, 24). The blue circle marks
the right midpoint of the ellipse's local box. The ellipse's local top is
−4 + 0.5 × 8 = 0. Its center lies four units below the top. A clockwise
quarter turn maps each local point (x, y) to (64 − y, 24 + x) in the scene.
[Scene](rotated-ellipse.nothing)

| Sample | Local left and right edges | Scene center of ellipse | Scene center of blue circle |
| --- | --- | --- | --- |
| Base | 8, 24 | (60, 40) | (60, 48) |
| Frame 0 | 12, 12 | (60, 36) | (60, 36) |
| Frame 4 | 12, 28 | (60, 44) | (60, 52) |
| Frame 8 | −4, 28 | (60, 36) | (60, 52) |

At frame 4 the width is 16 and its registration fraction is 0.5.
The blue center therefore lands at (60, 52). Interpolating the blue center
directly between frames 0 and 8 would give (60, 44).

For the standalone preview's `--inspect-attachments` output at frame 4,
look for local point `28 4` on drawable `0/1` before the parent rotates it.

At frame 0 the ellipse has zero width and paints no area. Both circles
remain visible at their respective centers. At Base, (60, 40) is orange.
At frame 0 that pixel is transparent. The white center stays at (64, 24)
throughout.

Change the frame-8 key on `ellipse.offset-x` from `value="28"` to
`value="20"`. Only the digit `8` changes to `0` on save. Reopen and seek to
frame 8. The orange center is now (60, 28) and the blue center is (60, 44).
Frame 4 now matches Base. Base and frame 0 still give their original samples.
