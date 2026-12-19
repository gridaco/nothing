# Keep hold of the drawing

[Design brief](../design.md) · [Jobs J01–J15, r1](../jobs.md)

**Prediction.** Hand two functions the same rectangle and the second
sees the first one's edits. Call the constructor twice and you get two
rectangles. Move one among its siblings and every reference follows it.
Detach it and a dependent read fails with the broken reference chain.

This is a design sketch. Every assessment predicts an outcome under
the proposed API. None reports an SDK run.

Assume `pip install libnothing` and `import nothing as n`. The script
owns ordinary mutable objects, including one source per resolved path
within a film. Opening afresh creates new objects. A field like
`word.opacity` is itself an object. Edit its base or keys, or ask a
sample for its value. Samples freeze one revision. Rendering uses a
proposed binding to the [native painter](../../../spec/render-requests.md)
and needs its device and codecs. Reading sources works offline.

Only the author runs Python. Sampling evaluates bound functions once
per requested field per sample, following reads and rejecting cycles
or scene mutation. The author must keep other inputs fixed. Pictures
can use these answers. Saving editable [NCF](../../../../ncf/spec/README.md)
rejects Python bindings and names their owners. Keys and attachments
travel. Reopening never executes the script.

## J01 Supply a chart

**Met** with a regular face supplied by the researcher.
Text defaults to white, 24 units, centered on the given baseline.

```python
def chart():
    s = n.Scene(640, 360, font="Caption.ttf")
    for x, name, count in [(120, "North", 12), (320, "East", 8),
                           (520, "West", 16)]:
        h = count * 10
        s.box(x - 40, 280 - h, 80, h, fill="#47C9CDFF")
        s.text(name, x, 320)
        s.text(str(count), x, 264 - h)
    return s

chart().at(0).png("bars.png")
```

Boxes start at the top left. Heights are 120, 80 and 160.
Inspect white counts over `#101820` and deliver only the transparent PNG.

## J02 Hand over the chart

**Met** when the author bundles the drawing, redistributable face and
[font bindings](../../../format/spec/project-format.md) together.
The designer opens that folder's drawing with the SDK.

```python
chart().bundle("handoff/bars.nothing")
s = n.open("handoff/bars.nothing")
bar, label, count = s.children[3:6]
label.copy.base = "Central"
bar.fill[0].color.base = "#FF9250FF"
count.x.base += 8
s.save()
```

The designer discovers those three shapes by inspecting drawing order.
Reordering before selection could invalidate this recipe. The references
stay valid after selection. The data connection ends at export.

## J03 Draw an instant

**Met** by binding all sixteen centers once. Capture the loop index in
each function. Replace the sine and rerun for a new cover.

```python
from math import sin, tau

s = n.Scene(640, 200, fps=24)
for i in range(16):
    dot = s.circle(20 + 40*i, 100, 6, fill="#FFCC00FF")
    dot.y.bind(lambda t, i=i: 100 + 40*sin(tau*(i/16 + t.frame/48)))
for f in (36, 0, 12, 36):
    s.at(f).png(f"cover-{f}.png")
s.movie("wave.mp4", frames=range(48))
```

The first center visits 60, 100, 140, 60. Dot five starts at 140.
Loop the movie after frame 47. No previous frame participates.

## J04 Delay one entrance

**Met** with linear tracks that freeze at the last key. Place the saved
title on V1 for [0, 48) at 24 fps. The receiving editor reopens
the scene and moves two keys together.

```python
s = n.Scene(640, 360, fps=24, font="Caption.ttf")
for copy, x, start in [("FIELD", 230, 0), ("NOTES", 410, 6)]:
    word = s.text(copy, x, 180, opacity=0)
    word.opacity.linear({start: 0, start+8: 1, 40: 1, 46: 0})
s.bundle("film/title.nothing")

s = n.open("film/title.nothing")
field, second = s.children
print(s.at(10)[second.opacity])  # 0.5
second.opacity.move({6: 8, 14: 16})
second.copy.base = "GUIDE"
print(s.at(10)[second.opacity])  # 0.25
s.save()
```

FIELD stays solid at 10. Both read 0.5 at 43. The cut is untouched.

## J05 Follow and measure

**Met** using a [bounds attachment](../../../../ncf/spec/attached-drawables.md)
on a left-registered rectangle. Stamp the measured scene position.

