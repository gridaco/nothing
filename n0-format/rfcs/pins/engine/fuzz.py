#!/usr/bin/env python3
"""Randomized checks for the claims the spec makes about every document:

    python3 engine/fuzz.py [count] [seed]

Each document is resolved at Base and at two frames. At every sample:

P1  total          any tree with any pins and any values resolves without an error, and every box is finite
P2  deterministic  resolving the same sample twice gives the same boxes
P3  transforms     changing translate, pivot, scale, skew, rotate or opacity moves no box
P4  paint order    reordering siblings moves no box, even when ids collide or pins form a cycle
P5  satisfied      every pin that was kept holds exactly
P6  frames         a subtree resolves the same boxes under a frame of equal size, and under a plain group
P7  carried        pinning a group around everything shifts what it carries by one offset, and leaves
                   in place whatever is pinned to the parent alone
P8  dangling       a pin that names nothing, added to a plain group, moves no drawable inside that group

The generator writes wrong documents on purpose: missing ids, self references,
cycles, lines of the other axis, conflicting pins, omitted and malformed sizes,
gaps that are not finite, keys that are not pins, keys that name other siblings,
tracks with one key, reserved ids.
"""

from __future__ import annotations

import copy
import math
import os
import random
import sys
import xml.etree.ElementTree as ET
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ncf_layout as L   # noqa: E402
from measure import Mono  # noqa: E402

X_PINS, Y_PINS = ("left", "center-x", "right"), ("top", "center-y", "bottom", "baseline")
X_LINES, Y_LINES = X_PINS, Y_PINS + ("last-baseline",)
WORDS = ("go", "make it move", "nothing", "", "a b c d e f g h", "Status\nREADY")
FRAMES = (None, 5, 17)


def _gap(rng: random.Random) -> str:
    return rng.choice(["0", "8", "24", "-12", "3.5", "120"] * 4 + ["1e999", "-1e999"])


def _reference(rng: random.Random, axis: int, ids: List[str]) -> str:
    roll = rng.random()
    if roll < 0.45:
        target = ""                                   # parent, same-named line
    elif roll < 0.85 and ids:
        target = rng.choice(ids)                      # may be this drawable, or form a cycle
    elif roll < 0.92:
        target = "ghost"
    else:
        target = "parent"
    if target:
        roll = rng.random()
        if roll < 0.35:
            target += "." + rng.choice(X_LINES if axis == 0 else Y_LINES)
        elif roll < 0.45:
            target += "." + rng.choice(["0%", "25%", "50%", "100%", "133.3%", "-20%"])
        elif roll < 0.5:
            target += "." + rng.choice(Y_LINES if axis == 0 else X_LINES)   # the other axis
    return target


def _pin(rng: random.Random, axis: int, ids: List[str]) -> str:
    target = _reference(rng, axis, ids)
    gap = _gap(rng) if rng.random() < 0.7 or not target else ""
    return (target + " " + gap).strip()


def _track(rng: random.Random, el: ET.Element, name: str, values: List[str]) -> None:
    track = ET.SubElement(el, "animate", {"attributeName": name})
    if rng.random() < 0.6:
        track.set("fill", "freeze")
    frame = rng.choice([0, 2, 8])
    for index, value in enumerate(values):
        key = ET.SubElement(track, "key", {"frame": str(frame), "value": value})
        if index < len(values) - 1:
            ease = rng.choice(["linear", "linear", "hold", "spline", "spline"])
            key.set("ease", ease)
            if ease == "spline" and rng.random() < 0.9:
                key.set("keySplines", rng.choice(["0.42 0 0.58 1", "0.2 0.8 0.3 1", "0 0 1 1"]))
        frame += rng.choice([4, 9, 12, 0 if rng.random() < 0.05 else 6])


