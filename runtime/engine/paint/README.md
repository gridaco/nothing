# Painting scenes in 2D

A scene becomes pixels in two steps. The engine describes what one frame shows as plain data. Then a painter draws that description and asks for nothing else.

## Development boundaries

The [picture crate](picture/src/lib.rs) owns the description of one frame: what stands in it, where, in which order, and with which ink, effects, masks and clips. It also widens, merges and measures [outlines](#outlines). It has no dependencies. The compiler therefore keeps scene files, fonts, clocks and graphics libraries out of it.

The engine [describes a scene](../src/render/ncf/describe.rs) at one moment and size, and [walks through what stands in it](../src/render/ncf/describe/walk.rs). It samples values, reads footage, lays out text, solves rigs and cuts brush marks. Every mistake that shows without painting is reported here, with its file and line. What it [keeps between frames](../src/render/ncf.rs) only saves time. That includes [the start of a scene](../src/render/ncf/describe/first.rs), as long as nothing in it changes. A picture is always the whole frame, with that part in it.

[Linked SVGs](svg/README.md) are pictures too. The [SVG compiler](svg/src/lib.rs) describes a resolved document on the grid of a fitted paint or mesh texture. An ink or a mesh can [sample that picture](picture/src/image.rs) the same way it reads pixels. Nested tiles, clips and filters stay in the picture. [Point queries](picture/src/point/image.rs) can follow them without a graphics device.

The [painter crate](wgpu/src/lib.rs) paints a picture on the graphics card with wgpu. It is the only painter, in previews and in exports. It never goes back to the scene, so what fails here names the scene, but no line in it. That can be a device, or a picture that holds more than the device has room for, even when it is painted in small windows. It can also be a [look](#looks) that never ends at some of its points. Then the message goes on with the shader's file, its line and the first such point. [Why there is one painter](../../wg/rfcs/0019-painter-cutover.md)

The compositor [asks for the scenes of a film](../src/render/gpu/scenes.rs), keeps those that are finished, and [stacks them](../src/render/gpu.rs) in linear light.

What an app shows around a film is a picture, too, such as the outline of what is selected. [The interface](../src/render/interface.rs) has a painter and a graphics device of its own for it, so it doesn't wait for a film that takes long to paint. Such a picture is mostly empty. So it is cut into squares, and only [those that something reaches](../src/render/interface/squares.rs) are painted and brought back as bytes.

Run these from `runtime/`. The first needs only the Rust toolchain. The others paint on a graphics device, without opening a window. One in software works too, such as Mesa's on Linux.

```sh
cargo test --locked -p nothing-picture
cargo test --locked -p nothing-svg --lib --example svg_replay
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

## Outlines

Every edge in a picture is an [outline](picture/src/outline.rs): an ellipse, a box, or a trace of lines and curves. The engine makes them, the editor picks with them, and the painter fills them. All that can be done with one is in the picture crate.

- **[A stroke](picture/src/outline/stroke.rs)** covers what a stretch as long as its width passes on its way along a path, and what its corners and ends add. What runs beside a curve is no curve that anyone can write down. So a curve is [cut into legs](picture/src/outline/stroke/leg.rs), until a cubic beside each of them is as good.
- **[Merging](picture/src/outline/merge.rs)** makes one outline of several, or of one that crosses itself. It takes [contours that touch](picture/src/outline/merge/group.rs), cuts their curves [where they cross](picture/src/outline/merge/strand.rs), and goes over all of it [once from left to right](picture/src/outline/merge/sweep.rs). What it keeps are parts of the curves that went in.
- **[Lengths](picture/src/outline/route.rs)** say what lies how far along a path, and which way the path goes there. Trims, brushes and whatever is attached to a path need them.
- **[What is inside](picture/src/outline/inside.rs)** is worked out from the curves themselves. So it can judge everything else in here, and tests let it.

Whatever changes, these stay:

1. **An outline knows no size on screen.** It is as good at any size, so a scene can keep it, and picking, exports and previews see the same edge. Only the painter [makes lines of curves](wgpu/src/cut/flatten.rs), for the pixels that it is about to paint. Brush marks are the exception. They are made [for the size at which they land](../src/render/ncf/pixel_grid.rs). How far their ink goes is [worked out apart from that](../src/render/ncf/brush/hull.rs), so a shader finds the same box around it at any size.
2. **It strays by less than anyone can see.** The edge of a stroke is off by a 4,096th of half its width at most, and a length by about a ten-billionth. [`a_round_line_covers_all_that_is_near`](picture/src/outline/stroke.rs) · [`lengths_are_exact`](picture/src/outline/route.rs)
3. **Curves stay curves, and few.** So what one of these makes can go into the next: a merged shape gets a stroke, and a stroke is cut by its shape. [`few_curves_are_enough`](picture/src/outline/stroke.rs) · [`curves_stay_curves` and `what_nothing_touches_stays_as_it_was_drawn`](picture/src/outline/merge.rs)
4. **Points that fall together are normal.** Artwork has sides that lie on each other, corners on curves and shapes that are there twice. A merge holds what its rule says all the same. Points that are nearer to each other than a two-millionth of how far they are from zero count as one, but only where shapes touch. [`shapes_on_a_grid_hold_what_the_rule_says` and `a_small_shape_in_a_huge_one_keeps_its_digits`](picture/src/outline/merge.rs)
5. **A stroke that is wider than the bend it follows has no hole.** On the inside of a tight bend the stretch across it moves backward. It [covers what it passes there](picture/src/outline/stroke/side.rs) all the same. [`a_round_line_covers_all_that_is_near`](picture/src/outline/stroke.rs)

## How the painter works

### From a picture to pixels

This is the way of one picture through the [painter crate](wgpu/src/lib.rs). The words in italics are those of its code.

1. **Windows.** [Painting](wgpu/src/paint/jobs.rs) tries the whole picture at once, as one *window*. Of a scene that is larger than its film, that is only the corner which the film shows. If a window takes more room than there is, painting halves it and paints one half after the other. [Each window](wgpu/src/paint.rs) goes through the steps below. What a [look](#looks) reads can be a [*study*](wgpu/src/plan/study.rs): a picture of its own that is painted before the window, and in windows, too.
2. **Nodes.** Everything that shows in the window becomes [one flat list](wgpu/src/plan/nodes.rs). A *node* is a shape, a group, a scene or a part of a tilted plane. It says where that shows, and whether it needs pixels of its own. Outlines are [cut into triangles](wgpu/src/cut.rs) here.
3. **Images and stills.** [The plan](wgpu/src/plan.rs) says which pixels have to be made, and from what. An *image* is a block of pixels that things are painted on, before something else shows all of them as one. A group at 40% can take one. A *still* is an image that is finished before others read it, because a blur or a lens needs many of its pixels at once. The window itself is a still, too. So is a scene whose camera softens what it shows. Stills are made in *rounds*. What an image shows was finished in an earlier one.
4. **Stages.** [The layout](wgpu/src/plan/layout.rs) gives each block of pixels its place on a texture. A *stage* finishes one texture, and reads only those that others before it have finished. There are four kinds:
   - The *tones* of [brush marks](wgpu/src/mark.rs) say how strong their ink is at each pixel. They lie side by side on a *shelf*, which is one texture.
   - A [*batch*](wgpu/src/plan/batch.rs) paints stills of one round together. Each [*pass*](wgpu/src/average.rs) paints all their images, moved by less than a pixel, and looks at four points in each pixel. A still is the average of all passes. The images lie side by side on a [*sheet*](wgpu/src/sheet.rs), which has the same images on a *tile* for each pass, so that a device paints many passes at once. If a sheet has no room for all of them, the batch takes *turns*. What an image shows is on the next sheet, so [the painting goes back and forth](wgpu/src/plan/order.rs). A *run* is as much of one sheet as can be painted without a break.
   - An [*album*](wgpu/src/lens/album.rs) has the flat images of all planes that a lens looks at. Each is a *print*. The texture has smaller and smaller copies, for what is out of focus.
   - A [*work*](wgpu/src/works.rs) fills a block of pixels with what a shader, its *tool*, makes of finished ones. It softens an image, lays a shadow, shrinks a video, or follows [rays through a lens](wgpu/src/lens.rs) to the prints of an album. One tool is [an author's own shader](#looks). Works that don't wait for each other share a shelf. One that takes long is done in turns too, and each of them fills some of its pixels.
5. **Coats.** [The fill](wgpu/src/fill.rs) turns each run into triangles. Those of a shape share the corners where they meet. A *coat* says which color they have at each pixel: that of an ink, an image or a still. A *share* says how much of it shows there, if a tone or a mask decides that.
6. **Sampled artwork.** The painter [orders missing grids](wgpu/src/paint/artwork.rs) so each tile or filter input is ready before anything uses it. Small independent pictures can [share temporary sheets](wgpu/src/paint/strip.rs). Each keeps its own coordinates, masks and transparent backdrop. The device copies each row to a texture of exactly the source size before [filtering](wgpu/src/paint/filter.rs). Coats and meshes can keep using that grid as they move. [An exact copy](picture/src/image.rs) can reuse it too. Even at pixel centers a bicubic reconstruction mixes neighbors, so it still needs its own grid.
7. **Painting.** [Everything so far](wgpu/src/paint/prepared.rs) needs no device. Only now it has something to do. It gets its long lists in [buffers that go round](wgpu/src/carrier.rs) from window to window. The frames of movies come in such buffers, too, and [get their colors](wgpu/src/video.rs) on the device. Then it paints [stage by stage](wgpu/src/paint/painting.rs). Most pixels look the same in every pass, so they are painted once. Only [those that a line splits](wgpu/src/split.rs) take all passes. A texture goes [back to the pool](wgpu/src/pool.rs) when nothing reads it any more. A [single turn](wgpu/src/paint/painting.rs) covering the whole picture can put its average straight into the destination. When one run on one sheet has no split pixels, the [draws themselves](wgpu/src/paint/sheets.rs) can go there. Partial windows and sums across turns still need a separate texture.

### Looks

A *look* is a step among a group's or a camera's effects that an author wrote: a function that says which color belongs at a point. [The format](../../../ncf/spec/filters.md#shaders) says what it gets and what its answer means.

In here, [one file](wgpu/src/look/contract.rs) says what an author declares, which functions of ours they find, and which names are ours. Everyone else asks there, so a change of the contract begins with it:

- A third function beside `source` and `bounds` changes that file, [our part of the shader](wgpu/src/shaders/look.wgsl), where it is written, and [the trial](wgpu/src/look/ask.rs), which says what it gives without a device. If it says something about a single look, as `bounds` does, [the plan](wgpu/src/plan/looks.rs) hands that to the device, and [whoever starts the trial](wgpu/src/look/ready.rs) to the trial. Outside of the painter, [the format](../../../ncf/shared/shader.rs), [Python](../../../sdk/python/src/nothing/_shader.py) and [JavaScript](../../../sdk/js/src/shader.ts) have to refuse a control with its name.
- No author can use a name that begins with `nothing_`. So a new function with such a name breaks nobody's file.
- A third kind of control changes no other file of the painter. Outside of it, [the picture](picture/src/effect.rs) needs a value of that kind, and [the engine](../src/render/ncf/shader.rs) has to read one.

An author's file goes through these hands.

1. **[Reading](wgpu/src/look/read.rs).** No device is needed to find a mistake. It is told with the file, line and column of the author's own text, and [in words that help](wgpu/src/look/mistakes.rs). So is anything that [would take too much](wgpu/src/look/limits.rs) by its length, its depth or its lists alone. An `alias` [becomes the type itself](wgpu/src/look/types.rs), because Metal takes the two for different ones. A list that never changes, also one in [a variable](wgpu/src/look/tables/variables.rs), [leaves the functions](wgpu/src/look/tables.rs) that look something up in it. A card's compiler takes far longer for one in there. Metal gets [a few kinds](wgpu/src/look/tables/layout.rs) wrong outside and can lose the numbers of one that is copied from there, so those stay.
2. **[Asking](wgpu/src/look/ask.rs).** The box that a look paints in belongs to the description of a frame, and has to be the same on every computer. So [an interpreter](wgpu/src/look/run.rs) runs the function that says how far past its input the look reaches. It also tries the look at five points before a device gets it, with the values and the box that it will have there. That finds most loops without an end, and says what a point costs.
3. **[Counting](wgpu/src/look/stop.rs).** Whether a loop ends can depend on the point. So all functions of an author's count their steps while they run, and a pixel that has taken as many as it may ends there. What only one device takes longer for counts on all of them. [The device writes that down](wgpu/src/look/unfinished.rs). Whoever shows a picture has to ask for it first, because such a picture fails.
4. **[Linking](wgpu/src/look/link.rs).** The author's functions meet [ours](wgpu/src/shaders/look.wgsl) only after both have been read. So no name of theirs clashes with one of ours, and every mistake is in their text. Metal's compiler loses some numbers of a variable that is one list and nothing else, so there each one gets [a spare number](wgpu/src/look/link/spare.rs) behind it. Windows' compiler refuses some of what is right, and the library gets matrices with two rows wrong there. So Windows gets [the same functions in other words](wgpu/src/look/link/by_index.rs).
5. **[Points](wgpu/src/look/work.rs).** A pixel is looked at in as many points as a shape's edge, so that an edge which a look draws is as smooth. Where the first few points and the corners show nearly the same color, there are no more. A look that takes long gets fewer. Between the middles of two pixels, colors change evenly, but never past what is there: a look that finds bright spots must not find any along a dark edge.
6. **[What it reads](wgpu/src/plan/looks.rs).** A look can ask for any point of its input. All that the picture shows of it is as fine as the picture there, with some pixels around it. What lies farther out stands on a second image, which is coarser and has no more pixels than the first. Each half of a window reads all that again, so dividing a picture doesn't help the look in it. If there isn't room for everything at once, or planes in it would get coarser for that, the look finds its input in a [study](wgpu/src/plan/study.rs). Then the picture is divided as it would be without the look, and shows the same. Only looks on planes don't use studies. Those that have no room for one get as much as their window has room for, and at least its own part stays fine.
7. **[Giving up](wgpu/src/look/given_up.rs).** No limit fits every card. If one gives up on a look twice in a row, no painter of the same process asks that look again until its file has changed. The engine says so, because only it knows [what the card gave up on](../src/render/gpu/card.rs).

### Rules

Whatever changes in the painter, these stay. Each names the tests that would notice.

1. **Edges come from hard samples.** A draft looks at 32 points of each pixel, a finished picture at 64, and each point counts for the pixel that it lies in. Nothing softens an edge by itself. So shapes that meet leave no line between them, and an edge between two pixels stays sharp. [`a_box_on_the_edges_of_pixels_fills_them_exactly`](wgpu/src/paint/tests.rs) · [Lines that split pixels](wgpu/src/paint/tests/split.rs) · [Random pictures](wgpu/src/paint/tests/random.rs)
2. **The points of a pixel are averaged in stored colors.** In light, type would get heavier. Blurs and glass work in light, and so does the stack of scenes in a film. An open lens averages in light, too, but only what comes through different points of its opening. Through each of them a pixel looks as it does through a closed lens. [`what_is_in_focus_is_as_bold_as_through_a_closed_lens` and `thin_strokes_keep_their_weight_while_the_focus_is_pulled`](wgpu/src/paint/tests/space.rs) · [`lines_shine_as_much_however_wide_a_blur_is`](wgpu/src/paint/tests/wide.rs) · [`the_edge_of_glass_mixes_as_light`](wgpu/src/paint/tests/soft.rs)
3. **Whatever isn't an edge is read at the middle of each pixel:** gradients, images, footage and brush marks. It doesn't move with the passes. [Random pictures](wgpu/src/paint/tests/random.rs) · [Brush marks](wgpu/src/paint/tests/marks.rs)
4. **What an effect changes is finished first, and so is what glass shows.** It is softened once, and all passes read that. Every other group keeps its passes apart until the end, so nothing is averaged twice. A camera changes the finished image of its scene like a group. For each of its steps the [outermost colors go on](wgpu/src/end.rs) past the edge. [Blurs, shadows and glass](wgpu/src/paint/tests/soft.rs) · [Shadows without blur](wgpu/src/paint/tests/crisp.rs) · [What a camera changes](wgpu/src/paint/tests/camera.rs)
5. **Stills have more than 8 bits for each color.** Soft shadows would have steps otherwise. [`flat_colors_stay_behind_glass_and_in_a_blur`](wgpu/src/paint/tests/flat.rs)
6. **Footage is smooth at any size, and has the same colors on every device.** [`a_video_can_shrink_to_nearly_nothing` and `a_video_has_the_same_colors_with_and_without_a_device`](wgpu/src/paint/tests/footage.rs) · [`a_video_on_a_plane_is_as_smooth_as_everything_else`](wgpu/src/paint/tests/space.rs)
7. **The same picture gets the same bytes every time on one device.** Nothing shows of what was painted before. [`a_picture_always_gets_the_same_pixels`](wgpu/src/paint/tests.rs) · [`a_picture_does_not_show_what_was_painted_before_it`](wgpu/src/paint/tests/kept.rs)
8. **Each thing is painted in one way, within the limits that every device has.** None gets a faster way of its own. All tests hold this, because [their device](wgpu/src/testing.rs) has no higher limits.
9. **Everything is painted straight onto the pixels of the picture,** also in turned and placed scenes. Nothing is painted at another size and scaled, unless a blur or a lens hides that. Planes in space are painted twice as finely as they show, because rays read them. [Planes](wgpu/src/paint/tests/space.rs) · [Planes close to the lens](wgpu/src/paint/tests/near.rs) · [`a_smaller_image_shows_the_same`](wgpu/src/paint/tests/wide.rs)
10. **It gets by with a set amount of memory.** A larger picture, or one with more on it, takes more windows and turns. Each window gets its textures when the device has none of the last one any more. They take 1.4 GB at most, with the studies for its looks, unless a smaller window would need nearly as much. Then the device [lets go in between](wgpu/src/plan/memory.rs) of whatever nobody reads any more. A window with a look does so before it is divided, because half of it would read nearly all again. What has no room even then is painted smaller if it is softened or out of focus, and first where nobody can see that. [Windows](wgpu/src/paint/tests/windows.rs) · [Crowded pictures](wgpu/src/paint/tests/crowded.rs) · [Endless blurs](wgpu/src/paint/tests/endless.rs) · [What stays on the device](wgpu/src/paint/tests/kept.rs)
11. **An author's shader is a step like any other.** One that changes nothing changes nothing, wherever it stands. What it reads elsewhere is as sharp as the picture, and what it draws is as smooth. It never sees more than its input, and learns the same box around that whichever part of the picture is painted. Whatever is in its file, the program goes on and the device stays free for others. [Looks](wgpu/src/paint/tests/look.rs) · [The box](wgpu/src/paint/tests/look/bounds.rs) · [Among everything else](wgpu/src/paint/tests/look/among.rs) · [Far outside of the picture](wgpu/src/paint/tests/look/large.rs) · [With little room](wgpu/src/paint/tests/look/studies.rs) · [What is in the file](wgpu/src/paint/tests/look/files.rs)

### Loops

A device can't put a pixel aside. If one keeps it busy for too long, it gives up, and [every open program feels it](../../docs/performance/rendering.md#passes). So each loop in a shader has a firm limit, and a new one needs its own.

| Shader | What the loop goes through | At most |
| --- | --- | --- |
| [average](wgpu/src/shaders/average.wgsl) | The points of a pixel | 64 in a turn |
| [fill](wgpu/src/shaders/fill.wgsl) | The stops of a gradient | 32 steps, because each halves what is left |
| [filter](wgpu/src/shaders/filter.wgsl) | A convolution or a symmetric weighted sum | [4,096 kernel entries or 127 taps](picture/src/filter.rs) |
| [noise](wgpu/src/shaders/noise.wgsl) | Octaves at a point | [24](picture/src/filter/noise.rs) |
| [works](wgpu/src/shaders/works.wgsl) | What a blur adds up for a pixel | [99 points](wgpu/src/soften/kernel.rs) |
| [soften](wgpu/src/shaders/soften.wgsl) | The pixels that become one | 4 x 4 |
| [cover](wgpu/src/shaders/cover.wgsl) | The points of a pixel at which brush marks add up | 2 x 2 |
| [together](wgpu/src/shaders/together.wgsl) | The pixels of a video that become one | 64 x 64, spread over all of them |
| [lens](wgpu/src/shaders/lens.wgsl) | The pixels of a plane that become one, far out of focus | 16 x 16, in two steps if there are more |
| [lens](wgpu/src/shaders/lens.wgsl) | The planes that the rays of a pixel look at | 24,576 for all its rays together |
| [look](wgpu/src/shaders/look.wgsl) | The points of a pixel that an author's shader is asked for | [65, and the four corners](wgpu/src/look/work.rs) |
| [An author's shader](wgpu/src/look/stop.rs) | All that it does for a pixel | 1,048,576 steps. A read of its input counts as 256, and a number in a long list as 8 |

## Coverage

| Change | Where to verify it |
| --- | --- |
| What a picture can hold | The crate's own tests read [groups with their masks](picture/src/item.rs), nest them deeper than a call stack goes, find [the box around all that a group paints](picture/src/extent.rs), and check that [outlines](picture/src/outline.rs) and [pixels](picture/src/pixels.rs) hold exactly what they say. |
| What an outline becomes | [Strokes](picture/src/outline/stroke.rs) and [merged shapes](picture/src/outline/merge.rs) are asked at thousands of points what they hold. The answers have to be those of the path and its width, or of the shapes that went in. Many of these are random, and many lie on a coarse grid, where most falls together. |
| What a scene becomes | The tests of [describing](../src/render/ncf/describe.rs) read the picture itself: the camera stays apart, colors arrive as written, the same scene gives an equal picture and any changed value another one, and a mistake that never shows is still reported. |
| What a scene means | The tests of [the walk through a scene](../src/render/ncf/describe/walk.rs), its [filters](../src/render/ncf/filter.rs), [brushes](../src/render/ncf/brush/cases.rs) and [tilted planes](../src/render/ncf/space.rs) describe small scenes and read the painted pixels. |
| How large something lands | [How a unit lands on pixels](../src/render/ncf/pixel_grid.rs) decides how finely brushes are cut and which copies of a scattered brush count against the limit. On a tilted plane it depends on how near something is, in steps of two. |
| How our painter paints a picture | Its tests paint [random pictures with everything in everything](wgpu/src/paint/tests/random.rs) and compare every pixel with what the picture says it [shows at that point](picture/src/point.rs). [Blurs, shadows and glass](wgpu/src/paint/tests/soft.rs) are compared with integrals and plain sums, [what a camera changes](wgpu/src/paint/tests/camera.rs) with a group in which everything goes on past the edge, [brush marks](wgpu/src/paint/tests/marks.rs) with their artwork, and [planes](wgpu/src/paint/tests/space.rs) with rays that are followed one by one. |
| What an author's shader shows | [Its tests](wgpu/src/paint/tests/look.rs) paint the same without a shader and compare: steps that leave everything as it is, shapes drawn by points, pictures that are moved, turned or made smaller, and [shots that have to be divided](wgpu/src/paint/tests/look/studies.rs). Mistakes are [read as an author reads them](wgpu/src/look/read.rs), and [a card gives the same answers](wgpu/src/look/run/tests.rs) as the interpreter. |
| Linked images | [SVG tests](svg/src/tests.rs) check the resolved drawing. [Sampled pictures](wgpu/src/paint/tests/artwork.rs) and [filter graphs](wgpu/src/paint/tests/filters.rs) also work without SVG. [Full replay](svg/README.md#full-replay) compares the uncomposited grids against a pinned CPU reference. |
| Whole scenes | The [conformance scenes](../../../ncf/conformance/README.md) and the [rig checks](../../docs/tests.md#character-and-rig-motion) compare painted pixels with authored expectations. |

## Updating coverage

Add a new kind of thing to the picture crate first, in words that a painter in any graphics library could follow, then describe it and paint it. Test its meaning with a small scene and an expected pixel. Test its data in the crate if it has rules of its own. When a change should leave pictures alone, paint a set of films and scenes with both builds and compare the bytes. [Compositing evidence](../../docs/tests.md#correctness-suite) · [Painting costs](../../docs/performance/rendering.md) · [Why there is one painter](../../wg/rfcs/0019-painter-cutover.md)
