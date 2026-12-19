# Ask the running film

First attempt for [J01–J15 r1](../jobs.md) under the [design doctrine](../design.md).
All verdicts are design inferences. The Python and host operations are proposals.

## Mental model

An animator pauses halfway through a shot. Join their session, try a change
and ask for the picture and the number behind it. They can keep working.
If they edit while you experiment, your preview can still answer questions
about its original revision. It can no longer replace their work.

Assume `pip install libnothing` supplies a matching native process, fonts
cleared for redistribution and a movie encoder on supported machines.
Even one still pays for startup. Each example uses this prelude.

```python
import nothing as n
h = n.start()
```

Alternatively `h = n.join(ticket)` connects to a tab the editor explicitly
shares. Use `s = h.current` to see unsaved changes there. Only the operator
runs Python. Opening artwork never executes it.

The host owns tabs, undo, evaluation and pixels. Each ordinary change takes
effect immediately. A preview batches changes into one undo step on
`keep()`. Closing or disconnecting drops an unaccepted preview. Other
participants see accepted edits before `save()` writes them. Reopening from disk
loses undo and unsaved work. Running an insertion twice adds twice,
or fails on a duplicate name. Named shapes carry opaque, unique NCF
attributes. Ambiguous lookups require a file or placement. An unnamed
selection expires on a structural change.

