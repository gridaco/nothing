#!/usr/bin/env python3
"""How much of flex is already a set of pins?  `python3 engine/flex.py [count] [seed]`

Each random container is laid out twice: once by a small direct flex
computation, once by lowering it to pins and resolving those. The boxes must
agree. The subset that lowers:

    direction        row, column
    gap, padding     any, per side
    justify-content  start, center, end
    align-items      start, center, end, baseline (row), stretch against a stated cross size
    container size   stated or hugging, per axis

What does not lower, because it needs free space divided among siblings or a
choice between lines: grow, shrink, wrap, space-between/around/evenly, and
stretch to the tallest sibling inside a run.

The lowering is always the same three parts:

    <group id="flex" ...>            the container: a frame where it states a size
      <shape id="pad">…</shape>      padding on a hugging axis: a plate pinned around the items
      <group id="items" ...>         the run: a group with no size, whose box is the items' extent
        …one drawable per item, chained on the main axis and aligned on the first item
          or, against a stated cross size, pinned to the container…
      </group>
    </group>
"""

from __future__ import annotations

import os
import random
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from typing import List, Optional, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ncf_layout as L   # noqa: E402
from measure import Mono  # noqa: E402

X0, Y0 = 50.0, 40.0          # where the container sits in the scene
PIN = (("left", "center-x", "right"), ("top", "center-y", "bottom"))


@dataclass
class Item:
    main: float                  # size along the main axis
    cross: Optional[float]       # None: stretches on the cross axis
    text: Optional[str] = None   # a text item, measured by Mono, for baseline alignment
    size: float = 0.0            # font size of a text item


@dataclass
class Flex:
    row: bool
    gap: float
    pad: Tuple[float, float, float, float]          # main-start, main-end, cross-start, cross-end
    justify: str
    align: str
    main: Optional[float]                            # stated container size, or None to hug
    cross: Optional[float]
    items: List[Item]


def reference(f: Flex) -> Tuple[List[Tuple[float, float, float, float]], Tuple[float, float, float, float]]:
    """Direct computation. Returns item boxes and the container box as (main, cross, main size, cross size)."""
    ps, pe, cs, ce = f.pad
    content = sum(i.main for i in f.items) + f.gap * max(0, len(f.items) - 1)
    main = f.main if f.main is not None else ps + content + pe
    free = main - ps - pe - content
    cursor = ps + {"start": 0.0, "center": free / 2, "end": free}[f.justify]
    if f.align == "baseline":
        above = max((0.8 * i.size for i in f.items), default=0.0)
        below = max((0.2 * i.size for i in f.items), default=0.0)
        inner = above + below
    else:
        inner = max((i.cross for i in f.items if i.cross is not None), default=0.0)
    cross = f.cross if f.cross is not None else cs + inner + ce
    if f.cross is not None:
        inner = cross - cs - ce
    boxes = []
    for item in f.items:
        size = item.cross if item.cross is not None else inner
        at = cs + {"start": 0.0, "stretch": 0.0, "center": (inner - size) / 2, "end": inner - size,
                   "baseline": 0.0}[f.align]
        if f.align == "baseline":
            at = cs + above - 0.8 * item.size
        boxes.append((cursor, at, item.main, size))
        cursor += item.main + f.gap
    return boxes, (0.0, 0.0, main, cross)