def _pins(rng: random.Random, el: ET.Element, ids: List[str]) -> None:
    for axis, names in enumerate((X_PINS, Y_PINS)):
        count = rng.choice([0, 0, 1, 1, 1, 2, 2, 3])
        for name in rng.sample(names, min(count, len(names))):
            el.set(name, _pin(rng, axis, ids))
            if rng.random() < 0.2:                     # a key is a pin: a gap, a line, another sibling, or nonsense
                values = [rng.choice([_gap(rng), _pin(rng, axis, ids), _pin(rng, axis, ids), "50%", "", "a b c"])
                          for _ in range(rng.choice([1, 2, 2, 3]))]
                _track(rng, el, name, values)


def _size(rng: random.Random) -> str:
    return rng.choice([str(v) for v in (0, 10, 40, 120, 33.5)] * 3 + ["auto", "1e999", "", "-5"])


def _geometry(rng: random.Random, shape: ET.Element) -> None:
    kind = rng.choice(["rect", "rect", "rect", "ellipse", "circle", "text", "text", "path", "line", "polygon"])
    g = ET.SubElement(shape, kind)
    if kind == "rect":
        for key in ("x", "y"):
            if rng.random() < 0.4:
                g.set(key, str(rng.choice([-20, 5, 60])))
        for key in ("width", "height"):
            if rng.random() < 0.65:
                g.set(key, _size(rng))
        if rng.random() < 0.15:
            _track(rng, g, "width", [_size(rng), _size(rng)])
    elif kind == "ellipse":
        for key in ("rx", "ry"):
            if rng.random() < 0.6:
                g.set(key, _size(rng))
    elif kind == "circle":
        g.set("r", _size(rng))
    elif kind == "text":
        g.set("font-family", "PT Serif")
        g.set("font-size", rng.choice(["12", "20", "48", "48", "0", "big"]))
        g.set("text-anchor", rng.choice(["start", "middle", "end"]))
        if rng.random() < 0.3:
            g.set("inline-size", rng.choice(["40", "90", "200", "wide"]))
        if rng.random() < 0.3:
            g.set("x", "30")
            g.set("y", "50")
        g.text = rng.choice(WORDS)
        if rng.random() < 0.15:
            _track(rng, g, "value", [rng.choice(WORDS), rng.choice(WORDS)])
    elif kind == "path":
        g.set("d", rng.choice(["M0 0 L40 12 L0 24 Z", "M10 10 C 20 -30 60 80 90 20", "", "M 0 0 L nope"]))
    elif kind == "line":
        g.set("x1", "5"); g.set("y1", "40"); g.set("x2", "70"); g.set("y2", "10")
    else:
        g.set("points", rng.choice(["0,0 30,5 12,40", "0,0 30", ""]))


def _children(rng: random.Random, parent: ET.Element, depth: int, counter: List[int]) -> None:
    count = rng.randint(0, 5)
    ids = [f"n{i}" for i in range(count)]
    if count > 1 and rng.random() < 0.08:
        ids[1] = ids[0]                                # a duplicate id among siblings
    if count and rng.random() < 0.03:
        ids[0] = rng.choice(["parent", "9x"])          # a reserved or malformed id
    for me in ids:
        counter[0] += 1
        serial = str(counter[0])                       # taken before the children claim theirs
        if depth < 3 and rng.random() < 0.3:
            if rng.random() < 0.2:
                el = ET.SubElement(parent, "sequence", {"begin": "0s", "dur": "1/2s", "source-start": "1/4s"})
            else:
                el = ET.SubElement(parent, "group")
            for key in ("width", "height"):
                if rng.random() < 0.35:
                    el.set(key, _size(rng))
            if rng.random() < 0.1:
                _track(rng, el, "width", [_size(rng), _size(rng)])
            _children(rng, el, depth + 1, counter)
        else:
            el = ET.SubElement(parent, "shape")
            _geometry(rng, el)
        el.set("id", me)
        el.set("k", serial)
        _pins(rng, el, ids)
        if rng.random() < 0.08:
            counter[0] += 1
            source = ET.SubElement(ET.SubElement(el, "mask"), "shape")
            source.set("k", str(counter[0]))
            ET.SubElement(source, "rect")
            _pins(rng, source, [])


