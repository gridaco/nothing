# Tell it once, seek anywhere

Recorded performance · First attempt · [Design](../design.md) · [Jobs](../jobs.md)

Run the story once from the beginning. Keep what happened. Ask the
recording for any frame, even the last one first. Call the story twice
and get two independent takes. Place a take twice and Python runs once.
A change to the story costs another performance.

Assume `pip install libnothing` and `import nothing as n`. This is a
design sketch. All assessments are predictions. The proposed wheel
includes an NCF compiler, a renderer and a movie encoder. Text examples
use a supplied redistributable `Sans.ttf`. Examples share imports and
the recording setup below.

`record` calls an ordinary function with a pen and the supplied arguments.
The pen starts at frame zero. `at` moves to an absolute frame, never
backwards. `by` starts a linear change ending at the specified frame
and leaves the pen free to start another. Overlapping writes to one
property fail with both call sites. `set` records a step. Handles identify
earlier marks in this performance and expire on return. Inputs are copied
at each mark. The compiler collects changes by owner into indexed tracks
with holds across gaps. A failed call returns no take. Python side effects
remain the caller's responsibility.

The author runs trusted Python. Opening a delivery runs none. A take
lives in memory until explicitly written. Editable output requires
representable [NCF](../../../../ncf/spec/README.md) tracks. Unsupported
marks stop that export. The editor owns the film. `read` captures a
revision. `replace` returns a revised copy in memory. On an existing
film, `record()` compiles the written edits and sources into a take.
Indexing samples the chosen frame. Request pixels to rasterize.

## J01 Supply a chart

```python
import nothing as n

def record(story, *args, frames=1):
    return n.record(story, *args, size=(640, 360), fps=24,
                    frames=frames, font="Sans.ttf")

def chart(p):
    for x, name, count in [(120, "North", 12), (320, "East", 8),
                           (520, "West", 16)]:
        h = 10 * count
        p.rect(x - 40, 280 - h, 80, h, fill="#48BDBC")
        p.text(str(count), x, 264 - h)
        p.text(name, x, 318)

bars = record(chart)
bars[0].png("chart.png")
```

**Met** by a transparent still alone. Rectangles start at top left.
White 24 px text centers on the given baseline. Counts clear the
120, 80 and 160 px bars against the dark cut. No film setup.

## J02 Give the designer the chart

```python
bars.write("chart.nothing")
```