```python
s = n.Scene(320, 160, fps=24)
box = s.box(40, 60, 80, 40, fill="#308898FF")
box.width.linear({8: 80, 20: 140})
tip = box.polygon([(0, 0), (14, -6), (14, 6)],
                  uv=(1, .5), fill="#FFFFFFFF")
pin = s.circle(*s.at(8)[tip.origin], 3, fill="#FF9933FF")
before = s.at(14)
box.width.keys[20].value = 180
for moment in (before, s.at(14), s.at(20), s.at(8)):
    print(moment[tip.origin], moment[pin.origin])
s.movie("guide.mp4", frames=range(24))
```

Pointer x reads 150, 170, 220, 120. The pin keeps (120, 80).
Further edits change the box alone. Seeking writes nothing.

## J06 Change both arrows

**Met** with coordinated writers. Inspect the two attachments in
[Route Card](../../../examples/route-card/route.nothing) in a copy.

```python
def tint(route):
    line, = route.children
    waypoint, arrow = line.children
    upper = arrow.fill[1].color
    if upper.base not in ("#F9DE6680", "#F5B8FF80"):
        raise ValueError(upper.location)
    upper.base = "#F5B8FF80"

film = n.open("route-card")
out, back = film.track("V2")
assert out.source is back.source
tint(out.source)
try:
    out.source.save()
except n.Conflict as error:
    print(error.path, error.changed_ranges)
    raise
```

Both 30 and 60 sample 22/24 seconds. The reader keeps original bytes
and token spans. Save locks the file's stable sibling lock, compares
current bytes to the opened revision, patches only changed spans,
reparses and atomically replaces. Equal values write nothing. Review
the conflict, reopen, reidentify the paint and retry deliberately.
An outside writer bypassing the lock can race the final replacement.

## J07 Separate the return

**Met** starting again on untouched files. Fork the source tree including
its syntax. Publish the independent sibling first.

```python
film = n.open("route-card")
out, back = film.track("V2")
other = back.source.clone()
tint(other)
other.create("route-card/return.nothing")
back.source = other
film.save()
out.source.children[0].points[2].base = (308, 164)
out.source.save()
```

Only the second path changes in the index. Creation refuses collisions.
A stale index leaves an unused file to inspect. Reopen and compare
30 and 60 for different colors and waypoints. Both drawings remain editable.

## J08 Deliver by ID

**Met** when the producer selects the approved line and its exclusive
screen rectangle once. Load CSV records into a list of string pairs. Pass either
all IDs or the corrected ID in `wanted`.

```python
def deliver(rows, wanted, region):
    positions = {}
    for line, (key, name) in enumerate(rows, 2):
        positions.setdefault(key, []).append(line)
    bad = {k: v for k, v in positions.items() if not k or len(v) > 1}
    if bad:
        raise ValueError(bad)
    template = n.open("approved")
    for key, name in rows:
        if key not in wanted:
            continue
        cut = template.clone()
        cut.find_text("RECIPIENT").copy.base = name
        with n.Movie(f"out/{key.encode().hex()}.mp4", fps=cut.fps) as movie:
            for f in range(cut.length):
                a, b = template.at(f).pixels(), cut.at(f).pixels()
                if any((x, y) not in region(f) for x, y in a.diff(b)):
                    raise ValueError(key, f)
                movie.append(b)
```

The selector requires one exact match. Clone copies mutable sources
once each. Diff yields every changed pixel before encoding. Use empty
regions outside the line's exposure and inspect a contact sheet for fit.
The writer renames a temporary movie only on success. This costs two
renders per frame. Hex filenames separate namesakes and survive reorder.

## J09 Preserve a nudge

**Met** using stable IDs. Python references expire on rebuild. The editor
owns a JSON map of relative offsets by station ID. Save `{"B": -6}`
before rebuilding.

```python
def badges(order, offsets, hidden, border):
    if lost := offsets.keys() - set(order):
        raise ValueError("Reassign or discard", lost)
    s = n.Scene(640, 120, font="Caption.ttf")
    for i, key in enumerate(order):
        if key in hidden:
            continue
        x = 80 + i*160
        s.box(x-50, 15, 100, 90, stroke=(3, border))
        s.text(key, x, 68 + offsets.get(key, 0))
    return s
```

