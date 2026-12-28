# Stellar Parallax

**Production trial r1 · 16 December 2026 · Private libnothing 0.9.9.dev14**
· [Decision ledger](domain-ledger.md) · [Milestones](milestones.md)

[Production trial r2](project-time.md) replaces the handwritten writer
below, replays both cuts and extends the telescope transition by two seconds.
[Production trial r3](delivery.md) moves the extended edit and replaces
two views of the night sky with one external movie.
[Production trial r4](coordinated-motion.md) retimes one landing and
revises the star's illustrated drift on the extended edit.

**One change of pace should move the bracket, its spark and the eyes together.**
Rebuild an existing illustrated film, then give another author the Python
and a change of direction. Keep the story, paintings and duration. Judge
motion and the cost of changing it. The brief allowed visual changes.

The control was Grida's [How Do We Know How Far Away a Star Is?](https://github.com/gridaco/examples/tree/23ea681bec0c61fab58fcaabd75aa36bd27fd6f9/film-stellar-parallax)
at `23ea681bec0c61fab58fcaabd75aa36bd27fd6f9`. Three coding agents
authored the passenger, ruler and telescope sections independently. A
fourth received the count and drift revisions. The crossing was a separate
edit. This counts as one production. Artist handoff remains untested.

## The retake

| Direction | What had to survive | Result in the generated project |
| --- | --- | --- |
| Slow the last two hops of the ruler. | Keep the first and last landings at 1743 and 1799 and reveal the answer at 1803. | Intervals went from four equal 14-frame steps to 11, 12, 15 and 18. The gaze anticipated the second and fourth landings. 97 lines changed in `the-ruler.nothing`. |
| Reduce the drift of Vega. | Keep the annual oval and the handoff at 2712. | Moving from 164 to 110 illustrated pixels per year moved the bracket, arrow and attached light with the trace. 216 lines changed in `telescope.nothing`. |
| Let the train clear the hill 16 frames earlier. | Keep the reflection with the window and the credit at 3960. | The crossing took 118 frames instead of 134. Five lines changed in `one-window.nothing` and one marker line in each timeline. |

The count exposed a hidden cost. A fixed 12-frame flight started before
the previous landing when the interval fell to 11 frames. The author
gave each landing two frames of rest, derived the flight and gaze from
the new times and checked the endpoints and minimum spacing. The old
times still reproduced the original SDK drawing. A four-frame interval
and a last landing at 1800 were both refused by the film's Python.

After that refactor the retake script took eight source lines, including
the call below. The three controls belong to this production.

```python
build(folder, beats=(1743, 1754, 1766, 1781, 1799), annual_drift=110, arrival=118)
```

The project diff paired 320 removed lines with 320 added lines in five
files. **52 of 57 files were byte-identical.** A fresh offline install
recreated both projects byte for byte. Each build wrote a fresh folder.
It did not merge edits made independently to generated files.
The [M6F replay](release-profile.md#installed-evidence) later reproduced
both folders with dev15 and checked the crossing in isolation.

## The two edits

The film runs 4,032 frames at 24 fps. A local writer emitted 26 picture
placements on five tracks, a train track and 34 ruler markers. It clipped
and rebased the same rows for the final 672 frames. The bank marker
moved from 3974 to 3958, crossing the credit. In the excerpt it moved
from 614 to 598. These are recomputed [ruler markers](../../../timeline/spec/README.md#timeline-markers).
A marker attached to a trimmed placement would exercise a different rule.

The ruler starts at film frame 1056 with an [in-point](../../../timeline/spec/README.md#in-point)
of 96. At this common rate, film frame 1743 addresses drawing frame
`1743 − 1056 + 96 = 783`. The nested eye placement has another origin.
The authors converted source offsets with `seconds(offset, 24)` while
placing [sequences](../../../ncf/spec/sequences.md#resolving-a-composition-at-time-t)
in frames. Forgetting the 96 leaves valid keys four seconds adrift.

Strict [Nothing renders](../ring-1.md#p09) on Apple silicon matched
the excerpt byte for byte at film frames 3888, 3684, 3360, 3888, 3963
and 4026, requested in that order. The earlier crossing changed 3888
and 3963 and preserved 3684 and 4026. The author checked audio
offsets separately. FFmpeg combined the native picture exports with
ambience made from three CC0 excerpts of Joseph Sardin's locomotive
recording. The trial omitted the score. The final 4,032 frames decoded
with no timing gaps.

## What the reader could miss

* The first reach fell nine pixels short. After revision, the star at
  (1308, 337) was visible at 3683, covered at 3684 and 3727, and visible
  again at 3728.
* Vega doubled during the telescope transition. The [base transform](../../../ncf/spec/animation.md#evaluation)
  applied until the first key at local frame 9. Explicitly setting the
  opening offset at frame zero kept a single light through the overlap.
* The source camera projects three planes. The SDK version used a 60 mm
  eye separation and a 1500 px focal length to move a hand 300 px at
  300 mm and 450 px at 200 mm. The saved drawing contains separate 2D
  keys. Changing one of them cannot reproject the other layers. Record
  that loss against the [spatial trial](../../../ncf/spec/type-model.md)
  separately from the [2D view selector](domain-ledger.md#d37).

## Source and output

| Physical source lines | Original | SDK build |
| --- | ---: | ---: |
| Visual inputs for full film and excerpt | 7,829 | 2,115 |
| Unchanged shared drawings | 10,874 | 10,874 |
| Visual inputs including shared art | 18,703 | 12,989 |
| Delivered top-level drawings and timelines alone | 7,829 | 19,174 |

Counts exclude blanks, comments, Python docstrings, sound preparation,
tests, one-time extraction and SDK internals. The original had 7,726 lines
in 20 placed drawings and a cover, plus 103 timeline lines. The rewrite
used 1,208 Python lines for direction and assembly, 857 generated lines
of scenery and 50 caption rows. Extraction read the original XML once.
Both versions retained 28 shared drawings with 117 animation elements
and four brush tips. Top-level keys grew from 1,180 to 3,297. Different
art direction and serialization limit comparisons. The 73% reduction
in top-level inputs measures source density. Time saved is unknown.

## Six decisions

| [Review question](design.md#six-decisions-for-every-proposal) | Finding |
| --- | --- |
| Without a helper | Named Python functions, timing lists, public drawing handles and a handwritten row writer completed the job. A cumulative distance table translated elapsed time to path progress for both the stroke and its follower. |
| Ship | Keep the count, eye projection, train, caption emphasis and procedural scenery in the film. Compare a shared time conversion or path sampler on a different production before promoting it. |
| Owner | Missing SDK access covers [project rows and markers](../ring-1.md#p06) and, separately, the experimental perspective syntax. Nothing evaluates pictures. The host chooses the active revision. Asset extraction and audio preparation stayed outside the SDK. |
| Names | Landings, drift and arrival describe this story. Independent discovery of general names remains unknown. |
| Ergonomics | The new author changed drift directly but had to repair the fixed flight. Preserve the failed edit and delayed first key as discovery checks. |
| Adjacent operations | Compare [shot composition](film-animation.md#transitions-and-shot-composition) and [sequence clocks](timing-composition.md#two-revisions) with project rows. Move a reused shot, trim one occurrence and check its captions, markers, sound and untouched occurrence after reopening. |
