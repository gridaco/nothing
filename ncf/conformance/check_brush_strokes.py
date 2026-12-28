"""Run the published brushed-stroke expectations on SVG emitted by ncf-preview."""

import argparse
from math import cos, floor, pi, sin
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from PIL import Image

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

    visit(svg, IDENTITY)
    return paths


def covers(shapes, rule, x, y):
    winding = 0
    for polygon in shapes:
        for (ax, ay), (bx, by) in zip(polygon, polygon[1:] + polygon[:1]):
            if (ay <= y) != (by <= y) and ax + (bx - ax) * (y - ay) / (by - ay) > x:
                winding += 1 if by > ay else -1
    return winding % 2 != 0 if rule == "evenodd" else winding != 0


def rasterize(svg, directory):
    """Read the final SVG, including its masks, in premultiplied RGBA like Nothing."""
    source, target = directory / "sample.svg", directory / "sample.png"
    source.write_text(svg)
    subprocess.run(["resvg", "--skip-system-fonts", source, target], check=True)
    with Image.open(target) as image:
        return image.convert("RGBA").convert("RGBa")


def check_pixel(image, x, y, kind, color, context):
    # The observation holds over a 1.5-unit disc. The pixel under its
    # center is inside that disc at one pixel per unit.
    pixel = image.getpixel((floor(x), floor(y)))
    if color:
        r, g, b, a = bytes.fromhex(color[0].removeprefix("#"))
        expected = tuple((c * a + 127) // 255 for c in (r, g, b)) + (a,)
        if any(abs(got - want) > 2 for got, want in zip(pixel, expected)):
            raise AssertionError(f"{context}: expected {expected}, got {pixel}")
    elif (pixel[3] != 0 if kind == "clear" else pixel[3] < 126):
        raise AssertionError(f"{context}: got {pixel}")


def check(binary, fixture):
    count = 0
    original = current = fixture.read_text()
    for (source, frame), expectations in samples(fixture).items():
        if source != current:
            fixture.write_text(source)  # Only the private copy can be edited.
            current = source
        run = subprocess.run([binary, fixture, "--frame", str(frame)], capture_output=True, text=True)
        where = f"{fixture.parent.name}/{fixture.name} frame {frame}"
        refusals = [want.removeprefix("diag ") for want in expectations if want.startswith("diag ")]
        if refusals:
            if len(refusals) != len(expectations):
                raise ValueError(f"{where}: a refused sample has no picture to observe")
            if not run.returncode:
                raise AssertionError(f"{where}: expected a diagnostic: {refusals}")
            for refusal in refusals:
                owner, _, words = refusal.partition(" ")
                # A tag mentioned in the explanation is not the location.
                location = re.search(r":\d+:\d+: (<\w+>): (.*)", run.stderr)
                if not words or not location or location[1] != owner or words not in location[2]:
                    raise AssertionError(f"{where}: expected {refusal!r}, got {run.stderr}")
            count += len(refusals)
            continue
        if run.returncode or run.stderr:
            raise AssertionError(f"{where}: {run.stderr}")
        # Keep the subpixel outline checks for SVG ink. Sample the final
        # pixels for tonal coverage and the plain stroke in loop/01-overlap.
        svg = ET.fromstring(run.stdout)
        raster = svg.find(f".//{SVG}image") is not None or any(
            node.get("stroke", "none") != "none" for node in svg.iter()
        )
        if raster:
            image = rasterize(run.stdout, fixture.parent)
        else:
            paths = painted(svg)
        for want in expectations:
            count += 1
            kind, x, y, *color = want.split()
            if kind not in ("ink", "clear") or (color and kind == "clear") or len(color) > 1:
                raise ValueError(f"{where}: unknown expectation: {want}")
            if raster:
                check_pixel(image, float(x), float(y), kind, color, f"{where}: {want}")
                continue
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
        fixtures = []
        # The separate masked/ case requires a stroked alpha mask source.
        for folder in ("", "tonal", "profile", "slice", "loop"):
            cases = work / folder
            scenes = sorted(cases.glob("*.nothing"))
            if not scenes or {p.with_suffix(".expect") for p in scenes} != set(cases.glob("*.expect")):
                raise ValueError(f"expected a .nothing and .expect pair for every case in {cases}")
            fixtures.extend(scenes)
        count = sum(check(binary, path) for path in fixtures)
        print(f"{CASES.name}: {len(fixtures)} scenes, {count} expectations passed")


if __name__ == "__main__":
    main()
