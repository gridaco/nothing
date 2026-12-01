"""Random documents against the properties the chapter promises.

    python3 fuzz.py 3000            3000 documents, each sampled at three frames
    python3 fuzz.py 300 --plant     also break the resolver three ways and require a property to notice

P1  Total: every document resolves at every sample, a located point is always finite, and every matrix is
    finite unless the source holds a number near the limit of a double, where ordinary transform arithmetic overflows.
P2  Seeking: an instant resolves the same whatever was resolved before it.
P3  Grouping: wrapping any drawable in a plain group moves nothing.
P4  Independence: a drawable's transform, and what is attached to it, never move anything outside its own subtree.
P5  Order: reordering sibling drawables moves nothing.
P6  Rigid: changing a drawable's own transform keeps everything inside it in the same place relative to it.
P7  On the host: a point from `along` or `vertex` lies on the host's contour; `u` and `v` in 0..1 lie in its bounds.
P8  Laps: on a closed contour, `along` plus a whole number and `vertex` plus the vertex count give the same place.
"""

from __future__ import annotations

import copy
import math
import os
import random
import sys
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sketch as S          # noqa: E402
from measure import Mono    # noqa: E402

FRAMES = (0.0, 7.0, 19.0)
EPS = 1e-6


class Maker:
    def __init__(self, rng: random.Random):
        self.rng, self.serial = rng, 0

    def num(self, lo=-200.0, hi=200.0):
        return repr(round(self.rng.uniform(lo, hi), 2))

    def track(self, el, name, lo, hi):
        r = self.rng
        an = ET.SubElement(el, "animate", attributeName=name)
        if r.random() < 0.6:
            an.set("fill", "freeze")
        if r.random() < 0.2:
            an.set("repeatCount", str(r.randint(2, 3)))
        at = r.randint(0, 6)
        for i in range(r.randint(1, 3)):
            key = ET.SubElement(an, "key", frame=str(at), value=self.num(lo, hi))
            ease = r.choice(["linear", "hold", "spline"])
            key.set("ease", ease)
            if ease == "spline":
                key.set("keySplines", "0.4 0 0.2 1")
            at += r.randint(1, 12)

    def geometry(self):
        r = self.rng
        kind = r.choice(["rect", "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "path", "text", "empty", "boolean"])
        if kind == "rect":
            g = ET.Element("rect", x=r.choice([self.num(-50, 50)] * 60 + ["1e308"]), y=self.num(-50, 50),
                           width=r.choice([self.num(0, 300)] * 50 + ["0"] * 5 + ["1e308"]), height=self.num(0, 200))
            if r.random() < 0.4:
                g.set("corner-radius", self.num(0, 60))
            if r.random() < 0.3:
                self.track(g, "width", 0, 300)
        elif kind == "circle":
            g = ET.Element("circle", cx=self.num(-50, 50), cy=self.num(-50, 50), r=r.choice([self.num(0, 120)] * 60 + ["1e308"]))
        elif kind == "ellipse":
            g = ET.Element("ellipse", cx=self.num(-50, 50), cy=self.num(-50, 50), rx=self.num(0, 120), ry=self.num(0, 120))
            if r.random() < 0.3:
                self.track(g, "ry", 0, 120)
        elif kind == "line":
            g = ET.Element("line", x1=self.num(), y1=self.num(), x2=self.num(), y2=self.num())
        elif kind in ("polyline", "polygon"):
            pts = " ".join(f"{self.num()},{self.num()}" for _ in range(r.randint(1, 6)))
            g = ET.Element(kind, points=pts)
        elif kind == "path":
            d = f"M {self.num()} {self.num()}"
            for _ in range(r.randint(0, 4)):
                op = r.choice("LHVCQST")
                d += f" {op} " + " ".join(self.num() for _ in range({"L": 2, "H": 1, "V": 1, "C": 6, "Q": 4, "S": 4, "T": 2}[op]))
            if r.random() < 0.4:
                d += " Z"
            if r.random() < 0.15:
                d += f" M {self.num()} {self.num()} L {self.num()} {self.num()}"
            if r.random() < 0.08:
                d = r.choice(["M 0", "L 5 5", d + " Z L 9 9", d + " 3", "M 0 0 L 1e999 0", ""])
            g = ET.Element("path", d=d)
        elif kind == "text":
            g = ET.Element("text", x=self.num(-20, 20), y=self.num(-20, 20))
            g.set("font-family", "PT Serif")
            g.set("font-size", self.num(8, 90))
            g.text = r.choice(["", "a", "word", "two words", "three\nlines\nhere", "a longer run of copy"])
            if r.random() < 0.3:
                g.set("text-anchor", r.choice(["start", "middle", "end"]))
            if r.random() < 0.3:
                g.set("inline-size", self.num(10, 200))
            if r.random() < 0.3:
                self.track(g, "font-size", 8, 90)
        elif kind == "empty":
            g = ET.Element("polyline", points=r.choice(["", "40,40", "40,40 40,40", "0,0 1e999,5"]))
        else:
            g = ET.Element("boolean", type="union")
            for _ in range(2):
                op = ET.SubElement(g, "shape")
                if r.random() < 0.3:
                    op.set("u", self.num(0, 1))
                op.set("translate-x", self.num(-40, 40))
                ET.SubElement(op, "rect", width=self.num(0, 100), height=self.num(0, 100))
        return g

    def locate(self, el):
        r = self.rng
        roll = r.random()
        bad = lambda: r.choice(["wide", "1e999", "", "nan", "12px", "5.", "٣"] * 3 + ["1e308", "-1e308"])   # noqa: E731
        value = lambda lo, hi: bad() if r.random() < 0.05 else self.num(lo, hi)   # noqa: E731
        if roll < 0.3:
            if r.random() < 0.85:
                el.set("u", value(-0.5, 1.5))
            if r.random() < 0.7:
                el.set("v", value(-0.5, 1.5))
            if r.random() < 0.25:
                self.track(el, "u", 0, 1)
        elif roll < 0.55:
            el.set("along", value(-2.5, 2.5))
            if r.random() < 0.3:
                self.track(el, "along", 0, 3)
        elif roll < 0.75:
            el.set("vertex", value(-3, 8))
            if r.random() < 0.3:
                self.track(el, "vertex", 0, 5)
        if r.random() < 0.08:
            el.set(r.choice(["u", "along", "vertex"]), self.num(0, 1))   # sometimes a second kind
        if r.random() < 0.35:
            el.set("orient", r.choice(["auto", "auto", "none", "reverse"]))

    def transform(self, el):
        r = self.rng
        for name, lo, hi, p in (("translate-x", -150, 150, 0.6), ("translate-y", -150, 150, 0.6), ("rotate", -180, 180, 0.3),
                                ("scale-x", 0.3, 2, 0.2), ("scale-y", 0.3, 2, 0.2), ("pivot-x", -40, 40, 0.15), ("skew-x", -40, 40, 0.1)):
            if r.random() < p:
                el.set(name, self.num(lo, hi))
        if r.random() < 0.2:
            self.track(el, r.choice(["translate-x", "rotate", "scale-x"]), 0.3, 90)
        if r.random() < 0.15:
            el.set("opacity", self.num(0, 1))

    def drawable(self, depth):
        r = self.rng
        kind = r.choices(["shape", "group", "sequence"], [0.7, 0.2, 0.1])[0]
        el = ET.Element(kind)
        self.serial += 1
        el.set("data-k", str(self.serial))
        self.transform(el)
        self.locate(el)
        count = r.randint(0, 3) if depth < 3 else 0
        children = [self.drawable(depth + 1) for _ in range(count)]
        if kind == "shape":
            before = r.randint(0, len(children)) if r.random() < 0.3 else 0
            el.extend(children[:before])
            el.append(self.geometry())
            el.extend(children[before:])
        else:
            el.extend(children)
            if kind == "sequence":
                el.set("begin", r.choice(["0s", "0.25s"]))
                el.set("dur", r.choice(["10s", "0.5s"]))
                el.set("source-start", r.choice(["0s", "1/3s"]))
        if r.random() < 0.1:
            source = ET.SubElement(ET.SubElement(el, "mask", type="geometry"), "shape")
            self.serial += 1
            source.set("data-k", str(self.serial))
            self.locate(source)
            source.append(self.geometry())
        return el

    def scene(self):
        root = ET.Element("scene", width="640", height="360")
        root.set("frame-rate", self.rng.choice(["24", "24", "30000/1001"]))
        root.extend(self.drawable(0) for _ in range(self.rng.randint(1, 4)))
        if "1e308" in ET.tostring(root, encoding="unicode"):
            root.set("data-huge", "1")
        return root


def snapshot(root, t):
    scene = S.resolve(root, t, Mono())
    return {n.el.get("data-k"): n for n in scene.top.walk() if n.el.get("data-k")}, scene


def close(a, b, tol=EPS):
    return all(abs(x - y) <= tol * max(1.0, abs(x), abs(y)) for x, y in zip(a, b))


def parents(root):
    return {child: parent for parent in root.iter() for child in parent}


def is_drawable_slot(el, up):
    """A drawable in an ordinary slot: not a mask's source and not a boolean's operand."""
    return el.tag in S.DRAWABLE and el in up and up[el].tag in ("scene", "shape", "group", "sequence")


def inside(el, ancestor, up):
    while el is not None:
        if el is ancestor:
            return True
        el = up.get(el)
    return False


def distance_to_contour(geo, p):
    best = float("inf")
    for a, b in zip(geo.pts, geo.pts[1:]):
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = dx * dx + dy * dy
        f = 0.0 if length == 0 else min(1.0, max(0.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length))
        best = min(best, math.hypot(p[0] - (a[0] + dx * f), p[1] - (a[1] + dy * f)))
    if len(geo.pts) == 1:
        best = math.hypot(p[0] - geo.pts[0][0], p[1] - geo.pts[0][1])
    return best


def check(root, rng, tally):
    fails = []
    base = {}
    huge = root.get("data-huge") is not None
    tally["huge"] = tally.get("huge", 0) + huge
    for t in FRAMES:
        nodes, scene = snapshot(root, t)                                          # P1
        base[t] = nodes
        for k, n in nodes.items():
            if not all(math.isfinite(v) for v in n.at):
                fails.append(f"P1 node {k}: the located point is not finite at frame {t}")
            if not huge and not all(math.isfinite(v) for v in n.world):
                fails.append(f"P1 node {k} is not finite at frame {t}")
            if n.locator and n.host.geo is not None and not n.host.geo.empty:     # P7
                geo, kind = n.host.geo, n.locator["kind"]
                tally[kind] = tally.get(kind, 0) + 1
                if kind in ("along", "vertex") and distance_to_contour(geo, n.at[:2]) > 1e-6 * max(1.0, geo.length):
                    fails.append(f"P7 node {k}: {kind} is off the contour at frame {t}")
                if kind == "uv" and all(0 <= n.locator.get(a, 0) <= 1 for a in "uv"):
                    x0, y0, x1, y1 = geo.box
                    if "u" in n.locator and not x0 - EPS <= n.at[0] <= x1 + EPS or "v" in n.locator and not y0 - EPS <= n.at[1] <= y1 + EPS:
                        fails.append(f"P7 node {k}: u, v outside the bounds at frame {t}")
        tally["diagnostics"] = tally.get("diagnostics", 0) + len(scene.diagnostics)
    if huge:
        return fails
    for t in reversed(FRAMES):                                                    # P2
        again, _ = snapshot(root, t)
        if any(not close(again[k].world, base[t][k].world, 0.0) for k in again):
            fails.append(f"P2 frame {t} differs when sought again")

    def same(variant, label, skip=lambda el: False, tol=EPS):
        up = parents(variant)
        by_k = {el.get("data-k"): el for el in variant.iter() if el.get("data-k")}
        for t in FRAMES:
            nodes, _ = snapshot(variant, t)
            for k, n in nodes.items():
                if k in base[t] and not skip(by_k[k]) and not close(n.world, base[t][k].world, tol):
                    fails.append(f"{label}: node {k} moved at frame {t}")
                    return

    def pick(variant, test=lambda el, up: True):
        up = parents(variant)
        found = [el for el in variant.iter() if is_drawable_slot(el, up) and test(el, up)]
        return (rng.choice(found), up) if found else (None, up)

    variant = copy.deepcopy(root)                                                 # P3
    target, up = pick(variant)
    if target is not None:
        holder = up[target]
        index = list(holder).index(target)
        holder.remove(target)
        group = ET.Element("group")
        group.append(target)
        holder.insert(index, group)
        same(variant, "P3 wrapping in a group")

    variant = copy.deepcopy(root)                                                 # P4, a transform
    target, up = pick(variant)
    if target is not None:
        for name in ("translate-x", "translate-y", "rotate", "scale-x"):
            target.set(name, repr(round(rng.uniform(0.3, 90), 2)))
        same(variant, "P4 a transform", skip=lambda el: inside(el, target, up))

    variant = copy.deepcopy(root)                                                 # P4, what is attached
    target, up = pick(variant, lambda el, up: el.tag == "shape")
    if target is not None:
        for child in [c for c in target if c.tag in S.DRAWABLE]:
            target.remove(child)
        same(variant, "P4 removing what is attached")

    variant = copy.deepcopy(root)                                                 # P5
    up = parents(variant)
    holders = [el for el in variant.iter() if el.tag in ("scene", "group", "sequence", "shape") and (el.tag == "scene" or is_drawable_slot(el, up))]
    holder = rng.choice(holders)
    kids = [c for c in holder if c.tag in S.DRAWABLE]
    if len(kids) > 1:
        slots = [i for i, c in enumerate(holder) if c.tag in S.DRAWABLE]
        shuffled = kids[:]
        rng.shuffle(shuffled)
        for i, child in zip(slots, shuffled):
            holder[i] = child
        same(variant, "P5 reordering siblings")

    variant = copy.deepcopy(root)                                                 # P6
    target, up = pick(variant)
    if target is not None:
        k = target.get("data-k")
        target.set("translate-x", repr(round(rng.uniform(-90, 90), 2)))
        target.set("rotate", repr(round(rng.uniform(-90, 90), 2)))
        for t in FRAMES:
            nodes, _ = snapshot(variant, t)
            was, now = S.invert(base[t][k].world), S.invert(nodes[k].world)
            if was is None or now is None:
                continue
            for j, n in nodes.items():
                if j != k and inside(n.el, target, up):
                    if not close(S.mul(now, n.world), S.mul(was, base[t][j].world), 1e-5):
                        fails.append(f"P6 node {j} moved inside node {k} at frame {t}")
                        break

    variant = copy.deepcopy(root)                                                 # P8
    changed = {}
    for el in variant.iter():
        k = el.get("data-k")
        node = base[0.0].get(k) if k else None
        if node is None or not node.locator or node.host.geo is None or not node.host.geo.closed:
            continue
        kind = node.locator["kind"]
        if kind in ("along", "vertex") and not S.tracks(el, kind) and S.as_number(el.get(kind)) is not None:
            laps = rng.randint(1, 3) * (1 if kind == "along" else len(node.host.geo.marks))
            el.set(kind, repr(float(el.get(kind)) + laps))
            changed[k] = True
    if changed:
        nodes, _ = snapshot(variant, 0.0)
        tally["laps"] = tally.get("laps", 0) + len(changed)
        for k in changed:
            if not close(nodes[k].world, base[0.0][k].world, 1e-5):
                fails.append(f"P8 node {k}: a whole lap moved it")
    return fails


PLANTS = {
    "a group blocks attachment": "P3",
    "a sibling's translation leaks": "P4",
    "a closed contour clamps": "P8",
}


def plant(name):
    locate, along = S._locate, S.Geo.along
    if name == "a group blocks attachment":
        def broken(node, t, rate, report):
            if node.parent.kind != "group":
                locate(node, t, rate, report)
        S._locate = broken
    elif name == "a sibling's translation leaks":
        def broken(node, t, rate, report):
            locate(node, t, rate, report)
            before = [c for c in node.parent.children if c is not node]
            if before and node.locator:
                node.at = (node.at[0] + before[-1].own[4], node.at[1], node.at[2])
        S._locate = broken
    else:
        def broken(self, share):
            s = min(max(share, 0.0), 1.0) * self.length
            return self.point(s) + (self.direction(s),)
        S.Geo.along = broken

    def restore():
        S._locate, S.Geo.along = locate, along
    return restore


def run(count, seed=1):
    tally, bad = {}, []
    for i in range(count):
        rng = random.Random(seed * 1000003 + i)
        root = Maker(rng).scene()
        try:
            fails = check(root, rng, tally)
        except Exception as error:   # P1: nothing may raise
            fails = [f"P1 raised {type(error).__name__}: {error}"]
        if fails:
            bad.append((i, fails, root))
    return tally, bad


def main(argv):
    count = int(next((a for a in argv if a.isdigit()), "500"))
    tally, bad = run(count)
    print(f"{count} documents x {len(FRAMES)} frames: {count - len(bad)} hold every property")
    print("  placed by " + ", ".join(f"{k} {tally.get(k, 0)}" for k in ("uv", "along", "vertex"))
          + f"; whole laps tried {tally.get('laps', 0)}; diagnostics {tally.get('diagnostics', 0)}"
          + f"; documents with a number near the limit {tally.get('huge', 0)}")
    for i, fails, root in bad[:5]:
        print(f"  document {i}: {fails[0]}")
        if "--show" in argv:
            ET.indent(root)
            print(ET.tostring(root, encoding="unicode"))
    status = 1 if bad else 0
    if "--plant" in argv:
        for name, wanted in PLANTS.items():
            restore = plant(name)
            _, broken = run(min(count, 300))
            restore()
            seen = sorted({f.split()[0] for _, fails, _ in broken for f in fails})
            caught = wanted in seen
            print(f"  planted: {name}: {'caught by ' + ', '.join(seen) if caught else 'NOT caught'} in {len(broken)} documents")
            status |= 0 if caught else 1
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
