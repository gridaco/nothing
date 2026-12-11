#!/usr/bin/env python3
"""Tools for the brush-stroke study.

  unbend   Straighten vector artwork along a guide into a brush strip.
  trace    Straighten a scanned mark along a guide and trace it into a strip.
  bend     Fit a strip to an interval of a guide and write the bent outline.
  bake     Rewrite a brushed scene as keyed path data, which is what the
           format needed before it had a brush.
  ring     Print a guide that follows a ring-shaped mark.
  compare  Measure a rendered frame against reference artwork.

A strip is an SVG whose width is its length along +x and whose height is
centered on y = height / 2. Standard library only. `trace` and `compare`
call ffmpeg to decode images.
"""

from __future__ import annotations

import argparse
import math
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

# --- path data -------------------------------------------------------------

ARITY = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6, "s": 4, "q": 4, "t": 2, "a": 7, "z": 0}
NUMBER = re.compile(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")


def parse_path(d: str) -> list[list[tuple]]:
    """Subpaths of absolute segments. Each starts with ('M', p), continues
    with ('L', p) or ('C', c1, c2, p), and ends with ('Z',) when closed.
    Accepts the whole SVG 2 command set."""
    subpaths: list[list[tuple]] = []
    current: list[tuple] = []
    x = y = sx = sy = 0.0
    last_control = None  # (kind, point) for S and T
    i, n = 0, len(d)
    command = ""

    def skip():
        nonlocal i
        while i < n and (d[i].isspace() or d[i] == ","):
            i += 1

    def number():
        nonlocal i
        skip()
        match = NUMBER.match(d, i)
        if not match:
            raise ValueError(f"expected a number at offset {i}")
        i = match.end()
        return float(match.group())

    def flag():
        nonlocal i
        skip()
        if i >= n or d[i] not in "01":
            raise ValueError(f"expected an arc flag at offset {i}")
        i += 1
        return d[i - 1] == "1"

    while True:
        skip()
        if i >= n:
            break
        if d[i].isalpha():
            command = d[i]
            i += 1
        elif not command:
            raise ValueError("path data must start with a command")
        lower = command.lower()
        if lower not in ARITY:
            raise ValueError(f"unknown path command {command}")
        relative = command.islower()
        ox, oy = (x, y) if relative else (0.0, 0.0)
        if lower == "z":
            if current:
                current.append(("Z",))
                subpaths.append(current)
                current = []
            x, y = sx, sy
            last_control = None
            command = ""
            continue
        if lower == "m":
            if current:
                subpaths.append(current)
            x, y = ox + number(), oy + number()
            sx, sy = x, y
            current = [("M", (x, y))]
            command = "l" if relative else "L"
            last_control = None
            continue
        if not current:
            current = [("M", (x, y))]
            sx, sy = x, y
        if lower == "l":
            x, y = ox + number(), oy + number()
            current.append(("L", (x, y)))
            last_control = None
        elif lower == "h":
            x = ox + number()
            current.append(("L", (x, y)))
            last_control = None
        elif lower == "v":
            y = oy + number()
            current.append(("L", (x, y)))
            last_control = None
        elif lower in "cs":
            if lower == "c":
                c1 = (ox + number(), oy + number())
            elif last_control and last_control[0] == "c":
                c1 = (2 * x - last_control[1][0], 2 * y - last_control[1][1])
            else:
                c1 = (x, y)
            c2 = (ox + number(), oy + number())
            x, y = ox + number(), oy + number()
            current.append(("C", c1, c2, (x, y)))
            last_control = ("c", c2)
        elif lower in "qt":
            if lower == "q":
                q = (ox + number(), oy + number())
            elif last_control and last_control[0] == "q":
                q = (2 * x - last_control[1][0], 2 * y - last_control[1][1])
            else:
                q = (x, y)
            p0 = (x, y)
            x, y = ox + number(), oy + number()
            c1 = (p0[0] + 2 / 3 * (q[0] - p0[0]), p0[1] + 2 / 3 * (q[1] - p0[1]))
            c2 = (x + 2 / 3 * (q[0] - x), y + 2 / 3 * (q[1] - y))
            current.append(("C", c1, c2, (x, y)))
            last_control = ("q", q)
        else:
            rx, ry, turn = number(), number(), number()
            large, sweep = flag(), flag()
            p0 = (x, y)
            x, y = ox + number(), oy + number()
            current.extend(arc(p0, abs(rx), abs(ry), turn, large, sweep, (x, y)))
            last_control = None
    if current:
        subpaths.append(current)
    return subpaths


def arc(p0, rx, ry, turn, large, sweep, p1):
    """An SVG elliptical arc as cubic segments (SVG 2 implementation notes)."""
    if p0 == p1:
        return []
    if rx == 0 or ry == 0:
        return [("L", p1)]
    phi = math.radians(turn)
    cos, sin = math.cos(phi), math.sin(phi)
    dx, dy = (p0[0] - p1[0]) / 2, (p0[1] - p1[1]) / 2
    x1, y1 = cos * dx + sin * dy, -sin * dx + cos * dy
    scale = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry)
    if scale > 1:
        rx, ry = rx * math.sqrt(scale), ry * math.sqrt(scale)
    num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
    den = rx * rx * y1 * y1 + ry * ry * x1 * x1
    k = math.sqrt(max(0.0, num / den)) * (-1 if large == sweep else 1)
    cx1, cy1 = k * rx * y1 / ry, -k * ry * x1 / rx
    cx = cos * cx1 - sin * cy1 + (p0[0] + p1[0]) / 2
    cy = sin * cx1 + cos * cy1 + (p0[1] + p1[1]) / 2
    a0 = math.atan2((y1 - cy1) / ry, (x1 - cx1) / rx)
    a1 = math.atan2((-y1 - cy1) / ry, (-x1 - cx1) / rx)
    da = a1 - a0
    if sweep and da < 0:
        da += 2 * math.pi
    elif not sweep and da > 0:
        da -= 2 * math.pi
    pieces = max(1, math.ceil(abs(da) / (math.pi / 2) - 1e-9))
    step = da / pieces
    handle = 4 / 3 * math.tan(step / 4)

    def at(a):
        ex, ey = rx * math.cos(a), ry * math.sin(a)
        return (cx + cos * ex - sin * ey, cy + sin * ex + cos * ey)

    def tangent(a):
        ex, ey = -rx * math.sin(a), ry * math.cos(a)
        return (cos * ex - sin * ey, sin * ex + cos * ey)

    out = []
    for piece in range(pieces):
        a, b = a0 + piece * step, a0 + (piece + 1) * step
        (ax, ay), (bx, by) = at(a), at(b)
        (tax, tay), (tbx, tby) = tangent(a), tangent(b)
        end = p1 if piece == pieces - 1 else (bx, by)
        out.append(
            ("C", (ax + handle * tax, ay + handle * tay), (bx - handle * tbx, by - handle * tby), end)
        )
    return out


