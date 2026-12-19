# Requests · The program supplies a result

[Design doctrine](../design.md) · [Jobs r1](../jobs.md) · First attempt

Imagine plugging a Python program into a slot on the timeline. The program
announces what it can supply. The host asks for a result, possibly for
many instants at once. The author can also make the request in a notebook.
Each answer is disposable until the caller accepts it.

This proposed `import nothing as n` is a small Python protocol with a
local caller. A host can run an explicitly enabled producer in a worker.
A worker is no security boundary. The host supplies pinned inputs, exact
local times in seconds, desired output and a private scratch directory.
It receives timestamped pictures, an asset bundle or a data answer.
The host validates completeness before accepting a delivery. A film opens
on its accepted assets with the producer absent.

This is deliberately attractive to people who already have a drawing tool.
It makes no assumption about Python representing a scene. Each verdict
describes a proposed path only.

## J01 One image, no clock

```python
import nothing as n
from PIL import Image, ImageDraw

def chart(q):
    im = Image.new("RGBA", (640, 360))
    draw = ImageDraw.Draw(im)
    for i, (name, count) in enumerate(q.inputs["rows"]):
        x, y = 70 + 180*i, 300 - 10*count
        draw.rectangle((x, y, x+79, 299), fill="#42D6AC")
        draw.text((x, 310), name, fill="white")
        draw.text((x, y-20), str(count), fill="white")
    return q.image(im)

rows = [("North", 12), ("East", 8), ("West", 16)]
still = n.ask(chart, rows=rows)
```

**Met.** A local call needs Python and the artist's graphics library.
The editor can take the returned PNG. For a one-off the artist could just
save the image directly. Wrapping this function earns its keep only when
someone wants to request it again.

## J02 Change the deliverable

```python
from xml.etree.ElementTree import Element, SubElement, tostring

def mark(page, tag, color, **attributes):
    shape = SubElement(page, "shape")
    item = SubElement(shape, tag, {k.replace("_", "-"): str(v)
                                   for k, v in attributes.items()})
    paint = SubElement(SubElement(shape, "fill"), "paint")
    SubElement(paint, "solid", color=color)
    return item

def artwork(q):
    page = Element("scene", width="640", height="360")
    for i, (name, count) in enumerate(q.inputs["rows"]):
        x, h = 70 + 180*i, 10*count
        mark(page, "rect", "#42D6ACFF", anchor_u=0, anchor_v=0,
             offset_x=x, offset_y=300-h, width=80, height=h)
        for y, copy in [(330, name), (292-h, str(count))]:
            mark(page, "text", "#FFFFFFFF", x=x, y=y,
                 font_family="Arial", font_size=16).text = copy
    return q.asset("chart.nothing", tostring(page, encoding="utf-8"))
```

**Met** with a shared font and a host that validates the delivery. Each
label, count and rectangle remains independently editable. A designer can
change the fifth shape's text, fourth shape's paint and sixth shape's
position. The author must understand NCF or bring a writer. There is no
automatic recovery of text or bars from J01's image.

## J03 A producer can receive sparse requests

```python
from math import tau, sin
from fractions import Fraction

@n.pictures(size=(320, 200), fps=24, frames=48)
def wave(q):
    for t in q.times:
        im = Image.new("RGBA", q.size)
        pen = ImageDraw.Draw(im)
        for i in range(16):
            x = 10 + 20*i
            y = 100 + 40*sin(tau*(i/16 + t/2))
            pen.ellipse((x-4, y-4, x+4, y+4), fill="white")
        yield q.picture(t, im)

cover = n.ask(wave, times=[Fraction(36, 24)])
```

**Met.** Request 36 first, or all 48. No repeated endpoint. Answers carry
the source time. A caller can deduplicate work and still return the requested
order. Final delivery requires every sample promised to the cut. Pin new
code when changing the formula.

## J04 Keep the keys

```python
def enter(shape, start):
    shape.set("opacity", "0")
    track = SubElement(shape, "animate", attributeName="opacity", fill="freeze")
    for f, a in [(start, 0), (start+8, 1), (40, 1), (46, 0)]:
        key = SubElement(track, "key", frame=str(f), value=str(a))
        if f != 46:
            key.set("ease", "linear")
```

**Met.** Start a fresh page as in J02 with frame rate 24. Add one text
shape per word, then call `enter` on the two shapes with 0 and 6. Deliver
the NCF and place it for 48 frames. Hand ownership to the editor. On the
second shape edit the string, 6 and 14 to GUIDE, 8 and 16. The last two
keys stay put. Accepting a fresh generation over this file could lose that
edit. End the link at handoff.

## J05 The author controls what is recomputed

```python
def positions(t, end, stamped):
    progress = min(1, max(0, (24*t - 8)/12))
    x = 120 + (end - 120)*progress
    return (40, x), (x, 100), (stamped, 100)
```

**Met.** Set the stamped input once to the right edge at 8, namely 120.
At each requested instant use the x interval for the box and the points
for the arrow tip and pin. Change only end from 180 to 220. The function
stays with the author, the viewer gets frames.

## J06 Someone else's file

```python
def suggested_revision(q):
    old = q.inputs["route"]
    token = b"#F9DE6680"
    if old.count(token) != 1:
        return q.problem("Select the arrow's upper paint again")
    return q.asset("route.nothing", old.replace(token, b"#F5B8FF80"))
```

**Partial.** The original has one matching token. Inspect the diff before
use. Accepting a generated asset ordinarily replaces a linked result.
It gives no authority to revise an independently edited source. This
protocol lacks a revision-checked writer for that source. A repeat also
cannot distinguish success from a replacement by another artist.

## J07 Supply the independent version

