---
title: Place and time nested sequences
description: Move or slip a clip and calculate its picture and sound sample across nested clocks.
referenceExample: moving-card
---

A `sequence` places one source on a parent timeline. Use `href` for audio, video, or a separate scene. Omit `href` and author drawable children for a local compound clip. A placement has `begin`, positive `dur`, and `source-start`. Place it in the parent with `begin`, trim its visible interval with `dur`, and slip its content with `source-start`. Resolve relative paths from the file containing that placement. [Sequence syntax and clocks](../../spec/sequences.md#sequence)

## Compute the source address

At parent time `t`, check that `begin ≤ t < begin + dur`. If active, compute:

```text
source-time = source-start + (t - begin)
```

Apply the same calculation again at the next nesting level. A property on the placement itself, such as its transform or gain, samples the parent clock. Its filter and mask also sample that clock. The picture and audio inside the clip sample the mapped source clock. Convert `f` addresses using the authored rate of the scene that declares them. A referenced scene uses its own rate, and an inline sequence inherits the containing scene’s rate. Use seconds for `source-start`.

In the [moving-card scene](../../examples/composition-card.nothing), two placements start together at frame 0 and show the same [child scene](../../examples/card-picture.nothing). At frame 24 in the 24 fps parent, the left placement reads child time 1s and the right reads child time 2s. Changing only the right `source-start` from `1s` to `1.25s` advances its stripe six child units. The right placement’s own translation and its window remain at the values sampled for parent frame 24. Both placements become inactive at frame 72. [Moving-card observations](../../conformance/composition-card.md)

## Direct one copy

Save [bird-pair.nothing](../../examples/performances/bird-pair.nothing) and [bird-hop.nothing](../../examples/performances/bird-hop.nothing) in the same directory. Both sequences start at frame 0 with the same source in-point. The right one contains a [performance](../reference/performance.md) with `inputs="hop.delay=6f blink=1"`. Its eye closes and every hop starts six source frames later. At frame 8 the left bird has climbed 56 units and the right bird 14.

Remove only `hop.delay=6f` to make both birds jump together. To close the right eye gradually, change the remaining assignment to `blink=0@0f,1@8f`. At source frame 4 the right bird’s blink weight is 0.5. The left bird still uses the original weight. Both edits preserve the placement clocks and shared artwork.

Put at most one `performance` inside a `sequence` that references a `.nothing` scene. Frame addresses in `inputs` use that source’s rate, even if the parent has another rate. Use `source-start` to slip the entire source, including its other movements. [Saved inputs and host overrides](../../spec/performances.md#saved-performances) · [Retime one hop](./animate-a-property.md#retime-one-hop)

## Predict a nested mix

Consider a compound clip beginning at shot time 4s with `dur="6s"` and `source-start="0s"`. Inside it, a voice starts at child time 2s with `dur="3s"` and `source-start="10s"`.

| Shot sample | Compound clip source time | Voice source sample |
| --- | --- | --- |
| 6s | 2s | 10s, the inclusive start |
| 7s | 3s | 11s |
| 9s | 5s | Silence, the exclusive end |

On aligned sample grids with matching channel layouts, sum active source samples per channel after applying each placement’s gain. Two coincident samples of 0.75 at gain 1 yield 1.5 inside a compound clip. The clip’s own gain of 0.5 then contributes 0.75 to its parent. Picture transforms, masks and opacity leave audio unchanged. [Audio sampling and mixing](../../spec/sequences.md#audio-sampling-and-mixing)

A picture request with a placement needs an explicit time, including at the opening. The SVG preview can sample inline and linked `.nothing` pictures. Use a media-capable host such as Nothing for footage and audio. [Preview coverage](../../tools/ncf-preview/README.md#preview-coverage) · [Nothing CLI](../../../runtime/cli/README.md)

<!-- ncf-example -->

![The left and right panels show source frames 24 and 48. The word WAIT appears in green and the progress stripe reaches the bend’s upper tip.](../media/moving-card/24.webp)

**Frame 24 · Full progress stripe**

[Complete .nothing scene](../../examples/composition-card.nothing) · [card-picture.nothing](../../examples/card-picture.nothing)

<!-- /ncf-example -->
