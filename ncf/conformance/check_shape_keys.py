"""Run the shape-key expectations on SVG and PNG samples emitted by ncf-preview.

Points are read from the SVG under --inspect-attachments: the first path in a
shape's paint group, with the SVG transforms of its enclosing elements composed
independently of the NCF placement rules. Pixel probes read the PNG raster that
ncf-preview writes with --png. An angle line reads a shape's world angle from
the same composed SVG transforms. Refusals run without --best-effort: a strict
reader reports one located condition and samples nothing. A refused sample
(`frame N: diag`) is one run at frame N that reports one located condition.
An `args:` line passes preview arguments, such as --set, to the samples that
follow it, up to the next edit.
"""

import argparse
from math import atan2, cos, degrees, isfinite, radians, sin, tan
from pathlib import Path
import re
import shutil
import struct
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET
import zlib


HERE = Path(__file__).resolve().parent
CASES = HERE / "shape-keys"
SVG = "{http://www.w3.org/2000/svg}"
IDENTITY = (1, 0, 0, 1, 0, 0)
WHITE = (255, 255, 255)


def compose(parent, local):
    a, b, c, d, e, f = parent
    x, y, z, w, u, v = local
    return (a*x + c*y, b*x + d*y, a*z + c*w, b*z + d*w,
            a*u + c*v + e, b*u + d*v + f)


def svg_transform(attrs):
    """Read an SVG transform list."""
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
            local = tuple(values)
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
        elif op == "skewY":
            local = (1, tan(radians(x)), 0, 1, 0, 0)
        else:
            raise AssertionError(f"unknown SVG transform: {op}")
        matrix = compose(matrix, local)
        remaining = remaining[match.end():]
    return matrix


def path_points(d):
    """One coordinate pair per point, in source order, from absolute M, L, C, Q and Z."""
    tokens = re.findall(r"[A-Za-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?", d)
    numbers, points = [], []
    for token in tokens + ["Z"]:
        if token.isalpha():
            if token not in "MLCQZz":
                raise ValueError(f"unexpected command {token} in emitted d {d!r}")
            if len(numbers) % 2:
                raise ValueError(f"odd coordinate count in emitted d {d!r}")
            points += list(zip(numbers[::2], numbers[1::2]))
            numbers = []
        else:
            numbers.append(float(token))
    return points


def contours(svg):
    """Map each inspected shape address to its paint path's data and root transform."""
    result = {}
    root = ET.fromstring(svg)

    def visit(node, parent, in_defs):
        world = compose(parent, svg_transform(node.get("transform", "")))
        if node is not root and node.tag == SVG + "svg":
            w, h = node.get("width"), node.get("height")
            if node.get("viewBox", f"0 0 {w} {h}").split() != ["0", "0", w, h] or \
                    float(node.get("x", 0)) or float(node.get("y", 0)):
                raise ValueError("a nested SVG with its own viewport mapping")
        in_defs = in_defs or node.tag == SVG + "defs"
        address = node.get("data-ncf-paint")
        if address is not None and not in_defs:
            if address in result:
                raise ValueError(f"duplicate paint group {address}")
            path = next((p for p in iter_visible(node) if p[0].tag == SVG + "path"), None)
            if path is None:
                raise ValueError(f"paint group {address} has no path")
            element, matrix = path
            result[address] = (element.get("d", ""), compose(world, matrix))
        for child in node:
            visit(child, world, in_defs)

    def iter_visible(group):
        """Descendants outside defs, in document order, with transforms below the group."""
        def walk(node, matrix):
            for child in node:
                if child.tag == SVG + "defs":
                    continue
                m = compose(matrix, svg_transform(child.get("transform", "")))
                yield child, m
                yield from walk(child, m)
        yield from walk(group, IDENTITY)

    visit(root, IDENTITY, False)
    return result


def root_points(d, matrix):
    """The points of emitted path data, mapped to root coordinates."""
    a, b, c, e_, u, v = matrix
    points = [(a*x + c*y + u, b*x + e_*y + v) for x, y in path_points(d)]
    if not all(isfinite(n) for p in points for n in p):
        raise ValueError(f"non-finite point in {d!r}")
    return points