def document(rng: random.Random) -> ET.Element:
    scene = ET.Element("scene", {"width": str(rng.choice([320, 640, 1])), "height": str(rng.choice([180, 360])),
                                 "frame-rate": "24"})
    _children(rng, scene, 0, [0])
    return scene


def boxes(root: ET.Element, frame: Optional[int]) -> Tuple[Dict[str, Tuple], List[str], L.Node]:
    scene = L.resolve(L.at(root, frame=frame), Mono())
    found = {}
    for node in scene.walk():
        if node.kind != "scene":
            found[node.a["k"]] = (node.box(), node.baselines[0] + node.origin[1], tuple(sorted(node.derived.items())))
    return found, scene.diagnostics, scene


def _flat(value: Tuple) -> List[float]:
    return [x for part in value[0] for x in part] + [value[1]] + [x for _, x in value[2]]


def same(a: Dict[str, Tuple], b: Dict[str, Tuple]) -> bool:
    return a.keys() == b.keys() and all(
        len(_flat(a[k])) == len(_flat(b[k])) and all(abs(p - q) < 1e-6 for p, q in zip(_flat(a[k]), _flat(b[k]))) for k in a)


def satisfied(scene: L.Node) -> List[str]:
    problems = []
    for node in scene.walk():
        for axis in (0, 1):
            wanted = {name: own for a, name, _, own in node.resolved if a == axis}
            if not wanted:
                continue
            lo, hi = node.placed(axis)
            mode = node.mode[axis]
            low, high = wanted.get(L.LO_PIN[axis]), wanted.get(L.HI_PIN[axis])
            if mode == "stretch":
                ok = abs(lo - low) < 1e-6 and abs(hi - max(low, high)) < 1e-6
            elif mode == "slot":
                ok = abs((lo + hi) / 2 - (low + high) / 2) < 1e-6
            else:
                name, own = next(iter(wanted.items()))
                line = L._line(lo, hi, (node.baselines[0] + node.ell[1], node.baselines[1] + node.ell[1]), name)
                ok = abs(line - own) < 1e-6
            if not ok:
                problems.append(f"{node.label()} {mode} on axis {axis}: {wanted} vs {(lo, hi)}")
    return problems


def _shuffled(root: ET.Element, rng: random.Random) -> ET.Element:
    """Reorder drawables among themselves. Tracks keep their order, which decides ties between them."""
    changed = copy.deepcopy(root)
    for el in changed.iter():
        if el.tag in ("scene", "group", "sequence"):
            slots = [i for i, kid in enumerate(el) if kid.tag in L.DRAWABLE]
            kids = [el[i] for i in slots]
            rng.shuffle(kids)
            for i, kid in zip(slots, kids):
                el[i] = kid
    return changed


def _wrapped(root: ET.Element, attrs: Dict[str, str]) -> ET.Element:
    outer = ET.Element("scene", dict(root.attrib))
    holder = ET.SubElement(outer, "group", dict(attrs, k="wrap"))
    holder.extend(copy.deepcopy(list(root)))
    return outer