**Met** by nine sibling shapes and the [font binding](../../../format/spec/project-format.md#font-resolution)
and face written alongside. In an NCF editor the designer replaces East's
literal copy with Central, changes the second rectangle's fill and translates
one number's shape. Heights and neighboring marks are independent. Running
`chart` again would lose those edits. Keep the received drawing.

## J03 Request the cover first

```python
from math import sin, tau

def wave(p, curve):
    dots = [p.dot(20 + 40*i, 100, radius=6) for i in range(16)]
    for f in range(48):
        p.at(f)
        for i, dot in enumerate(dots):
            p.set(dot, y=100 + 40*curve(tau*(i/16 + f/48)))

loop = record(wave, sin, frames=48)
for f in [36, 0, 12, 36]:
    print(loop[f].centers[0])
loop[36].png("cover.png")
loop.movie("wave.mp4")
```

**Met** after 768 evaluations up front. The first y readings round to
60, 100, 140, 60. Dot five starts at 140. Loop the movie after frame
47. Pass another curve and record again for the next cover.

## J04 Delay the second entrance

```python
def title(p):
    a = p.text("FIELD", 220, 180, opacity=0)
    b = p.text("NOTES", 420, 180, opacity=0)
    p.by(8, a, opacity=1)
    p.at(6)
    p.by(14, b, opacity=1)
    p.at(40)
    p.by(46, (a, b), opacity=0)

record(title, frames=48).write("title.nothing")
```

**Met** with the editor placing the file at [0, 48) at 24 fps.
The second shape gets base opacity zero and [keys](../../../../ncf/spec/animation.md)
at 6, 14, 40, 46, freezing at zero. On reopening, change the first
two addresses to 8 and 16 and replace NOTES with GUIDE. At 10 the second
opacity falls from ½ to ¼ while FIELD stays solid. Both reach ½ at 43.
The placement supplies the tail.

## J05 Track and stamp

```python
def edge(p, end):
    box = p.rect(40, 80, 80, 40, fill="#216789")
    right = p.anchor(box, 1, 0.5)
    p.dot(right, radius=8)
    p.at(8)
    p.dot(p.measure(right), radius=3, fill="#EA5020")
    p.by(20, box, width=end - 40)

for x in (180, 220):
    record(edge, x, frames=24).movie(f"edge-{x}.mp4")
```

**Met** using a left-registered rectangle. The first dot compiles to an
[attachment](../../../../ncf/spec/attached-drawables.md). Measurement at
8 copies (120, 100) into an independent dot. At 14 the pointer moves
from 150 to 170 across takes and ends at 220 after revision. A seek
only reads. The script retains the relationship.

## J06 Change both uses

Recording a new route would discard comments. Give the assistant a
separate tool for recording edits against the received bytes.

```python
paint = "./shape/shape[@along]/fill/paint[2]/solid/@color"

def recolor(doc):
    c = doc.one(paint)
    if c.value not in ("#F9DE6680", "#F5B8FF80"):
        raise ValueError(c.value)
    return doc.replace(c, "#F5B8FF80")

recolor(n.read("route.nothing")).save()
```

**Met** assuming a shared writer lock. The reader locates one XML
attribute span. Save compares all original bytes under lock, reports a
stale path or atomically replaces the file with just that value spliced
in. Equal values skip writing. Review the intervening edit and rerun.
Both [uses](../../../examples/route-card/composition.timeline) at 30 and
60 sample 22/24 seconds. No timeline write. Uncoordinated writers racing
inside the lock remain a risk.

## J07 Change only the return

```python
cut = n.read("composition.timeline")
recolor(n.read("route.nothing")).write_new("return.nothing")
cut.replace(cut.row("V2", start=52).path, "return.nothing").save()
```

**Met** on the untouched copy. Only the path changes, retaining
`in 14`. A stale cut leaves an unreferenced file to inspect before
retrying. Frame 30 stays gold and 60 turns pink. Changing `308,211`
to `308,164` in the original moves only the first waypoint. Reopen
`return.nothing` to edit its independent geometry.

## J08 Repeat a delivery

```python
from collections import defaultdict

def deliver(rows, wanted, template, line, box, middle):
    rows = list(rows)
    positions = defaultdict(list)
    for i, (key, name) in enumerate(rows, 1):
        positions[key].append(i)
    bad = {k: v for k, v in positions.items() if len(v) > 1}
    if bad:
        raise ValueError(bad)
    reference = template.record()
    for key, name in rows:
        if key in wanted:
            take = template.replace(line, name).record()
            for f in (0, middle, len(take) - 1):
                a, b = reference[f].rgba(), take[f].rgba()
                changed = {xy for xy in a if a[xy] != b[xy]}
                if changed - (box if f == middle else set()):
                    raise ValueError((key, f))
            take.movie(key.encode().hex() + ".mp4")
```

**Met** given a frozen project read and the approved literal span.
Project recording resolves the cut against the substituted in-memory
source. The producer supplies the line frame and allowed pixel set.
`rgba()` renders a coordinate-to-color map, expensive for large pictures.
Compare opening and closing in full, the line frame outside that box
and the copy inside by eye. Retain the ID, name and hex filename
together for both namesakes. Supply all IDs then just the corrected
ID after reordering. Staged movies replace only requested outputs.
Duplicate rows fail before recording.

## J09 Let B keep its adjustment

```python
def stations(p, order, hidden, shifts, border):
    if missing := shifts.keys() - set(order):
        raise ValueError(missing)
    for i, key in enumerate(order):
        if key in hidden:
            continue
        x = 80 + 150*i
        p.rect(x - 50, 80, 100, 60, stroke=border, fill="#101820")
        p.text(key, x, 118 + shifts.get(key, 0))

record(stations, "XCAB", set(), {"B": -6}, "#F09010")
```

**Met** if the editor keeps shifts in a JSON file beside the script.
Reread it on every performance, starting with ABC. Hiding B skips its
marks. Reset deletes its entry. Permanent removal before reset reports B
before drawing. Discard or transfer that entry and rerun. Handles never
have to survive a reorder.

## J10 Add a view

```python
def point(corners, u, v):
    weights = ((1-u)*(1-v), u*(1-v), (1-u)*v, u*v)
    return tuple(sum(w*x for w, x in zip(weights, axis))
                 for axis in zip(*corners))

def perform(p, original, poses):
    shapes = {k: p.polygon(points) for k, points in original.items()}
    for f, (u, v, cells) in enumerate(poses):
        p.at(f)
        for part, shape in shapes.items():
            vertices = zip(*cells[part], strict=True)
            p.set(shape, points=[point(q, u, v) for q in vertices])
```

**Partial** for the head and map. Start with one polygon per part.
Before recording, enumerate all nine coordinate pairs per part and
report missing drawings by part and pair. For each pose, find the two
neighboring coordinates on each axis. Normalize within those intervals
to get `u,v`. Supply the four drawings per part from lower left through
upper right in row order. Add blink once afterwards or move the beacon
separately. A corner change of (+8, −8) contributes (+2, −2) halfway.

This is the hardest counterexample. Insert a column by sampling every
row at ¼. Even an exact performance can omit that view entirely. The
recipient cannot move it to ⅓ while retaining a corrected ear and an
artist's fringe edit and note. Likewise for route and shadow. The
[draft study](../sources.md#s09) suggests preserving the whole grid.
That requires shared editable drivers, cell ownership and a reader
that understands them. A reader of baked keys can play only the path.

## J11 Repair contact

```python
def correction(rest, lean, weights):
    return tuple(sum(w*(b-a) for w, a, b in zip(weights, start, end))
                 for start, end in zip(zip(*rest), zip(*lean)))

def repair(candidates):
    if len(candidates) != 1:
        raise ValueError("Identify the token ring triangle again")
    rest, lean = candidates[0]
    return correction(rest, lean, (1/4, 3/12, 6/12))
```

**Partial** given stable vertex correspondence. The second artist
selects matching rest and lean triangles in the saved drawing. For
this right triangle the second and third weights come directly from
(3, 6) divided by 12. The result (−1.5, −2) scales linearly from
zero through (−0.75, −1). The artist could replace two absolute lean
values on a dedicated enclosing translation with J06, preserving swing,
shadow and offsets. Repeating that replacement changes no bytes.
Without saved correspondence and a separate correction owner, the
recording cannot distinguish an intentional offset from a broken
contact. Report the token ring and request its triangle before writing.

## J12 Read through the trim

```python
shot = n.read("composition.timeline").record()
print(shot[0].degrees("bob"))
full = n.read("swing.nothing").record(frames=25, fps=24)
print([full[i].degrees("bob") for i in (4, 1, 24)])
```

**Partial** pending a [draft spring](../sources.md#s11) evaluator that
exposes numeric rotation. Assume a unique bob label on the rotating
owner. The cut maps frame 0 to source frame 24. Starting settled at
source zero, advance 240 steps per second through the lead-in and
retain each requested angle alongside its drawing transform. Expect
2.290°, then −4.346°, 28.648°, 2.290°.
Rerecord the entire source after changing the starting support. With
no impulse expect zero. Current Level 1 alone cannot read this spring.

## J13 Trace written exposures

```python
def uses(index, f, path=()):
    for row in index.enabled_pictures:
        if row.start <= f < row.end:
            t = f - row.start + row.offset
            via = path + ((index.path, row.track, row.start),)
            if row.child_index:
                yield from uses(row.child_index, t, via)
            elif row.target == motion and t == 36:
                yield via

master = n.read("composition.timeline", index_only=True)
motion = master.path.parent / "motion.nothing"
for f in range(252):
    for path in uses(master, f):
        print(f, path)
```

**Met** with an index-only read of [Mist Cuts](../../../examples/mist-cuts/README.md).
Resolve relative targets to compare with the root motion path. All clocks
match. Inserts through Passage gives 72 once, Passage alone 126 and
186, direct 234. Slipping gives Inserts 72 and 144, Passage 126 and
198, direct 234. No media, display or writes.

## J14 Accept an outside performance

```python
from pathlib import Path

def package(folder, slate):
    files = [folder / f"{i}.png" for i in range(1001, 1011)]
    if missing := [f for f in files if not f.is_file()]:
        raise FileNotFoundError(missing)
    n.pictures(files, fps=30).movie(slate)

package(Path("frames"), Path("shot.mp4"))
first = n.read("composition.timeline").record()
forward = [first[f].rgba() for f in range(12)]
film = n.read("composition.timeline").record()
for f in (11, 2, 6, 0, 5, 9, 2):
    print(f, film[f].rgba() == forward[f])
```

**Met** for a placeholder already referencing a movie. Decode all ten
images, encode at constant 30 fps starting at zero, verify ten successive
presentation times and atomically replace that movie. Missing 1006
leaves the prior delivery intact. Save the twelve forward pixel maps
as `forward` and reopen with Blender closed for the seeks. For local
frame `f` and film offset `i`, select `1001 + (f+i)*30//24`. This gives
1001, 1002, 1003, 1004, 1006, 1007 then 1003, 1004, 1006, 1007, 1008,
1009, independently of seek order. Timeline bytes stay fixed.

## J15 Keep an approved cut playable

```python
from shutil import copytree

def revision(base, dest, word, finished=None):
    copytree(base, dest)
    label = n.read(dest / "label.nothing")
    label.replace(label.one("./shape/text/text()"), word).save()
    if finished:
        package(finished, dest / "shot.mp4")
    return n.read(dest / "composition.timeline").record()

def export(job, ledger, target):
    if ledger[job].status != "approved":
        raise ValueError(f"Unavailable delivery {job}")
    n.read(ledger[job].folder / "composition.timeline").record().movie(target)

west = revision(Path("A"), Path("west"), "WEST")
checks = revision(Path("west"), Path("C"), "WEST", Path("checks"))
```

**Met** with an external operator and storage for complete copies.
The editor places J04, J14 and the end card consecutively on V1 and
a separate label on V2 at [54, 60). Export A with stripes and EAST.
Keep its whole directory immutable. Copy A with WEST and no new frames.
The producer logs each render start and picture by request ID. Compare
logs across this revision for zero starts. Frames 50 and 54 both use
1003, with WEST only at 54.

At submission the operator copies each self-contained Blender project,
including texture bytes, into its own job folder. Run B and C there.
Workers only deliver numbered folders. After success the operator
packages the checked walls into the WEST copy, reopens it without
Blender and reviews 47/48, 53/54 and 59/60. Mark C approved in the
ledger alongside A. Atomically replace a local text file naming the
active directory. Late dots never switch it.
Open A directly to repeat its export. Mark a cancelled job unavailable
in the operator's ledger and refuse explicit exports by that ID even
if pictures arrive. C stays active. The recorder supplies neither
job supervision nor approval history.