def cubic(p0, c1, c2, p1, t):
    u = 1 - t
    a, b, c, d = u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t
    return (
        a * p0[0] + b * c1[0] + c * c2[0] + d * p1[0],
        a * p0[1] + b * c1[1] + c * c2[1] + d * p1[1],
    )


def split(p0, c1, c2, p1):
    """Halve a cubic."""
    mid = lambda a, b: ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    a, b, c = mid(p0, c1), mid(c1, c2), mid(c2, p1)
    d, e = mid(a, b), mid(b, c)
    f = mid(d, e)
    return (p0, a, d, f), (f, e, c, p1)


def cubics(subpath, longest):
    """The subpath as cubic pieces no longer than `longest`, plus whether it
    closes. Lines become straight cubics so every piece bends the same way."""
    pieces = []
    start = point = subpath[0][1]
    closed = False
    for segment in subpath[1:]:
        if segment[0] == "Z":
            closed = True
            if math.dist(point, start) < 1e-9:
                continue
            segment = ("L", start)
        if segment[0] == "L":
            end = segment[1]
            c1 = (point[0] + (end[0] - point[0]) / 3, point[1] + (end[1] - point[1]) / 3)
            c2 = (point[0] + (end[0] - point[0]) * 2 / 3, point[1] + (end[1] - point[1]) * 2 / 3)
            stack = [(point, c1, c2, end)]
        else:
            stack = [(point, segment[1], segment[2], segment[3])]
        while stack:
            piece = stack.pop()
            span = math.dist(piece[0], piece[1]) + math.dist(piece[1], piece[2]) + math.dist(piece[2], piece[3])
            if span > longest:
                first, second = split(*piece)
                stack += [second, first]
            else:
                pieces.append(piece)
        point = segment[-1]
    return pieces, closed


def flatten(subpath, step):
    """A polyline with no edge longer than `step`, and whether it closes."""
    pieces, closed = cubics(subpath, step * 4)
    points = [subpath[0][1]]
    for p0, c1, c2, p1 in pieces:
        points += [cubic(p0, c1, c2, p1, k / 4) for k in range(1, 5)]
    if closed and len(points) > 1 and math.dist(points[0], points[-1]) < 1e-9:
        points.pop()
    return points, closed


def fmt(n: float, digits: int = 2) -> str:
    text = f"{n:.{digits}f}".rstrip("0").rstrip(".")
    return "0" if text in ("", "-0") else text