def check(root: ET.Element, rng: random.Random, frame: Optional[int], stats: Dict[str, int]) -> None:
    first, diags, scene = boxes(root, frame)
    # P1
    for key, value in first.items():
        assert all(math.isfinite(x) for x in _flat(value)), f"non-finite box {key}: {value}"
    # P2
    assert same(first, boxes(root, frame)[0]), "not deterministic"
    # P5
    problems = satisfied(scene)
    assert not problems, problems
    # P3
    moved = copy.deepcopy(root)
    for el in moved.iter():
        if el.tag in L.DRAWABLE:
            el.set("translate-x", str(rng.uniform(-300, 300)))
            el.set("translate-y", str(rng.uniform(-300, 300)))
            el.set("rotate", str(rng.uniform(-720, 720)))
            el.set("scale-x", str(rng.choice([0, -1, 0.3, 4])))
            el.set("scale-y", str(rng.uniform(0.1, 3)))
            el.set("skew-x", str(rng.uniform(-80, 80)))
            el.set("pivot-x", rng.choice(["50%", "13", "-200", "left"]))
            el.set("pivot-y", rng.choice(["100%", "0"]))
            el.set("opacity", str(rng.random()))
    assert same(first, boxes(moved, frame)[0]), "a transform moved a layout box"
    # P4
    assert same(first, boxes(_shuffled(root, rng), frame)[0]), "paint order moved a layout box"
    # P6: a frame of the scene's size, at the scene's origin, changes nothing inside it; nor does a plain group
    for attrs in ({"width": root.get("width"), "height": root.get("height")}, {}):
        inside = boxes(_wrapped(root, attrs), frame)[0]
        inside.pop("wrap")
        assert same(first, inside), f"a subtree resolved differently under a wrapper {attrs}"
    # P7: a pinned group around everything carries what does not lean on the frame.
    # One axis at a time, so that a height never differs because a width did.
    for axis, attrs in ((0, {"left": "37"}), (1, {"top": "11"})):
        pinned, _, wrapped_scene = boxes(_wrapped(root, attrs), frame)
        wrap = wrapped_scene.children[0]
        plan = wrap.plan[axis]
        only_frame: Dict[int, bool] = {}
        for node in plan.order:                        # leans, and nothing it is pinned to is carried
            targets = [s for _, found in plan.usable[id(node)] for s in found.values()]
            only_frame[id(node)] = plan.leans[id(node)] and all(only_frame[id(s)] for s in targets) and (
                node.kind == "shape" or node.sized[axis] or node.pinned(axis))
        for node in wrap.children:
            before, after = first[node.a["k"]][0][axis], pinned[node.a["k"]][0][axis]
            if not plan.leans[id(node)]:
                assert all(abs(q - p - wrap.ell[axis]) < 1e-6 for p, q in zip(before, after)), \
                    f"a carried child did not move with its group on axis {axis}: {before} to {after}"
            elif only_frame[id(node)]:
                assert all(abs(q - p) < 1e-6 for p, q in zip(before, after)), \
                    f"a child pinned to the parent alone moved with a group on axis {axis}: {before} to {after}"
    # P8: a pin that names nothing, on a plain top-level group, moves nothing inside the group
    dangling = copy.deepcopy(root)
    inside_plain: List[str] = []
    for el in dangling:
        if el.tag in ("group", "sequence") and not any(name in el.attrib for name in L.PIN_AXIS):
            el.set("left", "ghost 5")
            el.set("top", "ghost 5")
            own_mask = el.find("mask/shape")           # pinned to the group's own box, which may now leave out leaning children
            inside_plain += [d.get("k") for d in el.iter() if d is not el and d is not own_mask and d.get("k")]
    if inside_plain:
        after = boxes(dangling, frame)[0]
        assert same({k: first[k] for k in inside_plain}, {k: after[k] for k in inside_plain}), \
            "a dangling pin on a plain group moved something inside it"
    stats["samples"] += 1
    stats["drawables"] += len(first)
    stats["pins applied"] += sum(len(n.resolved) for n in scene.walk())
    stats["diagnostics"] += len(diags)
    stats["with a cycle"] += any("cycle" in d for d in diags)


def main(argv: List[str]) -> int:
    count = int(argv[0]) if argv else 3000
    rng = random.Random(int(argv[1]) if len(argv) > 1 else 20261201)
    stats = {"documents": 0, "samples": 0, "drawables": 0, "pins applied": 0, "diagnostics": 0, "with a cycle": 0}
    for index in range(count):
        root = document(rng)
        for frame in FRAMES:
            try:
                check(root, rng, frame, stats)
            except Exception:
                print(f"document {index} failed at frame {frame}:\n{ET.tostring(root, encoding='unicode')}")
                raise
        stats["documents"] += 1
    print("all properties hold: " + ", ".join(f"{v} {k}" for k, v in stats.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