def lower(f: Flex) -> ET.Element:
    """The same container, written with pins only."""
    m, c = (0, 1) if f.row else (1, 0)                 # main and cross as engine axes
    ps, pe, cs, ce = f.pad
    scene = ET.Element("scene", {"width": "2000", "height": "2000"})
    flex = ET.SubElement(scene, "group", {"id": "flex", "left": str(X0), "top": str(Y0)})
    if f.main is not None:
        flex.set(L.SIZE[m], str(f.main))
    if f.cross is not None:
        flex.set(L.SIZE[c], str(f.cross))

    pad = ET.SubElement(flex, "shape", {"id": "pad"})
    plate = ET.SubElement(pad, "rect")
    for axis, stated, before, after in ((m, f.main, ps, pe), (c, f.cross, cs, ce)):
        if stated is None:                              # hugging: the plate carries the padding
            pad.set(PIN[axis][0], f"items {-before}")
            pad.set(PIN[axis][2], f"items {-after}")
        else:
            plate.set(L.SIZE[axis], "0")

    items = ET.SubElement(flex, "group", {"id": "items"})
    if f.main is not None:                              # place the run inside the stated size
        name, value = {"start": (PIN[m][0], ps), "center": (PIN[m][1], (ps - pe) / 2), "end": (PIN[m][2], pe)}[f.justify]
        items.set(name, str(value))
    if f.align == "baseline" and f.cross is not None:
        items.set(PIN[c][0], str(cs))                   # the run's top goes to the padding edge

    for n, item in enumerate(f.items):
        shape = ET.SubElement(items, "shape", {"id": f"i{n}"})
        if n:
            shape.set(PIN[m][0], f"i{n - 1}.{PIN[m][2]} {f.gap}")
        if item.text is not None:
            ET.SubElement(shape, "text", {"font-family": "PT Serif", "font-size": str(item.size)}).text = item.text
        else:
            rect = ET.SubElement(shape, "rect", {L.SIZE[m]: str(item.main)})
            if item.cross is not None:
                rect.set(L.SIZE[c], str(item.cross))
        if f.align == "baseline":
            if n:
                shape.set("baseline", "i0")             # every item shares the first item's baseline
        elif f.cross is not None:                       # the run has no cross size: its items pin to the container
            align = f.align
            if align == "stretch" and item.cross is not None:
                align = "start"                         # flex stretches only an item with no cross size of its own
            for name, value in {"start": [(PIN[c][0], cs)], "center": [(PIN[c][1], (cs - ce) / 2)],
                                "end": [(PIN[c][2], ce)], "stretch": [(PIN[c][0], cs), (PIN[c][2], ce)]}[align]:
                shape.set(name, str(value))
        elif n:                                         # hugging: align every item on the first one
            shape.set({"start": PIN[c][0], "center": PIN[c][1], "end": PIN[c][2]}[f.align], "i0")
    return scene


def spec(rng: random.Random) -> Flex:
    row = rng.random() < 0.6
    align = rng.choice(["start", "center", "end", "stretch"] + (["baseline"] if row else []))
    cross = rng.choice([None, 80.0, 200.0, 310.5])
    if align == "stretch" and cross is None:
        cross = 200.0                                   # stretch needs a stated cross size to lower
    items = []
    for _ in range(rng.randint(0, 6)):
        if align == "baseline" or (row and rng.random() < 0.25):
            size = rng.choice([12.0, 20.0, 48.0])
            text = rng.choice(["go", "nothing", "make it"])
            items.append(Item(0.6 * size * len(text), size, text, size))
        else:
            cross_size = None if align == "stretch" and rng.random() < 0.6 else rng.choice([10.0, 40.0, 75.5])
            items.append(Item(rng.choice([8.0, 30.0, 120.0]), cross_size))
    pad = tuple(rng.choice([0.0, 4.0, 16.0, 33.0]) for _ in range(4))
    return Flex(row, rng.choice([0.0, 8.0, 24.0]), pad, rng.choice(["start", "center", "end"]), align,
                rng.choice([None, 100.0, 400.0, 733.0]), cross, items)


def main(argv: List[str]) -> int:
    count = int(argv[0]) if argv else 3000
    rng = random.Random(int(argv[1]) if len(argv) > 1 else 144)
    for index in range(count):
        f = spec(rng)
        want, container = reference(f)
        root = lower(f)
        scene = L.resolve(L.build(root), Mono())
        flip = (lambda a, b: (a, b)) if f.row else (lambda a, b: (b, a))

        def got(node: L.Node) -> Tuple[float, float, float, float]:
            (x0, x1), (y0, y1) = node.box()
            (p, q), (w, h) = flip(x0 - X0, y0 - Y0), flip(x1 - x0, y1 - y0)
            return (p, q, w, h)

        pairs = [(container, got(L.find(scene, "flex")), "container")]
        pairs += [(want[n], got(L.find(scene, f"flex/items/i{n}")), f"item {n}") for n in range(len(f.items))]
        for expected, actual, what in pairs:
            if any(abs(a - b) > 1e-6 for a, b in zip(expected, actual)) or scene.diagnostics:
                print(f"spec {index}: {f}\n{what}: flex {expected} vs pins {actual}\n{scene.diagnostics}\n"
                      f"{ET.tostring(root, encoding='unicode')}")
                return 1
    print(f"{count} flex containers agree with their lowering to pins")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
