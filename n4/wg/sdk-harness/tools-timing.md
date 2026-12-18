# Timing, footage and delivery

**Ring 3 · eight proposals · 15 December 2026.** These are comparisons
for a second author, with [five existing trials](contracts-01.md) and
[eight authoring candidates](tools-authoring.md) as neighbors. The first
block of each pair uses ordinary Python or an existing operation. The
second is a proposed call on the same inputs. Nothing here adds exports.
Use Python 3.11+, `from fractions import Fraction` and
`import nothing as n` where indicated. The [station walkthrough](station.md)
shows where the inputs come from.

All counts use integers, excluding booleans. Intervals are half-open.
Reject invalid data before producing a candidate. Keep a changed source
window separate from writing the editor's current document. A source
adapter validates its output requests through the existing
[Source contract](../../../sdk/python/README.md#ask-for-source-frames-in-any-order)
before remapping any frame. An address transformation alone offers no
retention, sampling purity or permission to run code when opening a film.

## Slip edit

Keep the second cut at [6,12) on the 24 fps clock. Show the take one
film tick earlier. The ten pictures at 30 fps supply eight film ticks.
[Premiere's slip](https://helpx.adobe.com/uk/premiere/desktop/edit-projects/trim-clips/perform-slip-edits.html)
preserves the placement and both neighbors.

```python
from typing import NamedTuple

class Row(NamedTuple):                    # project data
    key: str
    start: int
    end: int
    source: str
    inpoint: int

second = Row("return", 6, 12, "plate", 2)
candidate = second._replace(inpoint=1)
if not 0 <= candidate.inpoint <= 8 - (candidate.end - candidate.start):
    raise ValueError(candidate.key)
```

```python
candidate = slip(second, by=-1, available=(0, 8))
assert candidate == Row("return", 6, 12, "plate", 1)
```

**Contract.** A complete authored unit-speed row, signed change in
parent frames and known available interval in that same clock yield a
new row with only the in-point changed. Check both ends of the new
source window and the [row limits](../../../timeline/spec/README.md#rows).
An out-of-bounds request reports the proposed and available intervals.
Unknown availability cannot certify a legal slip. A clipped inspection
occurrence may omit the authored head. Never use it as a write target.

**Challenge.** A change of +1 from the original needs [3,9) and fails.
An absolute replacement and range check already say almost everything.
Keep the calculation local unless another editor needs the same
diagnostic. D09 can verify the effect on a newly resolved edit without
acquiring a writer.

## Clip marker projection

A flag at source tick 4 belongs to the return cut. A note at tick 7
should disappear when that use slips. [FCPXML](https://developer.apple.com/documentation/professional-video-applications/associating-ratings-keywords-markers-and-metadata-with-media?language=objc)
associates annotations with clips. The local
[marker rules](../../../timeline/spec/README.md#timeline-markers)
retain authored time while clipping the projected result.

```python
row = candidate
points = {"flag": 4, "late": 7}
visible = {key: row.start + tick - row.inpoint
           for key, tick in points.items()
           if row.inpoint <= tick < row.inpoint + row.end - row.start}
hidden = points.keys() - visible.keys()
```

```python
flags = project_points(row, points)
assert flags.visible == {"flag": 9}
assert flags.hidden == {"late"}
assert project_points(second, points).visible == {"flag": 8, "late": 11}
```

**Contract.** One identified occurrence and its own point annotations
give exact parent coordinates plus hidden IDs. Use nonnegative integral
or rational ticks on the containing grid. Reject invalid spans. The
caller must convert times to that grid first. Untagged numbers cannot
reveal an accidental change of clock. A fractional coordinate can be a valid marker between
pictures. Keep the input points intact. Ranges, nested projection and
file-level ID validation already have an owner.

**Challenge.** Share the interval arithmetic with D09. Do not substitute
its exact integer-picture test. For a received project, prefer the
[editor's marker view](../../spec/editor-session.md#marker-views-and-edits)
including the marker's file, scope, path and exact boundaries. Drop a
separate general query if the caller already has that view. Deriving
D01 chapter times from a cut list remains a different operation.

## Protected hold

An editor asks for twelve fewer frames without cutting off the arrival.
[After Effects protected regions](https://helpx.adobe.com/after-effects/desktop/motion-graphics/add-responsive-design/responsive-design.html)
keep selected sections at their original duration. Here a single width
track has a constant suffix. The author chooses what to protect.

```python
keys = ((0, 460), (6, 516), (40, 932), (51, 966), (59, 966))
# Only three interior addresses change. The new shot has 48 frames.
revised = ((0, 460), (5, 516), (31, 932), (39, 966), (47, 966))
```

```python
short = retime_hold(keys, old_length=60, new_length=48, hold=9)
assert short == revised
```

**Contract.** Return new integer-frame linear keys in the original order
and with the same values. Require positive lengths, a positive suffix
shorter than both lengths, strictly increasing keys and explicit keys at
zero, the start of the hold and the last frame. All values across the
protected suffix must agree. The approach ends at `length − hold`.
Multiply each approach address by the exact ratio of new to old approach
lengths. Round once to nearest, ties to even. Translate the suffix by
the change in length. Map the shared boundary once.

**Challenge.** A new length of ten leaves one approach interval. Report
the first two colliding keys instead of discarding a pose. An eased
curve, a seconds key or an unprotected second track is outside the
operation. Keep the explicit keys if timing is art-directed. Test the
formula on a second independent protected interval before sharing it.
No general retime or change to the source clock follows.

## Freeze frame

The camera keeps moving while a monitor shows frame 36 of a 48-frame
wave. [VapourSynth FreezeFrames](https://www.vapoursynth.com/doc/functions/video/freezeframes.html)
replaces an inclusive span with a chosen frame. The proposed Python
operation uses the local half-open convention.

```python
seek = (42, 36, 35, 41, 36)
selected = [36 if 36 <= i < 42 else i for i in seek]
samples = wave_source.request(frames=selected)
```

```python
monitor = freeze_frame(wave_source, span=(36, 42), at=36)
samples = monitor.request(frames=seek)     # reads 42, 36, 35, 36, 36
```

**Contract.** Return a source with unchanged rate, duration and payload
type. Require a nonempty span within the legal index range and a valid
replacement index. The replacement may be outside the span. Validate at
construction without sampling. Each request in the span calls the
producer at the chosen address. All other frames pass through.

**Challenge.** With an incrementing counter, three calls at 36 can give
three values. An author requiring the identical picture can capture a
single immutable result and use that in their composition. Preserve this
distinction from [freezing a drawing](../../../sdk/python/src/nothing/_scene.py).
This is a strong recipe beside D02. The producer call policy matters
more than a shared public time-mapping class.

## Loop

Repeat the 48-frame wave twice, starting each pass from zero.
[VapourSynth Loop](https://www.vapoursynth.com/doc/functions/video/loop.html)
supports a repeat count and uses zero for a special maximum-length mode.
The proposed job has an explicit finite length.

```python
seek = (95, 47, 48, 0, 48)
samples = wave_source.request(frames=[i % 48 for i in seek])
```

```python
twice = loop(wave_source, cycles=2)
assert twice.duration == 4
samples = twice.request(frames=seek)       # reads 47, 47, 0, 0, 0
```

**Contract.** Keep the original rate and payload. Require a positive
whole cycle count including the first play, and a positive integral
`duration × fps`. Return a source with duration multiplied by that count.
Refuse nonintegral cycle lengths until the author chooses a boundary.
Reject output 96 before sampling even though the control would wrap it
to zero. Do not insert an extra endpoint or retain a cycle in memory.

**Challenge.** A three-frame subject looped twice then paired reads
0, 0, 2, 2, 1, 1. Pairing before the loop reads 0, 0, 2, 0, 0, 2.
Order is visible. Combine the validation examples for D02, freeze and
loop. Keep each operation independently replaceable. A timeline that
just repeats one authored shot can use another placement.

## Sequence preflight

A Blender artist delivers pictures 1001–1010. A caller supplies
`files`, a list of number and path pairs discovered in any order.
[FFmpeg image2](https://ffmpeg.org/ffmpeg-formats.html#image2-1) uses
numbered sequences. A successful read to the last available picture
alone cannot prove that an intended last picture ever arrived.

```python
from collections import Counter

expected = range(1001, 1011)
counts = Counter(number for number, path in files)
missing = set(expected) - counts.keys()
extra = counts.keys() - set(expected)
duplicates = {number for number, count in counts.items() if count > 1}
if missing or extra or duplicates:
    raise ValueError(missing, extra, duplicates)
paths = tuple(path for number, path in sorted(files))
```

```python
paths = check_sequence(files, expected=range(1001, 1011))
```

**Contract.** Given a nonempty increasing unit-step range and numbered
entries, return a tuple of paths in expected order. Reject noninteger
IDs and report missing, duplicate and unexpected numbers together,
including both paths for each duplicate. Check multiplicity before making
a dictionary. The producer discovers and parses names. The calculation
does no filesystem access, decoding, validation of content or publication.

**Challenge.** Replace 1010 with a second 1009. The count remains ten.
[The two cuts](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
never request 1010. A complete-input check catches both errors. A later
read can still fail. Compare the same test with a second provider that
already supplies a manifest. Consider a trial for this narrow diagnostic,
independent of the choice of reader.

## Plate adapter

Use the ordered paths above. [OpenTimelineIO ImageSequenceReference](https://opentimelineio.readthedocs.io/en/latest/api/python/opentimelineio.schema.html#opentimelineio.schema.ImageSequenceReference)
keeps numbering and rate separate. Here the first payload is addressed
at zero regardless of its filename.

```python
from fractions import Fraction
import nothing as n

pictures = tuple(path.read_bytes() for path in paths)
take = n.Source(duration=Fraction(len(pictures), 30), fps=30,
                sample=lambda t, frames=pictures: frames[int(30 * t)])
```

```python
take = plate_source(pictures, fps=30)
assert take.request(frames=[5, 0, 5]) == (pictures[5], pictures[0], pictures[5])
```

**Contract.** Capture a nonempty ordered tuple of immutable byte strings
and a positive rational rate. Return an ordinary source with the given
rate and duration `count / rate`. Each local index selects its own bytes.
The film chooses how to map another clock to this one. The adapter
cannot attest that arbitrary bytes are usable pictures. The producer
validates its inputs and owns retention. Reading the tuple can fail
before any source exists.

**Challenge.** Replacing picture 1006 on disk must leave this take's
sample 5 unchanged. Retaining all bytes is expensive for a long take.
The [existing example](../../../sdk/python/examples/plates.py) and a
[prepared movie](evidence.md#can-a-prepared-movie-answer-the-film) already
offer alternatives. Keep [D07](domain-ledger.md#d07) local. Combining it
with preflight would force a storage decision on an inventory check.

## Batch delivery selection

A title template produces 100 versions. Two people share a name. Correct
one record and reorder the list. [After Effects](https://helpx.adobe.com/after-effects/desktop/render-and-export/basics-of-rendering-and-exporting/basics-rendering-and-exporting.html)
separates a render item from its output modules.
[Airflow mapped tasks](https://airflow.apache.org/docs/apache-airflow/stable/authoring-and-scheduling/dynamic-task-mapping.html)
can display a name based on input. Delivery identity must survive a
change to either name or position.

```python
# Each row is (delivery ID, immutable description of the required result).
# Include template revision, copy, asset revisions and output settings.
ids = [key for key, spec in rows]
if len(set(ids)) != len(ids):
    raise ValueError("duplicate delivery ID")
changed = tuple((key, spec) for key, spec in rows
                if key not in accepted or accepted[key] != spec)
```

```python
changed = select_deliveries(rows, previous=accepted)
assert tuple(key for key, spec in changed) == ("r042",)
```

**Contract.** Compare the proposed rows with a supplied map describing
still-available, accepted outputs. Require unique, nonempty string IDs.
Validate the full input and report both row positions on collision before
returning anything. Return new or changed rows in caller order. An empty
result is legal. An omitted old ID never requests deletion. Selection is
only as reliable as the producer's immutable descriptions and retention
check. Missing output files must be removed from the supplied availability
map. No inference from filenames, object identity or modification dates.

**Challenge.** Changing the shared template makes all 100 descriptions
different. A one-row correction is a separate edit against a fixed
template. [The view quilt](reserve.md#h02) requires completeness of
`(moment, view)` pairs even when the output list is unchanged. A difference
between manifests cannot prove completeness. Keep selection with the
producer. Split it from both the sequence check and D10 iteration.
