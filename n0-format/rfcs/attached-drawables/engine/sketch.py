"""Reference resolver for attached drawables. Disposable: it exists to run the cases.

A drawable's host is the nearest enclosing shape, or the scene. `u` and `v`,
`along`, or `vertex` name the point of the host's geometry where the
drawable's origin sits. Evaluation is one pass down the tree: sample, build
the host's geometry, place what is attached, recurse.

Limits of this sketch, which are not limits of the rules: no elliptical arcs
in path data, one shared corner radius on a rectangle, bounds of a boolean
only for a union, unshaped text, and no referenced sources. The draft leaves
interpolation of `points` and `d` open; two values of the same shape are
mixed number by number here.
"""

from __future__ import annotations

import bisect
import math
import os
import re
import sys
from collections import namedtuple
from typing import List, Optional, Tuple

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

DRAWABLE = ("shape", "group", "sequence")
GEOMETRY = ("rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "boolean")
LOCATORS = ("u", "v", "along", "vertex")
NUM = re.compile(r"[-+]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)(?:[eE][-+]?[0-9]+)?")
COLOR = re.compile(r"^#[0-9a-fA-F]{8}$")
Font = namedtuple("Font", "family weight size")
IDENTITY = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)


# Matrices are (a, b, c, d, e, f): x' = a x + c y + e, y' = b x + d y + f.

def mul(m, n):
    a, b, c, d, e, f = m
    g, h, i, j, k, l = n
    return (a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f)


def apply(m, p):
    return (m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5])


def invert(m):
    a, b, c, d, e, f = m
    det = a * d - b * c
    if abs(det) < 1e-12:
        return None
    return (d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det)


def translate(x, y):
    return (1.0, 0.0, 0.0, 1.0, x, y)


def rotate(degrees):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return (c, s, -s, c, 0.0, 0.0)


# Sampling

def seconds(text: str) -> float:
    text = text.strip().rstrip("s")
    if "/" in text:
        a, b = text.split("/")
        return float(a) / float(b)
    return float(text)


def frame_rate(root) -> float:
    text = root.get("frame-rate", "24")
    if "/" in text:
        a, b = text.split("/")
        return float(a) / float(b)
    return float(text)


def _key_time(key, rate):
    if key.get("frame") is not None:
        return float(key.get("frame"))
    return seconds(key.get("time")) * rate


def _eased(key, u):
    kind = key.get("ease", "linear")
    if kind == "hold":
        return 0.0
    if kind == "spline":
        x1, y1, x2, y2 = (float(v) for v in key.get("keySplines").split())
        lo, hi = 0.0, 1.0
        for _ in range(40):
            s = (lo + hi) / 2
            x = 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s * s * x2 + s ** 3
            lo, hi = (s, hi) if x < u else (lo, s)
        s = (lo + hi) / 2
        return 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s * s * y2 + s ** 3
    return u


def _mix(a: str, b: str, f: float) -> str:
    if f <= 0:
        return a
    if COLOR.match(a) and COLOR.match(b):
        ca = [int(a[i:i + 2], 16) for i in (1, 3, 5, 7)]
        cb = [int(b[i:i + 2], 16) for i in (1, 3, 5, 7)]
        return "#" + "".join("%02X" % round(x + (y - x) * f) for x, y in zip(ca, cb))
    na, nb = NUM.findall(a), NUM.findall(b)
    if len(na) != len(nb) or " ".join(NUM.sub("#", a).split()) != " ".join(NUM.sub("#", b).split()):
        return a
    mixed = iter(repr(float(x) + (float(y) - float(x)) * f) for x, y in zip(na, nb))
    return NUM.sub(lambda _: next(mixed), a)


def tracks(el, name: str):
    return [t for t in el.findall("animate") if t.get("attributeName") == name and t.findall("key")]