def read_png(data):
    """Decode an 8-bit RGBA or RGB, non-interlaced PNG into rows of pixel tuples."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    pos, idat, header = 8, b"", None
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
    width, height, depth, color, _, _, interlace = header
    channels = {6: 4, 2: 3}.get(color)
    if depth != 8 or channels is None or interlace:
        raise ValueError(f"unsupported PNG format {header}")
    raw = zlib.decompress(idat)
    stride = width * channels
    rows, previous, pos = [], bytearray(stride), 0
    for _ in range(height):
        kind, line = raw[pos], bytearray(raw[pos + 1:pos + 1 + stride])
        pos += 1 + stride
        for i in range(stride):
            left = line[i - channels] if i >= channels else 0
            up = previous[i]
            corner = previous[i - channels] if i >= channels else 0
            if kind == 1:
                line[i] = (line[i] + left) & 255
            elif kind == 2:
                line[i] = (line[i] + up) & 255
            elif kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif kind == 4:
                p = left + up - corner
                pa, pb, pc = abs(p - left), abs(p - up), abs(p - corner)
                predictor = left if pa <= pb and pa <= pc else up if pb <= pc else corner
                line[i] = (line[i] + predictor) & 255
        rows.append([tuple(line[x:x + channels]) + ((255,) if channels == 3 else ())
                     for x in range(0, stride, channels)])
        previous = line
    return rows


def strip_comment(line):
    """A '#' followed by a space, or at the end of a line, starts a comment."""
    return re.split(r"#(?: |$)", line, maxsplit=1)[0].strip()


def variants(fixture):
    """Group the expectation lines by the edited source they apply to."""
    original = fixture.read_text()
    source, extra = original, ()
    result = {(original, extra): {"diags": [], "frames": {}}}
    for number, raw in enumerate(fixture.with_suffix(".expect").read_text().splitlines(), 1):
        line = strip_comment(raw)
        if not line:
            continue
        where = f"{fixture.with_suffix('.expect').name}:{number}"
        if line.startswith("edit: "):
            edit = line.removeprefix("edit: ")
            source = original
            if edit != "none":
                old, new = edit.split(" -> ", 1)
                if original.count(old) != 1:
                    raise ValueError(f"{where}: OLD must occur exactly once: {old}")
                source = original.replace(old, new)
            extra = ()
            result.setdefault((source, extra), {"diags": [], "frames": {}})
        elif line.startswith("args: "):
            # Preview arguments, such as --set, for this source from here to the next edit.
            extra = tuple(line.removeprefix("args: ").split())
            result.setdefault((source, extra), {"diags": [], "frames": {}})
        elif line.startswith("diag "):
            result[(source, extra)]["diags"].append((where, *diag(where, line.removeprefix("diag "))))
        else:
            match = re.fullmatch(r"frame (-?\d+): (\w+) (.*)", line)
            if not match:
                raise ValueError(f"{where}: unknown expectation: {line}")
            frame, kind, rest = int(match[1]), match[2], match[3].split()
            if kind == "diag":
                probe = (kind, *diag(where, match[3]))
            elif kind == "point" and len(rest) == 4:
                probe = (kind, rest[0], int(rest[1]), float(rest[2]), float(rest[3]))
            elif kind == "angle" and len(rest) == 4 and rest[2] == "±":
                probe = (kind, rest[0], float(rest[1]), float(rest[3]))
            elif kind in ("ink", "clear") and len(rest) in (2, 3):
                color = (0, 0, 0) if kind == "ink" else WHITE
                if len(rest) == 3:
                    if not re.fullmatch(r"#[0-9A-Fa-f]{6}", rest[2]) or kind == "clear":
                        raise ValueError(f"{where}: invalid probe color")
                    color = tuple(int(rest[2][i:i + 2], 16) for i in (1, 3, 5))
                probe = (kind, float(rest[0]), float(rest[1]), color)
            else:
                raise ValueError(f"{where}: malformed {kind} line")
            result[(source, extra)]["frames"].setdefault(frame, []).append((where, probe))
    return original, result


def wrap(angle):
    """An angle difference in degrees, into (-180, 180]."""
    return angle - 360 * -((180 - angle) // 360)


def diag(where, rest):
    """Split `L:C TEXT` of a diag line."""
    spot, _, text = rest.partition(" ")
    if not re.fullmatch(r"\d+:\d+", spot) or not text:
        raise ValueError(f"{where}: expected diag L:C TEXT")
    return spot, text


def preview(binary, fixture, *args):
    return subprocess.run([binary, fixture, *args], capture_output=True)


def check_refusal(binary, fixture, diags, args, extra=()):
    """One strict run that samples nothing and reports exactly one located condition."""
    if len(diags) != 1:
        raise AssertionError(f"{diags[0][0]}: a refusal has exactly one condition")
    where, spot, text = diags[0]
    run = preview(binary, fixture, *extra, *args)
    reports = [line for line in run.stderr.decode().splitlines() if line.strip()]
    pattern = re.escape(f":{spot}: <") + r"[\w-]+>: .*" + \
        ".*".join(re.escape(part) for part in text.split("…"))
    if run.returncode == 0 or run.stdout:
        return [f"{where}: expected a refusal at {spot}; the variant was sampled"]
    if len(reports) != 1 or not re.search(pattern, reports[0]):
        return [f"{where}: expected one report at {spot} containing {text!r}; got {reports}"]
    return []


def check_frame(binary, fixture, frame, probes, extra=()):
    refusals = [(where, probe[1], probe[2]) for where, probe in probes if probe[0] == "diag"]
    if refusals:
        if len(refusals) != len(probes):
            raise ValueError(f"{refusals[0][0]}: a refused sample has no other probes")
        return check_refusal(binary, fixture, refusals, ["--frame", str(frame)], extra)
    failures = []
    run = preview(binary, fixture, *extra, "--frame", str(frame), "--inspect-attachments")
    if run.returncode or run.stderr.strip():
        return [f"{probes[0][0]}: frame {frame} was not sampled cleanly: {run.stderr.decode()}"]
    # An image-only paint can emit an SVG image without a path. Pixel probes
    # still require a valid SVG sample, but only geometry probes need contours.
    if any(probe[0] in ("angle", "point") for _, probe in probes):
        shapes = contours(run.stdout.decode())
    else:
        ET.fromstring(run.stdout)
    raster = None
    for where, probe in probes:
        if probe[0] == "angle":
            _, address, want, tolerance = probe
            if address not in shapes:
                failures.append(f"{where}: frame {frame}: no shape at {address}")
                continue
            a, b = shapes[address][1][:2]
            got = degrees(atan2(b, a))
            if abs(wrap(got - want)) > tolerance:
                failures.append(f"{where}: frame {frame}: angle {address} expected "
                                f"{want:g} ± {tolerance:g}, got {got:.9f}")
            continue
        if probe[0] == "point":
            _, address, index, x, y = probe
            points = shapes.get(address)
            if points is not None:
                points = root_points(*points)
            if points is None:
                failures.append(f"{where}: frame {frame}: no shape at {address}")
            elif not 1 <= index <= len(points):
                failures.append(f"{where}: frame {frame}: {address} has {len(points)} points")
            else:
                gx, gy = points[index - 1]
                if abs(gx - x) > 0.01 or abs(gy - y) > 0.01:
                    failures.append(f"{where}: frame {frame}: point {address} {index} "
                                    f"expected ({x:g}, {y:g}), got ({gx:.4f}, {gy:.4f})")
            continue
        if raster is None:
            png = preview(binary, fixture, *extra, "--frame", str(frame), "--png")
            if png.returncode:
                return failures + [f"{where}: frame {frame}: {png.stderr.decode()}"]
            raster = read_png(png.stdout)
        kind, x, y, color = probe
        if x != int(x) or y != int(y):
            raise ValueError(f"{where}: probes sit on pixel corners")
        x, y = int(x), int(y)
        want = color + (255,)
        pixels = [raster[py][px] for py in (y - 1, y) for px in (x - 1, x)]
        if not all(abs(a - b) <= 2 for pixel in pixels for a, b in zip(pixel, want)):
            failures.append(f"{where}: frame {frame}: {kind} {x} {y} expected "
                            f"#{bytes(color).hex().upper()}, got {pixels}")
    return failures


def check(binary, fixture):
    original, cases = variants(fixture)
    timed = 'frame-rate="' in original
    count, failures = 0, []
    try:
        for (source, extra), expectations in cases.items():
            fixture.write_text(source)  # Only the private copy is edited.
            diags, frames = expectations["diags"], expectations["frames"]
            if diags:
                if frames:
                    raise ValueError(f"{diags[0][0]}: a refused variant has no samples")
                failures += check_refusal(binary, fixture, diags,
                                          ["--frame", "0"] if timed else [], extra)
                count += 1
                continue
            if not frames:
                if source == original and not extra:
                    continue  # The scene as written carries no samples of its own.
                raise ValueError(f"{fixture.name}: an edit with no expectations")
            for frame, probes in sorted(frames.items()):
                failures += check_frame(binary, fixture, frame, probes, extra)
                count += len(probes)
    finally:
        fixture.write_text(original)
    return count, failures


def main(cases=CASES, label="shape keys", description=__doc__.splitlines()[0],
         example="01-weights"):
    """Run one directory of cases written in this expectation format."""
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("binary", type=Path, help="path to the built ncf-preview")
    parser.add_argument("cases", nargs="*", help=f"case stems to run, such as {example}")
    args = parser.parse_args()
    binary = args.binary.resolve()
    total_failures = 0
    with TemporaryDirectory() as dest:
        work = Path(dest) / cases.name
        shutil.copytree(cases, work)
        fixtures = sorted(work.glob("*.nothing"))
        if not fixtures or {p.stem for p in fixtures} != {p.stem for p in work.glob("*.expect")}:
            raise ValueError(f"expected a .nothing and .expect pair for every case in {cases}")
        for fixture in fixtures:
            if args.cases and fixture.stem not in args.cases:
                continue
            count, failures = check(binary, fixture)
            total_failures += len(failures)
            status = "ok" if not failures else f"FAILED {len(failures)}"
            print(f"{fixture.stem}: {count} expectations, {status}")
            for failure in failures:
                print(f"  {failure}")
    if total_failures:
        raise SystemExit(f"{label}: {total_failures} expectations failed")
    print(f"{label}: all expectations passed")


if __name__ == "__main__":
    main()
