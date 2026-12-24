# Painting scenes in 2D

A scene becomes pixels in two steps. The engine describes what one frame shows as plain data. Then a painter draws that description and asks for nothing else.

## Development boundaries

The [picture crate](picture/src/lib.rs) owns the description of one frame: what stands in it, where, in which order, and with which ink, effects, masks and clips. It has no dependencies. The compiler therefore keeps scene files, fonts, clocks and graphics libraries out of it.

The engine [describes a scene](../src/render/ncf/describe.rs) at one moment and size, and [walks through what stands in it](../src/render/ncf/describe/walk.rs). It samples values, reads footage, lays out text, solves rigs and cuts brush marks. Every mistake an author can make is reported here, with its file and line. What it [keeps between frames](../src/render/ncf.rs) only saves time. That includes [the start of a scene](../src/render/ncf/describe/first.rs), as long as nothing in it changes. A picture is always the whole frame, with that part in it.

The [painter crate](wgpu/src/lib.rs) paints a picture on the graphics card with wgpu. It is the only painter, in previews and in exports. It never goes back to the scene, so after describing only a device can fail. Such a failure names the scene, but no line. An author can still cause one: a picture can hold more than the device has room for, even when it is painted in small windows. [Why there is one painter](../../wg/rfcs/0019-painter-cutover.md)

The compositor [asks for the scenes of a film](../src/render/gpu/scenes.rs), keeps those that are finished, and [stacks them](../src/render/gpu.rs) in linear light.

Run these from `runtime/`. The first needs only the Rust toolchain. The others paint on a graphics device, without opening a window. One in software works too, such as Mesa's on Linux.

```sh
cargo test --locked -p nothing-picture
cargo test --locked -p nothing-paint-wgpu
cargo test --locked -p nothing-engine --lib -- render::
```

## What a picture promises

- **It is complete.** Two pictures that are equal paint the same.
- **It says what a frame means, not how to paint it.** A group at 40% that multiplies what is below, a blur of what is behind, a shadow. Nothing in it exists because one graphics library needs it.
- **It keeps where things stand.** Each thing has its place in what holds it. The camera's view is one value of its own. Tilted planes keep their depth, because they can cross.
- **Every length says its units:** those of the shape, of the scene, or pixels.
- **Big things are shared.** Outlines, pixels and artwork can be used by many pictures without a copy.
- **Colors are as scenes store them,** sRGB with straight alpha. An image says how its own are stored.
- **The rules for painting are part of it.** [How colors mix and how images are read](picture/src/lib.rs) is written where a painter needs it, with the formulas beside [blends](picture/src/ink.rs), [effects](picture/src/effect.rs), [overlapping brush marks](picture/src/mark.rs) and [the lens](picture/src/space.rs).

## Coverage

| Change | Where to verify it |
| --- | --- |
| What a picture can hold | The crate's own tests read [groups with their masks](picture/src/item.rs), nest them deeper than a call stack goes, and check that [outlines](picture/src/outline.rs) and [pixels](picture/src/pixels.rs) hold exactly what they say. |
| What a scene becomes | The tests of [describing](../src/render/ncf/describe.rs) read the picture itself: the camera stays apart, colors arrive as written, the same scene gives an equal picture and any changed value another one, and a mistake that never shows is still reported. |
| What a scene means | The tests of [the walk through a scene](../src/render/ncf/describe/walk.rs), its [filters](../src/render/ncf/filter.rs), [brushes](../src/render/ncf/brush/cases.rs) and [tilted planes](../src/render/ncf/space.rs) describe small scenes and read the painted pixels. |
| How large something lands | [How a unit lands on pixels](../src/render/ncf/pixel_grid.rs) decides how finely brushes are cut and which copies of a scattered brush count against the limit. On a tilted plane it depends on how near something is, in steps of two. |
| How our painter paints a picture | Its tests paint [random pictures with everything in everything](wgpu/src/paint/tests/random.rs) and compare every pixel with what the picture says it [shows at that point](picture/src/point.rs). [Blurs, shadows and glass](wgpu/src/paint/tests/soft.rs) are compared with integrals and plain sums, [brush marks](wgpu/src/paint/tests/marks.rs) with their artwork, and [planes](wgpu/src/paint/tests/space.rs) with rays that are followed one by one. |
| Whole scenes | The [conformance scenes](../../../ncf/conformance/README.md) and the [rig checks](../../docs/tests.md#character-and-rig-motion) compare painted pixels with authored expectations. |

## Updating coverage

Add a new kind of thing to the picture crate first, in words that a painter in any graphics library could follow, then describe it and paint it. Test its meaning with a small scene and an expected pixel. Test its data in the crate if it has rules of its own. When a change should leave pictures alone, paint a set of films and scenes with both builds and compare the bytes. [Compositing evidence](../../docs/tests.md#correctness-suite) · [Painting costs](../../docs/performance/rendering.md) · [Why there is one painter](../../wg/rfcs/0019-painter-cutover.md)