def sample(el, name: str, t: float, rate: float, base: Optional[str] = None) -> Optional[str]:
    """The value of one property at frame `t`: the winning track, or the authored base."""
    best = None
    for order, track in enumerate(tracks(el, name)):
        keys = track.findall("key")
        times = [_key_time(k, rate) for k in keys]
        begin, length, count = times[0], times[-1] - times[0], int(track.get("repeatCount", "1"))
        if t < begin:
            continue
        if length <= 0 or t >= begin + count * length:
            if track.get("fill") != "freeze":
                continue
            value = keys[-1].get("value")
        else:
            q = begin + ((t - begin) % length)
            j = max(i for i, at in enumerate(times[:-1]) if at <= q)
            u = (q - times[j]) / (times[j + 1] - times[j])
            value = _mix(keys[j].get("value"), keys[j + 1].get("value"), _eased(keys[j], u))
        if best is None or (begin, order) >= best[0]:
            best = ((begin, order), value)
    if best:
        return best[1]
    return el.get(name) if base is None else base


def authored(el, name: str) -> List[str]:
    """Every value the source gives a property: its base and each key."""
    values = [el.get(name)] if el.get(name) is not None else []
    for track in tracks(el, name):
        values += [k.get("value") for k in track.findall("key")]
    return values


def as_number(text: Optional[str]) -> Optional[float]:
    if text is None or not NUM.fullmatch(text.strip()):
        return None
    value = float(text)
    return value if math.isfinite(value) else None


def last_frame(root, rate: float) -> float:
    end = 0.0
    for track in root.iter("animate"):
        keys = track.findall("key")
        if keys:
            times = [_key_time(k, rate) for k in keys]
            end = max(end, times[0] + int(track.get("repeatCount", "1")) * (times[-1] - times[0]))
    for placement in root.iter("sequence"):
        if placement.get("begin") and placement.get("dur"):
            end = max(end, (seconds(placement.get("begin")) + seconds(placement.get("dur"))) * rate)
    return end


# Geometry

def _bisect(arriving: float, leaving: float) -> float:
    turn = (leaving - arriving + 180) % 360 - 180
    return leaving if abs(abs(turn) - 180) < 1e-9 else arriving + turn / 2