def path_data(subpaths, digits: int = 2) -> str:
    out = []
    for subpath in subpaths:
        for segment in subpath:
            if segment[0] == "Z":
                out.append("Z")
            else:
                numbers = " ".join(f"{fmt(p[0], digits)} {fmt(p[1], digits)}" for p in segment[1:])
                out.append(segment[0] + numbers)
    return " ".join(out)


def read_paths(path: str) -> tuple[float, float, list[list[tuple]]]:
    """Width, height and every filled path of a plain SVG."""
    root = ET.parse(path).getroot()
    width = float(root.get("width"))
    height = float(root.get("height"))
    subpaths = []
    for node in root.iter():
        if node.tag.rsplit("}", 1)[-1] == "path" and node.get("fill") != "none":
            subpaths += parse_path(node.get("d", ""))
    return width, height, subpaths


def write_svg(width, height, subpaths, fill="#000000", note="", digits=2):
    comment = f"  <!-- {note} -->\n" if note else ""
    sys.stdout.write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{fmt(width)}" height="{fmt(height)}">\n'
        f"{comment}"
        f'  <path d="{path_data(subpaths, digits)}" fill="{fill}"/>\n'
        "</svg>\n"
    )


# --- guides ----------------------------------------------------------------


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def unit(v):
    n = math.hypot(*v) or 1.0
    return (v[0] / n, v[1] / n)


