"""Study editor for a complete, two-input, points-only NCF recipe.

Run on a scene the reader has already validated. Find a candidate by its
dependency graph. Only patch a *selected* stop. Never reserialize the scene.
"""
import argparse
from collections import defaultdict
from itertools import product
import json
import math
from pathlib import Path
import re
from xml.etree import ElementTree as ET

from table import locate, numbers, number


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def recover(data, axis):
    root = ET.fromstring(data)
    at = locate(data, root)
    drives = {m.get("id"): m.find("drive") for m in root.iter("morph")
              if m.find("drive") is not None and m.find("drive").get("morph")}
    groups = defaultdict(list)
    for m in root.iter("morph"):
        p = m.find("combine")
        if p is None or p.get("by") != "product":
            continue
        pair = p.get("morphs").split()
        if len(pair) != 2 or not all(k in drives for k in pair):
            continue
        a, b = (drives[k].get("morph") for k in pair)
        if a != b:
            groups[tuple(sorted((a, b)))].append((m, dict(zip((a, b), pair))))
    candidates = []
    for parents, entries in groups.items():
        # One product is also a common sparse corrective. Require two independent
        # sets of at least two stops before interpreting a shared rectangle.
        if min(len({keys[p] for _, keys in entries}) for p in parents) < 2:
            continue
        for p in parents:
            if p == axis or (p in drives and drives[p].get("morph") == axis):
                candidates.append(([p, next(q for q in parents if q != p)], entries))
    require(len(candidates) == 1, f"found {len(candidates)} candidate grids for {axis}")
    parents, entries = candidates[0]
    axes, wiring, peaks = [], [], {}
    protected = set()
    for parent in parents:
        ids = {keys[parent] for _, keys in entries}
        knots = sorted({v for k in ids for v in numbers(drives[k].get("weight-at"))})
        require(len(knots) == len(ids), f"incomplete basis for {parent}")
        for k in ids:
            curve = drives[k]
            stops, weights = (numbers(curve.get(s)) for s in ("weight-at", "weight"))
            require(1 in weights, f"line {at[curve][1]}: missing peak in {k}")
            peak = stops[weights.index(1)]
            index = knots.index(peak)
            require(list(stops) == knots[max(0,index-1):index+2]
                    and weights == tuple(int(v == peak) for v in stops),
                    f"line {at[curve][1]}: altered basis {k}")
            peaks[k] = index
        require(len({peaks[k] for k in ids}) == len(ids), "duplicate basis")
        protected.update(ids)
        if parent in drives:
            remap = drives[parent]
            require(numbers(remap.get("weight")) == tuple(range(len(knots)))
                    and knots == list(range(len(knots))), f"unrecognized remap {parent}")
            axes.append((remap.get("morph"), numbers(remap.get("weight-at"))))
            wiring.append([remap])
            protected.add(parent)
        else:
            axes.append((parent, knots))
            wiring.append([drives[k] for k in ids])
    lookup = {}
    for m, keys in entries:
        address = tuple(stops[peaks[keys[p]]] for p, (_, stops) in zip(parents, axes))
        require(address not in lookup.values(), f"line {at[m][1]}: duplicate product {address}")
        lookup[m.get("id")] = address
    expected = set(product(*(s for _, s in axes)))
    require(expected == set(lookup.values()), "missing product")
    owners = []
    for node in root.iter():
        group = {}
        for t in node.findall("morph-target"):
            name = t.get("morph")
            if name in protected:
                raise ValueError(f"line {at[t][1]}: extra use of {name}")
            if name not in lookup:
                continue
            pos = lookup[name]
            require(pos not in group, f"line {at[t][1]}: duplicate {pos}")
            require(t.get("at", "1") == "1" and t.get("points") and node.get("points")
                    and len(numbers(t.get("points"))) == len(numbers(node.get("points"))),
                    f"line {at[t][1]}: expected matching points at {pos}")
            group[pos] = at[t][1]
        if group:
            missing = sorted(expected-set(group))
            require(not missing, f"line {at[node][1]}: incomplete {node.tag}, missing {missing}")
            owners.append(dict(line=at[node][1], tag=node.tag, cells=len(group),
                               addresses={str(k):v for k,v in sorted(group.items())}))
    require(owners, "grid has no drawings")
    # Refuse to move an input that also feeds a separate drive or product.
    for m in root.iter("morph"):
        if m.get("id") in protected | lookup.keys():
            continue
        for n in m:
            refs = [n.get("morph")] + n.get("morphs", "").split()
            require(not (set(refs) & (protected | lookup.keys())),
                    f"line {at[n][1]}: shared dependency outside the grid")
    return dict(axes=dict(axes), owners=owners), [at[t][0] for t in wiring[0]]


def attribute(data, start, attr):
    """Skip whole quoted values, including host notes containing '>' or quotes."""
    pos = re.compile(rb'<[^\s/>]+').match(data, start).end()
    field = re.compile(rb'''\s+([^\s=/>]+)\s*=\s*(['"])(.*?)\2''', re.S)
    while match := field.match(data, pos):
        if match[1] == attr:
            return match
        pos = match.end()
    raise ValueError(f"missing {attr!r} at byte {start}")


def patch(data, offsets, attr, old, new):
    """Edit only the matched numeric token in each selected start tag."""
    matches = []
    for start in offsets:
        field = attribute(data, start, attr)
        for token in re.finditer(rb'\S+', field[3]):
            if float(token[0]) == old:
                pos = field.start(3) + token.start()
                matches.append((pos, pos+len(token[0])))
    require(matches, "stop absent")
    for start, end in sorted(matches, reverse=True):
        data = data[:start]+number(new).encode()+data[end:]
    return data


def move(data, axis, old, new):
    report, offsets = recover(data, axis)
    if old == new:
        return data
    knots = report["axes"][axis]
    i = knots.index(old)
    require(0 < i < len(knots)-1 and math.isfinite(new) and knots[i-1] < new < knots[i+1],
            "keep the selected stop between its neighbors")
    result = patch(data, offsets, b"weight-at", old, new)
    actual, _ = recover(result, axis)
    require(list(actual["axes"][axis]) == [new if x == old else x for x in knots],
            "the selected stop did not move")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("axis")
    parser.add_argument("--move", type=float, nargs=2)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    data = args.scene.read_bytes()
    print(json.dumps(recover(data, args.axis)[0], indent=2))
    if args.out:
        edited = move(data, args.axis, *args.move) if args.move else data
        with args.out.open("xb") as f:
            f.write(edited)
