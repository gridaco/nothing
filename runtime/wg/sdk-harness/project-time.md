# Cut the film and keep its clocks

**M7A and M7B · Internal trial · 17 December 2026 · `0.9.9.dev16`**
· [Try the installed example](../../../sdk/python/README.md#cut-a-film-and-a-trailer-experimental)
· [Production control](stellar-parallax.md) · [Milestones](milestones.md)

Give the audience two more seconds to follow Earth around the Sun. Let
the train continue under the pause. Bring the next caption in with the
telescope and deliver the last 30 seconds as a second playable edit.

The author supplies the direction. [Timeline](../../../sdk/python/src/nothing/timeline.py)
can now carry out the recut. Keep it experimental. Its outputs are ordinary
[timeline files](../../../timeline/spec/README.md) and editable drawings.
The saved film has no Python runtime dependency.

## The telescope edit

The original writer clipped every row, added the lost head to each
in-point, rebased ruler markers, prefixed paths and sorted formatted
strings. Its 672-frame closing cut worked. Its author also had to remember
which clock a number belonged to. A valid row could be four seconds off.

The new script places the same sources through `film.place` and calls
`film.marker` for the same 34 ruler cues. The count has one additional
source cue. The whole pause and the new 720-frame excerpt use public
calls. Here `film` already contains the full original edit.

```python
cut, extra = 2304, 48
longer = film.with_gap(at=cut, duration=extra)
longer.marker("breath", at=cut, label="One more look")
for clip in film.placements:
    if clip.start < cut < clip.end and clip.track != "V5":
        head = clip.source_time(cut - extra).frame(fps=film.fps)
        longer.place(clip.source, track=clip.track, start=cut,
                     duration=extra, source_start=head)

last = longer.excerpt(start=longer.duration - 720, duration=720)
files = longer.files(drawings=drawings, timelines={"last-30": last})
```

The decision to replay the previous orbit and train sound, leaving V5
clear, belongs to this film. A different production could fill the gap
with a new shot. The insertion splits crossing placements. Their right
halves resume on the source samples that originally played at 2304.

| Control | First edit | With two more seconds |
| --- | --- | --- |
| Telescope and ruler overlap | [2304, 2328) | [2352, 2376) |
| First telescope caption | 2305 | 2353 |
| First train sample after the pause, on the film clock | Source 2304 at 2304 | Source 2304 at 2352 |
| Full duration and excerpt origin | 4,032 and 3,312 | 4,080 and 3,360 |
| First frame of either excerpt | Landscape 240, distance label 70, captions and train 3312 | Same four addresses |
| Last frame of either excerpt | Train 4031 at 719 | Same address |

The first and last parts of the replay overlap a caption fade in the
control. Compare samples of the replay against the same edit with its
caption track removed. Matching the unmodified picture there would
be a bug.

## One use of three

The glass drawing plays three times. In a separate edit the author
tried moving its middle occurrence one frame into the first. The SDK
reported the conflicting V2 interval. Both the existing handle and
the saved bytes survived. Then the author applied three edits.

```python
first, middle, last = [c for c in film.placements if c.source == "glass.nothing"]
middle.move(start=208)
middle.trim(start=220, end=544)
assert middle.source_time(220).frame(fps=24) == 228
middle.slip(source_start=236)
```

Nothing reopened the middle window at [220, 544) with in-point 236. The
other two stayed at [0, 84) in 0 and [3600, 3768) in 576. Moving changes
the timeline address. Trimming preserves the samples in the retained
interval. Slipping changes the absolute in-point. No operation edits a
source file or checks the physical length of a recording.

## Two kinds of marker

Ruler markers use the containing edit. A placement marker stores a
source address. The ruler drawing starts at 1056 with an in-point of
96. The first landing at 1743 therefore uses drawing frame 783. The
author derived that cue and the anticipatory looks from the same
placement's `source_time`. A trim can hide the marker while leaving
it available for a later edit. [Native checks](../../../sdk/python/parity/test_timeline.py)
also cover clipped ranges and reopening a child with hidden cues.

An excerpt clips ruler ranges and keeps the source annotations of
retained rows. Inserting time moves ruler cues at the cut. An attached
point exactly on a split belongs to the right half. A placement range
straddling the split would need two IDs. The trial refuses that edit.
A trailing gap cannot set a timeline's duration, so an excerpt ending
in one also fails. Both operations return independent timelines.

## Follow the clock

For a row, `source_start` counts **parent frames**. A
[sequence](../../../ncf/spec/sequences.md) takes seconds for its
in-point. The same [mapping](../ring-1.md#p06) returns exact seconds
from either, and from a shot including its dissolve handles. Pass
the result to the next placement. Request a whole frame only at the
rate where it will be used. A fractional result raises an error
instead of silently snapping a key.

- In the [nested case](../../../timeline/conformance/README.md), film
  frame 10 maps to child frame 4 and then 8/24 seconds, frame 10 in
  a 30 fps drawing. At 15 it maps to 13/24 seconds, or 16¼ frames.
  Frame 16 is outside the placement.
- A 30 fps lamp flashes from 1/25 to 1/20 second, between frames 1
  and 2. Through a child at 24000/1001 fps, its first visible parent
  sample is 1001/24000 seconds. [Strict renders](../../../sdk/python/parity/test_pictures.py)
  at 5, 4 and 5 matched independent white, red and white controls.
- Active lookup excludes pre-roll and the exclusive end. The ruler
  still authors keys outside its visible window. Its script derives
  that origin from the planned start and in-point. The mapping alone
  makes no claim about visibility, source coverage or action playback.

## Independent retake

Another coding agent received the installed guide and a five-second
lighthouse brief. Two uses of 30 fps artwork play on a 24 fps timeline.
The second starts at 60 in 12. A chapter lands at 60 and a source
marker at 1½ seconds lands at 84.

Only after the delivery did the author receive a revision. Insert
twelve frames of fog at 60, interrupt the caption and slip only the
returning light by three timeline frames. The new chapter was at 72,
the light at 93 and its cue at 9 in the standalone last two seconds.
The caption resumed
at its own frame 20. A rejected one-frame overlap preserved the
original. Both versions and both excerpts reopened in Nothing.

The author used seconds to avoid guessing a source frame rate. They
had to retrieve the new handle from the longer edit and translate
“three later” to the absolute in-point 15. Keep both observations for
the next review. This is a second brief by an agent. An unrelated
full production and artist handoff remain open.

## Six decisions

| Question | Decision |
| --- | --- |
| Without the tool | The handwritten writer worked at one rate. Every new cut had to keep path, time, sorting, escaping and marker rules consistent. Retain it as an independent control. |
| Ship | Trial the new writer and exact mapping in the private wheel. Keep the particular selection of tracks, ambient replay and gaze in the film. |
| Owner | Timeline owns track admission, windows, switches and cue addresses. NCF owns scene content. Nothing resolves actual resources and projected occurrences. A caller writes the returned bytes. The existing editor owns revision of received projects. |
| Names | Use `nothing.timeline.Timeline` to match the file and distinguish a new edit from `nothing.editor.Project.open`. Keep `source_start` explicit about units in each signature and example. |
| Ergonomics | Reuse `place`, `marker` and `source_time` at the object that owns each clock. The first installed example now writes both drawings and the timeline without any literal format syntax. |
| Neighboring tools | `nothing.edit.Composition` permits paint overlap, transforms and masks. A track forbids overlapping rows. Share the exact mapping, keep the two authoring operations separate and leave acceptance of incoming versions to the host. |

## Evidence and limits

The three full edits and their three excerpts matched 14,304 expected
frame states from Nothing inspection, including all active sources and
in-points. Each full delivery kept 55 non-index files byte-identical
to its corresponding earlier build. The count, drift and crossing
retake still changed the intended pictures. The native comparison
made 263 strict picture requests, including boundary samples and
scrambled repeat visits. This samples the rendered result. It does
not compare every pixel of a full export.

Nothing exported the original and extended telescope sections (240 and
288 frames), the extended film's final 720 frames and both lighthouse
cuts (120 and 132 frames) without diagnostics. All five decoded at
24 fps. For the three train clips, compare decoded mono audio at
48 kHz against the prepared recording. Across five intervals, excluding
one frame on each boundary, correlation exceeded 0.9998. Shifting
the reference one frame either way gave at most 0.034. This checks
timing within each interval. It leaves splice quality for listening.

The private wheel passed 381 checks per interpreter on CPython 3.11–3.15
on macOS. Those include 228 producer tests, 58 parity checks and 41
native film tests. Six additional editor checks passed per interpreter
and five replacement checks on 3.13. All 34 installed guide programs
ran. Pyright checked the SDK, guide and film authoring code. The separate
format and editor suites passed 77 and 132 tests on Apple silicon.
Rebuilding the wheel offline from the source archive
reproduced its bytes. Six editor checks passed at each step of a 3.13
upgrade from dev15 to dev16 and a rollback to dev15.

An offline install from the extracted kit regenerated the original,
retake, insertion and glass revision, including their additional
timelines, byte for byte. The independent script and its revision
also regenerated all four lighthouse folders. The working film is
still responsible for copying the shared artwork and train recording.

[M7C](delivery.md) tests relocation, missing
resources and replacement. The present writer checks supplied child
timelines, keeps drawing references intact and permits external
sources. The recipient still needs their files and a compatible reader.