class Contour:
    """One directed contour, measured by arc length. Positions and tangents
    come from a fine polyline, so they agree with a curve to well under a
    hundredth of a unit."""

    def __init__(self, subpath, step: float = 0.05):
        self.points, self.closed = flatten(subpath, step)
        if self.closed:
            self.points.append(self.points[0])
        self.lengths = [0.0]
        for a, b in zip(self.points, self.points[1:]):
            self.lengths.append(self.lengths[-1] + math.dist(a, b))
        self.length = self.lengths[-1]

    def index(self, s: float) -> int:
        lo, hi = 0, len(self.lengths) - 1
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if self.lengths[mid] <= s:
                lo = mid
            else:
                hi = mid
        return lo

    def frame(self, s: float):
        """Position and unit tangent at distance s, clamped to the ends."""
        s = min(max(s, 0.0), self.length)
        lo = self.index(s)
        a, b = self.points[lo], self.points[lo + 1]
        span = self.lengths[lo + 1] - self.lengths[lo]
        t = (s - self.lengths[lo]) / span if span else 0.0
        return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t), unit(sub(b, a))

    def curvature(self, s: float, reach: float = 0.5) -> float:
        """Signed turn per unit length, positive toward the normal."""
        _, t0 = self.frame(s - reach)
        _, t1 = self.frame(s + reach)
        span = min(s + reach, self.length) - max(s - reach, 0.0)
        return math.atan2(t0[0] * t1[1] - t0[1] * t1[0], t0[0] * t1[0] + t0[1] * t1[1]) / (span or 1.0)

    def locate(self, p, near=None, window: float = 40.0):
        """Distance along the contour and signed normal offset of the point
        of the contour closest to p. `near` keeps a search local, which
        matters where the mark runs back over itself."""
        if near is None:
            lo, hi = 0, len(self.points) - 1
        else:
            lo = self.index(max(near - window, 0.0))
            hi = min(self.index(min(near + window, self.length)) + 1, len(self.points) - 1)
        best = None
        for i in range(lo, hi):
            a, b = self.points[i], self.points[i + 1]
            ab = sub(b, a)
            span2 = ab[0] * ab[0] + ab[1] * ab[1]
            t = 0.0 if not span2 else min(1.0, max(0.0, ((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / span2))
            q = (a[0] + ab[0] * t, a[1] + ab[1] * t)
            d2 = (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2
            if best is None or d2 < best[0]:
                best = (d2, i, t, q)
        _, i, t, q = best
        tangent = unit(sub(self.points[i + 1], self.points[i]))
        s = self.lengths[i] + (self.lengths[i + 1] - self.lengths[i]) * t
        offset = -(p[0] - q[0]) * tangent[1] + (p[1] - q[1]) * tangent[0]
        return s, offset


def contours(d: str) -> list[Contour]:
    return [Contour(subpath) for subpath in parse_path(d)]


def ring_guide(cx, cy, r0, r1, a0, sweep, pieces=16) -> str:
    """An arc from angle a0 (degrees, clockwise on screen from +x) through
    `sweep` degrees, with the radius running from r0 to r1."""
    a0, a1 = math.radians(a0), math.radians(a0 + sweep)
    da = (a1 - a0) / pieces

    def radius(a):
        return r0 + (r1 - r0) * (a - a0) / (a1 - a0)

    def point(a):
        return (cx + radius(a) * math.cos(a), cy + radius(a) * math.sin(a))

    def velocity(a):
        dr = (r1 - r0) / (a1 - a0)
        return (dr * math.cos(a) - radius(a) * math.sin(a), dr * math.sin(a) + radius(a) * math.cos(a))

    out = [f"M{fmt(point(a0)[0])} {fmt(point(a0)[1])}"]
    for k in range(pieces):
        a, b = a0 + k * da, a0 + (k + 1) * da
        p0, p1, v0, v1 = point(a), point(b), velocity(a), velocity(b)
        c1 = (p0[0] + v0[0] * da / 3, p0[1] + v0[1] * da / 3)
        c2 = (p1[0] - v1[0] * da / 3, p1[1] - v1[1] * da / 3)
        out.append("C" + " ".join(f"{fmt(p[0])} {fmt(p[1])}" for p in (c1, c2, p1)))
    return " ".join(out)


# --- the mapping -----------------------------------------------------------
#
# A strip point (x, y) lands at
#
#     P(s) + (y - height / 2) * (width / height) * N(s),   s = from + x / length * span
#
# where P and T are the position and unit tangent of the contour at distance
# s, and N = (-T.y, T.x) is T turned a quarter turn from +x toward +y. The
# interval [from, from + span] is the part of the contour the stroke keeps:
# the strip's two ends always sit on the ends of that interval.


def bend(strip, contour: Contour, width: float, interval=(0.0, 1.0), longest=2.0, split=None):
    """Fit `strip` (length, height, subpaths) to an interval of `contour`.
    Each piece of the outline is refitted as a cubic from its mapped ends
    and end directions, which follows the true image closely for pieces
    that are short beside the bend. `split` fixes the longest piece in strip
    units, so every interval gives the same commands, an empty one included."""
    length, height, subpaths = strip
    start = interval[0] * contour.length
    span = max(0.0, (interval[1] - interval[0]) * contour.length)
    if split is None and (span <= 0 or width <= 0):
        return []
    along, across = span / length, width / height
    if split is None:
        split = longest / max(along, across)

    def place(p):
        (px, py), (tx, ty) = contour.frame(start + p[0] * along)
        offset = (p[1] - height / 2) * across
        return (px - ty * offset, py + tx * offset)

    def push(p, v):
        """Image of direction v at strip point p."""
        s = start + p[0] * along
        (_, _), (tx, ty) = contour.frame(s)
        offset = (p[1] - height / 2) * across
        stretch = along * (1 - contour.curvature(s) * offset)
        ds, dn = v[0] * stretch, v[1] * across
        return (tx * ds - ty * dn, ty * ds + tx * dn)

    out = []
    for subpath in subpaths:
        pieces, closed = cubics(subpath, split)
        if not pieces:
            continue
        bent = [("M", place(pieces[0][0]))]
        for p0, c1, c2, p1 in pieces:
            q0, q1 = place(p0), place(p1)
            v0, v1 = push(p0, sub(c1, p0)), push(p1, sub(p1, c2))
            bent.append(("C", (q0[0] + v0[0], q0[1] + v0[1]), (q1[0] - v1[0], q1[1] - v1[1]), q1))
        if closed:
            bent.append(("Z",))
        out.append(bent)
    return out


def unbend(subpaths, contour: Contour, width: float, height: float, longest=2.0, window=40.0):
    """The inverse of `bend` over the whole contour: artwork drawn around the
    contour becomes a strip `height` tall whose length keeps the contour's
    own scale. Returns (length, height, subpaths)."""
    across = width / height
    length = contour.length / across

    out = []
    for subpath in subpaths:
        pieces, closed = cubics(subpath, longest)
        if not pieces:
            continue
        near = None
        located = {}

        def find(p):
            nonlocal near
            if p not in located:
                s, offset = contour.locate(p, near, window)
                near = s
                located[p] = (s, offset)
            return located[p]

        def place(p):
            s, offset = find(p)
            return (s / across, height / 2 + offset / across)

        def pull(p, v):
            """Strip direction of artwork direction v at p."""
            s, offset = find(p)
            (_, _), (tx, ty) = contour.frame(s)
            stretch = 1 - contour.curvature(s) * offset
            ds = (v[0] * tx + v[1] * ty) / (stretch if abs(stretch) > 1e-6 else 1e-6)
            dn = -v[0] * ty + v[1] * tx
            return (ds / across, dn / across)

        bent = [("M", place(pieces[0][0]))]
        for p0, c1, c2, p1 in pieces:
            q0, q1 = place(p0), place(p1)
            v0, v1 = pull(p0, sub(c1, p0)), pull(p1, sub(p1, c2))
            bent.append(("C", (q0[0] + v0[0], q0[1] + v0[1]), (q1[0] - v1[0], q1[1] - v1[1]), q1))
        if closed:
            bent.append(("Z",))
        out.append(bent)
    return length, height, out


# --- tracing a scan --------------------------------------------------------


def decode(path: str):
    """Width, height and RGB bytes of an image, through ffmpeg."""
    probe = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", path],
        check=True, capture_output=True, text=True,
    )
    width, height = (int(n) for n in probe.stdout.strip().split(",")[:2])
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        check=True, capture_output=True,
    ).stdout
    return width, height, raw


def ink_field(path: str, mode: str):
    """A function from image coordinates to ink in [0, 1], bilinear between
    pixel centers. `dark` reads neutral dark marks on a light ground and
    ignores saturated color such as a red seal. `light` reads brightness."""
    width, height, raw = decode(path)
    ink = [0.0] * (width * height)
    for i in range(width * height):
        r, g, b = raw[3 * i], raw[3 * i + 1], raw[3 * i + 2]
        if mode == "dark":
            darkness = 1 - max(r, g, b) / 255
            ink[i] = darkness
        else:
            ink[i] = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255

    def sample(x, y):
        x, y = x - 0.5, y - 0.5
        if x < 0 or y < 0 or x > width - 1 or y > height - 1:
            return 0.0
        x0, y0 = min(int(x), width - 2), min(int(y), height - 2)
        fx, fy = x - x0, y - y0
        i = y0 * width + x0
        top = ink[i] * (1 - fx) + ink[i + 1] * fx
        bottom = ink[i + width] * (1 - fx) + ink[i + width + 1] * fx
        return top * (1 - fy) + bottom * fy

    return sample


def march(grid, columns, rows, level):
    """Closed outlines of the region where grid > level, by marching squares
    with linear interpolation. Ink lies to the left of each directed edge, so
    a nonzero fill of the result is that region."""
    def value(c, r):
        return grid[r * columns + c] if 0 <= c < columns and 0 <= r < rows else 0.0

    def cross(a, b, va, vb):
        t = (level - va) / (vb - va)
        return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)

    edges = {}
    for r in range(-1, rows):
        for c in range(-1, columns):
            corners = [(c, r), (c + 1, r), (c + 1, r + 1), (c, r + 1)]
            values = [value(*p) for p in corners]
            inside = [v > level for v in values]
            if all(inside) or not any(inside):
                continue
            crossings = {}
            for k in range(4):
                j = (k + 1) % 4
                if inside[k] != inside[j]:
                    crossings[k] = cross(corners[k], corners[j], values[k], values[j])
            # Walk each inside corner run: enter on the side before it, leave after.
            segments = []
            for k in range(4):
                if inside[k] and not inside[(k - 1) % 4]:
                    j = k
                    while inside[(j + 1) % 4]:
                        j = (j + 1) % 4
                    segments.append((crossings[j], crossings[(k - 1) % 4]))
            for a, b in segments:
                edges[(round(a[0], 6), round(a[1], 6))] = b
    loops = []
    while edges:
        start, nxt = edges.popitem()
        loop = [start]
        while True:
            key = (round(nxt[0], 6), round(nxt[1], 6))
            if key == start or key not in edges:
                break
            loop.append(key)
            nxt = edges.pop(key)
        if len(loop) >= 3:
            loops.append(loop)
    return loops