class Geo:
    """A host's geometry at one instant: its bounds, and when it has one, a directed contour and its vertices."""

    def __init__(self, pts=None, closed=False, marks=None, box=None, text=None, single=True, corners=None):
        self.pts: List[Tuple[float, float]] = pts or []
        self.closed = closed
        self.marks: List[int] = marks or []
        self.text = text
        self.empty = not self.pts and box is None
        self.contour = single and text is None and bool(self.pts)
        # Indices of points where the contour may turn sharply. The other joints are a curve's flattening.
        self.corners = set(range(len(self.pts))) if corners is None else set(corners)
        self.cum = [0.0]
        for p, q in zip(self.pts, self.pts[1:]):
            self.cum.append(self.cum[-1] + math.hypot(q[0] - p[0], q[1] - p[1]))
        # Stretches of positive length: start distance, end distance, direction, index of the point they start at.
        self.runs = [(a, b, math.degrees(math.atan2(q[1] - p[1], q[0] - p[0])), i)
                     for i, (p, q, a, b) in enumerate(zip(self.pts, self.pts[1:], self.cum, self.cum[1:])) if b > a]
        if box is None:
            xs, ys = [p[0] for p in self.pts] or [0.0], [p[1] for p in self.pts] or [0.0]
            box = (min(xs), min(ys), max(xs), max(ys))
        self.box = box

    @property
    def length(self):
        return self.cum[-1]

    def point(self, s: float) -> Tuple[float, float]:
        if len(self.pts) < 2 or self.length <= 0:
            return self.pts[0] if self.pts else (0.0, 0.0)
        s = min(max(s, 0.0), self.length)
        i = min(bisect.bisect_right(self.cum, s) - 1, len(self.pts) - 2)
        (x0, y0), (x1, y1) = self.pts[i], self.pts[i + 1]
        f = (s - self.cum[i]) / ((self.cum[i + 1] - self.cum[i]) or 1.0)
        return x0 + (x1 - x0) * f, y0 + (y1 - y0) * f

    def _joint(self, before, after, halfway):
        """Direction where stretch `before` meets stretch `after`. A smooth joint is the curve's tangent."""
        sharp = any(i in self.corners for i in range(self.runs[before][3] + 1, self.runs[after][3] + 1)) \
            if after > before else (0 in self.corners or len(self.pts) - 1 in self.corners)
        if halfway or not sharp:
            return _bisect(self.runs[before][2], self.runs[after][2])
        return self.runs[after][2]

    def direction(self, s: float, halfway: bool = False) -> float:
        """The way the contour leaves distance `s`. With `halfway`, a corner faces between arriving and leaving."""
        if not self.runs:
            return 0.0
        eps = 1e-9 * max(1.0, self.length)
        starts = [r[0] for r in self.runs]
        k = min(max(bisect.bisect_right(starts, s + eps) - 1, 0), len(self.runs) - 1)
        last = len(self.runs) - 1
        if abs(s - self.runs[k][0]) <= eps:                       # at the start of stretch k
            if k > 0:
                return self._joint(k - 1, k, halfway)
            return self._joint(last, 0, halfway) if self.closed else self.runs[0][2]
        if k == last and abs(s - self.runs[k][1]) <= eps:         # at the very end
            return self._joint(last, 0, halfway) if self.closed else self.runs[last][2]
        return self.runs[k][2]

    def along(self, share: float) -> Tuple[float, float, float]:
        share = share - math.floor(share) if self.closed else min(max(share, 0.0), 1.0)
        s = share * self.length
        return self.point(s) + (self.direction(s),)

    def vertex(self, v: float) -> Tuple[float, float, float]:
        """Vertex `v`. A fraction is a share of the length of the stretch to the next vertex."""
        n = len(self.marks)
        whole = abs(v - round(v)) < 1e-6
        if whole:
            v = float(round(v))
        stops = self.marks + ([len(self.pts) - 1] if self.closed else [])
        v = v % n if self.closed else min(max(v, 0.0), n - 1.0)
        if len(stops) < 2:
            return self.pts[stops[0]] + (0.0,)
        i = min(int(math.floor(v)), len(stops) - 2)
        a, b = self.cum[stops[i]], self.cum[stops[i + 1]]
        s = a + (b - a) * (v - i)
        return self.point(s) + (self.direction(s, halfway=whole),)

    def slice(self, start: float, end: float) -> List[Tuple[float, float]]:
        """The contour between two shares of an open contour, for a trimmed stroke."""
        if end <= start or self.length <= 0:
            return []
        a, b = start * self.length, end * self.length
        return [self.point(a)] + [p for p, c in zip(self.pts, self.cum) if a < c < b] + [self.point(b)]


class Malformed(ValueError):
    pass


