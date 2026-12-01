"""Run the published attachment expectations on SVG emitted by ncf-preview."""

import argparse
from collections import defaultdict
from math import atan2, cos, degrees, isfinite, radians, sin, tan
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


HERE = Path(__file__).resolve().parent
CASES = HERE / "attached-drawables"
AUTHORS = HERE.parent / "rfcs" / "attached-drawables" / "authors"
FONT = CASES / "arithmetic.ttf"
IDENTITY = (1, 0, 0, 1, 0, 0)


def compose(parent, local):
    a, b, c, d, e, f = parent
    x, y, z, w, u, v = local
    return (a*x + c*y, b*x + d*y, a*z + c*w, b*z + d*w,
            a*u + c*v + e, b*u + d*v + f)


def svg_transform(attrs):
    """Read the SVG transform list, independently of the NCF placement rules."""
    matrix = IDENTITY
    remaining = attrs.strip()
    while remaining:
        match = re.match(r"(\w+)\(([^()]*)\)[ ,]*", remaining)
        if not match:
            raise ValueError(f"invalid SVG transform: {remaining}")
        op, numbers = match.groups()
        values = [float(s) for s in re.split(r"[ ,]+", numbers.strip())]
        x = values[0]
        if op == "matrix":
            local = values
        elif op == "translate":
            local = (1, 0, 0, 1, x, values[1] if len(values) == 2 else 0)
        elif op == "scale":
            local = (x, 0, 0, values[1] if len(values) == 2 else x, 0, 0)
        elif op == "rotate":
            c, s = cos(radians(x)), sin(radians(x))
            cx, cy = values[1:] if len(values) == 3 else (0, 0)
            local = (c, s, -s, c, cx - c*cx + s*cy, cy - s*cx - c*cy)
        elif op == "skewX":
            local = (1, 0, tan(radians(x)), 1, 0, 0)
        else:
            raise AssertionError(f"unknown SVG transform: {op}")
        matrix = compose(matrix, local)
        remaining = remaining[match.end():]
    return matrix


def inspect(svg):
    """Read positions from real SVG transforms and stacking from painted groups."""
    drawables, paints = {}, []
    root = ET.fromstring(svg)
    def visit(node, parent, visible, scope, owner):
        if node is not root and node.tag == "{http://www.w3.org/2000/svg}svg":
            # The preview embeds an external composition as its own SVG. Its
            # source addresses restart at 0 in each distinct placement.
            scope = owner + "/source/"
        world = compose(parent, svg_transform(node.get("transform", "")))
        if not all(isfinite(n) for n in world):
            raise ValueError(f"non-finite SVG transform: {world}")
        if (address := node.get("data-ncf-address")) is not None:
            owner = scope + address
            if owner in drawables:
                raise ValueError(f"duplicate drawable {owner}")
            x, y = map(float, node.attrib["data-ncf-point"].split())
            a, b, c, d, e, f = parent
            point = (a*x + c*y + e, b*x + d*y + f)
            if not all(isfinite(n) for n in point):
                raise ValueError(f"non-finite attachment point for {owner}: {point}")
            drawables[owner] = {
                "origin": world[4:], "point": point,
                "angle": (degrees(atan2(world[1], world[0])),),
                "active": ({"true": 1, "false": 0}[node.attrib["data-ncf-active"]],),
            }
        visible = visible and node.tag != "{http://www.w3.org/2000/svg}defs"
        if visible and (paint := node.get("data-ncf-paint")) is not None:
            paints.append(scope + paint)
        for child in node:
            visit(child, world, visible, scope, owner)

    visit(root, IDENTITY, True, "", "")
    return drawables, paints


def samples(fixture):
    """Group expectation lines which observe the same source, viewport and frame."""
    original = fixture.read_text()
    source, viewport = original, None
    result = defaultdict(list)
    for line in fixture.with_suffix(".expect").read_text().splitlines():
        line = line.partition("#")[0].strip()
        if not line:
            continue
        if line.startswith("viewport "):
            viewport = "x".join(line.split()[1:])
        elif line.startswith("edit: "):
            edit = line.removeprefix("edit: ")
            source = original
            if edit != "none":
                old, new = edit.split(" -> ")
                if original.count(old) != 1:
                    raise ValueError(f"ambiguous edit in {fixture.name}: {edit}")
                source = original.replace(old, new)
        elif line.startswith("diag: "):
            result[source, viewport, 0].append("diag " + line.removeprefix("diag: "))
        else:
            frame, rest = line.split(": ", 1)
            if not frame.startswith("frame "):
                raise ValueError(f"{fixture.name}: unknown expectation: {line}")
            result[source, viewport, 0]  # Also check initial absence of unexpected reports.
            result[source, viewport, int(frame.removeprefix("frame "))].append(rest)
    if not result:
        raise ValueError(f"no expectations for {fixture.name}")
    return result


def check(binary, fixture):
    count = 0
    original = current = fixture.read_text()
    for (source, viewport, frame), expectations in samples(fixture).items():
        if source != current:
            fixture.write_text(source)  # Only the private copy can be edited.
            current = source
        args = [binary, fixture, "--frame", str(frame), "--inspect-attachments", "--best-effort"]
        for weight in (400, 700):
            args.extend(["--font", f"PT Serif@{weight}={FONT}"])
        if viewport:
            args.extend(["--viewport", viewport])
        run = subprocess.run(args, capture_output=True, text=True)
        if run.returncode:
            raise AssertionError(f"{fixture.name} frame {frame}: {run.stderr}")
        nodes, paints = inspect(run.stdout)
        reports = run.stderr.splitlines()
        expected_reports = []
        for want in expectations:
            count += 1
            words = want.split()
            if words[0] == "diag":
                expected_reports.append(want.removeprefix("diag "))
                ok = any(expected_reports[-1] in r for r in reports)
                actual = reports
            elif words[0] == "paint":
                actual = paints
                ok = words[1:] == actual
            else:
                address, prop, *values = words
                if address not in nodes:
                    raise AssertionError(f"{fixture.name} frame {frame}: missing {address}")
                actual = nodes[address][prop]
                diffs = [float(v) - a for v, a in zip(values, actual, strict=True)]
                if prop == "angle":
                    diffs = [(d + 180) % 360 - 180 for d in diffs]
                ok = all(abs(d) <= 0.05 for d in diffs)
            if not ok:
                raise AssertionError(f"{fixture.name} frame {frame}: {want}; got {actual}")
        if frame == 0:
            unexpected = [r for r in reports if not any(d in r for d in expected_reports)]
            if unexpected:
                raise AssertionError(f"{fixture.name} frame 0: unexpected reports: {unexpected}")
    if current != original:
        fixture.write_text(original)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to the built ncf-preview")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with TemporaryDirectory() as dest:
        for src in (CASES, AUTHORS):
            work = Path(dest) / src.name
            shutil.copytree(src, work)
            fixtures = sorted(work.glob("*.nothing"))
            if not fixtures or {p.stem for p in fixtures} != {p.stem for p in work.glob("*.expect")}:
                raise ValueError(f"expected a .nothing and .expect pair for every case in {src}")
            count = sum(check(binary, path) for path in fixtures)
            print(f"{src.name}: {len(fixtures)} scenes, {count} expectations passed")


if __name__ == "__main__":
    main()