```python
variant = n.ask(suggested_revision, route=route_bytes)
```

**Met** with an editor. Save the successful result alongside the unchanged
route as `return.nothing`. Retarget just the row beginning at 52, preserving
its in-point of 14. Hand over both editable scenes. The example's points
are embedded in each. The next move to (308, 164) in the original has
no effect on the copy. This route includes one explicit editorial edit.

## J08 One output per recipient

```python
def deliveries(rows, selected):
    positions = {}
    for i, (key, name) in enumerate(rows, 1):
        positions.setdefault(key, []).append(i)
    duplicates = {k: v for k, v in positions.items() if len(v) > 1}
    if duplicates:
        raise ValueError(duplicates)
    for key, name in rows:
        if key in selected:
            yield key, n.ask(card, template=approved, line=name)
```

**Met** with a rendering service. In the producer, copy the template into
scratch, replace just its agreed text element with escaped text and render
the same interval with the template's assets. Check the unchanged region
before encoding. Stage and deliver by ID. Preflight the full table even
on one redelivery. Reordered rows never determine filenames.

## J09 Overrides are another input

```python
def label_offsets(q):
    ids, dy, hidden = (q.inputs[k] for k in ("ids", "dy", "hidden"))
    missing = dy.keys() - set(ids)
    if missing:
        raise ValueError(sorted(missing))
    return [(i, key, dy.get(key, 0)) for i, key in enumerate(ids)
            if key not in hidden]
```

**Met** when the editor maintains a separate table of named adjustments.
Lay out each visible cell by index with the common border and add dy only
to its label. Retain B's −6 across requests, remove that entry to reset,
and use the missing-key report to recover from deletion before reset.
This requires a stable ID convention provided by the production.

## J10 Delivering a grid is easier than receiving one

```python
def blend(a, b, u):
    return tuple((1-u)*x + u*y for x, y in zip(a, b, strict=True))

def point(ll, lr, ul, ur, u, v):
    return blend(blend(ll, lr, u), blend(ul, ur, u), v)
```

**Partial.** Validate the Cartesian product of stops and owners first.
Between center and right, use u = ¼ for the inserted drawing at each
pitch. The upper-right influence at half each way is ¼. An author can
encode draft motion targets weighted by products of adjacent linear
weights, leaving blink or beacon independent. Returning a fresh bundle
cannot identify a column and recover intervening ear and fringe edits.
The folding map has the same unresolved source-only handoff.

## J11 Report a displacement

```python
def contact(q):
    return q.data(tuple(d * q.inputs["lean"]/2 for d in (-3, -4)))
```

**Partial.** This is a deliberately insufficient answer. It uses the
specified last vertex's weight ½ and a stationary follower. A numeric
answer cannot authorize changing a token's parent or distinguish a
previous repair from an artist's offset. Ambiguity must stop the job.
Repeatable reconstruction and writing remain open.

## J12 Query another evaluator

```python
answer = n.ask(inspector, scene=source, group="bob",
               times=[Fraction(f, 24) for f in (24, 4, 1, 24)])
```

**Partial.** The protocol can transport timed numeric results. The missing
piece is the inspector. It must resolve the designated group's inputs and
ancestors, integrate the motion draft at 240 steps per second from source
zero through the requested instants and restore request order. Replacing
the full movement history invalidates earlier answers. A movie producer
cannot give the angle back.

## J13 Return a list

```python
def project(row, f):
    candidate = f - row.in_point + row.start
    if row.start <= candidate < row.end:
        return candidate
```

**Met** for the specified files using Python alone. Read each timeline's
picture rows, resolve relative paths and walk every use of the drawing.
Start with 36 and apply this function to enclosing rows from inside out.
Stop a path on a missing result. Preserve that path with each answer.
Child frame 24 becomes newly reachable at 144 after the slip. The caller
can return the list directly without packaging a producer.

## J14 Range delivery from a different clock

```python
@n.pictures(size=(160, 96), fps=30, frames=10)
def outside(q):
    files = {i: q.inputs["frames"] / f"{i}.png" for i in range(1001, 1011)}
    lost = [i for i, path in files.items() if not path.is_file()]
    if lost:
        return q.problem("Missing pictures", numbers=lost)
    return q.sequence(files, first=1001, origin=0, fps=30)
```

**Met.** The caller may request a subset and receive the complete range.
Pin inputs, decode the numbered frames, encode a supported constant-rate
movie in scratch and check each presentation interval before acceptance.
Install a reference to the new movie in the existing slate, leaving both
rows alone. A cut at source time 2/24 s selects picture 1003. The worker
never needs to see the placements.

## J15 Production is a consumer of the same protocol

```python
a = film.request("walls", outside, frames=stripes)
film.accept(a.result())
delivery = film.pin()
film.change_label("WEST")
b = film.request("walls", outside, frames=dots)
c = film.request("walls", outside, frames=checks)
film.accept(c.result())
film.accept(b.result())  # rejected as stale
```

**Met** conditional on an editor implementing these responsibilities.
The film contains the editable title, two uses of the same slate, label
on the return only and end card. Pin a copy of the complete project,
dependencies and render settings for EAST. The label lives downstream of
the accepted movie. Recompose without invoking the producer. Keep its
call log. Each request captures actual input bytes including same-path
texture changes and increments the slot's request number. The outside
artist renders each version against its own snapshot. The frames above
are those deliveries. Accept only the newest live request after validating
coverage and checking the expected slot revision in one host transaction.
Cancellation revokes that request. An export pinned to it reports failure.
Export the earlier snapshot separately after reopening on C.

**Strongest counterexample.** The producer can deliver an entire movie
without understanding a single drawing. J11 can still fail on two numbers
because the protocol knows nothing about ownership inside one drawing.