def _subpaths(d: str):
    """Path data as subpaths of flattened points. Raises Malformed for data the draft rejects as a whole."""
    token = r"[MmLlHhVvCcSsQqTtZzAa]|" + NUM.pattern
    if not re.fullmatch(r"(?:\s|,|" + token + r")*", d):
        raise Malformed("path data is malformed")
    tokens = re.findall(token, d)
    subs, cur = [], None
    here = start = (0.0, 0.0)
    control, last, command, i = None, "", "", 0

    def take(n):
        nonlocal i
        chunk = tokens[i:i + n]
        if len(chunk) < n or any(c.isalpha() for c in chunk):
            raise Malformed("path data is malformed")
        values = [float(v) for v in chunk]
        if not all(math.isfinite(v) for v in values):
            raise Malformed("path data has a number that is not finite")
        i += n
        return values

    def begin(point):
        nonlocal cur
        cur = dict(pts=[point], marks=[0], closed=False)
        subs.append(cur)

    def curve(points):
        for s in range(1, 33):
            t = s / 32
            level = list(points)
            while len(level) > 1:
                level = [(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t) for p, q in zip(level, level[1:])]
            cur["pts"].append(level[0])
        cur["marks"].append(len(cur["pts"]) - 1)

    if tokens and tokens[0] not in "Mm":
        raise Malformed("path data must start with a move")
    while i < len(tokens):
        if tokens[i].isalpha():
            command = tokens[i]
            i += 1
            if command in "Zz":
                if cur is None:
                    raise Malformed("path data is malformed")
                cur["pts"].append(start)     # the closing stretch, which may have no length
                cur["closed"], here, last = True, start, "Z"
                continue
        elif command in "Zz":
            raise Malformed("path data is malformed")
        rel, op = command.islower(), command.upper()
        ox, oy = here if rel else (0.0, 0.0)
        if op == "A":
            raise Malformed("sketch: arcs in path data are not read")
        if op == "M":
            x, y = take(2)
            here = start = (ox + x, oy + y)
            begin(here)
            command = "l" if rel else "L"
            last = "M"
            continue
        if cur["closed"]:
            begin(start)                     # a command after a close starts a new subpath at the same point
        if op in "LHV":
            if op == "L":
                x, y = take(2)
                here = (ox + x, oy + y)
            elif op == "H":
                here = (ox + take(1)[0], here[1])
            else:
                here = (here[0], oy + take(1)[0])
            cur["pts"].append(here)
            cur["marks"].append(len(cur["pts"]) - 1)
        elif op in "CS":
            if op == "C":
                x1, y1 = take(2)
                c1 = (ox + x1, oy + y1)
            else:
                c1 = (2 * here[0] - control[0], 2 * here[1] - control[1]) if last in "CS" and control else here
            x2, y2, x, y = take(4)
            c2, end = (ox + x2, oy + y2), (ox + x, oy + y)
            curve([here, c1, c2, end])
            control, here = c2, end
        else:
            if op == "Q":
                x1, y1 = take(2)
                c1 = (ox + x1, oy + y1)
            else:
                c1 = (2 * here[0] - control[0], 2 * here[1] - control[1]) if last in "QT" and control else here
            x, y = take(2)
            end = (ox + x, oy + y)
            curve([here, c1, end])
            control, here = c1, end
        last = op
    return subs


def _path(d: str, report) -> Geo:
    try:
        subs = _subpaths(d or "")
    except Malformed as error:
        report(str(error) if str(error).startswith("sketch") else f"{error}; the path draws nothing")
        return Geo()
    if not subs:
        return Geo()
    if len(subs) == 1:
        return Geo(subs[0]["pts"], subs[0]["closed"], subs[0]["marks"], corners=subs[0]["marks"] + [len(subs[0]["pts"]) - 1])
    xs, ys = [p[0] for sub in subs for p in sub["pts"]], [p[1] for sub in subs for p in sub["pts"]]
    return Geo(box=(min(xs), min(ys), max(xs), max(ys)), single=False)


def _rect(x, y, w, h, r) -> Geo:
    r = max(0.0, min(r, w / 2, h / 2))
    if r <= 0:
        return Geo([(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)], True, [], (x, y, x + w, y + h))
    pts = [(x + r, y)]
    for cx, cy, a0 in ((x + w - r, y + r, -90), (x + w - r, y + h - r, 0), (x + r, y + h - r, 90), (x + r, y + r, 180)):
        for s in range(0, 9):
            a = math.radians(a0 + 90 * s / 8)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    pts.append(pts[0])
    return Geo(pts, True, [], (x, y, x + w, y + h), corners=[])


def break_lines(measure, copy: str, font: Font, inline: Optional[float]) -> List[Tuple[str, float]]:
    """Line feeds, greedy soft breaks at spaces, an unbreakable word may overflow, spaces at a soft break are dropped."""
    lines: List[Tuple[str, float]] = []
    for paragraph in copy.split("\n"):
        if inline is None:
            lines.append((paragraph, measure.advance(paragraph, font)))
            continue
        current = ""
        for word in re.findall(r"\s*\S+|\s+$", paragraph) or [""]:
            trial = current + word
            if current and measure.advance(trial.rstrip(" "), font) > inline + 1e-9:
                lines.append((current.rstrip(" "), measure.advance(current.rstrip(" "), font)))
                current = word.lstrip(" ")
            else:
                current = trial
        lines.append((current, measure.advance(current, font)))
    return lines


