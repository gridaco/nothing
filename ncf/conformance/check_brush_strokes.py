"""Run the published brushed-stroke expectations on SVG emitted by ncf-preview."""

import argparse
from math import cos, pi, sin
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from check_attached_drawables import IDENTITY, compose, svg_transform


HERE = Path(__file__).resolve().parent
CASES = HERE / "brush-strokes"
SVG = "{http://www.w3.org/2000/svg}"
# An observation holds over a disc of this radius, so a reader that samples
# whole pixels at one unit per pixel can check it too. Sample two rings and
# never the point itself: outline vertices often meet on round coordinates,
# and a point that sits exactly on one has no side.
MARGIN = 1.5
RING = [(MARGIN * cos(k * pi / 4), MARGIN * sin(k * pi / 4)) for k in range(8)]
RING += [(MARGIN / 3 * cos(k * pi / 2 + 0.4), MARGIN / 3 * sin(k * pi / 2 + 0.4)) for k in range(4)]


def samples(fixture):
    """Group expectation lines which observe the same source and frame."""
    original = fixture.read_text()
    source = original
    result = {}
    for line in fixture.with_suffix(".expect").read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("edit: "):
            old, new = line.removeprefix("edit: ").split(" -> ")
            if original.count(old) != 1:
                raise ValueError(f"ambiguous edit in {fixture.name}: {line}")
            source = original.replace(old, new)
            continue
        frame, _, rest = line.partition(": ")
        if not frame.startswith("frame ") or not rest:
            raise ValueError(f"{fixture.name}: unknown expectation: {line}")
        result.setdefault((source, int(frame.removeprefix("frame "))), []).append(rest)
    if not result:
        raise ValueError(f"no expectations for {fixture.name}")
    return result


def polygons(data):
    """Read the closed polygons of path data made of M, L and Z commands."""
    result, tokens = [], re.findall(r"[MLZ]|-?\d+(?:\.\d+)?(?:e-?\d+)?", data)
    if "".join(tokens) != re.sub(r"[\s,]+", "", data):
        raise ValueError(f"unsupported path data: {data[:60]}")
    index = 0
    while index < len(tokens):
        command = tokens[index]
        if command == "Z":
            index += 1
        elif command in "ML":
            if command == "M":
                result.append([])
            result[-1].append((float(tokens[index + 1]), float(tokens[index + 2])))
            index += 3
        else:
            raise ValueError(f"unsupported path data: {data[:60]}")
    return result


def painted(svg):
    """List each filled path as polygons in scene coordinates, bottom to top."""
    paths = []

    def visit(node, parent):
        tag = node.tag.removeprefix(SVG)
        if tag == "defs":
            return
        for name in ("clip-path", "mask", "filter"):
            if name in node.attrib:
                raise ValueError(f"cannot evaluate {name} on <{tag}>")
        if float(node.get("opacity", "1")) != 1 or "blend" in node.get("style", ""):
            raise ValueError(f"cannot evaluate compositing on <{tag}>")
        world = compose(parent, svg_transform(node.get("transform", "")))
        if tag == "path":
            if node.get("stroke", "none") != "none":
                raise ValueError("cannot evaluate a plain stroke")
            fill = node.attrib["fill"]
            if not re.fullmatch(r"#[0-9a-f]{6}", fill):
                raise ValueError(f"cannot evaluate fill {fill}")
            alpha = round(float(node.get("fill-opacity", "1")) * 255)
            a, b, c, d, e, f = world
            shapes = [[(a*x + c*y + e, b*x + d*y + f) for x, y in polygon]
                      for polygon in polygons(node.attrib["d"])]
            paths.append((shapes, node.get("fill-rule", "nonzero"), f"{fill.upper()}{alpha:02X}"))
        elif tag not in ("svg", "g"):
            raise ValueError(f"cannot evaluate <{tag}>")
        for child in node:
            visit(child, world)

    visit(ET.fromstring(svg), IDENTITY)
    return paths


def covers(shapes, rule, x, y):
    winding = 0
    for polygon in shapes:
        for (ax, ay), (bx, by) in zip(polygon, polygon[1:] + polygon[:1]):
            if (ay <= y) != (by <= y) and ax + (bx - ax) * (y - ay) / (by - ay) > x:
                winding += 1 if by > ay else -1
    return winding % 2 != 0 if rule == "evenodd" else winding != 0


def check(binary, fixture):
    count = 0
    original = current = fixture.read_text()
    for (source, frame), expectations in samples(fixture).items():
        if source != current:
            fixture.write_text(source)  # Only the private copy can be edited.
            current = source
        run = subprocess.run([binary, fixture, "--frame", str(frame)], capture_output=True, text=True)
        where = f"{fixture.name} frame {frame}"
        refusals = [want.removeprefix("diag ") for want in expectations if want.startswith("diag ")]
        if refusals:
            if len(refusals) != len(expectations):
                raise ValueError(f"{where}: a refused sample has no picture to observe")
            if not run.returncode:
                raise AssertionError(f"{where}: expected a diagnostic: {refusals}")
            for text in refusals:
                if text not in run.stderr:
                    raise AssertionError(f"{where}: expected {text!r}; got {run.stderr}")
            count += len(refusals)
            continue
        if run.returncode or run.stderr:
            raise AssertionError(f"{where}: {run.stderr}")
        paths = painted(run.stdout)
        for want in expectations:
            count += 1
            kind, x, y, *color = want.split()
            if kind not in ("ink", "clear") or (color and kind == "clear") or len(color) > 1:
                raise ValueError(f"{where}: unknown expectation: {want}")
            for dx, dy in RING:
                top = [paint for shapes, rule, paint in paths
                       if covers(shapes, rule, float(x) + dx, float(y) + dy)][-1:]
                if bool(top) != (kind == "ink") or (color and top != color):
                    raise AssertionError(
                        f"{where}: {want}; got {top or 'clear'} at offset ({dx:.2f}, {dy:.2f})")
    if current != original:
        fixture.write_text(original)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to the built ncf-preview")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with TemporaryDirectory() as dest:
        work = Path(dest) / CASES.name
        shutil.copytree(CASES, work)
        fixtures = sorted(work.glob("*.nothing"))
        if not fixtures or {p.stem for p in fixtures} != {p.stem for p in work.glob("*.expect")}:
            raise ValueError(f"expected a .nothing and .expect pair for every case in {CASES}")
        count = sum(check(binary, path) for path in fixtures)
        print(f"{CASES.name}: {len(fixtures)} scenes, {count} expectations passed")


if __name__ == "__main__":
    main()
