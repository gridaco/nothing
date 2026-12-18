"""Received two-input point grids with index remaps. No recipe or saved manifest."""

from bisect import bisect_left
from dataclasses import dataclass
from decimal import Decimal
from itertools import product
from math import isfinite
from xml.etree.ElementTree import Element

from markup import Markup, references


def numbers(text):
    return tuple(float(t) for t in text.replace(",", " ").split())


def sequence(values):
    return " ".join(map(str, values))


def basis(index, count):
    knots = range(max(0, index - 1), min(count, index + 2))
    return tuple(knots), tuple(int(i == index) for i in knots)


def require(condition, message):
    if not condition:
        raise ValueError(message)


@dataclass
class Axis:
    remap: Element
    stops: tuple[float, ...]
    hats: dict[int, tuple[str, Element]]


def axis(xml, name):
    # Direct users of a raw input (blink, turn, etc.) may be unrelated.
    # An index remap has a distinctive output. Refuse ambiguous candidates.
    candidates = []
    for key, morph in xml.morphs.items():
        curve = morph.find("drive")
        if curve is None or curve.get("morph") != name:
            continue
        weights = numbers(curve.attrib["weight"])
        if len(weights) >= 2 and weights == tuple(range(len(weights))):
            if any(n.get("morph") == key for n in xml.root.iter("drive")):
                candidates.append((key, curve))
    require(len(candidates) == 1, f"{name}: found {len(candidates)} possible index remaps")
    key, remap = candidates[0]
    stops = numbers(remap.attrib["weight-at"])
    require(len(stops) == len(numbers(remap.attrib["weight"])) and
            all(map(isfinite, stops)) and all(a < b for a, b in zip(stops, stops[1:])),
            f"{name}: invalid remap on line {xml.line(remap)}")
    shapes = {basis(i, len(stops)): i for i in range(len(stops))}
    hats = {}
    for drive in xml.root.iter("drive"):
        if drive.get("morph") != key:
            continue
        shape = numbers(drive.attrib["weight-at"]), numbers(drive.attrib["weight"])
        require(shape in shapes and shapes[shape] not in hats,
                f"{name}: altered or shared index on line {xml.line(drive)}")
        hats[shapes[shape]] = xml.parents[drive].attrib["id"], drive
    require(len(hats) == len(stops), f"{name}: missing basis")
    return Axis(remap, stops, hats)