def geometry(el, t, rate, measure, report, operands=None) -> Geo:
    def n(name, default=0.0):
        value = sample(el, name, t, rate)
        if value is None:
            return default
        number = as_number(value)
        if number is None:
            report(f"{el.tag} {name}=\"{value}\" is not a finite number")
            return default
        return number

    tag = el.tag
    if tag == "rect":
        if any(el.get(f"corner-{c}-radius") for c in ("top-left", "top-right", "bottom-right", "bottom-left")):
            report("sketch: one shared corner radius is read")
        return _rect(n("x"), n("y"), max(n("width"), 0.0), max(n("height"), 0.0), n("corner-radius"))
    if tag in ("circle", "ellipse"):
        cx, cy = n("cx"), n("cy")
        rx, ry = (n("r"), n("r")) if tag == "circle" else (n("rx"), n("ry"))
        # Start at the rightmost point and travel clockwise, the direction a trim uses.
        pts = [(cx + rx * math.cos(2 * math.pi * s / 96), cy + ry * math.sin(2 * math.pi * s / 96)) for s in range(96)]
        return Geo(pts + [pts[0]], True, [], (cx - rx, cy - ry, cx + rx, cy + ry), corners=[])
    if tag == "line":
        return Geo([(n("x1"), n("y1")), (n("x2"), n("y2"))], False, [0, 1])
    if tag in ("polyline", "polygon"):
        values = [float(v) for v in NUM.findall(sample(el, "points", t, rate) or "")]
        if not all(math.isfinite(v) for v in values):
            report(f"{tag} points has a number that is not finite; it draws nothing")
            return Geo()
        pts = list(zip(values[0::2], values[1::2]))
        marks = list(range(len(pts)))
        if tag == "polygon" and pts:
            pts.append(pts[0])
        return Geo(pts, tag == "polygon" and bool(pts), marks)
    if tag == "path":
        return _path(sample(el, "d", t, rate) or "", report)
    if tag == "text":
        font = Font(sample(el, "font-family", t, rate), int(sample(el, "font-weight", t, rate) or 400), n("font-size", 16.0))
        copy = sample(el, "value", t, rate, base=el.text or "")
        inline = as_number(sample(el, "inline-size", t, rate))
        broken = break_lines(measure, copy, font, inline)
        lines, widths = [b[0] for b in broken], [b[1] for b in broken]
        width = inline if inline is not None else (max(widths) if widths else 0.0)
        share = {"start": 0.0, "middle": 0.5, "end": 1.0}.get(sample(el, "text-anchor", t, rate) or "start", 0.0)
        x, y, lead = n("x"), n("y"), n("line-height", 1.2 * font.size)
        left, top = x - share * width, y - measure.ascent(font)
        box = (left, top, left + width, y + (len(lines) - 1) * lead + measure.descent(font))
        return Geo(box=box, text=dict(font=font, lines=lines, widths=widths, share=share, x=x, y=y, lead=lead))
    if tag == "boolean":
        boxes = []
        for geo, own in operands or []:
            x0, y0, x1, y1 = geo.box
            corners = [apply(own, p) for p in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]
            boxes.append((min(c[0] for c in corners), min(c[1] for c in corners), max(c[0] for c in corners), max(c[1] for c in corners)))
        if el.get("type") != "union":
            report("sketch: the bounds of a boolean are read only for a union")
        if not boxes:
            return Geo()
        geo = Geo(box=(min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes)))
        geo.contour = False
        return geo
    return Geo()


# The resolved tree

class Placed:
    """One drawable at one instant."""

    def __init__(self, el, path, parent, host, role="drawable"):
        self.el, self.path, self.parent, self.host, self.role = el, path, parent, host, role
        self.kind = el.tag
        self.children: List["Placed"] = []   # drawables, in document order
        self.mask: Optional["Placed"] = None
        self.under = False                    # written before its host shape's geometry: painted beneath it
        self.active = True                    # False for a sequence outside its interval, and for what it holds
        self.t = 0.0                          # the frame its own properties are sampled at
        self.geo: Optional[Geo] = None
        self.geometry_el = None
        self.locator: Optional[dict] = None   # how the origin was placed on the host
        self.at = (0.0, 0.0, 0.0)             # the point of the host and the rotation it adds, in the parent's coordinates
        self.own = IDENTITY
        self.world = IDENTITY
        self.opacity = 1.0

    def walk(self):
        yield self
        if self.mask:
            yield from self.mask.walk()
        for child in self.children:
            yield from child.walk()

    @property
    def origin(self):
        return apply(self.world, (0.0, 0.0))

    @property
    def point(self):
        return apply(self.parent.world, self.at[:2]) if self.parent else (0.0, 0.0)

    @property
    def angle(self):
        return math.degrees(math.atan2(self.world[1], self.world[0]))