def area(loop):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(loop, loop[1:] + loop[:1])) / 2


def simplify(loop, tolerance):
    """Douglas-Peucker on a closed loop, split at its two farthest points."""
    if len(loop) < 8:
        return loop

    def reduce(points):
        keep = [0, len(points) - 1]
        stack = [(0, len(points) - 1)]
        while stack:
            lo, hi = stack.pop()
            a, b = points[lo], points[hi]
            span = math.dist(a, b) or 1e-12
            worst, index = 0.0, None
            for k in range(lo + 1, hi):
                p = points[k]
                d = abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / span
                if d > worst:
                    worst, index = d, k
            if index is not None and worst > tolerance:
                keep.append(index)
                stack += [(lo, index), (index, hi)]
        return [points[k] for k in sorted(keep)]

    far = max(range(len(loop)), key=lambda k: math.dist(loop[0], loop[k]))
    first, second = loop[: far + 1], loop[far:] + loop[:1]
    return reduce(first)[:-1] + reduce(second)[:-1]


def trace(args):
    contour = contours(args.guide)[0]
    sample = ink_field(args.image, args.mode)
    across = args.width / args.height
    pitch = args.pitch  # strip units per grid cell
    columns = int(contour.length / across / pitch) + 1
    rows = int(args.height / pitch) + 1
    grid = [0.0] * (columns * rows)
    for c in range(columns):
        (px, py), (tx, ty) = contour.frame(c * pitch * across)
        for r in range(rows):
            offset = (r * pitch - args.height / 2) * across
            grid[r * columns + c] = sample(px - ty * offset, py + tx * offset)
    loops = march(grid, columns, rows, args.level)
    subpaths = []
    for loop in loops:
        if abs(area(loop)) * pitch * pitch < args.speck:
            continue
        loop = simplify([(x * pitch, y * pitch) for x, y in loop], args.tolerance)
        if len(loop) >= 3:
            subpaths.append([("M", loop[0])] + [("L", p) for p in loop[1:]] + [("Z",)])
    write_svg((columns - 1) * pitch, args.height, subpaths, note=args.credit)


