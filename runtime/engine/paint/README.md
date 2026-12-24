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

## How the painter works

### From a picture to pixels

This is the way of one picture through the [painter crate](wgpu/src/lib.rs). The words in italics are those of its code.

1. **Windows.** [Painting](wgpu/src/paint.rs) tries the whole picture at once, as one *window*. If that takes more room than there is, it halves the window and paints one half after the other. Each window goes through the steps below.
2. **Nodes.** Everything that shows in the window becomes [one flat list](wgpu/src/plan/nodes.rs). A *node* is a shape, a group, a scene or a part of a tilted plane. It says where that shows, and whether it needs pixels of its own. Outlines are [cut into triangles](wgpu/src/cut.rs) here.
3. **Images and stills.** [The plan](wgpu/src/plan.rs) says which pixels have to be made, and from what. An *image* is a block of pixels that things are painted on, before something else shows all of them as one. A group at 40% can take one. A *still* is an image that is finished before others read it, because a blur or a lens needs many of its pixels at once. The window itself is a still, too. So is a scene whose camera softens what it shows. Stills are made in *rounds*. What an image shows was finished in an earlier one.
4. **Stages.** [The layout](wgpu/src/plan/layout.rs) gives each block of pixels its place on a texture. A *stage* finishes one texture, and reads only those that others before it have finished. There are four kinds:
   - The *tones* of [brush marks](wgpu/src/mark.rs) say how strong their ink is at each pixel. They lie side by side on a *shelf*, which is one texture.
   - A [*batch*](wgpu/src/plan/batch.rs) paints stills of one round together. Each [*pass*](wgpu/src/average.rs) paints all their images, moved by less than a pixel, and looks at four points in each pixel. A still is the average of all passes. The images lie side by side on a [*sheet*](wgpu/src/sheet.rs), which has the same images on a *tile* for each pass, so that a device paints many passes at once. If a sheet has no room for all of them, the batch takes *turns*. What an image shows is on the next sheet, so [the painting goes back and forth](wgpu/src/plan/order.rs). A *run* is as much of one sheet as can be painted without a break.
   - An [*album*](wgpu/src/lens/album.rs) has the flat images of all planes that a lens looks at. Each is a *print*. The texture has smaller and smaller copies, for what is out of focus.
   - A [*work*](wgpu/src/works.rs) fills a block of pixels with what a shader, its *tool*, makes of finished ones. It softens an image, lays a shadow, shrinks a video, or follows [rays through a lens](wgpu/src/lens.rs) to the prints of an album. Works that don't wait for each other share a shelf. One that takes long is done in turns too, and each of them fills some of its pixels.
5. **Coats.** [The fill](wgpu/src/fill.rs) turns each run into triangles. A *coat* says which color they have at each pixel: that of an ink, an image or a still. A *share* says how much of it shows there, if a tone or a mask decides that.
6. **Painting.** Only now the device has something to do, [stage by stage](wgpu/src/paint/painting.rs). Most pixels look the same in every pass, so they are painted once. Only [those that a line splits](wgpu/src/split.rs) take all passes. A texture goes [back to the pool](wgpu/src/pool.rs) when nothing reads it any more. The finished window is written into the picture.

### Rules

Whatever changes in the painter, these stay. Each names the tests that would notice.

1. **Edges come from hard samples.** A draft looks at 32 points of each pixel, a finished picture at 64, and each point counts for the pixel that it lies in. Nothing softens an edge by itself. So shapes that meet leave no line between them, and an edge between two pixels stays sharp. [`a_box_on_the_edges_of_pixels_fills_them_exactly`](wgpu/src/paint/tests.rs) · [Lines that split pixels](wgpu/src/paint/tests/split.rs) · [Random pictures](wgpu/src/paint/tests/random.rs)
2. **The points of a pixel are averaged in stored colors.** In light, type would get heavier. Blurs and glass work in light, and so does the stack of scenes in a film. An open lens averages in light, too, but only what comes through different points of its opening. Through each of them a pixel looks as it does through a closed lens. [`what_is_in_focus_is_as_bold_as_through_a_closed_lens` and `thin_strokes_keep_their_weight_while_the_focus_is_pulled`](wgpu/src/paint/tests/space.rs) · [`lines_shine_as_much_however_wide_a_blur_is`](wgpu/src/paint/tests/wide.rs) · [`the_edge_of_glass_mixes_as_light`](wgpu/src/paint/tests/soft.rs)
3. **Whatever isn't an edge is read at the middle of each pixel:** gradients, images, footage and brush marks. It doesn't move with the passes. [Random pictures](wgpu/src/paint/tests/random.rs) · [Brush marks](wgpu/src/paint/tests/marks.rs)
4. **What an effect changes is finished first, and so is what glass shows.** It is softened once, and all passes read that. Every other group keeps its passes apart until the end, so nothing is averaged twice. A camera changes the finished image of its scene like a group. For each of its steps the [outermost colors go on](wgpu/src/end.rs) past the edge. [Blurs, shadows and glass](wgpu/src/paint/tests/soft.rs) · [Shadows without blur](wgpu/src/paint/tests/crisp.rs) · [What a camera changes](wgpu/src/paint/tests/camera.rs)
5. **Stills have more than 8 bits for each color.** Soft shadows would have steps otherwise. [`flat_colors_stay_behind_glass_and_in_a_blur`](wgpu/src/paint/tests/flat.rs)
6. **Footage is smooth at any size.** [`a_video_can_shrink_to_nearly_nothing`](wgpu/src/paint/tests/footage.rs) · [`a_video_on_a_plane_is_as_smooth_as_everything_else`](wgpu/src/paint/tests/space.rs)
7. **The same picture gets the same bytes every time on one device.** Nothing shows of what was painted before. [`a_picture_always_gets_the_same_pixels`](wgpu/src/paint/tests.rs) · [`a_picture_does_not_show_what_was_painted_before_it`](wgpu/src/paint/tests/kept.rs)
8. **Each thing is painted in one way, within the limits that every device has.** None gets a faster way of its own. All tests hold this, because [their device](wgpu/src/testing.rs) has no higher limits.
9. **Everything is painted straight onto the pixels of the picture,** also in turned and placed scenes. Nothing is painted at another size and scaled, unless a blur or a lens hides that. Planes in space are painted twice as finely as they show, because rays read them. [Planes](wgpu/src/paint/tests/space.rs) · [Planes close to the lens](wgpu/src/paint/tests/near.rs) · [`a_smaller_image_shows_the_same`](wgpu/src/paint/tests/wide.rs)
10. **It gets by with a set amount of memory.** A larger picture, or one with more on it, takes more windows and turns. Each window gets its textures when the device has none of the last one any more. They take 1.4 GB at most, unless a smaller window would need nearly as much. What has no room even then is painted smaller if it is softened or out of focus, and first where nobody can see that. [Windows](wgpu/src/paint/tests/windows.rs) · [Crowded pictures](wgpu/src/paint/tests/crowded.rs) · [Endless blurs](wgpu/src/paint/tests/endless.rs) · [What stays on the device](wgpu/src/paint/tests/kept.rs)