class Scene:
    def __init__(self, root, t, rate, width, height):
        self.root, self.t, self.rate, self.width, self.height = root, t, rate, width, height
        self.top: Optional[Placed] = None
        self.diagnostics: List[str] = []

    def find(self, path: str) -> Placed:
        for node in self.top.walk():
            if node.path == path:
                return node
        raise KeyError(path)


def own_transform(el, t, rate, report) -> Tuple[float, ...]:
    def n(name, default=0.0):
        value = sample(el, name, t, rate)
        if value is None:
            return default
        number = as_number(value)
        if number is None:
            report(f"{el.tag} {name}=\"{value}\" is not a finite number")
            return default
        return number

    px, py = n("pivot-x"), n("pivot-y")
    sx, sy, k = n("scale-x", 1.0), n("scale-y", 1.0), math.tan(math.radians(n("skew-x")))
    m = translate(n("translate-x") + px, n("translate-y") + py)
    m = mul(m, rotate(n("rotate")))
    m = mul(m, (1.0, 0.0, k, 1.0, 0.0, 0.0))
    m = mul(m, (sx, 0.0, 0.0, sy, 0.0, 0.0))
    return mul(m, translate(-px, -py))


def _has(el, name):
    return el.get(name) is not None or bool(tracks(el, name))


def _locate(node: Placed, t, rate, report):
    """One locator names the point of the host. A report is about this sample."""
    el, geo, where = node.el, node.host.geo, node.path
    kinds = [k for k in ("vertex", "along") if _has(el, k)] + (["u and v"] if _has(el, "u") or _has(el, "v") else [])
    orient = sample(el, "orient", t, rate)
    if orient not in (None, "none", "auto"):
        report(f"{where}: orient=\"{orient}\" is not a value")
        orient = None
    faces = orient == "auto"
    if node.role == "operand":
        if kinds or _has(el, "orient"):
            report(f"{where}: an operand of a boolean takes no locator")
        return
    if len(kinds) > 1:
        report(f"{where}: {' and '.join(kinds)} are different locators; none is used")
        return
    if faces and (not kinds or kinds[0] == "u and v"):
        report(f"{where}: orient needs along or vertex")
    if not kinds:
        return
    kind = kinds[0]
    values = {}
    for name in LOCATORS:
        if tracks(el, name) and el.get(name) is None:
            report(f"{where}: {name} is keyed and has no base")
            continue
        text = sample(el, name, t, rate)
        if text is not None:
            values[name] = as_number(text)
            if values[name] is None:
                report(f"{where}: {name}=\"{text}\" is not a finite number")
                del values[name]
    if kind == "u and v":
        x0, y0, x1, y1 = geo.box
        x = x0 + values["u"] * (x1 - x0) if "u" in values else 0.0
        y = y0 + values["v"] * (y1 - y0) if "v" in values else 0.0
        angle = 0.0
    elif geo.empty and geo.text is None and node.host.geometry_el is not None and node.host.geometry_el.tag != "boolean":
        return                                # a point list or path with no points: the origin
    elif not geo.contour:
        report(f"{where}: {kind} needs a host with one contour")
        return
    elif kind == "vertex" and not geo.marks:
        report(f"{where}: the host has no vertices")
        return
    elif kind not in values:
        return
    else:
        limit = 1.0 if kind == "along" else len(geo.marks) - 1.0
        if not geo.closed and not 0.0 <= values[kind] <= limit:
            report(f"{where}: {kind} is outside the open contour; the nearest end is used")
        x, y, angle = geo.along(values[kind]) if kind == "along" else geo.vertex(values[kind])
    if not (math.isfinite(x) and math.isfinite(y) and math.isfinite(angle)):
        report(f"{where}: the point is not finite; the locator is not used")
        return
    faces = faces and kind != "u and v"
    node.at = (x, y, angle if faces else 0.0)
    node.locator = dict(kind="uv" if kind == "u and v" else kind, orient=faces,
                        **{k: values[k] for k in (("u", "v") if kind == "u and v" else (kind,)) if k in values})