# --- commands --------------------------------------------------------------


def run_unbend(args):
    _, _, subpaths = read_paths(args.artwork)
    k = args.scale
    subpaths = [[(seg[0], *[(p[0] * k, p[1] * k) for p in seg[1:]]) for seg in sub] for sub in subpaths]
    contour = contours(args.guide)[0]
    length, height, strip = unbend(subpaths, contour, args.width, args.height, args.longest)
    write_svg(length, height, strip, note=args.credit, digits=args.digits)


def run_bend(args):
    strip = read_paths(args.strip)
    out = []
    for contour in contours(args.guide):
        out += bend(strip, contour, args.width, (args.start, args.end), args.longest)
    write_svg(args.canvas[0], args.canvas[1], out, fill=args.fill, digits=args.digits)


def spline(u, x1, y1, x2, y2):
    """The y of a unit cubic Bezier ease at x = u."""
    if u <= 0 or u >= 1:
        return min(1.0, max(0.0, u))
    low, high = 0.0, 1.0
    for _ in range(60):
        t = (low + high) / 2
        if 3 * (1 - t) ** 2 * t * x1 + 3 * (1 - t) * t * t * x2 + t ** 3 < u:
            low = t
        else:
            high = t
    t = (low + high) / 2
    return 3 * (1 - t) ** 2 * t * y1 + 3 * (1 - t) * t * t * y2 + t ** 3


def sample_track(node, name, frame):
    """A scalar attribute with optional frame keys, at an integer frame."""
    value = float(node.get(name))
    for animate in node.findall("animate"):
        if animate.get("attributeName") != name:
            continue
        keys = [(int(k.get("frame")), float(k.get("value")), k) for k in animate.findall("key")]
        if frame < keys[0][0]:
            return value
        for (f0, v0, key), (f1, v1, _) in zip(keys, keys[1:]):
            if f0 <= frame < f1:
                u = (frame - f0) / (f1 - f0)
                ease = key.get("ease", "linear")
                if ease == "hold":
                    u = 0.0
                elif ease == "spline":
                    u = spline(u, *(float(n) for n in key.get("keySplines").split()))
                return v0 + (v1 - v0) * u
        if frame == keys[-1][0] or animate.get("fill") == "freeze":
            return keys[-1][1]
    return value


def run_bake(args):
    """Rewrite a scene for a reader with no brush. Each brushed stroke on a
    static open path becomes a filled shape.

    `--as keys` gives its path data one key per frame, which reproduces the
    brush at every authored frame. With `--ease linear` every key has the
    same commands, so a reader that interpolates path data can move between
    them. `--as matte` draws the finished mark once and reveals it through a
    plain trimmed stroke, which cuts the mark flat where the brush would
    have carried its tail."""
    tree = ET.parse(args.scene)
    root = tree.getroot()
    base = args.scene.rsplit("/", 1)[0] if "/" in args.scene else "."
    frames = range(args.first, args.last + 1)
    for parent in list(root.iter()):
        for shape in list(parent):
            path = shape.find("path") if shape.tag == "shape" else None
            if path is None:
                continue
            for stroke in shape.findall("stroke"):
                brush = stroke.find("brush")
                if brush is None or brush.get("type") != "stretch":
                    continue
                strip = read_paths(f"{base}/{brush.get('href')}")
                guides = contours(path.get("d"))
                trim = stroke.find("trim")
                samples = []
                for frame in frames:
                    interval = (0.0, 1.0)
                    if trim is not None:
                        interval = (sample_track(trim, "start", frame), sample_track(trim, "end", frame))
                    samples.append((sample_track(stroke, "stroke-width", frame), interval))
                widest = max(
                    max((b - a) * guide.length / strip[0], width / strip[1])
                    for width, (a, b) in samples for guide in guides
                )
                split = args.longest / widest
                values = []
                for width, interval in samples:
                    outline = []
                    if args.ease == "linear" or (interval[1] > interval[0] and width > 0):
                        for guide in guides:
                            outline += bend(strip, guide, width, interval, split=split)
                    values.append(path_data(outline, args.digits))

                baked = ET.Element("shape", dict(shape.attrib))
                fill = ET.Element("fill")
                fill.extend(stroke.findall("paint"))
                if args.form == "keys":
                    still = ET.SubElement(baked, "path", {"d": values[-1]})
                    track = ET.SubElement(still, "animate", {"attributeName": "d", "fill": "freeze"})
                    for index, (frame, value) in enumerate(zip(frames, values)):
                        held = 0 < index < len(values) - 1 and values[index - 1] == value == values[index + 1]
                        if not held:
                            ET.SubElement(track, "key", {"frame": str(frame), "value": value, "ease": args.ease})
                    track[-1].attrib.pop("ease")
                    baked.append(fill)
                else:
                    whole = []
                    for guide in guides:
                        whole += bend(strip, guide, float(stroke.get("stroke-width")), split=split)
                    ET.SubElement(baked, "path", {"d": path_data(whole, args.digits)})
                    baked.append(fill)
                    mask = ET.SubElement(baked, "mask", {"type": "alpha"})
                    source = ET.SubElement(mask, "shape")
                    ET.SubElement(source, "path", {"d": path.get("d")})
                    reveal = ET.SubElement(source, "stroke", {"stroke-width": stroke.get("stroke-width")})
                    reveal.extend(stroke.findall("animate"))
                    if trim is not None:
                        reveal.append(trim)
                    solid = ET.SubElement(ET.SubElement(reveal, "paint"), "solid")
                    solid.set("color", "#FFFFFFFF")
                parent.insert(list(parent).index(shape) + 1, baked)
                shape.remove(stroke)
            if all(child.tag == "path" for child in shape):
                parent.remove(shape)
    ET.indent(tree, "  ")
    tree.write(sys.stdout, encoding="unicode")
    sys.stdout.write("\n")


