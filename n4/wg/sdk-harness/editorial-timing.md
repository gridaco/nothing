# Bring the train in half a second earlier

**M10A · Station · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Run the comparison](../../../sdk/python/experiments/station_recut/README.md)
· [Brief](comparison-briefs.md#one-shorter-shot) · [Ledger](domain-ledger.md#register)

**Keep the shot list.** It was the simplest way to change the length,
move selected cues and protect the old cut. Both authoring routes
delivered the same nine files byte for byte. The comparison exposed
two limits worth carrying forward. An issued ruler chapter cannot be
reassigned through the current authoring handle. An exact source search
needs a complete placement report and a definition inventory from the
same revision. Neither finding requires a new scheduler.

## Predict the head trim

One independent coding agent used the installed guide, signatures and
docstrings before running the [head trim](completeness.md#what-does-trim-keep).
Its first instinct was that both uses would crop. It then predicted the
following results correctly, with less confidence in the sequence.
All values below are frame equivalents at 24 fps. Both started on
[0,24) with source in-point 12.

| After `trim(start=6)` | Active parent | Source at 6 | At 23 | At 24 | Last sample | First excluded |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| Timeline row | [6,24) | 18 | 35 | Outside | 23 → 35 | 24 |
| Scene sequence | [6,30) | 12 | 29 | 30 | 29 → 35 | 30 |

The difference first matters at frame 6. Moving a layer preserves its
duration and source head. Cropping preserves the samples at retained
parent times. To crop the sequence the author set start 6, duration 18
and source 18/24 s. Taking its old source time at 6 **before** changing
the window also worked. The [control](../../../sdk/python/experiments/station_recut/test_cut.py)
checks every retained sample and both boundaries. Review the two verbs
together in M12. One informed prediction leaves the unaided reading open.

## Rebuild the chapters

Before receiving the revision, the author made the [five-shot silent cut](station.md#timeline)
by placing each shot at the current project end. We then disclosed the
shorter sign, bed, review cue, air vent and caption. The author predicted
and reproduced the failure. Placing the bed first silently started Crossing
at 504 and ended the revised picture at 996. Counting only V1 lengths
fixed it on the first attempt.

| At 24 fps, ends excluded | Original | Revised |
| --- | --- | --- |
| Crossing and Express | [0,120), [120,210) | Unchanged |
| Sign | [210,270) | [210,258) |
| Window and Harbor | [270,384), [384,504) | [258,372), [372,492) |
| Ruler chapters | 0, 270, 384 | 0, 258, 372 |
| Caption tied to Window | [282,354) | [270,342) |
| Review cue and air vent | 300 and [300,312) | Unchanged |
| Bed | [0,504) | Unchanged, last 12 frames over black |
| Silent project end | 504 | 492 |

On already-issued rows, moving the three followers left the Window and
Harbor chapters late. Adding the same ID again failed. Attaching a cue
to each source head up front made it follow the row, but a later crop
can hide that cue. Moving all rows aside and extracting them again
reproduced the expected bytes only by discarding **every** ruler cue
and recreating the four known ones. Reject that workaround for received
edits. The successful handle comparison used a fresh draft and issued
the chapters after the moves. It does not repair arbitrary saved cues.

## Move only the followers

The [native session](../../../sdk/python/experiments/station_recut/ripple.py)
reopened each saved result before undo. A plain end trim left a gap
at [258,270). [Ripple](../../spec/editor-session.md#history-and-writeback)
closed the gap and moved both picture followers and the caption. It also
moved the air vent to [288,300). The bed spanned the cut and stayed put.
All ruler cues stayed put, including both downstream chapters.

With another V2 row at [264,282), an explicit slide onto V2 failed
without changing the bytes, revision or history. Native ripple found V3
for the caption. One undo restored the previous index in each case.
The Python draft instead refused the last move after Window had already
moved. The approved cut and its live handles survived because the draft
was separate. The director chooses whether a track change is acceptable.
An author working in a live session must use that session's history.

## Preserve the arrival

The straight crop left the pointer **12.5 rendered pixels short** at
257, consistent with 12.36 from linear interpolation. The five
[handwritten keys](station.md#1-bring-the-arrival-forward) and the
[protected ending calculation](tools-timing.md#protected-hold) produced
identical artwork. The pointer sat at x = 1123 on 261–269 in the original
and 249–257 in both retimed versions. The moving lettering matched on all
48 retained frames. The shot length alone could not distinguish the edits.

For a further change to 44 frames the 932 px key belongs at local 27
when retimed from 60. Reusing the rounded 48-frame keys put it at 28.
Keep the original timing. A ten-frame request mapped both keys 0 and
6 to frame 0. Refuse the collision and name both keys. This tests a
single linear approach ending in a constant pose. Repeat edits on this
track count as one production.

## Find the affected pictures

The [inverse query](../../../sdk/python/experiments/station_recut/lookup.py)
and an independent forward scan agreed. For a unit-speed occurrence,
multiply source seconds by the **film** rate, subtract the clipped source
head once and add the occurrence start. Keep integer frames inside the
half-open window. Keep every enabled picture path, even under another
picture. This measures structural use. Occlusion and decoder choice
are separate questions.

| Query | Before | After a fresh inspection |
| --- | --- | --- |
| Station Sign, local 48 | 258 | No match. Its authored point still says 48 and projects to 258 with visibility false. Local 47 still maps to 257. |
| Station Window, local 0 | 270 | 258 with a new occurrence path |
| [Mist Cuts](jobs.md#j13-find-every-cut-that-shows-a-drawing), motion 36/24 s | 72, 126, 186, 234 | Second Passage in-point 36 → 24 gives 72, 126, 144, 198, 234. A nested path enters at 144. |
| [Route Card](../../examples/route-card/README.md), 11/12 s | 30, 60 | Second in-point 14 → 0 gives 30, 74. Adding V3 keeps two distinct hits at 30. |

The Route Card query is 27½ drawing frames at 30 fps and 22 film ticks.
A query at 1/48 s had no exact 24 fps hit. A separate 24000/1001
control excluded a disabled overlay. The [tests](../../../sdk/python/experiments/station_recut/test_lookup.py)
use a copy of Mist Cuts and rebuild the original Route Card index
byte for byte before changing its retained handle.

After setting the copied mist movie aside, checked inspection failed
and named the missing file. A previously supplied report still answered
offline **for its own revision**. Missing report, unknown definition
and known definition with zero hits gave three distinct outcomes.
The wheel's list of uses alone cannot distinguish the last two. The
Station reader used the native definition catalog. The fixture tests
supplied their own drawing and media inventory, including an unused
cover. No partial report can prove its own completeness. Reconstructing
a fresh report with absent dependencies remains open.

**[M13E](delivery-review.md#m13e-results).** Station and the fixture
searches now use `report.definition_ids` from the same check as
`report.placements`. Both treat the unused Mist Cuts cover as unknown
to the main edit. A definition outside the selected window can still
be known and yield no hits. The second Station read checks markers and
the native catalog independently on an unchanged folder.

## Six decisions

| Job | Without another tool | Ship and owner | Name and use | Adjacent change and reopening test |
| --- | --- | --- | --- | --- |
| [D01](domain-ledger.md#d01), [D51](domain-ledger.md#d51) | Accumulate picture lengths, select followers and issue chapters last. | Retain the row trial. Keep the list and follower policy with the author. | The author searched for move, trim, ripple, marker, copy and excerpt. Calling selective moves “ripple” predicts the wrong sound here. | Keep host undo. Revisit named marker revision if another author must preserve unknown cues while changing issued chapters. |
| [D12](domain-ledger.md#d12), [D13](domain-ledger.md#d13) | Set one in-point. Read the native cue projection. | Keep absolute slip in trial and projection with the reader. | Compare crop, move and window replacement in one example. A clip cue can go out of view. | Test explicit verbs against existing sequence callers before renaming. Keep the old easy trim and this two-clock case. |
| [D14](domain-ledger.md#d14) | Change three key addresses or derive them from the master. | Keep the hold recipe local. | “Retime” could imply changing every track. Name the protected pose and track in the film. | Reopen when a second production needs this rounding rule and the same collision refusal. |
| [D09](domain-ledger.md#d09) | Enumerate a supplied report using each occurrence's source clock. | Keep the inverse calculation local. The reader owns resolution and identity. | “Uses” includes disabled rows. “Visible” would imply a pixel test. Require exact seconds and return paths with frames. | Compare a reader-supplied catalog with a separate inventory if offline authors cannot supply one. No new lookup spelling was tested with a fresh author. |

## What ran

CPython 3.13.11, the unchanged dev20 wheel, release N4 on Apple M4 Pro
with Metal, Avenir Next, Pillow 13 and FFmpeg. Nine experiment tests,
246 existing SDK tests and three editor cases passed. All six deliveries
reopened. Four sound editions each
passed 504 strict renders and eight repeat seeks. The [verifier](../../../sdk/python/experiments/station_recut/verify.py)
compared the original, crop and both recuts, including the caption,
the unchanged opening, the shifted ending and all twelve black frames.
The 21-second export matched the strict RGBA digest before encoding.

An initial check compared the isolated air vent with the mixed AAC
and missed its 0.90 threshold. Comparing the whole expected stereo mix
with the decoded export gave 0.920 correlation. The door and tail
windows scored 0.859 and 0.993 respectively. Each matched best at zero
offset against shifts of one sample or one frame in either direction.
This tests alignment, without claiming lossless sound.

The independent author tried the timing and marker edits on the same Mac.
The rendering, retime and search are technical controls. The [M8 artist
session](artist-handoff.md#artist-session) remains pending.