def resolve(root, t: float, measure, viewport: Optional[Tuple[float, float]] = None) -> Scene:
    rate = frame_rate(root)
    lone = (root.get("width") is None) != (root.get("height") is None)
    if root.get("width") is not None and root.get("height") is not None:
        width, height = float(root.get("width")), float(root.get("height"))
    else:
        width, height = viewport or (0.0, 0.0)
    scene = Scene(root, t, rate, width, height)
    report = scene.diagnostics.append
    if lone:
        report("scene: width and height go together")
    top = Placed(root, "", None, None)
    top.geo = _rect(0.0, 0.0, width, height, 0.0)
    top.t = t
    scene.top = top

    def place(node: Placed, container: Placed, tc: float):
        node.t, node.active = tc, container.active
        el = node.el
        if el.tag == "shape":
            geos = [c for c in el if c.tag in GEOMETRY]
            if geos:
                node.geometry_el = geos[0]
                operands = None
                if geos[0].tag == "boolean":
                    operands = []
                    for index, op in enumerate(c for c in geos[0] if c.tag == "shape"):
                        operand = Placed(op, f"{node.path}/operand{index}", node, node, "operand")
                        _locate(operand, tc, rate, report)
                        if any(c.tag in DRAWABLE for c in op):
                            report(f"{operand.path}: drawables inside an operand are not drawn")
                        inner = [c for c in op if c.tag in GEOMETRY]
                        if inner:
                            operands.append((geometry(inner[0], tc, rate, measure, report), own_transform(op, tc, rate, report)))
                node.geo = geometry(geos[0], tc, rate, measure, report, operands)
            else:
                node.geo = Geo()
        _locate(node, tc, rate, report)
        node.own = own_transform(el, tc, rate, report)
        x, y, angle = node.at
        node.world = mul(container.world, mul(mul(translate(x, y), rotate(angle)), node.own))
        node.opacity = as_number(sample(el, "opacity", tc, rate)) if sample(el, "opacity", tc, rate) is not None else 1.0
        if node.opacity is None:
            node.opacity = 1.0
        inner = tc
        if el.tag == "sequence":
            if el.get("href") is not None:
                report(f"sketch: {node.path}: referenced sources are not read")
            begin, dur = seconds(el.get("begin", "0s")) * rate, seconds(el.get("dur", "0s")) * rate
            node.active = node.active and begin <= tc < begin + dur
            inner = seconds(el.get("source-start", "0s")) * rate + (tc - begin)
        descend(node, inner)

    def descend(container: Placed, tc: float):
        host = container if container.kind in ("shape", "scene") else container.host
        index, seen_geometry = 0, False
        for el in container.el:
            if el.tag in GEOMETRY:
                seen_geometry = True
            elif el.tag == "mask":
                sources = [c for c in el if c.tag == "shape"]
                if sources:
                    container.mask = Placed(sources[0], f"{container.path}/mask".lstrip("/"), container, host, "mask")
                    place(container.mask, container, container.t)
            elif el.tag in DRAWABLE:
                node = Placed(el, f"{container.path}/{index}".lstrip("/"), container, host)
                node.under = container.kind == "shape" and not seen_geometry
                index += 1
                container.children.append(node)
                place(node, container, tc)

    descend(top, t)
    return scene


def paint_order(scene: Scene) -> List[str]:
    """The order in which shapes draw their own paint: beneath, the host, then above."""
    out: List[str] = []

    def visit(node: Placed):
        if not node.active:
            return
        if node.kind == "shape":
            for child in node.children:
                if child.under:
                    visit(child)
            out.append(node.path)
        for child in node.children:
            if not (node.kind == "shape" and child.under):
                visit(child)

    visit(scene.top)
    return out
