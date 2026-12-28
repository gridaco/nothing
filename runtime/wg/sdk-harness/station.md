# One station film, three revisions

**Ring 4 · integrated walkthrough · 15 December 2026.** A director
shortens an arrival, changes the view through a carriage window and
corrects a title before delivery. One production exercises the
[21 proposals](rings.md). It counts as one source of demand.

The **with candidates** blocks are proposed consumer code. The **without**
blocks remove all Ring 3 calls. They may retain a Ring 2 sketch, such as
`assemble`. Follow the paired controls for the
[five trials](contracts-01.md), [eight timing and delivery tools](tools-timing.md)
and [eight authoring tools](tools-authoring.md) to remove those too.
No proposed helper has been implemented. The [checks](#what-ran) distinguish
measured observations, calculated results and missing capabilities.

## Timeline

Use one 24 fps film, 1280 × 720. These are the five lengths of the
[station reduction](domain-trial-01.md#d01--place-cuts-without-choosing-how-to-draw-them).
All intervals below exclude the end. The examples use synthetic artwork.

| V1 shot | Original | Proposed recut | What the author retains |
| --- | --- | --- | --- |
| Crossing | [0,120) | [0,120) | A route drawing |
| Express | [120,210) | [120,210) | The return appearance of the route |
| Sign | [210,270) | [210,258) | Editable bar, pointer and lettering |
| Window | [270,384) | [258,372) | Two uses of an outside take in its first twelve frames |
| Harbor | [384,504) | [372,492) | A title and wave background in its last 48 frames |

This recut measures **picture** duration. The scratch project has no
sound track. A retained A1 ending at 504 would leave twelve frames over
black. Neither the chapter list nor the visual retime can decide whether
to change that bed.

## 1. Bring the arrival forward

The request is to arrive earlier and preserve the last nine displayed
frames. First try a trim without retiming. The width moves linearly from
932 to 966 over local frames 40–51. At frame 257, local 47, the pointer
is still 12.36 px short. A trim and retime can have identical cuts and
different last pictures.

**With candidates.** Start with the author-owned [Shot rows](contracts-01.md#d01)
and the original [width keys](tools-timing.md#protected-hold). The first
step replaces only the length. `bar` is a new rectangle handle in a
private 24 fps scene. A child follows the edge. Keep the lettering on
its existing track.

```python
recut = (*shots[:2], shots[2]._replace(frames=48), *shots[3:])
picture = assemble(recut)
assert picture.end == 492
assert [t for _, t, _ in picture.chapters] == [0, 258, 372]
short = retime_hold(keys, old_length=60, new_length=48, hold=9)
bar.width.linear(short, fill="freeze")
bar.circle(uv=(1, 0.5), r=7, fill="red")
```

**Without.** Keep `picture`. Write the five revised keys by hand on a
fresh bar. The outgoing and incoming scopes meet at 258. The first
full-width frame is 249, nine frames before that boundary.

```python
short = ((0, 460), (5, 516), (31, 932), (39, 966), (47, 966))
bar.width.linear(short, fill="freeze")
bar.circle(uv=(1, 0.5), r=7, fill="red")
```

A film writer places the drawing and creates the chapter markers. It
must validate the entire index. The schedule alone cannot answer a
project-wide query. For each written revision use a fresh
[inspection](../ring-1.md#p07). The scratch drawing is named
`sign.nothing`. The supplied reports are the JSON results of
`nothing inspect PROJECT` on those copies.

```python
from fractions import Fraction as F

assert find_uses(original_report, definition="sign.nothing", at=F(48, 24)) == (
    (258, "V1:sign.nothing@210"),)
assert find_uses(recut_report, definition="sign.nothing", at=F(48, 24)) == ()
```

The earlier shot can still display local 48 in its original revision.
The recut has no such occurrence. Missing media during inspection is a
different outcome. Never convert a failed inspection to zero uses.

### A separate route edit

The art director also wants one station badge raised and one return
arrow permanently independent. Use two top-level placements of the same
artwork for this **authoring variant**. The native timing fixture uses
blank stand-ins for these two shots. These sketches use the proposed
snapshot with source bytes and the actual inspection path of the return.
The first pair of named objects is the stroke and its attached tip on
the same contour. Use local frame keys on that artwork's clock.

```python
badge = resolve_overrides(defaults, {("B", "label.dy"): -6})
fork = make_independent(snapshot, path=return_path, new_file="return.nothing")
reveal = draw_on(stripe, tip=arrow, progress=((0, 0.0), (45, 1.0)))
```

**Without.** Keep the producer's stable badge IDs and unresolved entries.
Copy only the drawing and change only the return row. Both byte strings
below describe the unambiguous root row in this variant. Share progress
at authoring time. A writer still has to encode both tracks.

```python
edits = {("B", "label.dy"): -6}
offsets = {k: edits.get(k, value) for k, value in defaults.items()}
missing = edits.keys() - defaults.keys()
old = b"[120,210) V1 route.nothing"
assert index.count(old) == 1
changes = {"return.nothing": art,
           "composition.timeline": index.replace(old, b"[120,210) V1 return.nothing")}
progress = ((0, 0.0), (45, 1.0))
tracks = {(stripe, "trim.end"): progress, (arrow, "along"): progress}
```

Check the source revision and unused sibling path before writing. Do
not apply this byte replacement to general documents. Move a bend in
the outbound arrow. The detached route must retain its old bend. The
tip follows each respective contour. Reordering badges keeps B's −6
offset. Removing B reports the unmatched adjustment. A registration
point stored as two copied coordinates cannot pass the next edit.
See [P02–P03](../ring-1.md#p02) and [P12](../ring-1.md#p12) for what
a capable writer must still supply.

## 2. Change the view through the window

An outside producer supplies ten distinguishable pictures numbered
1001–1010 at 30 fps. Give the nested window a 24 fps clock like its
parent. Its opening uses the take at [0,6) and [6,12), then continues
with other artwork. Slip just the second row from in-point 2 to 1.
Hold only the subject in pairs. Keep the moving foreground on ones.

**With candidates.** The producer supplies numbered files. The second
row and point IDs use the [slip example](tools-timing.md#slip-edit).
`new_plate` below would be the two placed uses after sampling. It is
a picture layer, a different input from the ordinary byte source.

```python
paths = check_sequence(files, expected=range(1001, 1011))
pictures = tuple(path.read_bytes() for path in paths)
take = plate_source(pictures, fps=30)
subject = on_twos(take)
return_cut = slip(second, by=-1, available=(0, 8))
marks = project_points(return_cut, {"flag": 4, "late": 7})
assert marks.visible == {"flag": 9} and marks.hidden == {"late"}
view = track_matte(new_plate, matte=window, channel="alpha")
```

**Without.** Check the discovered inventory before opening a single
picture. The producer also verifies file contents and format. This
control retains bytes in memory. `sample` is supplied to the existing
Python trial. For each position in this twelve-frame interval, the
consumer maps film ticks to the containing source picture.

```python
from collections import Counter
import nothing as n

assert Counter(i for i, path in files) == Counter(range(1001, 1011))
pictures = tuple(path.read_bytes() for i, path in sorted(files))
take = n.Source(duration=F(10, 30), fps=30,
                sample=lambda t, p=pictures: p[int(t * 30)])
return_cut = second._replace(inpoint=1)
assert 0 <= return_cut.inpoint <= 8 - (return_cut.end - return_cut.start)
flag = return_cut.start + 4 - return_cut.inpoint
assert flag == 9 and return_cut.inpoint + 6 == 7  # late sits at the excluded end
samples = []
for f in range(12):
    tick = f if f < 6 else f - 6 + return_cut.inpoint
    i = int(F(tick, 24) * 30)
    samples.append(take.request(frames=[i - i % 2])[0])
```

The assertions here check examples. A real producer must report bad
input explicitly. Neither block decodes, places or composites the bytes.
The producer can prepare a movie and use native placement. For a local
window shape use the [NCF mask control](tools-authoring.md#track-matte).
Preserving an independently placed, shared matte through a handoff needs
a separate agreement on layer references and which inputs the renderer
can read. An external composite yields pictures and loses this edit.
Changing only the overlay should start zero external renders if the take
is retained. That is a proposed check, with no launch count measured.

### Follow the same instant

Ask for local 1/6 s, exactly four film ticks or five take ticks. The
first two columns refer to the 24 fps nested edit and its root after the
sign recut. The last three are calculated picture IDs for alternative
sampling orders. The direct control above chooses the middle policy.

| Use | Window frame | Root frame | Ordinary | Pair take | Pair window |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | 4 | 262 | 1006 | 1005 | 1006 |
| Return before slip | 8 | 266 | 1006 | 1005 | 1006 |
| Return after slip | 9 | 267 | 1006 | 1005 | 1004 |

At window frame 9 the last policy asks for window frame 8. The slipped
row sends that to local 3/24 s, inside picture index 3. Pairing the take
first instead maps index 5 to 4. Both clocks are meaningful. D09 answers
the structural question before either policy.

```python
hits = find_uses(slipped_report, definition="plate.nothing", at=F(1, 6))
assert hits == ((262, "V1:window@258/V1:plate.nothing@0"),
                (267, "V1:window@258/V1:plate.nothing@6"))
```

Replace 1010 with a duplicate 1009. The length still looks right and
neither trim requires 1010. Reject the incomplete candidate. Keep the
old take for both trims. A late success may finish after a newer
selection. Only the [film owner](../ring-0.md#r09) can accept it.

## 3. Correct the title and review the cover

The title occupies [444,492) in the recut. The second word changes
from NOTES to GUIDE. Delay just its entrance by two frames. Start a
second, independent edit for recipient r042 only after adopting the
revised common title. The producer supplies the [wave source](contracts-01.md#d10),
a fresh staging directory and `stage` from the direct control. The
[caption tokens](tools-authoring.md#caption-pagination) preserve spaces.

**With candidates.** Spread two roles evenly, then translate starts
into opacity keys. Keep caption pages independently timed. Use a 48-frame
wave twice for a monitor across the harbor shot. Only the monitor pauses.
The title background still uses the original wave.

```python
copy = {"heading": "FIELD", "descriptor": "GUIDE"}
starts = stagger(tuple(copy), start=0, spacing=8, entrance=8, finish_by=40)
opacity = entrance_keys(starts, duration=8, exit=(40, 46))
pages = caption_pages(words, break_before=("d",))
monitor = freeze_frame(loop(wave_source, cycles=2), span=(36, 42), at=36)
review = monitor.request(frames=[47, 48, 41])      # wave 47, 0, 36
order = (36, *range(36), *range(37, 48))
delivery = bake(wave_source, frames=order)
i, drawing = next(delivery)
staged = {i: stage(i, drawing)}                   # review this cover first
for i, drawing in delivery:
    staged[i] = stage(i, drawing)
background = tuple(staged[i] for i in range(48))
changed = select_deliveries(rows, previous=accepted)
```

**Without.** Choose exact starts. Explicit cues survive delaying only
the middle of three entrances. A fixed split works for this version
of the caption. A stable break ID also survives an earlier insertion.

```python
exit_keys = ((40, 1), (46, 0))
opacity = {"heading": ((0, 0), (8, 1), *exit_keys),
           "descriptor": ((8, 0), (16, 1), *exit_keys)}
pages = (words[:3], words[3:])
seek = (47, 48, 41)
assert all(0 <= i < 96 for i in seek)
review = wave_source.request(frames=[36 if 36 <= i < 42 else i % 48 for i in seek])
staged = {}
for i in order:
    drawing, = wave_source.request(frames=[i])
    staged[i] = stage(i, drawing)
background = tuple(staged[i] for i in range(48))
assert len({key for key, spec in rows}) == len(rows)
changed = tuple((k, spec) for k, spec in rows if k not in accepted or accepted[k] != spec)
```

An editor needs editable spelling, base opacity zero and independent
linear tracks. Keys alone deliver timing. The trial cannot author the
text handoff. At root 454 the descriptor changes from ½ to ¼ opacity.
At 487 both remain at ½. Moving the page break before token d leaves
caption frames [18,21) blank. The monitor's 96 frames start at Harbor
local zero, while the title starts at Harbor local 72.

**Interrupt the bake.** Fail on background index 37, root frame 481.
The cover and 0–35 are available. Withhold the candidate and keep the
previous output. A separate pass cannot silently import the old cover.
If one instead bakes a source on twos, output keys 36 and 37 must both
survive even when both ask for address 36. They are separate calls.

**Change the delivery.** A global template change invalidates all 100
descriptions in this control. Once the new baseline is available, reorder
the list and change only r042. Two people sharing a name must keep
distinct IDs. Selection can identify one changed row. It cannot prove
the recipient received a movie.

## Transfer beyond the film

**The map and the turning head.** Supply the [pose axes](tools-authoring.md#pose-grid)
and [triangle](tools-authoring.md#mesh-pin) from the two controls. Place
a folding map in the sign shot as a variant. Use the same pose
calculation for the map's two creases and a head's turn and pitch.
Keep the map beacon and the character blink independent.

```python
weights = pose_weights(columns, rows, at=(F(1, 2), F(1, 2)))
change = tuple(weights["right", "high"] * v for v in (8, -8))
correction = pin_offset(rest, posed, contact=(3, 6))
assert change == (2, -2) and correction == (-1.5, -2)
```

**Without.** On the original unit cell the upper-right weight is
½ × ½. The contact in the reference triangle uses weights ¼, ¼, ½.
Only the third vertex moves in this case.

```python
change = tuple(F(1, 2) * F(1, 2) * v for v in (8, -8))
correction = tuple(F(b - a, 2) for a, b in zip(rest["c"], posed["c"]))
```

Moving a new pose column from ¼ to ⅓ at fixed query (½, ½) changes the
upper-right weight from ⅙ to ⅛. Keep the artist's corrections and note
on reopening. Reapplying a contact correction must leave the file
unchanged. Neither numerical answer provides correspondence or a file
editor. Removing every target of a part can destroy proof it existed.
The [previous recovery attempt](evidence.md#what-disappears-with-the-last-target)
records that failure. A second artist's repair remains unverified.

**Two moments, 66 views each.** Compare the [quilt](reserve.md#h02)
with the delivery selector. Supply all pairs except (1, 11) and repeat
(1, 10). Count 132 and still refuse the second sheet. The first sheet
keeps its complete set. Borrowing its view 11 would use the wrong time. An
equivalent control counts by (moment, view) before packing. A diff of two
recipient manifests answers a different question. Do not expand the batch
selector into a general delivery engine.

## What ran

**Control evidence · 15 December 2026.** Python 3.13, the private
[`libnothing 0.0.0.dev1` trial](trial-01.md#what-ran) and the prebuilt
release Nothing CLI. All 21 before blocks ran with fixture or synthetic inputs. The
21 after blocks and this walkthrough are design sketches. Syntax checks
do not establish their behavior. No renderer, GPU, external application,
artist handoff or proposed SDK implementation was exercised in this pass.

- **Inspection observed.** Three scratch timelines used the V1 schedule
  above, a keyed rectangle with a child circle for the sign, and a simple
  30 fps NCF rectangle for the plate. The other drawings were stand-ins.
  The nested index began with `[0,6) V1 ../plate.nothing` and
  `[6,12) V1 ../plate.nothing in 2`, followed by a still to 114. The
  second placement had point markers at 4f and 7f. A fresh
  `nothing inspect PROJECT` read each copy. The table reports actual
  `duration` and projected `exactStart` values. The query examples
  use these placements. The proposed queries themselves did not run.

| Revision | Duration | Window | Harbor | Flag | Later point |
| --- | ---: | ---: | ---: | ---: | --- |
| Original | 504 | 270 | 384 | 278 | 281 |
| Shortened sign | 492 | 258 | 372 | 266 | 269 |
| Second use slipped to 1 | 492 | 258 | 372 | 267 | Absent from parent projection, still authored |

- **Data observed.** A numbered byte control retained the previous
  sample after its file and caller variable changed. A missing 1010
  and duplicate 1009 were detected together. A reordered batch selected
  only r042, then a changed common template selected 100. A direct wave
  loop failed on call 38 with 37 staged paths and the original 48 files
  byte-identical.
- **Other controls.** The role table identified B's offset after
  removal. A unique byte substitution prepared the Route Card copy
  without writing it. A fixed caption split changed its next word
  after an insertion. The direct hold selected frames 42, 36, 35,
  36, 36. Hand-entered sign keys were used for the shorter drawing.
  For a request order of 36, 0, 48 on a 48-frame source, the existing
  eager batch started no callbacks. Single requests started two before
  rejecting the final index.
- **Calculated or desk-reviewed.** The width shortfall, discrete
  picture IDs, opacity, pose weights and contact correction are
  expectations from the supplied values. The XML mask control built
  a tree only. The [earlier movie experiment](evidence.md#can-a-prepared-movie-answer-the-film)
  is independent evidence for the original placement order. It does
  not verify this new composite or a working independent matte.

[Return to the decisions for all 21 tools](rings.md#dispositions)
