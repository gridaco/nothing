# Five author decisions in Python

**15 December 2026 · proposed contracts for internal trials.** The
[decision](promotion-01.md) covers the jobs. All spellings, result shapes,
imports and package boundaries below are open. The **after** blocks are
consumer sketches. None of the five operations ships in
[`libnothing`](../../../sdk/python/README.md). Only `import nothing as n`
refers to the trial package. Each pair shares its example's inputs.

The [subsequent ring review](rings.md#five-internal-trials) revisits
these original sketches, including a narrower ID rule for D01.

| The author wants to… | Proposed exchange | Current judgment |
| --- | --- | --- |
| [D01](#d01) revise a chaptered cut | Ordered shots → placements with chapter points | Share if it replaces two schedules |
| [D09](#d09) assess a source change | Snapshot and exact source time → every matching root frame and path | Strongest case for sharing |
| [D10](#d10) deliver procedural stills | Producer and frame order → indexed drawings, one at a time | Test failure handling against a direct loop |
| [D11](#d11) fit repeated entrances | Roles and timing constraint → named starts | Prefer explicit cues for the title |
| [D02](#d02) hold a subject in pairs | Source → source with the same clock | Start with a recipe |

Use plain values wherever possible. All frame counts below are whole
numbers, excluding booleans. A rejected calculation leaves its inputs
alone. Only requests to a source can execute user code. All examples
assume a trusted author. There is no implicit current film, write, clock,
registry, retry or cache. See the [ownership review](reconciliation-01.md)
for the limits of each promise.

## D01

**Shorten the station sign.** A five-shot 24 fps edit has chapters for the
opening, the view through a window and the arrival. The music bed ends at
504. These labels are illustrative. The lengths come from the
[original trial](domain-trial-01.md#d01--place-cuts-without-choosing-how-to-draw-them).

**Before** · Use one loop for both outputs. This already avoids keeping
chapter times by hand.

```python
from typing import NamedTuple

class Shot(NamedTuple):                  # the author's own row
    key: str
    target: str
    frames: int
    chapter: str | None = None

shots = (
    Shot("open", "crossing", 120, "Departure"),
    Shot("train", "express", 90),
    Shot("sign", "next-stop.nothing", 60),
    Shot("view", "window", 114, "Through the window"),
    Shot("end", "harbor", 120, "Arrival"),
)
revised = (*shots[:2], shots[2]._replace(frames=48), *shots[3:])
cuts, markers, start = [], [], 0
for shot in revised:
    end = start + shot.frames
    cuts.append((shot.key, start, end, shot.target))
    if shot.chapter is not None:
        markers.append((shot.key, start, shot.chapter))
    start = end
```

**After** · Keep the same author data. The result is ordinary read-only
data a film writer or cue sheet can consume.

```python
original = assemble(shots)
edit = assemble(revised)
assert edit.cuts[3] == ("view", 258, 372, "window")
assert [frame for key, frame, label in edit.chapters] == [0, 258, 372]
assert (original.end, edit.end) == (504, 492)
film_end = max(edit.end, 504)             # explicit decision to keep A1
```

**Contract.** A nonempty ordered sequence of four-field rows on one film
grid gives adjacent half-open intervals from zero, with source in-point
zero. The chapter projection uses the occurrence key as its marker ID.
Targets and labels may repeat. Keys must be distinct, valid
[marker IDs](../../../timeline/spec/README.md#timeline-markers).
A missing label omits the chapter. Reject a duplicate key, nonpositive
length or end outside the unsigned 32-bit row range with the offending
row identified. Validate before returning either projection. The writer
owns target resolution, available media and collisions with existing IDs.

**Next edit.** The sign ends at 258, trimming twelve frames. Retiming
its artwork to keep the last pose is another edit. Keeping A1 leaves
twelve frames of black here. Leave a fixed review note at its original
frame. Regeneration moves bound chapters. A saved ruler point has no
persistent binding through a later [editor ripple](../../spec/editor-session.md#marker-views-and-edits).

**Does it earn a name?** [Series and FCPXML](../research/video-editor/operation-precedents.md#contiguous-sequences-and-chapters)
suggest separating sequential placement from optional annotation. Keep
the projection if two writers can reuse the checks and remove their own
chapter arithmetic. For one track without markers, accumulating lengths
is compelling. Do not expand this to transitions or all-track ripple.

## D09

**Locate the cost of repainting a drawing.** The film runs at 24 fps.
[Route Card](../../examples/route-card/composition.timeline) uses the
same 30 fps artwork twice. Which placements request exactly 11/12 s?
Use an existing inspection snapshot, with no running editor.

**Before** · From `runtime/`, with the existing CLI on PATH. The same small
walk also handles [Mist Cuts](jobs.md#j13-find-every-cut-that-shows-a-drawing).
This control assumes well-formed, complete input.

```python
import json
import subprocess
from fractions import Fraction

report = json.loads(subprocess.check_output(
    ["nothing", "inspect", "examples/route-card"]
))
target, at = "route.nothing", Fraction(11, 12)
tick = at * Fraction(*report["fps"])
pending = list(report["placements"])
matches = []
while pending:
    row = pending.pop()
    if not row["enabled"] or not row["track"].startswith("V"):
        continue
    pending.extend(row.get("children", ()))
    if row.get("definition") != target:
        continue
    start, end = row["project"]
    frame = start + tick - row.get("in", 0)
    if frame.denominator == 1 and start <= frame < end:
        matches.append((int(frame), row["path"]))
matches.sort()
```

**After** · Give the query the same data. A report prepared by another
machine can travel without media. The query never invokes the CLI.

```python
hits = find_uses(report, definition="route.nothing", at=Fraction(11, 12))
assert hits == ((30, "V2:route.nothing@8"), (60, "V2:route.nothing@52"))
# Repeat on a report prepared after slipping the second use from 14 to 0.
assert [f for f, path in find_uses(slipped, definition=target, at=at)] == [30, 74]
```

**Contract.** Consume one complete, resolved inspection with a positive
rational film rate, a definition catalog and occurrence tree for unit-speed
timeline rows. The example borrows [inspection field names](../../engine/src/inspect.rs)
to avoid inventing an adapter. Only the listed data is needed. Treat the
catalog key as identity within this snapshot. Supply nonnegative exact
seconds as an integer or fraction. Return all `(root_frame, path)` pairs in
frame then path order, retaining simultaneous uses. Include covered
pictures. Exclude disabled ancestors, sound and the exclusive end.
A known definition without matches returns an empty tuple. Report an
unknown ID, unresolved data or unsupported time mapping separately from
an empty result. A caller supplying partial data as complete can hide a
use. No algorithm can detect every missing row. Paths expire on revision.

**Next edit.** The local tick is 22 on the film grid and 27½ on the
drawing grid. Use 22. For Mist Cuts, the [resolver](../../engine/src/project/composition.rs)
already trims each nested occurrence and advances its in-point. A path
through Passage and Inserts at root 72 has window [72,96) and in-point
36. Inside the second Inserts use the motion drawing's adjusted in-point
is 48. Of five structural uses, four request local 36. After the second
Passage slip, a fresh inspection must yield 72, 126, 144, 198, 234.
Never subtract the ancestors a second time.

**Does it earn a name?** [Reverse match frame, GES and OTIO](../research/video-editor/operation-precedents.md#reverse-match-frame)
expose three distinct jobs. Navigate, transform a time, restrict it to
actual uses. Only the last two combined answer this question. Prefer
sharing if a second author otherwise loses a path or rounds a match.
If the question is simply “where is this asset placed?”, existing
`nothing inspect PROJECT --placement PATH` supplies structural paths. No new
query is justified for that job. A project that cannot be inspected
offline still needs a source of complete rows.

## D10

**Deliver a two-second procedural loop.** Review frame 36 first and use
that very drawing once in the film. Start with the existing
[wave recipe](../../../sdk/python/examples/wave_loop.py). Run from the
examples directory with the trial installed. The author supplies a fresh
empty staging directory `draft` for each attempt.

**Before** · Arrange the work so no request has to be remembered by the
source. Only paths need to survive the loop.

```python
import nothing as n
from wave_loop import wave

loop = n.Source(duration=2, fps=24, sample=wave)
frames, cover = range(48), 36
order = (cover, *(i for i in frames if i != cover))

def stage(i, drawing):
    path = draft / f"wave-{i:02}.nothing"
    path.write_bytes(drawing.ncf())
    return path

staged = {}
for i in order:
    (drawing,) = loop.request(frames=[i])
    staged[i] = stage(i, drawing)
cover_file = staged[cover]
film_order = tuple(staged[i] for i in frames)
```

**After** · Change only how work is requested. Keep the same file
convention, cover and delivery order.

```python
delivery = bake(loop, frames=order)
i, drawing = next(delivery)
staged = {i: stage(i, drawing)}
cover_file = staged[cover]
# After review, continue the same iterator in this session.
for i, drawing in delivery:
    staged[i] = stage(i, drawing)
film_order = tuple(staged[i] for i in frames)
```

**Contract.** Given a trusted source of still drawings, snapshot a finite,
nonempty, ordered sequence of distinct indices. Validate the whole order
against `0 <= i < duration * fps` before calling the producer. Never
truncate a fractional final frame count. Return a single-pass iterator.
Advance once per requested drawing, in order, with no read-ahead.
Each result carries its original frame. Stopping early starts no further
work. A sampling exception, including an exhausted callback, or a value
of the wrong type terminates the pass. Identify the index and preserve
the cause. Earlier effects survive. Storage exceptions remain the
caller's, with the current index in hand.

**Next edit.** After frame 36 the author can stop. Continuing the same
pass gives 48 calls total. A separate preview plus a fresh full pass
costs 49. Change the formula and start a new pass in a new directory.
There is no channel for injecting old results. The producer must hold its
inputs steady during the pass. If 37 fails, the successful prefix is 36
followed by 0–35. The caller can inspect those 37 paths. It must leave
the last accepted film alone and withhold the incomplete candidate.

A [frozen drawing](../../../sdk/python/src/nothing/_scene.py) can contain
animation. A type check can catch bytes, yet cannot certify a still.
The producer promises that each drawing is a standalone picture at its
own time zero. Reject the job as specified if the desired operation is
to evaluate and flatten a timed NCF scene.

**Does it earn a name?** [VapourSynth and Remotion](../research/video-editor/operation-precedents.md#frame-iteration-and-delivery)
separate iteration from output. The loop above already handles the cover.
Even `zip(order, loop.request(frames=order))` works for small successful
runs, at the cost of retaining every drawing and losing access to the
prefix on failure. Share only if whole-order validation, bounded live
drawings and indexed failure recur together. If the helper saves one
unpacking line, keep the direct loop. Neither route confers approval.

## D11

**Delay one word and protect the common exit.** In [J04](jobs.md#j04-delay-one-beat-of-an-editable-title),
two entrance fades last eight frames each. Both words fade out over
40–46. The producer keeps copy independent from role identifiers.

**Before** · Two named starts express the whole correction.

```python
copy = {"heading": "FIELD", "descriptor": "NOTES"}
starts = {"heading": 0, "descriptor": 6}
exit_keys = ((40, 1), (46, 0))
copy["descriptor"] = "GUIDE"
starts["descriptor"] = 8
assert all(t + 8 <= exit_keys[0][0] for t in starts.values())
```

**After** · Useful when the director actually wants uniform spacing.
Keep the same copy correction and exit keys.

```python
roles = ("heading", "descriptor")
entrance, deadline = 8, exit_keys[0][0]
starts = stagger(roles, start=0, spacing=8, entrance=entrance, finish_by=deadline)
keys = {}
for role, t in starts.items():
    finish = t + entrance
    tail = exit_keys[1:] if finish == deadline else exit_keys
    keys[role] = ((t, 0), (finish, 1), *tail)
assert keys["descriptor"] == ((8, 0), (16, 1), (40, 1), (46, 0))
```

**Contract.** A nonempty ordered list of distinct role IDs, nonnegative
origin and spacing, positive common entrance length and an explicit
deadline, all timings in the same frame grid. Return an ordered mapping
of role to `start + index × spacing`. Entrances may overlap. The deadline
is the first frame of the common exit. Finishing exactly there is legal.
Reject the whole schedule on a duplicate or conflict, naming the first
offending role, its finish and the deadline for an overrun. No implicit
compression. The caller owns interpolation, holds, exit and typography.
If a finish coincides with the first exit key, the writer emits the
shared full-opacity key once.

**Next edit.** At frame 10 the descriptor's linear opacity changes from
½ to ¼. Both words remain at ½ at 43. Five roles eight frames apart fit,
the sixth finishes at 48. With starts 0, 6, 12, delaying only the middle
to 8 should leave the third at 12. Recomputing a uniform stagger would
move it to 16.

**Does it earn a name?** [GSAP and Manim](../research/video-editor/operation-precedents.md#spacing-versus-duration)
distinguish fixed start spacing from a fraction of the previous duration.
Choose fixed spacing for this test. Explicit cues win the isolated edit.
Even for uniform starts, `{role: 8*i for i, role in enumerate(roles)}`
is a strong control. Look for a second author repeatedly inserting items
against a hard deadline. Keep this a recipe until the diagnostics justify
sharing. Editable text and opacity tracks remain [a separate gap](domain-ledger.md#d05).

## D02

**Keep the pan smooth while the subject changes every other frame.**
Use the wave source above as the subject. The independently moving plate
would still receive the original requests.

**Before** · Remap the request where the subject is sampled.

```python
seek = (37, 0, 47, 37)
poses = loop.request(frames=[i - i % 2 for i in seek])
# The plate receives seek unchanged.
```

**After** · Pass a source through an existing consumer, including one
that chooses its own frames. The [plate adapter](../../../sdk/python/examples/plates.py)
supplies the second example using a numbered take at 30 fps.

```python
from plates import two_cuts

subject = on_twos(loop)
poses = subject.request(frames=seek)
# take is a ten-picture Source of bytes, numbered 1001 through 1010.
held_take = two_cuts(on_twos(take))
held_film = on_twos(two_cuts(take))
picture_a, = held_take.request(frames=[4])   # 1005
picture_b, = held_film.request(frames=[4])   # 1006
```

**Contract.** For any source, return a source of the same payload type,
rate and duration. Validate original requests before mapping. A valid
local frame `i` selects `2 × floor(i / 2)`, anchored at this source's
zero. Keep a final unpaired even frame. Each request still calls the
underlying producer once, including repeats. The example requests
36, 0, 46, 36 underneath. A changing producer may return different
pictures. In the direct control an invalid 3 on a three-frame source
would silently map to valid 2. The wrapper must refuse it before work.

**Next edit.** At 24 fps, frame 4 addresses index 5 of the 30 fps take.
Pairing the take selects index 4. Pairing film addresses retains film 4.
Cut from A to B at film frame 5. Pairing the entire edit gives A4 at 5.
Pairing separately inside the two zero-based shots gives B0. Slipping an
existing paired source to an odd in-point preserves its original phase.
The caller chooses which clock to wrap.

**Does it earn a name?** [OpenToonz, After Effects and VapourSynth](../research/video-editor/operation-precedents.md#drawing-exposures-and-sampling)
distinguish exposing every cell twice from sampling an existing movement
at half frequency. This proposal selects A A C C E from A B C D E.
For an authored pose sheet prefer explicit hold keys. For procedural
work compare the [small source wrapper](domain-trial-01.md#d02--expose-each-pose-for-two-frames)
with the direct control. Share only if placing the wrapper consistently
prevents a real clock or endpoint error in independent productions.