class Grid:
    """A selection and its source addresses expire together at the next edit."""

    def __init__(self, data, inputs, select_parts):
        xml = self.xml = Markup(data)
        self.x, self.y = axes = [axis(xml, name) for name in inputs]
        require(self.x.remap is not self.y.remap, "Expected distinct inputs")
        ids = [{name: i for i, (name, _) in a.hats.items()} for a in axes]
        protected = {xml.parents[a.remap].get("id") for a in axes}
        allowed = set()
        for a in axes:
            for name, drive in a.hats.values():
                allowed.add(drive)
                protected.add(name)
        cells = {}
        for combine in xml.root.iter("combine"):
            keys = references(combine)
            if not protected.intersection(keys):
                continue
            matches = [d.keys() & set(keys) for d in ids]
            require(len(keys) == 2 and all(len(m) == 1 for m in matches) and
                    combine.get("by") == "product", f"Shared helper on line {xml.line(combine)}")
            xy = tuple(d[next(iter(m))] for d, m in zip(ids, matches))
            require(xy not in cells, f"Duplicate cell on line {xml.line(combine)}")
            cells[xy] = xml.parents[combine].attrib["id"]
            allowed.add(combine)
        expected = set(product(self.x.hats, self.y.hats))
        require(cells.keys() == expected, f"Missing products {sorted(expected - cells.keys())}")
        lookup = {name: pos for pos, name in cells.items()}
        locked = protected | lookup.keys()
        owners = {}
        for node in xml.at:
            if node in allowed:
                continue
            ref = node.get("morph")
            if node.tag == "morph-target" and ref in lookup:
                owner = xml.parents[node]
                group = owners.setdefault(owner, {})
                props = {k for k in node.attrib if not k.startswith("{")}
                require(lookup[ref] not in group and props <= {"morph", "at", "points"} and
                        float(node.get("at", "1")) == 1 and "points" in node.attrib and
                        "points" in owner.attrib and len(numbers(node.get("points"))) ==
                        len(numbers(owner.get("points"))), f"Unsupported target on line {xml.line(node)}")
                group[lookup[ref]] = node
            elif locked.intersection(references(node)):
                raise ValueError(f"Shared helper on line {xml.line(node)}")

        # A whole missing part is invisible to a completeness check over survivors.
        selected = select_parts(xml.root)
        require(selected and all(node in xml.at for node in selected.values()) and
                len(set(selected.values())) == len(selected), "Select distinct parts in this revision")
        missing = [f"{role} at line {xml.line(node)} has 0 of {len(expected)} grid targets"
                   for role, node in selected.items() if node not in owners]
        extras = [xml.line(node) for node in owners if node not in selected.values()]
        if missing or extras:
            if extras:
                missing.append(f"unselected target owners on lines {extras}")
            raise ValueError(". ".join(missing) + ". Confirm the selection or restore the drawings.")
        self.parts = {}
        for role, node in selected.items():
            targets = owners[node]
            require(targets.keys() == expected,
                    f"{role} line {xml.line(node)} missing {sorted(expected - targets.keys())}")
            self.parts[role] = targets

    def insert(self, value):
        x, xml = self.x, self.xml
        i = bisect_left(x.stops, value)
        require(0 < i < len(x.stops) and x.stops[i - 1] < value < x.stops[i],
                "Insert strictly between existing stops")
        used = {n.get("id") for n in xml.at}

        def fresh(prefix):
            for j in range(len(used) + 1):
                key = f"{prefix}-{j}"
                if key not in used:
                    used.add(key)
                    return key

        count = len(x.stops) + 1
        tokens = x.remap.get("weight-at").split()
        tokens.insert(i, str(value))
        xml.set(x.remap, "weight-at", sequence(tokens))
        xml.set(x.remap, "weight", sequence(range(count)))
        for index, (_, drive) in x.hats.items():
            if index >= i:
                knots, _ = basis(index + 1, count)
                xml.set(drive, "weight-at", sequence(knots))

        hat = fresh("column")
        knots, weights = basis(i, count)
        parent = xml.parents[x.remap]
        additions = [f'<morph id="{hat}"><drive morph="{parent.get("id")}" '
                     f'weight-at="{sequence(knots)}" weight="{sequence(weights)}"/></morph>']
        products = {}
        for j, (row, _) in sorted(self.y.hats.items()):
            key = products[j] = fresh("cell")
            additions.append(f'<morph id="{key}"><combine by="product" morphs="{hat} {row}"/></morph>')
        xml.insert_before(parent, additions)

        left, at, right = (Decimal(str(v)) for v in (x.stops[i-1], value, x.stops[i]))
        u = (at - left) / (right - left)
        for targets in self.parts.values():
            lines = []
            for j, key in products.items():
                a, b = [map(Decimal, targets[k, j].get("points").replace(",", " ").split())
                        for k in (i - 1, i)]
                coords = iter(p + (q - p) * u for p, q in zip(a, b, strict=True))
                points = sequence(f"{s},{t}" for s, t in zip(coords, coords, strict=True))
                lines.append(f'<morph-target morph="{key}" points="{points}"/>')
            xml.insert_before(targets[i, 0], lines)
        return xml.result()

    def move(self, old, new):
        stops = self.x.stops
        i = stops.index(old)
        require(0 < i < len(stops) - 1 and isfinite(new) and stops[i-1] < new < stops[i+1],
                "Keep the stop between its neighbors")
        if old == new:
            return self.xml.data
        self.xml.move_number(self.x.remap, "weight-at", i, new)
        return self.xml.result()
