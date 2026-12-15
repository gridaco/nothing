"""Two-axis study only. Direct table interpreter and ordinary NCF encoders."""

from bisect import bisect_right
from dataclasses import dataclass
from itertools import product
import math
import re
from xml.etree import ElementTree as ET
from xml.parsers import expat


def numbers(text):
    return tuple(map(float, text.replace(",", " ").split()))


def number(v):
    return str(int(v)) if v == int(v) else str(v)


def values(row):
    return " ".join(map(number, row))


def points(data):
    return " ".join(f"{number(x)},{number(y)}" for x, y in zip(data[::2], data[1::2], strict=True))


@dataclass(frozen=True)
class Axis:
    source: str
    stops: tuple
    keys: tuple

    def __post_init__(self):
        if (len(self.stops) < 2 or len(set(self.keys)) != len(self.stops)
                or len(self.keys) != len(self.stops)
                or not all(map(math.isfinite, self.stops))
                or any(a >= b for a, b in zip(self.stops, self.stops[1:]))):
            raise ValueError(f"invalid axis {self.source}")

    def interval(self, v):
        v = min(max(v, self.stops[0]), self.stops[-1])
        i = min(bisect_right(self.stops, v)-1, len(self.stops)-2)
        return i, (v-self.stops[i])/(self.stops[i+1]-self.stops[i])


def blend(axes, drawings, x, y):
    """Candidate sampler. Only read the four drawings around this point."""
    (i, u), (j, v) = (axis.interval(value) for axis, value in zip(axes, (x, y)))
    def row(k):
        left, right = (drawings[axes[0].stops[p], axes[1].stops[k]]["points"] for p in (i, i+1))
        return [a*(1-u) + b*u for a, b in zip(left, right, strict=True)]
    return [(1-v)*a + v*b for a, b in zip(row(j), row(j+1), strict=True)]


def cells(axes):
    for (x, col), (y, row) in product(*(zip(a.stops, a.keys) for a in axes)):
        yield (x, y), col, row


def product_id(col, row):
    return f"pose-{col}-{row}"


def drive(name, source, stops, weights):
    return (f'<morph id="{name}"><drive morph="{source}" weight-at="{values(stops)}" '
            f'weight="{values(weights)}"/></morph>')


def controls(axes, kind):
    if kind == "table":
        attrs = " ".join(f'{d}-morph="{a.source}" {d}-at="{values(a.stops)}" '
                         f'{d}-keys="{" ".join(a.keys)}"' for d, a in zip("xy", axes))
        yield f'<morph-grid id="view" {attrs}/>'
        return
    for d, axis in zip("xy", axes):
        source, knots = axis.source, axis.stops
        if kind == "sdk":
            source, knots = "index-"+d, tuple(range(len(knots)))
            yield drive(source, axis.source, axis.stops, knots)
        for i, key in enumerate(axis.keys):
            # Only the two adjacent intervals have nonzero weight.
            local = range(max(0, i-1), min(i+2, len(knots)))
            yield drive(f"axis-{key}", source, [knots[j] for j in local],
                        [int(j == i) for j in local])
    for _, col, row in cells(axes):
        yield (f'<morph id="{product_id(col, row)}"><combine by="product" '
               f'morphs="axis-{col} axis-{row}"/></morph>')


def encode(template, drawings, axes, kind):
    def fill(match):
        space, owner = match.groups()
        if not owner:
            lines = controls(axes, kind)
        else:
            lines = []
            for xy, col, row in cells(axes):
                tag = (f'grid-target grid="view" column="{col}" row="{row}"' if kind == "table"
                       else f'morph-target morph="{product_id(col, row)}"')
                lines.append(f'<{tag} points="{points(drawings[owner][xy]["points"])}"/>')
        return "\n".join(space + line for line in lines)
    return re.sub(r"^( *)<!--grid(?::([\w-]+))?-->", fill, template, flags=re.M)


def locate(data, root):
    parser = expat.ParserCreate()
    starts = []
    def start(name, attrs):
        starts.append((parser.CurrentByteIndex, parser.CurrentLineNumber))
    parser.StartElementHandler = start
    parser.Parse(data, True)
    return dict(zip(root.iter(), starts, strict=True))


def decode(source):
    """Read the study's direct points tables, check addresses and lower for playback."""
    root = ET.fromstring(source)
    at = locate(source.encode(), root)
    grid, = root.iter("morph-grid")
    def axis(d):
        return Axis(grid.get(d+"-morph"), numbers(grid.get(d+"-at")),
                    tuple(grid.get(d+"-keys").split()))
    try:
        axes = axis("x"), axis("y")
    except ValueError as error:
        raise ValueError(f"line {at[grid][1]}: {error}") from error
    if axes[0].source == axes[1].source:
        raise ValueError("expected distinct inputs")
    addresses = {(col, row): xy for xy, col, row in cells(axes)}
    drawings = []
    for owner in root.iter():
        targets = owner.findall("grid-target")
        if not targets:
            continue
        table = {}
        for target in targets:
            key = target.get("column"), target.get("row")
            if key not in addresses or target.get("grid") != grid.get("id"):
                raise ValueError(f"line {at[target][1]}: unknown address {key}")
            xy = addresses[key]
            if xy in table:
                raise ValueError(f"line {at[target][1]}: duplicate address {key}")
            data = numbers(target.get("points"))
            if len(data) != len(numbers(owner.get("points"))):
                raise ValueError(f"line {at[target][1]}: wrong point count {key}")
            table[xy] = {"points": data}
        for key, xy in addresses.items():
            if xy not in table:
                raise ValueError(f"line {at[owner][1]}: missing address {key}")
        drawings.append(table)
    return axes, drawings


def lower(source):
    """Export the prototype, preserving ordinary content between its declarations."""
    axes, _ = decode(source)
    def replace(match):
        space, tag = match.groups()
        node = ET.fromstring(tag)
        if node.tag == "morph-grid":
            return "\n".join(space+line for line in controls(axes, "ordinary"))
        name = product_id(node.get("column"), node.get("row"))
        return f'{space}<morph-target morph="{name}" points="{node.get("points")}"/>'
    return re.sub(r'^( *)(<(?:morph-grid|grid-target) [^>]+/>)', replace, source, flags=re.M)


def snapshot(source, inputs):
    """Evaluate the table outside both readers, then paint a constant offset.

    Keep the explicit rest points: changing the mesh basis would crop the
    texture. Ordinary controls (blink, jaw etc.) still run in each reader.
    """
    axes, tables = decode(source)
    root = ET.fromstring(source)
    grid = root.find(".//morph-grid")
    grid.tag = "morph"
    grid.attrib = {"id": "sampled-view", "weight": "1"}
    drawings = iter(tables)
    for owner in root.iter():
        targets = owner.findall("grid-target")
        if targets:
            drawing = blend(axes, next(drawings), *(inputs[a.source] for a in axes))
            targets[0].tag = "morph-target"
            targets[0].attrib = {"morph": "sampled-view", "points": points(drawing)}
            for t in targets[1:]:
                owner.remove(t)
    return ET.tostring(root, encoding="utf-8")