Use `ABC` then `XCAB` with the revised border. Hide B by passing
`{"B"}`, restore with an empty set. Delete its JSON entry to reset.
Removing B first stops the build before output.

## J10 Add and move a view

**Partial** because the rig survives only in memory. Each part owns a
dictionary of corresponding NumPy point arrays keyed by turn and pitch.
Within each neighboring cell use the following weights in normalized
coordinates. The rigger supplies `required` and the cheek point index.

```python
def blend(a, b, c, d, u, v):
    return (1-v)*((1-u)*a + u*b) + v*((1-u)*c + u*d)

for name in required:
    part = parts[name]
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            if (x, y) not in part:
                raise ValueError(name, x, y)
parts["face"][1, 1][cheek] += (8, -8)
for part in parts.values():
    for y in (-1, 0, 1):
        part[.25, y] = .75*part[0, y] + .25*part[1, y]
```

Validate all required parts, correspondence and cells before applying
even the cheek edit to a working copy. At halfway the corner contributes
(2, −2). Apply blink once after interpolation. Splitting each linear
span preserves motion. Moving the stop to ⅓ keeps the corrected drawing
itself unchanged. Compare it at its old and new addresses.
Keep the corrected objects and notes together. Compare ear and fringe
arrays before and after. Repeat for paper, route and shadow, excluding
the beacon.