def rasterize(subpaths, columns, rows, scale=1.0, rows_per_pixel=16):
    """Nonzero coverage of filled outlines on a pixel grid. Horizontal
    coverage is exact. Vertical coverage averages `rows_per_pixel` lines."""
    lines = [[] for _ in range(rows * rows_per_pixel)]
    for subpath in subpaths:
        points, _ = flatten(subpath, 0.25 / scale)
        points = [(x * scale, y * scale) for x, y in points]
        for a, b in zip(points, points[1:] + points[:1]):
            if a[1] == b[1]:
                continue
            direction = 1 if b[1] > a[1] else -1
            low, high = (a, b) if a[1] < b[1] else (b, a)
            first = max(0, math.ceil(low[1] * rows_per_pixel - 0.5))
            last = min(len(lines) - 1, math.ceil(high[1] * rows_per_pixel - 0.5) - 1)
            for k in range(first, last + 1):
                t = ((k + 0.5) / rows_per_pixel - low[1]) / (high[1] - low[1])
                lines[k].append((low[0] + (high[0] - low[0]) * t, direction))
    cover = [0.0] * (columns * rows)
    weight = 1 / rows_per_pixel
    for k, crossings in enumerate(lines):
        crossings.sort()
        base = (k // rows_per_pixel) * columns
        winding = 0
        for (x0, direction), (x1, _) in zip(crossings, crossings[1:]):
            winding += direction
            x0, x1 = max(x0, 0.0), min(x1, float(columns))
            if winding == 0 or x1 <= x0:
                continue
            first, last = int(x0), min(int(x1), columns - 1)
            if first == last:
                cover[base + first] += (x1 - x0) * weight
                continue
            cover[base + first] += (first + 1 - x0) * weight
            for column in range(first + 1, last):
                cover[base + column] += weight
            cover[base + last] += (x1 - last) * weight
    return cover


def run_compare(args):
    """Compare the ink of a rendered frame with reference artwork drawn at
    `--scale`. Ink is the position of each pixel between paper and ink."""
    paper = [int(args.paper[i:i + 2], 16) for i in (1, 3, 5)]
    ink = [int(args.ink[i:i + 2], 16) for i in (1, 3, 5)]
    axis = [i - p for i, p in zip(ink, paper)]
    norm = sum(a * a for a in axis)

    def inked(path):
        columns, rows, raw = decode(path)
        out = []
        for i in range(columns * rows):
            c = sum((raw[3 * i + k] - paper[k]) * axis[k] for k in range(3)) / norm
            out.append(min(1.0, max(0.0, c)))
        return columns, rows, out

    columns, rows, got = inked(args.render)
    if args.reference.endswith(".svg"):
        _, _, subpaths = read_paths(args.reference)
        wanted = rasterize(subpaths, columns, rows, args.scale)
    else:
        size = inked(args.reference)
        if size[:2] != (columns, rows):
            raise SystemExit("the two frames differ in size")
        wanted = size[2]
    differences = [abs(a - b) for a, b in zip(got, wanted)]
    both = sum(1 for a, b in zip(got, wanted) if a >= 0.5 and b >= 0.5)
    either = sum(1 for a, b in zip(got, wanted) if a >= 0.5 or b >= 0.5)
    print(f"canvas             {columns} x {rows}")
    print(f"reference ink      {sum(wanted):.1f} px")
    print(f"rendered ink       {sum(got):.1f} px")
    print(f"overlap / union    {both / either:.5f}")
    print(f"mean difference    {sum(differences) / len(differences):.5f}")
    print(f"largest difference {max(differences):.3f}")
    for level in (0.25, 0.5):
        print(f"pixels off by more than {level}: {sum(1 for d in differences if d > level)}")
    if args.picture:
        pixels = bytearray()
        for a, b in zip(got, wanted):
            shade = 255 - round(255 * min(a, b) * 0.55)
            extra, missing = max(0.0, a - b), max(0.0, b - a)
            pixels += bytes((
                round(shade * (1 - missing)), round(shade * (1 - extra) * (1 - missing)),
                round(shade * (1 - extra)),
            ))
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{columns}x{rows}", "-i", "-", args.picture],
            input=bytes(pixels), check=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)

    u = commands.add_parser("unbend")
    u.add_argument("artwork")
    u.add_argument("--guide", required=True, help="path data of the contour the mark follows")
    u.add_argument("--width", type=float, required=True, help="stroke width the strip height stands for")
    u.add_argument("--height", type=float, default=100)
    u.add_argument("--scale", type=float, default=1.0, help="scale the artwork into the guide's units first")
    u.add_argument("--longest", type=float, default=2.0, help="longest outline piece before refitting")
    u.add_argument("--digits", type=int, default=2)
    u.add_argument("--credit", default="")
    u.set_defaults(run=run_unbend)

    t = commands.add_parser("trace")
    t.add_argument("image")
    t.add_argument("--guide", required=True)
    t.add_argument("--width", type=float, required=True)
    t.add_argument("--height", type=float, default=100)
    t.add_argument("--mode", choices=["dark", "light"], default="dark")
    t.add_argument("--level", type=float, default=0.5)
    t.add_argument("--pitch", type=float, default=0.5, help="strip units between samples")
    t.add_argument("--tolerance", type=float, default=0.15, help="outline simplification in strip units")
    t.add_argument("--speck", type=float, default=0.5, help="drop outlines smaller than this area")
    t.add_argument("--credit", default="")
    t.set_defaults(run=trace)

    b = commands.add_parser("bend")
    b.add_argument("strip")
    b.add_argument("--guide", required=True)
    b.add_argument("--width", type=float, required=True, help="stroke width in guide units")
    b.add_argument("--start", type=float, default=0.0)
    b.add_argument("--end", type=float, default=1.0)
    b.add_argument("--canvas", type=float, nargs=2, required=True)
    b.add_argument("--fill", default="#000000")
    b.add_argument("--longest", type=float, default=2.0)
    b.add_argument("--digits", type=int, default=2)
    b.set_defaults(run=run_bend)

    k = commands.add_parser("bake")
    k.add_argument("scene")
    k.add_argument("--first", type=int, default=0)
    k.add_argument("--last", type=int, required=True)
    k.add_argument("--as", dest="form", choices=["keys", "matte"], default="keys")
    k.add_argument("--ease", choices=["hold", "linear"], default="hold", help="how a reader moves between keys")
    k.add_argument("--longest", type=float, default=2.0, help="longest outline piece at the widest frame")
    k.add_argument("--digits", type=int, default=2)
    k.set_defaults(run=run_bake)

    r = commands.add_parser("ring")
    r.add_argument("--center", type=float, nargs=2, required=True)
    r.add_argument("--radius", type=float, nargs=2, required=True, help="radius at the start and at the end")
    r.add_argument("--from", dest="start", type=float, required=True, help="start angle in degrees, clockwise from +x")
    r.add_argument("--sweep", type=float, required=True, help="degrees travelled, negative for counterclockwise")
    r.add_argument("--pieces", type=int, default=16)
    r.set_defaults(run=lambda a: print(ring_guide(*a.center, *a.radius, a.start, a.sweep, a.pieces)))

    c = commands.add_parser("compare")
    c.add_argument("render", help="a rendered frame")
    c.add_argument("reference", help="an SVG of filled paths, or another frame of the same size")
    c.add_argument("--scale", type=float, default=1.0, help="reference units to frame pixels")
    c.add_argument("--paper", default="#FFFFFF")
    c.add_argument("--ink", default="#000000")
    c.add_argument("--picture", help="write a picture: red is extra ink, blue is missing ink")
    c.set_defaults(run=run_compare)

    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