`at(f)` pins an answer to one revision and frame without moving playback.
Numbers cross to Python immediately. Pictures stay native until read back.
Interactive loops pay for each query. Exports pin their starting revision.
The snippets use fresh tabs and reusable Python functions defined above.
Assume white fills unless specified. Jobs with supplied artwork use copies.
For J10–J12 assume a host built for [motion draft #197](../sources.md),
plus the proposed inspectors below. Ordinary readers cannot be counted on
to evaluate those scenes. No new syntax is needed for the earlier jobs.

## J01 Supply a chart for tomorrow's cut

```python
def chart():
    s = h.drawing(640, 360)
    for x, region, count in [(120, "North", 12), (320, "East", 8),
                             (520, "West", 16)]:
        height = 10 * count
        s.rect(region, 96, height, at=(x, 280), anchor=(.5, 1),
               fill="#55E0B8FF")
        s.text(region + "-value", str(count), at=(x, 266-height))
        s.text(region + "-label", region, at=(x, 318))
    return s

chart().at(0).png("bars.png")
```

**Met** with a transparent canvas, bottom registration and centered white
24 px type on the indicated baselines. A plotting library could deliver
this alone. The scratch tab needs no project.

## J02 Hand the same chart to a designer

```python
chart().save("art/bars.nothing", bundle_fonts=True)
s = h.open("art/bars.nothing")
s["East-label"].text = "Central"
s["East"].fill = "#F5B8FFFF"
s["East-value"].move(4, 0)
s.save()
```

**Met** by shipping `art/` including the font and
[manifest](../../../format/spec/project-format.md#font-resolution).
Three sibling shapes per region leave the data behind. Labels survive
copy changes as selection names. A second designer can pick the shapes
visually in a compatible editor.

## J03 Draw one instant of a moving wave

```python
from math import sin, tau
s = h.drawing(640, 200)
def show(f, wave=sin):
    with s.preview() as p:
        for i in range(16):
            y = 100 + 40 * wave(tau * (i/16 + f/48))
            p.circle(str(i), 6, at=(20 + 40*i, y))
        p.at(0).png(f"wave-{f:02}.png")

for f in (36, 0, 12, 36, *range(48)):
    show(f)
```

**Met** for a 24 fps image sequence. Each preview starts blank. File
writes survive its disposal. Replace the function for another cover.
There is no frame 48 or dependence on the last request.

## J04 Delay one beat of an editable title

```python
s = h.film(640, 360, fps=24)
t = s.place_drawing("title.nothing", "V1", 0, 48)
for word, x, start in [("FIELD", 230, 0), ("NOTES", 410, 6)]:
    w = t.text(word, word, at=(x, 180), opacity=0)
    w.linear("opacity", {start: 0, start+8: 1, 40: 1, 46: 0})
s.save("titles/", bundle_fonts=True)

s = h.open("titles/")
with s.preview() as p:
    w = p["NOTES"]
    w.text = "GUIDE"
    w.shift_keys("opacity", frames=[6, 14], by=2)
    for f in (10, 43):
        print(s.at(f).opacity("NOTES"), p.at(f).opacity("NOTES"))
    p.keep()
s.save()
```

**Met** with a [48-frame cut](../../../../timeline/spec/README.md#rows)
and separate linear tracks freezing their final
values. The pairs are (.5, .25) and (.5, .5). Moving selected keys together
rejects collisions before changing either one. In a shared tab the editor
can scrub the original alongside `p` before acceptance. If another edit
wins, `keep()` raises `Conflict` with the changed keys. Check those against
the new timing before opening another preview.

## J05 Keep a pointer moving and a pin still

```python
s = h.drawing(320, 200, fps=24)
b = s.rect("box", 80, 50, at=(40, 100), anchor=(0, .5))
b.linear("width", {8: 80, 20: 140})
b.at_bounds(1, .5).polygon("pointer", [(0, 0), (15, -7), (15, 7)])
s.circle("pin", 3, at=s.at(8).origin("pointer"), fill="#FF7040FF")
print(s.at(14).origin("pointer"))
b.key("width", 20, 180)
s.movie("edge.mp4", frames=range(24))
s.save("edge.nothing")
```

**Met** by [nesting the pointer](../../../../ncf/spec/attached-drawables.md).
The pin receives a measured pair in scene coordinates. Its x stays 120
as the pointer's frame-14 x changes from 150 to 170. The attachment survives reopening.

For a live check, leave the following running in the attached interpreter
while the designer drags the width key. Each reading belongs to the
displayed revision, including a provisional drag. Slow clients can miss
intermediate pictures. A requested `at(14)` still returns exactly frame 14.

```python
for view in s.displayed():
    print(view.frame, view.origin("pointer"), view.origin("pin"))
```

## J06 Recolor both appearances of one arrow

```python
def recolor(route):
    paint = route.one("shape[along] > fill").paints[1]
    if paint.color not in ("#F9DE6680", "#F5B8FF80"):
        raise ValueError(paint.color)
    paint.color = "#F5B8FF80"

s = h.open("Route Card/")
recolor(s.file("route.nothing"))
try:
    s.save()
except n.Conflict as e:
    print(e.path, e.diff)
```

**Met** for a changed file at save. Inspect the [route](../../../examples/route-card/route.nothing)
to find the `along` child. The selector requires exactly one matching fill.
The host checks original bytes under a cooperating writer lock,
[patches the upper solid's value](../../../../ncf/spec/README.md#source-preserving-editing) and
skips equal writes. Review the conflict and rerun from a new open. A writer
ignoring the lock during replacement remains a race. Both placements read
the same paint at 30 and 60. The index stays clean.

## J07 Recolor only the return trip

```python
s = h.open("Route Card/")
with s.preview() as p:
    recolor(p.row("V2", start=52).copy_source("return.nothing"))
    p.keep()
s.save()
s = h.open("Route Card/")
s.file("route.nothing").one("polyline").point(2, (308, 164))
s.save()
```

**Met** by copying the drawing beside its source and retargeting just the
path token. Save creates the copy exclusively before publishing the index.
A stale index may leave an unused file. Frame 30 follows the moved point,
60 retains the old geometry. Edit `return.nothing` directly next time.

## J08 Deliver a hundred personalized videos

```python
def deliver(rows, only=None):
    ids = {}
    for i, (key, name) in enumerate(rows, 1):
        if key in ids:
            raise ValueError(key, ids[key], i)
        ids[key] = i
    s = h.open("approved/")
    for key, name in rows:
        if only is not None and key != only:
            continue
        with s.preview() as p:
            p["line"].text = name
            seen = False
            for f in range(s.length):
                a, b = s.at(f), p.at(f)
                if not b.ink("line").empty:
                    seen = True
                    if b.text("line") != name:
                        raise ValueError(key, name, f)
                if not b.difference(a).inside(a.ink("line") | b.ink("line")):
                    raise ValueError(key, f)
            if not seen:
                raise ValueError(key, "invisible line")
            p.movie(key.encode().hex() + ".mp4")
```

**Met** for the supplied table of short string IDs. Native pixel differences
must fit the union of both rendered line masks before encoding. The line
must carry the row's name whenever visible. Distinct IDs survive namesakes.
Pass the corrected full list and `only` to replace one movie. Comparing every
frame before export adds two full picture passes unless cached.

## J09 Keep a local adjustment through a rebuild

```python
s = h.drawing(640, 120)
def rebuild(order, border):
    with s.preview() as p:
        dy = {t.name: t.y - 68 for t in p.texts() if t.y != 68}
        if missing := dy.keys() - set(order):
            raise ValueError(missing, dy)
        p.clear()
        for i, key in enumerate(order):
            x = 80 + i*150
            p.rect(key+"-rim", 110, 80, at=(x, 60),
                   fill="#101820FF", stroke=border)
            p.text(key, key, at=(x, 68 + dy.get(key, 0)))
        p.keep()

rebuild("ABC", "#FFFFFFFF")
s["B"].move(0, -6)
rebuild("XCAB", "#55E0B8FF")
s.save("badges.nothing", bundle_fonts=True)
with s.preview() as p:
    p["B"].opacity = p["B-rim"].opacity = 0
    p.at(0).png("without-b.png")
```

**Met** for a fixed baseline. Read each label's translated baseline
from the live row, including saved moves after reopening. Closing the shot
preview restores B. Removing B before reset stops the rebuild. Move B back
to 68 to discard, or transfer the reported delta first.

## J10 Add a view to a turning head

```python
head = h.open("head.nothing")
paper = h.open("map.nothing")
face = head.views("turn", "pitch", ["face", "ear", "fringe", "back"])
fold = paper.views("a", "b", ["paper", "route", "shadow"])
for views in (face, fold):
    views.require_square([-1, 0, 1])
face[1, 1]["face"].move_point("cheek", 8, -8)
for views in (face, fold):
    views.insert_column(.25)
head.save()
paper.save()
```

**Partial** under the [motion draft](../sources.md#s09), with the artist
identifying the named parts and cheek point. Preflight both files before
editing. A missing combination stops the script with its part and coordinates.
The host would interpolate corresponding control points across each row,
excluding blink and beacon. Before insertion the corner weight is .25 at
(.5, .5), hence (+2, −2) even while blinking. Sampling the old bilinear
surface at the new knots leaves each subdivided patch unchanged.
Save both scenes, let artists correct ear, fringe, route and shadow and
write notes. To move the column after reopening, the host needs evidence
of common membership so it can patch only participating axis addresses
and compare poses at old and new coordinates. Equal turn values alone
could also select body motion. This draft needs the next artist to reconstruct
the selection. It lacks durable grouping and a verified way to preserve the
other artist's notes through that move.

## J11 Repair a dangling token after a redraw

```python
s = h.open("zip.nothing")
tri = s.contact("zipper").unique_triangle()
correction = {}
for lean in (0, .5, 1):
    a, b, c = tri.vertices(lean=lean)
    correction[lean] = (a + b + 2*c)/4 - n.vec(3, 6)
print(correction)
```

**Partial** given [corresponding vertices](../sources.md#s10). The proposed
inspector tests the marked rest contact against the fabric's triangles.
Require one containing triangle with corresponding corners in the lean pose.
Otherwise identify the zipper and request reselection before any write.
For this stationary follower the deltas are (0, 0), (−.75, −1) and
(−1.5, −2). An artist could assign these as absolute translations to a
dedicated parent of swing and shadow, skipping equal values on repeat.
The received file may lack both that parent and a surviving rest mark.
Inferring them from the current picture could double the correction.

## J12 Inspect the swing inside a trimmed shot

```python
print(h.open("cut/").at(0).degrees("bob"))
s = h.open("cut/bob.nothing")
for f in (4, 1, 24):
    print(s.at(f).degrees("bob"))
s["support"].key("x", 0, 24)
print(s.at(24).degrees("bob"))
```

**Met** conditional on a [draft spring evaluator](../sources.md#s11) exposing
its actual rendered rotation. Resolve source frame 24, start settled at
source zero and replay ten steps per frame. Cache checkpoints by source
revision, including parent motion. Here the support has a held key at zero
followed by the step at one. Expect +2.290°, −4.346°, +28.648°,
+2.290°, then zero. A current reader without springs cannot answer.

## J13 Find every cut that shows a drawing

```python
for root in ("mist/", "slipped/"):
    s = h.index(root)
    for f in range(s.length):
        for use in s.at(f).picture_rows():
            if use.path == "motion.nothing" and use.source_frame == 36:
                print(f, use.route)
```

**Met** with a read-only timing walk. For each active half-open picture
row, append its file and row to the route, subtract start, add in-point
and descend. Resolve paths from each owner. No footage or display needed.
Frames 72, 126, 186 and 234 become 72, 126, 144, 198 and 234.

## J14 Replace a slate with two cuts of a Blender render

```python
from pathlib import Path
def package(folder):
    files = [Path(folder)/f"{i}.png" for i in range(1001, 1011)]
    if missing := [f for f in files if not f.is_file()]:
        raise FileNotFoundError(missing)
    return h.encode(files, fps=30)

s = h.open("slate/")
s.replace_media("plate.mp4", package("render/"))
s.save()
s = h.open("slate/")
forward = [s.at(f) for f in range(12)]
print([v.picture_number("plate.mp4") + 1001 for v in forward])
for f in (11, 2, 6, 0, 5, 9, 2):
    assert s.at(f).difference(forward[f]).empty
```

**Met** for a movie placeholder. Validate sizes, decodability and ten
presentation times starting at zero before atomically replacing only the
movie. Missing 1006 leaves the old delivery. Select picture
`1001 + (local_frame + in_point)*30//24` using actual presentation times.
Compare decoded frames against forward playback with Blender closed.

## J15 Finish a film while a replacement is in flight

```python
s = h.open("film/")
before = producer.starts()
s.replace_media("plate.mp4", package("A/"))
s.save()
s.archive("original/")
s.movie("A.mp4")
s["station"].text = "WEST"
s.save()
s.movie("revision.mp4")
assert producer.starts() == before
B = producer.start("dots")
C = producer.start("checks")
s.replace_media("plate.mp4", package(C.wait()))
s.save()
B.wait()
h.open("original/").movie("repeat.mp4")
D = producer.start("next")
D.cancel()
final = h.open("film/")
for f in (47, 48, 53, 54, 59, 60):
    final.at(f).png(f"review-{f}.png")
```

**Met** assuming a separate production operator. Start with the specified
editable cuts and EAST on V2 only during [54, 60). Archive copies all
relative inputs, including fonts and stripes, independently of later writes.
Frames 50 and 54 share picture 1003, with WEST only on 54. The producer is
an external launcher with a per-shot process log. A is already delivered
and the artist retains its Blender folder. On each explicit start the launcher
copies the closed Blender project and current texture into a fresh directory, logs
the input hashes and process start, then renders ten numbered PNGs there.
The artist changes the texture at the same path before each request.
The start call returns only after copying. The supplied names identify
requests. A job's wait returns only its own completed folder. The label
revision adds zero starts. Only the director imports C. B can
finish safely. Cancellation marks D unavailable before terminating its
process. Asking for `D.wait()` raises even if pictures remain. Reopen the
ordinary film without Blender to inspect 47/48, 53/54 and 59/60.

## Hardest counterexample

J10 exposes the cost of trusting a live answer. While both artists are
connected, the host can remember exactly which views they meant. After
handoff two plausible selections can give identical pictures and disagree
about the next edit. More accurate sampling cannot resolve that choice.