**Hardest counterexample.** Another artist has only the saved scene.
Python loses the dictionaries, corrections and column identity on exit.
The [motion study](../sources.md#s09) uses a draft. A durable axis,
part and sample correspondence plus reader support for editing and
evaluating it remain missing. An older reader can show a separate
static export. Rebuilding from the earlier script loses the artist's work.

## J11 Reattach the token

**Partial** pending durable contact identity. Have the artist identify
a unique rest triangle and its matching lean vertices in common
coordinates. Reject ambiguity, missing
points or a singular triangle before touching the ring.

```python
import numpy as np

def correction(rest, lean):
    system = np.vstack([rest.T, np.ones(3)])
    if np.linalg.matrix_rank(system) < 3:
        raise ValueError("Identify zipper contact again")
    weights = np.linalg.solve(system, [3, 6, 1])
    return weights @ (lean - rest)
```

Weights (¼, ¼, ½) give (−1.5, −2), half that at half lean.
Replace the absolute correction on a dedicated parent of ring and
shadow. Preserve child swing and offsets. Equal replacement skips
writeback. This assumes identifiable corresponding vertices, an isolated
correction field and a persisted lean driver. The proposal cannot recover
those from arbitrary artwork or guarantee a second byte-identical repair.

## J12 Inspect the trimmed bob

**Blocked** on evaluated spring access. A proposed read would follow
the placement to the scene, locate the bob by an artist-supplied name
and query evaluated rotation on the source clock.

```python
shot, = n.open("trimmed").track("V1")
s = shot.source
bob = s.named("bob")
for f in (shot.in_point, 4, 1, 24):
    print(s.at(f)[bob.rotation])
```

Here both clocks run at 24. The [draft spring](../sources.md#s11)
needs a numeric evaluator shared with playback. Replay from settled
source zero at 240 steps per second for every cold query. Expect
2.290°, −4.346°, 28.648°, 2.290°. A constant support gives zero on
a fresh evaluation. Neither the source inspector nor that draft
dynamics contract is available through the proposed ordinary keys.

## J13 Trace nested uses

**Met** using indexes only. Resolve paths relative to each index and
stop at media leaves. Each placement carries its containing file and row.

```python
def find(index, f, target, path=()):
    for row in index.pictures:
        if row.enabled and row.start <= f < row.end:
            local = f - row.start + row.in_point
            route = path + (row.location,)
            if row.nested:
                yield from find(row.source, local, target, route)
            elif row.path == target and local == 36:
                yield route

cut = n.open("mist-cuts", indexes_only=True)
for f in range(cut.length):
    for path in find(cut, f, cut.folder / "motion.nothing"):
        print(f, path)
```

The [matching clocks](../../../../timeline/spec/README.md#in-point)
give 72 via both children, 126 and 186 via Passage alone, 234 directly.
Reopen the slipped copy for 72, 126, 144, 198, 234. No saves or decoding.

## J14 Replace the slate

**Met** for a movie placeholder. The artist supplies ten film-sized
PNGs. The operator uses FFmpeg and a fresh staging folder beside the film.

```python
from pathlib import Path
from subprocess import run
from fractions import Fraction
import json

files = [Path(f"plates/{i}.png") for i in range(1001, 1011)]
if missing := [p for p in files if not p.is_file()]:
    raise FileNotFoundError(missing)
temp = Path("stage/slate.mp4")
run(["ffmpeg", "-n", "-xerror", "-framerate", "30", "-start_number",
     "1001", "-i", "plates/%04d.png", "-frames:v", "10", "-c:v",
     "libx264", "-vf", "scale=out_color_matrix=bt709:out_range=tv",
     "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries",
     "bt709", "-color_trc", "bt709", "-color_range", "tv", str(temp)], check=True)
probe = run(["ffprobe", "-v", "error", "-select_streams", "v:0",
             "-show_frames", "-show_streams", "-of", "json", str(temp)],
            capture_output=True, check=True)
data = json.loads(probe.stdout)
clock = Fraction(data["streams"][0]["time_base"])
frames = data["frames"]
if len(frames) != 10 or any(
    (p["width"], p["height"]) != film_size or p["pts"] * clock != Fraction(i, 30)
    for i, p in enumerate(frames)
):
    raise ValueError(temp)
temp.replace("film/slate.mp4")
```

Read `film_size` from the index. Assume full-range RGB plates prepared
with Rec.709 transfer and primaries. Check native admission in staging
before the final replace. Reject mismatched decoded frames or timestamps.
Missing 1006 stops before encoding.
Keep the index unchanged.
Reopen offline and compare the twelve numbered pictures with
`1001 + (local * 30) // 24` for local frames 0–5 and 2–7. Repeat
11, 2, 6, 0, 5, 9, 2 against the forward pictures.

## J15 Keep the approved version playable

**Met** with a separate producer and one operator approving releases.
Give the editor an ordinary folder with J04's title,
J14's movie and separate end and label drawings. Build the index once.

```python
film = n.Film(640, 360, fps=24)
film.place("V1", 0, 48, "title.nothing")
film.place("V1", 48, 54, "slate.mp4")
film.place("V1", 54, 60, "slate.mp4", in_point=2)
film.place("V2", 54, 60, "station.nothing")
film.place("V1", 60, 72, "end.nothing")
film.create("active/composition.timeline")

from pathlib import Path
from shutil import copytree

copytree("active", "archive/A")
n.open("archive/A").movie("A.mp4")
launches = Path("producer/starts.log")
before = launches.read_bytes()
label = n.open("active/station.nothing")
label.find_text("EAST").copy.base = "WEST"
label.save()
n.open("active").movie("west.mp4")
assert launches.read_bytes() == before
```

Archive A's striped producer files separately. Keep a film-specific
append-only log of every Blender launch including A. Frames 50 and 54
share 1003. Only 54 shows WEST. The log should show zero new launches.
Repeat A from its archive independently.

The operator issues unique request directories. Before each Blender
launch, copy the self-contained producer folder there, including
same-path texture bytes. Log the request, texture digest and process
start. Launch B with dots, then C with checks. Each worker renders
1001–1010 in its own copy and stages a validated movie using J14.
Only the operator can move a completed result into `ready/<request>.mp4`.
Workers never write the live film.

```python
from shutil import copyfile

def required(request):
    path = Path("ready") / f"{request}.mp4"
    if not path.is_file():
        raise FileNotFoundError("Unavailable delivery", request)
    return path

def approve(request):
    temp = Path("active/next.mp4")
    copyfile(required(request), temp)
    temp.replace("active/slate.mp4")

def deliver_version(request, destination, output):
    plate = required(request)
    folder = Path(copytree("active", destination))
    copyfile(plate, folder / "slate.mp4")
    n.open(folder).movie(output)

approve("C")
```

Reopen without Blender and inspect 47/48, 53/54 and 59/60. B finishing
last only adds a candidate. For D, stop and join the worker halfway
and withhold the ready file. A delivery naming D fails before copying
anything. C stays live. The cost is full directory copies, immutable
finished movies, explicit bookkeeping and serial approvals.
