---
title: Animate a property
description: Place keys on the property owner and predict the sampled value between keys.
referenceExample: moving-locator
---

Put `animate` directly inside the element that owns the property. Key a shape’s `translate-x` to move its whole picture, a rectangle’s `width` to resize its contour, or a child shape’s `along` to move it on its host’s contour. For each track, declare an authored scene `frame-rate` and at least two strictly increasing keys. Keep a valid base value on the owner when the property requires one. [Track authoring and key ownership](../../spec/animation.md#authoring)

## Match a moving marker to a stroke reveal

In the [runnable road scene](../../conformance/attached-drawables/01-road-arrow.nothing), the marker starts with `along="0"`. Its track advances the locator from 0 on frame 0 to 1 on frame 24. The stripe uses the same keys for the `end` on its `trim`. The road travels 60 units right, then 40 units down, with its origin translated to (16, 16).

| Sample | Locator and trim end | Marker origin in the scene |
| --- | --- | --- |
| Frame 0 | 0 | (16, 16) |
| Frame 12 | 0.5 | (66, 16), facing right |
| Frame 18 | 0.75 | (76, 31), facing down |
| Frame 24 | 1 | (76, 56), facing down |

The ease on the first key applies to the segment leaving it. `linear` gives the halfway value at frame 12. Try `ease="hold"` on both tracks’ first keys. At frame 12 the marker stays at the start and the stripe remains empty. Frame 24 still reaches the end because both tracks use `fill="freeze"`. Change both tracks to `fill="remove"` and frame 24 instead returns to the authored base values of zero. [Track evaluation and repeat boundaries](../../spec/animation.md#evaluation)

A frame address follows the authored rate. At 24 fps, `frame="12"` and `time="0.5s"` denote the same instant, so they would be duplicate addresses in the same track. At 30 fps, frame 12 moves to 0.4 seconds and the seconds address stays at 0.5. For a track inside another composition, resolve the [owning clock](./sequences-and-audio.md) first.

<!-- ncf-example -->

![The stripe runs 15 units down the vertical leg. The marker points down from (76, 31).](../media/moving-locator/18.webp)

**Frame 18 · Around the corner**

[Complete .nothing scene](../../conformance/attached-drawables/01-road-arrow.nothing)

<!-- /ncf-example -->

## Retime one hop

In [bird-hop.nothing](../../examples/performances/bird-hop.nothing), the body’s vertical movement and wing rotation each have an `animate` with `action="hop"`. Both tracks stay on their groups. One [action](../reference/action.md) directly under the scene gives them 16 local frames. The first [play](../reference/play.md) starts at frame 0. The next starts at frame 24 with `rate="2"`.

At local frame 8 the bird has risen 56 units. The second play reaches that pose at scene frame 28 because eight local frames take four scene frames at double speed. Change only the second `begin` to `30f`. The second peak moves to frame 34 and the first stays at frame 8. Editing a local key instead changes both hops. To shift every hop for one bird in a pair, [direct one copy](./sequences-and-audio.md#direct-one-copy).

When gestures overlap, check [which track applies last](../../spec/performances.md#priority-and-transitions). In the [interruption example](../../conformance/performances/04-interruption.nothing), a four-frame fade starts at frame 4. At frame 6, the moving bar is halfway from the underlying x = 6 to the new x = 60, giving x = 33. The lower square switches on immediately because its opacity track contains only a hold.
