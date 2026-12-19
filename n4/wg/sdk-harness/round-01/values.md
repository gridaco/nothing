# Values · A picture is a return value

[Design doctrine](../design.md) · [Jobs r1](../jobs.md) · First attempt

Start a Python file or notebook. A page, a layer and a sequence of keys
are immutable data. A component is an ordinary function. Call it twice
with different inputs and keep both answers. A drawing can contain other
drawings. Composition preserves paint order. Sharing the same value costs
no new identity. Two uses remain independently replaceable.

Python constructs and inspects these values without a host. Optional
rendering and precise motion queries use an evaluator chosen by the
caller. File I/O belongs to that caller. In these proposed fragments
`import nothing as n` and `from dataclasses import replace` apply throughout.
Verdicts concern the explanation on paper. No implementation is implied.

## J01 A chart from a table

```python
import nothing as n
from dataclasses import replace

def column(name, count, x):
    h = 10 * count
    return n.Group((
        n.Rect((x, 300 - h), (80, h), fill="#42D6AC"),
        n.Text(name, (x, 330), fill="white"),
        n.Text(str(count), (x, 292 - h), fill="white"),
    ))

data = [("North", 12), ("East", 8), ("West", 16)]
bars = tuple(column(name, count, 70 + 180*i)
             for i, (name, count) in enumerate(data))
chart = n.Page((640, 360), bars)
png = n.image(chart).png()
```

**Met** on paper. A transparent page with a label and count for each
bar needs no project. Rectangle heights are 120,
80 and 160. The caller supplies a font available to the renderer and takes
the PNG bytes. An existing plotting library is a reasonable control.

## J02 A different destination

```python
payload = n.ncf(chart)
page = n.read_ncf(payload)
bar, label, count = page.layers[1].children
middle = n.Group((replace(bar, fill="#FFCC00"),
                  replace(label, text="Central"),
                  replace(count, at=(254, 212))))
revision = replace(page, layers=(page.layers[0], middle, page.layers[2]))
```

**Met** for this subset. Encode one group per column, a rectangle and two
text owners per group, preserving order and explicit transforms. Only NCF
and the agreed font travel. The designer can make these edits directly in
the drawing. The example spells out the labor of rebuilding the parent in
Python. Positions are safe here because the designer inspected this page.

## J03 Ask for the cover first

```python
from math import sin, tau

def wave(t):
    return n.Page((320, 200), tuple(
        n.Disc((10 + 20*i, 100 + 40*sin(tau*(i/16 + t/2))), 5)
        for i in range(16)
    ))

from fractions import Fraction
cover = n.image(wave(Fraction(36, 24)))
frames = (n.image(wave(Fraction(f, 24))) for f in range(48))
```

**Met.** The function consumes seconds. An encoder consumes 48 images
at 24 fps. Seek order has no effect. Changing the formula means calling
new Python code. Nothing in the delivered frames can recover the equation.

## J04 Preserve timing as data

```python
def word(copy, x, start):
    alpha = n.LinearKeys(((start, 0), (start + 8, 1), (40, 1), (46, 0)),
                         before=0, after=0)
    return n.Text(copy, (x, 120), opacity=alpha)

title = n.Page((640, 240), (word("FIELD", 80, 0), word("NOTES", 320, 6)),
               fps=24)
delivery = n.ncf(title)
```

**Met.** Keep the 48-frame duration in the cut. Each word carries its
own four opacity keys, with zero as the underlying value. A recipient
changes the second string and first two times to 8 and 16 in NCF. Linear
interpolation gives ¼ at 10 and ½ at 43. Arbitrary Python functions have
no implicit conversion into portable keys.

## J05 What moves when the formula changes?

```python
def edge(f, end):
    return 120 + (end - 120) * min(1, max(0, (f - 8) / 12))

pin = edge(8, 180)

def diagram(f, end):
    x = edge(f, end)
    return n.Page((320, 200), (
        n.Rect((40, 80), (x - 40, 40)),
        n.Line((280, 100), (x, 100)),
        n.Disc((pin, 100), 3),
    ))

old, new = diagram(14, 180), diagram(14, 220)
```

**Met.** Recompute the box and pointer together. The saved pin is the
number 120. Both pages can be inspected simultaneously. Rebuilding from
the script requires retaining that measurement if the initial edge changes.

## J06 Return a proposed change

```python
def recolor(original):
    old, new = b"#F9DE6680", b"#F5B8FF80"
    if original.count(old) != 1:
        raise ValueError("Review the upper paint in this revision")
    return original.replace(old, new, 1)

request = (original, recolor(original))
```

**Partial.** In the supplied file the target is the sole occurrence. A
reviewer must verify that fact against the intended paint anew. An
unrelated occurrence could become the sole match after an edit. Repeating
the attempt raises a demand for review. Byte comparison and replacement
must occur together under a writer's authority. The value library has
neither a writer nor a portable locator for the authored token. A complete
decode and re-encode could change unrelated bytes.

## J07 Make a separate route

```python
second = recolor(original)
assert timeline.count(b"V2 route.nothing in 14") == 1
revised = timeline.replace(b"V2 route.nothing in 14",
                            b"V2 return.nothing in 14")
```

**Met** for the supplied copy under one editor's control. Write the new
drawing next to the original under an unused name, then install the revised
index. A failure between writes leaves the old cut plus an unused drawing.
No data is shared after copying this self-contained drawing. A general
asset with nested references would require a deeper choice.

## J08 A table of deliveries