### Loops

A device can't put a pixel aside. If one keeps it busy for too long, it gives up, and [every open program feels it](../../docs/performance/rendering.md#passes). So each loop in a shader has a firm limit, and a new one needs its own.

| Shader | What the loop goes through | At most |
| --- | --- | --- |
| [average](wgpu/src/shaders/average.wgsl) | The points of a pixel | 64 in a turn |
| [fill](wgpu/src/shaders/fill.wgsl) | The stops of a gradient | 32 steps, because each halves what is left |
| [works](wgpu/src/shaders/works.wgsl) | What a blur adds up for a pixel | [99 points](wgpu/src/soften/kernel.rs) |
| [soften](wgpu/src/shaders/soften.wgsl) | The pixels that become one | 4 x 4 |
| [cover](wgpu/src/shaders/cover.wgsl) | The points of a pixel at which brush marks add up | 2 x 2 |
| [together](wgpu/src/shaders/together.wgsl) | The pixels of a video that become one | 64 x 64, spread over all of them |
| [lens](wgpu/src/shaders/lens.wgsl) | The pixels of a plane that become one, far out of focus | 16 x 16, in two steps if there are more |
| [lens](wgpu/src/shaders/lens.wgsl) | The planes that the rays of a pixel look at | 24,576 for all its rays together |

## Coverage

| Change | Where to verify it |
| --- | --- |
| What a picture can hold | The crate's own tests read [groups with their masks](picture/src/item.rs), nest them deeper than a call stack goes, and check that [outlines](picture/src/outline.rs) and [pixels](picture/src/pixels.rs) hold exactly what they say. |
| What a scene becomes | The tests of [describing](../src/render/ncf/describe.rs) read the picture itself: the camera stays apart, colors arrive as written, the same scene gives an equal picture and any changed value another one, and a mistake that never shows is still reported. |
| What a scene means | The tests of [the walk through a scene](../src/render/ncf/describe/walk.rs), its [filters](../src/render/ncf/filter.rs), [brushes](../src/render/ncf/brush/cases.rs) and [tilted planes](../src/render/ncf/space.rs) describe small scenes and read the painted pixels. |
| How large something lands | [How a unit lands on pixels](../src/render/ncf/pixel_grid.rs) decides how finely brushes are cut and which copies of a scattered brush count against the limit. On a tilted plane it depends on how near something is, in steps of two. |
| How our painter paints a picture | Its tests paint [random pictures with everything in everything](wgpu/src/paint/tests/random.rs) and compare every pixel with what the picture says it [shows at that point](picture/src/point.rs). [Blurs, shadows and glass](wgpu/src/paint/tests/soft.rs) are compared with integrals and plain sums, [what a camera changes](wgpu/src/paint/tests/camera.rs) with a group in which everything goes on past the edge, [brush marks](wgpu/src/paint/tests/marks.rs) with their artwork, and [planes](wgpu/src/paint/tests/space.rs) with rays that are followed one by one. |
| Whole scenes | The [conformance scenes](../../../ncf/conformance/README.md) and the [rig checks](../../docs/tests.md#character-and-rig-motion) compare painted pixels with authored expectations. |

## Updating coverage

Add a new kind of thing to the picture crate first, in words that a painter in any graphics library could follow, then describe it and paint it. Test its meaning with a small scene and an expected pixel. Test its data in the crate if it has rules of its own. When a change should leave pictures alone, paint a set of films and scenes with both builds and compare the bytes. [Compositing evidence](../../docs/tests.md#correctness-suite) · [Painting costs](../../docs/performance/rendering.md) · [Why there is one painter](../../wg/rfcs/0019-painter-cutover.md)