```python
from collections import defaultdict

def plan(rows, wanted):
    positions = defaultdict(list)
    for i, (key, name) in enumerate(rows, 1):
        positions[key].append(i)
    bad = {k: v for k, v in positions.items() if len(v) > 1}
    if bad:
        raise ValueError(bad)
    return {k: replace(template, layers=(*template.layers[:-1],
                replace(template.layers[-1], text=name)))
            for k, name in rows if k in wanted}
```

**Met** for a known template with its delivery line last. Load a page once.
Run the plan over all rows before writing. Supply all IDs or the corrected
ID. For each selected page, render the original duration, compare RGBA
outside the reserved line against the approved frames and send the frames
to the movie encoder under that ID. Equal names produce separate files.
This requires knowledge of the original template's structure.

## J09 A badge survives an insertion

```python
def layout(order, hidden, offsets, border):
    missing = offsets.keys() - set(order)
    if missing:
        raise ValueError(sorted(missing))
    return tuple(badge(k, x=140*i, dy=offsets.get(k, 0), border=border)
                 for i, k in enumerate(order) if k not in hidden)

adjustments = {"B": -6}
row = layout("XCAB", set(), adjustments, "orange")
```

**Met** if the editor controls an explicit adjustment table kept with the
recipe. The ordinary badge function groups a bordered box and a label at
its nominal y plus dy. Hiding leaves a slot. Removing B diagnoses its
key before discarding anything. Delete its entry to reset. No general
matching of edits to flattened art is offered.

## J10 A pose is a table of values

```python
def insert_column(grid):
    out = dict(grid)
    for owner in owners:
        for y in (-1, 0, 1):
            a, b = grid[owner, 0, y], grid[owner, 1, y]
            out[owner, "extra", y] = tuple(
                (3*p + q)/4 for p, q in zip(a, b, strict=True))
    return out
```

**Partial.** Check the full owner × column × row product and point
counts before using this on flat coordinate vectors. A separate sequence
of stops places “extra” at ¼. Moving it to ⅓ need not rekey a drawing.
Two linear intervals give four tensor weights. A changed corner at half
turn and pitch contributes ¼. Add blink or beacon separately. These
calculations transfer to paper. They do not recover an edited grid or
annotations from ordinary draft motion data. Rebuilding from the old
table would lose the other artist's corrections.

## J11 Repair from two displacements

```python
def additional(host_delta, follower_delta):
    return tuple(sum(w*d for w, d in zip((.25, .25, .5), axis, strict=True))
                 - carried for axis, carried in zip(host_delta, follower_delta,
                                                     strict=True))

delta = additional(((0, 0, -3), (0, 0, -4)), (0, 0))
```

**Partial.** The two component arrays give (−1.5, −2). Scale with lean
and replace the previous correction, keeping the artist's offsets separate.
The example assumes the contacts have been identified in a common frame.
When an earlier correction is indistinguishable from a manual adjustment,
stop and request the contacts and their owner. Source-preserving rewrite
and a byte-identical second repair are still missing.

## J12 A value can be an observation

```python
def angle(source, f):
    pose = n.evaluate(source, seconds=Fraction(f, 24))
    return pose.group("bob").angle_degrees

readings = [angle(source, f) for f in (24, 4, 1, 24)]
```

**Met** conditional on a numerical evaluator for the motion draft.
The first f comes from the trimmed row's in-point. Give the evaluator
the entire original page. Integrate the draft recurrence from rest in
1/240 s steps, including the step at source frame 1. Changing the support
track creates a new page. An image-only backend cannot supply this query.

## J13 Search the timing data

```python
def hits(cut, target, frame):
    for row in cut.picture_rows:
        inner = (hits(row.child, target, frame) if row.child else
                 [(frame, ())] if row.source == target else [])
        for f, path in inner:
            parent = row.start + f - row.offset
            if row.start <= parent < row.end:
                yield parent, (row.address, *path)
```

**Met** on this common-rate input. Read index files into rows, resolve
paths relative to each parent, reject recursive inclusion and leave media
unopened. Recurse per use. The parent range test admits child 24 only in
uses that include it. A new index value yields the five-hit revision.

## J14 Accept someone else's frames

```python
def supply(folder):
    paths = [folder / f"{i}.png" for i in range(1001, 1011)]
    missing = [p.name for p in paths if not p.is_file()]
    if missing:
        raise ValueError(missing)
    return tuple(paths), 30
```

**Met** for one operator with a local encoder. Decode and validate all ten
images, encode a fresh constant-rate movie and check its intervals. Prepare
the same-size slate scene with a timed reference to that movie, then replace
the slate atomically. Leave the cut untouched. Sampling at t selects
1001 + floor(30t), with t measured from each placement's own start plus
its in-point. No generator is needed afterward.

## J15 Rebuild a film without rerendering the walls

```python
first = (title, movie_a, "EAST", end_card)
relabelled = (title, movie_a, "WEST", end_card)
final = (title, movie_c, "WEST", end_card)
```

**Partial.** Keeping the movies and full input closures lets the operator
reconstruct either edit. The label exists only over the second placement.
Reusing the same movie requires no new producer call. These tuples cannot
tell a late worker which revision may become current. No authority for
accepting, cancelling or publishing a generation has been specified.

**Strongest counterexample.** A beautiful pure reconstruction of J10
reproduces every original pose and still deletes the artist's note.
Immutable answers make comparison easy. They do not establish which parts
of a received document the author is entitled to replace.
