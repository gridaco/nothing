"""Reference resolver for the NCF anchored-layout study.

Disposable. It exists so that the rules in ../spec.md have run against the
cases in ../cases. The resolver is a pure function of a sampled scene, a
viewport and a text measurer. It writes nothing back to the source.

The abstractions a real implementation needs are few:

    Pin         one equation on one axis: own line = reference line ± gap.
                A keyed pin blends two such equations.
    box         two intervals in the drawable's own coordinates  (_extent)
    frame       the nearest enclosing box that has a size, in local coordinates
    leaning     a drawable whose pins reach the frame, directly or through siblings.
                A pinned group without a size does not carry its leaning children.
    measure     advance, ascent and descent of a face; the only outside input
    result      per drawable: a layout offset ℓ per axis, and the sizes it derived

Evaluation order, per sample:

1. Sample every property at the requested instant (Base when t is None).
2. Resolve the x axis for the whole tree, then the y axis. Within one sibling
   list: keep the pins that can be evaluated, drop every pin on a cycle, then
   place each drawable after the siblings it is pinned to. A group without a
   size that is itself pinned places the children it carries, is placed, and
   then places its leaning children against the frame. Each drawable is
   placed once per axis and nothing iterates.
3. Compose transforms on top of the resolved boxes.

Layout never reads translate, pivot, scale, skew, rotate, opacity or masks.

Limits of this prototype, not of the model: it recurses once per level of
group nesting (about 300 levels under CPython's default stack), text is
measured without shaping, and `boolean` geometry and decoded media have no box.
"""

from __future__ import annotations

import math
import os
import re
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from fractions import Fraction
from typing import Dict, List, Optional, Set, Tuple

X, Y = 0, 1
AXIS = ("horizontal", "vertical")
SIZE = ("width", "height")
ORIGIN = ("x", "y")
LO_PIN = ("left", "top")
HI_PIN = ("right", "bottom")
MID_PIN = ("center-x", "center-y")
PIN_AXIS = {
    "left": X, "center-x": X, "right": X,
    "top": Y, "center-y": Y, "bottom": Y, "baseline": Y,
}
BASELINES = ("baseline", "last-baseline")
SIZES = ("width", "height", "rx", "ry", "inline-size")   # omitted or stated is structure: it decides who takes a slot
LINE_AXIS = dict(PIN_AXIS, **{"last-baseline": Y})
DRAWABLE = ("shape", "group", "sequence")
GEOMETRY = ("rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "boolean")

NUMBER = re.compile(r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$")
IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_-]*$")

Interval = Tuple[float, float]


# ---------------------------------------------------------------- values

def number(text: Optional[str]) -> Optional[float]:
    """A finite Level 1 number, or None."""
    if text is None or len(text) > 64:
        return None
    text = text.strip()
    if not NUMBER.match(text):
        return None
    value = float(text)
    return value if math.isfinite(value) else None


def percent(text: Optional[str]) -> Optional[float]:
    """`N%` as N, or None."""
    if text is None or not text.strip().endswith("%"):
        return None
    return number(text.strip()[:-1])


@dataclass
class Pin:
    """One equation on one axis: self.<name> = <ref>.<line> ± gap."""

    name: str                 # the line of this drawable: left, center-x, right, top, center-y, bottom, baseline
    ref: Optional[str]        # a sibling id, or None for the parent
    line: str                 # a line name or "N%" on the reference
    gap: float                # space on the named side; +axis for center and baseline
    explicit: bool = False    # the source named a reference; a key that names none keeps the base's
    line_named: bool = False  # the source named a line; otherwise it is the line of the pin's own name
    keys: List["Pin"] = field(default_factory=list)                # every key of every track on this pin
    blend: Optional[Tuple["Pin", "Pin", float]] = None             # the two keys in force at this instant

    @property
    def sign(self) -> float:
        return -1.0 if self.name in HI_PIN else 1.0

    def every(self) -> List["Pin"]:
        """The base and its keys: everything this pin can ever refer to."""
        return [self] + self.keys


def parse_pin(name: str, text: str, base: Optional[Pin] = None) -> Pin:
    """`[reference] [gap]` with reference `id[.line]` or `parent[.line]`.
    A key (`base` given) that names no reference keeps the base's reference and line."""
    tokens = text.split()
    if not tokens or len(tokens) > 2:
        raise ValueError(f"{name}={text!r}: expected '[reference] [gap]'")
    gap = 0.0
    if NUMBER.match(tokens[-1]):
        gap = number(tokens.pop())
        if gap is None:
            raise ValueError(f"{name}={text!r}: the gap is not a finite number")
    if not tokens:
        if base is not None:
            return Pin(name, base.ref, base.line, gap, False, base.line_named)
        return Pin(name, None, name, gap)
    if len(tokens) != 1:
        raise ValueError(f"{name}={text!r}: expected one reference before the gap")
    target, dot, named = tokens[0].partition(".")
    if not IDENT.match(target):
        raise ValueError(f"{name}={text!r}: {target!r} is not an id")
    line = name
    if dot:
        if named not in LINE_AXIS and percent(named) is None:
            raise ValueError(f"{name}={text!r}: unknown line {named!r}")
        line = named
    return Pin(name, None if target == "parent" else target, line, gap, True, bool(dot))


def line_share(line: str) -> Optional[float]:
    """Where a line sits along its box, from 0 to 1. A baseline has no share."""
    share = percent(line)
    if share is not None:
        return share / 100
    if line in LO_PIN:
        return 0.0
    if line in MID_PIN:
        return 0.5
    return 1.0 if line in HI_PIN else None


# ------------------------------------------------------------- animation

def _bezier_y(x: float, x1: float, y1: float, x2: float, y2: float) -> float:
    if x <= 0.0:
        return 0.0
    if x >= 1.0:
        return 1.0
    lo, hi = 0.0, 1.0
    for _ in range(60):
        s = (lo + hi) / 2
        bx = 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s * s * x2 + s ** 3
        lo, hi = (s, hi) if bx < x else (lo, s)
    s = (lo + hi) / 2
    return 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s * s * y2 + s ** 3


def _key_time(key: ET.Element, rate: Fraction) -> Fraction:
    if "frame" in key.attrib:
        return Fraction(int(key.get("frame"))) / rate
    clock = key.get("time", "")
    if not clock.endswith("s"):
        raise ValueError(f"key time {clock!r} needs an 's' suffix")
    return Fraction(clock[:-1])


def _segment(track: ET.Element, t: Optional[Fraction], rate: Optional[Fraction]) -> Optional[Tuple[Fraction, int, int, float]]:
    """(first key time, left key, right key, eased fraction) if the track contributes at t.
    Level 1 rules: nothing before the first key, modulo repeats, freeze or release at the end.
    A malformed track raises at every instant, Base included, so that what is ignored never changes over time."""
    keys = [k for k in track if k.tag == "key"]
    times = [_key_time(k, rate or Fraction(24)) for k in keys]
    if len(keys) < 2 or any(b <= a for a, b in zip(times, times[1:])):
        raise ValueError("a track needs at least two keys in increasing time")
    begin, dur = times[0], times[-1] - times[0]
    repeats = int(track.get("repeatCount", "1"))
    for key in keys[:-1]:
        if key.get("ease") == "spline" and len([float(v) for v in key.get("keySplines", "").split()]) != 4:
            raise ValueError("a spline key needs four keySplines numbers")
    if t is None or t < begin:
        return None
    if t >= begin + repeats * dur:
        last = len(keys) - 1
        return (begin, last, last, 0.0) if track.get("fill", "remove") == "freeze" else None
    q = begin + ((t - begin) % dur)
    i = max(j for j, kt in enumerate(times[:-1]) if kt <= q)
    u = float((q - times[i]) / (times[i + 1] - times[i]))
    ease = keys[i].get("ease", "linear")
    if ease == "hold":
        return (begin, i, i, 0.0)
    if ease == "spline":
        u = _bezier_y(u, *[float(v) for v in keys[i].get("keySplines", "").split()])
    return (begin, i, i + 1, u)


def _mix(a: str, b: str, u: float, diags: List[str], who: str) -> str:
    """Numbers, percentages and #RRGGBBAA colors interpolate. Anything else holds."""
    if a == b or u == 0.0:
        return a
    if a.startswith("#") and b.startswith("#") and len(a) == len(b) == 9:
        try:
            channels = [int(a[i:i + 2], 16) + (int(b[i:i + 2], 16) - int(a[i:i + 2], 16)) * u for i in (1, 3, 5, 7)]
            return "#" + "".join(f"{round(c):02X}" for c in channels)
        except ValueError:
            pass
    for read, suffix in ((percent, "%"), (number, "")):
        x, y = read(a), read(b)
        if x is not None and y is not None:
            return f"{x + (y - x) * u:.12f}{suffix}"
    _report(diags, f"{who}: cannot interpolate between {a!r} and {b!r}; the left key holds")
    return a


def _report(diags: List[str], message: str) -> None:
    if message not in diags:
        diags.append(message)


# ------------------------------------------------------------------ tree

@dataclass
class Font:
    family: str
    weight: int
    size: float


@dataclass
class Node:
    kind: str                                  # scene, group, sequence, shape
    id: Optional[str]
    a: Dict[str, str]                          # sampled attributes of the drawable
    pins: Dict[str, Pin]
    parent: Optional["Node"] = None
    children: List["Node"] = field(default_factory=list)
    mask: Optional["Node"] = None              # the mask's source shape
    geometry: Optional[str] = None             # tag of the geometry child
    g: Dict[str, str] = field(default_factory=dict)   # sampled geometry attributes
    copy: str = ""
    paint: Dict[str, str] = field(default_factory=dict)
    authored: Set[str] = field(default_factory=set)   # pin attributes present in the source, valid or not
    diagnostics: List[str] = field(default_factory=list)
    active: bool = True                        # a placement outside its interval keeps its box and paints nothing
    # resolved
    local: List[Optional[Interval]] = field(default_factory=lambda: [None, None])
    ell: List[float] = field(default_factory=lambda: [0.0, 0.0])
    mode: List[str] = field(default_factory=lambda: ["free", "free"])
    sized: List[bool] = field(default_factory=lambda: [False, False])     # a container with a size on this axis
    leans: List[bool] = field(default_factory=lambda: [False, False])     # its pins reach the frame
    has_box: List[bool] = field(default_factory=lambda: [True, True])     # False: nothing to measure
    has_text: bool = False                     # offers a real baseline
    baselines: Interval = (0.0, 0.0)           # first and last, local y
    lines: List[Tuple[str, float]] = field(default_factory=list)   # text lines and advances
    derived: Dict[str, float] = field(default_factory=dict)
    resolved: List[Tuple[int, str, float, float]] = field(default_factory=list)   # axis, pin, reference line, own line; parent space
    origin: Tuple[float, float] = (0.0, 0.0)   # this drawable's local origin in scene layout space
    matrix: Tuple[float, ...] = (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    plan: List[Optional["Plan"]] = field(default_factory=lambda: [None, None])
    settled: List[bool] = field(default_factory=lambda: [False, False])

    def placed(self, axis: int) -> Interval:
        lo, hi = self.local[axis]
        return (lo + self.ell[axis], hi + self.ell[axis])

    def box(self) -> Tuple[Interval, Interval]:
        """Layout box in scene layout space: layout offsets only, no transforms."""
        return tuple((self.local[a][0] + self.origin[a], self.local[a][1] + self.origin[a]) for a in (X, Y))

    def pinned(self, axis: int) -> bool:
        """Whether the source pins this axis. Decided by what is written, not by whether it resolves."""
        return any(PIN_AXIS[name] == axis for name in self.authored)

    def num(self, mapping: Dict[str, str], key: str, default: Optional[float] = None) -> Optional[float]:
        text = mapping.get(key)
        if text is None:
            return default
        value = number(text)
        if value is None:
            _report(self.diagnostics, f"{self.label()}: {key}={text[:24]!r} is not a finite number; it is read as omitted")
            return default
        return value

    def font(self) -> Font:
        weight = self.num(self.g, "font-weight", 400.0)
        size = self.num(self.g, "font-size")
        if size is None or size <= 0:
            _report(self.diagnostics, f"{self.label()}: text needs a positive font-size; it is 0")
            size = 0.0
        return Font(self.g.get("font-family", ""), int(weight), size)

    def label(self) -> str:
        return self.id or (self.geometry and f"<{self.geometry}>") or f"<{self.kind}>"

    def walk(self):
        yield self
        for child in self.children:
            yield from child.walk()
        if self.mask is not None:
            yield from self.mask.walk()


def _copy_of(el: ET.Element, t, rate, diags: List[str]) -> str:
    """Literal copy in document order. A held `value` track on a text or span replaces its own copy."""
    held = _sampled(el, t, rate, diags, el.tag)[0].get("value") if t is not None else None
    if held is not None and "value" not in el.attrib:
        return held
    parts = [el.text or ""]
    for child in el:
        if child.tag == "span":
            parts.append(_copy_of(child, t, rate, diags))
        parts.append(child.tail or "")
    return "".join(parts)


def _sampled(el: ET.Element, t, rate, diags: List[str], who: str) -> Tuple[Dict[str, str], Dict[str, Pin], Set[str]]:
    """Attributes and pins of one element at one instant.

    A key on a pin is itself a pin. Every key of every track is parsed here,
    whatever the instant, because what a pin can refer to is structure."""
    attrs = dict(el.attrib)
    pins: Dict[str, Pin] = {}
    authored: Set[str] = set()
    is_drawable = el.tag in DRAWABLE
    if is_drawable:
        for name in PIN_AXIS:
            if name in attrs:
                authored.add(name)
                try:
                    pins[name] = parse_pin(name, attrs.pop(name))
                except ValueError as error:
                    _report(diags, f"{who}: {error}; the pin is ignored")
    winners: Dict[str, Tuple[Tuple[Fraction, int], ET.Element, int, int, float]] = {}
    key_pins: Dict[int, List[Pin]] = {}
    for order, track in enumerate(c for c in el if c.tag == "animate"):
        name = track.get("attributeName", "")
        keys = [k for k in track if k.tag == "key"]
        if is_drawable and name in PIN_AXIS:
            if name not in pins:
                _report(diags, f"{who}: a track on {name!r} needs an authored pin as its base; the track is ignored")
                continue
            try:
                key_pins[id(track)] = [parse_pin(name, k.get("value", ""), pins[name]) for k in keys]
            except ValueError as error:
                _report(diags, f"{who}: {error}; the track is ignored")
                continue
            pins[name].keys.extend(key_pins[id(track)])
        if name in SIZES and number(el.get(name)) is None and el.tag != "scene":
            # Whether a size is stated decides what a drawable is on that axis, so a track cannot supply one.
            _report(diags, f"{who}: a track on {name!r} needs an authored {name} as its base; the track is ignored")
            continue
        try:
            segment = _segment(track, t, rate)
        except (ValueError, TypeError, ZeroDivisionError) as error:
            _report(diags, f"{who}: the track on {name!r} is malformed ({error}); it is ignored")
            if id(track) in key_pins:
                for key in key_pins.pop(id(track)):
                    pins[name].keys.remove(key)
            continue
        if segment is None:
            continue
        begin, i, j, u = segment
        if name not in winners or (begin, order) >= winners[name][0]:
            winners[name] = ((begin, order), track, i, j, u)
    for name, (_, track, i, j, u) in winners.items():
        if id(track) in key_pins:
            pins[name].blend = (key_pins[id(track)][i], key_pins[id(track)][j], u)
        else:
            keys = [k for k in track if k.tag == "key"]
            attrs[name] = _mix(keys[i].get("value", ""), keys[j].get("value", ""), u, diags, who)
    return attrs, pins, authored


def _clock(text: str) -> Fraction:
    return Fraction(text.rstrip("s"))


def build(el: ET.Element, t: Optional[Fraction] = None, rate: Optional[Fraction] = None,
          parent: Optional[Node] = None, diags: Optional[List[str]] = None, base: str = ".",
          placing: Tuple[str, ...] = ()) -> Node:
    """Lower one sampled element into a layout node. `diags` is shared by the tree."""
    if diags is None:
        diags = []
    if el.tag == "scene" and el.get("frame-rate"):
        try:
            rate = Fraction(el.get("frame-rate"))
        except (ValueError, ZeroDivisionError):
            _report(diags, f"<scene>: frame-rate={el.get('frame-rate')!r} is not a rate")
    who = el.get("id") or f"<{el.tag}>"
    attrs, pins, authored = _sampled(el, t, rate, diags, who)
    node = Node(kind=el.tag, id=el.get("id"), a=attrs, pins=pins, parent=parent, authored=authored, diagnostics=diags)
    if node.id is not None and (node.id == "parent" or not IDENT.match(node.id)):
        _report(diags, f"{node.id[:24]!r} is reserved or is not an id; no pin can name it")
    content, inner_t, inner_rate, inner_base = el, t, rate, base
    if el.tag == "sequence":
        # The placement's own properties use the parent's time. Its contents use source time,
        # inside and outside the placement's interval: activity is not a layout input.
        try:
            begin, start = _clock(el.get("begin", "0s")), _clock(el.get("source-start", "0s"))
            if t is not None:
                inner_t = start + (t - begin)
                node.active = begin <= t and ("dur" not in el.attrib or t < begin + _clock(el.get("dur")))
        except (ValueError, ZeroDivisionError):
            _report(diags, f"{who}: the placement's clock values are malformed")
        href = el.get("href")
        if href and href.endswith(".nothing"):
            path = os.path.normpath(os.path.join(base, href))
            if path in placing:
                _report(diags, f"{who}: {href!r} places itself; it has no content")
                content = ET.Element("scene")
            else:
                try:
                    content = ET.parse(path).getroot()
                except (OSError, ET.ParseError) as error:
                    _report(diags, f"{who}: {href!r} cannot be read ({type(error).__name__}); it has no content")
                    content = ET.Element("scene")
                placing = placing + (path,)
            inner_base = os.path.dirname(path)
            if content.get("frame-rate"):
                try:
                    inner_rate = Fraction(content.get("frame-rate"))
                except (ValueError, ZeroDivisionError):
                    pass
            for key in SIZE:                    # a scene with a canvas brings its size; one without is a group without a size
                if key in content.attrib:
                    if key in attrs:
                        _report(diags, f"{who}: the placement and its source both state a {key}; the source's is used")
                    attrs[key] = content.get(key)
            if "background" in content.attrib:
                node.paint["background"] = content.get("background")
        elif href:
            _report(diags, f"{who}: {href!r} has no intrinsic size in this prototype")
    if el.tag != "shape":
        for child in content:
            if child.tag in DRAWABLE:
                node.children.append(build(child, inner_t, inner_rate, node, diags, inner_base, placing))
    for child in el:                            # what the element owns itself: geometry, mask and paint
        if child.tag in GEOMETRY and el.tag == "shape":
            node.geometry = child.tag
            node.g = _sampled(child, t, rate, diags, who)[0]
            for name in PIN_AXIS:               # the shape owns its place; the geometry owns its form
                if node.g.pop(name, None) is not None:
                    _report(diags, f"{who}: {name} belongs on the shape, not on <{child.tag}>; it is ignored")
            if child.tag == "text":
                node.g.pop("value", None)
                node.copy = _copy_of(child, t, rate, diags)
        elif child.tag == "mask":
            source = child.find("shape")
            if source is not None:
                node.mask = build(source, t, rate, node, diags, base, placing)
        elif child.tag in ("fill", "stroke"):
            solid = child.find("./paint/solid")
            if solid is not None:
                node.paint[child.tag] = _sampled(solid, t, rate, diags, who)[0].get("color", "#000000FF")
            if child.tag == "stroke":
                node.paint["stroke-width"] = child.get("stroke-width", "1")
    return node


def at(root: ET.Element, frame: Optional[int] = None, time: Optional[str] = None, base: str = ".") -> Node:
    """Sample a parsed scene at Base, a frame of its authored rate, or an exact time."""
    if frame is None and time is None:
        return build(root, None, base=base)
    rate = Fraction(root.get("frame-rate", "24"))
    t = Fraction(frame) / rate if frame is not None else _clock(time)
    return build(root, t, base=base)


# --------------------------------------------------------------- measure

def break_lines(measure, copy: str, font: Font, inline: Optional[float]) -> List[Tuple[str, float]]:
    """Level 1 line layout reduced to what a box needs: LF breaks, greedy soft
    breaks at spaces, an unbreakable word may overflow, and the spaces at a
    soft break are dropped."""
    lines: List[Tuple[str, float]] = []
    for paragraph in copy.split("\n"):
        if inline is None:
            lines.append((paragraph, measure.advance(paragraph, font)))
            continue
        words = re.findall(r"\s*\S+|\s+$", paragraph) or [""]
        current = ""
        for word in words:
            trial = current + word
            if current and measure.advance(trial.rstrip(" "), font) > inline + 1e-9:
                lines.append((current.rstrip(" "), measure.advance(current.rstrip(" "), font)))
                current = word.lstrip(" ")
            else:
                current = trial
        lines.append((current, measure.advance(current, font)))
    return lines


# ---------------------------------------------------------------- extent

_PATH_BOUNDS: Dict[str, Tuple[float, float, float, float]] = {}


def path_bounds(d: str) -> Tuple[float, float, float, float]:
    if d not in _PATH_BOUNDS:
        from fontTools.pens.boundsPen import BoundsPen
        from fontTools.svgLib.path import parse_path
        pen = BoundsPen(None)
        if d.strip():
            parse_path(d, pen)
        bounds = pen.bounds or (0.0, 0.0, 0.0, 0.0)
        if not all(math.isfinite(v) for v in bounds):
            raise ValueError("path bounds are not finite")
        _PATH_BOUNDS[d] = bounds
    return _PATH_BOUNDS[d]


def stretchable(node: Node, axis: int) -> bool:
    """A drawable takes a slot's size only where its own size is omitted."""
    if node.kind in ("group", "sequence"):
        return number(node.a.get(SIZE[axis])) is None
    return {
        "rect": number(node.g.get(SIZE[axis])) is None,
        "ellipse": number(node.g.get(("rx", "ry")[axis])) is None,
        "text": axis == X and number(node.g.get("inline-size")) is None,
    }.get(node.geometry, False)


def _geometry_extent(node: Node, axis: int, measure, forced: Optional[float]) -> Interval:
    g, kind = node.g, node.geometry
    get = lambda key, default=0.0: node.num(g, key, default)

    def derived(key: str, value: float) -> float:
        node.derived[key] = value
        return value

    if kind == "rect":
        lo = get(ORIGIN[axis])
        size = node.num(g, SIZE[axis])
        if size is None:
            if forced is None:
                _report(node.diagnostics, f"{node.label()}: rect {SIZE[axis]} is omitted and no slot supplies it; it is 0")
                size = 0.0
            else:
                size = derived(SIZE[axis], forced)
        return (lo, lo + max(0.0, size))
    if kind == "ellipse":
        c = get(("cx", "cy")[axis])
        key = ("rx", "ry")[axis]
        r = node.num(g, key)
        if r is None:
            if forced is None:
                _report(node.diagnostics, f"{node.label()}: ellipse {key} is omitted and no slot supplies it; it is 0")
                r = 0.0
            else:
                r = derived(key, forced / 2)
        r = max(0.0, r)
        return (c - r, c + r)
    if kind == "circle":
        c, r = get(("cx", "cy")[axis]), max(0.0, get("r"))
        return (c - r, c + r)
    if kind == "line":
        a, b = get(("x1", "y1")[axis]), get(("x2", "y2")[axis])
        return (min(a, b), max(a, b))
    try:
        if kind in ("polyline", "polygon"):
            values = [number(pair.split(",")[axis]) for pair in g.get("points", "").split()]
            if any(v is None for v in values):
                raise ValueError("a coordinate is not a finite number")
            return (min(values), max(values)) if values else (0.0, 0.0)
        if kind == "path":
            bounds = path_bounds(g.get("d", ""))
            return (bounds[axis], bounds[axis + 2])
    except Exception as error:                  # any malformed contour has an empty box
        _report(node.diagnostics, f"{node.label()}: <{kind}> geometry is malformed ({type(error).__name__}); its box is empty")
        return (0.0, 0.0)
    if kind == "text":
        font = node.font()
        if axis == X:
            inline = node.num(g, "inline-size")
            if inline is None and forced is not None:
                inline = derived("inline-size", forced)
            node.lines = break_lines(measure, node.copy, font, inline)
            width = inline if inline is not None else max(w for _, w in node.lines)
            x = get("x")
            anchor = g.get("text-anchor", "start")
            lo = {"middle": x - width / 2, "end": x - width}.get(anchor, x)
            return (lo, lo + width)
        y = get("y")
        step = get("line-height", 1.2 * font.size)
        last = y + (len(node.lines) - 1) * step
        node.baselines = (y, last)
        return (y - measure.ascent(font), last + measure.descent(font))
    _report(node.diagnostics, f"{node.label()}: <{kind}> has no layout box in this prototype")
    return (0.0, 0.0)


def _extent(node: Node, axis: int, measure, forced: Optional[float], frame: Optional[Interval]) -> Interval:
    """The drawable's box on one axis, in its own coordinates.

    A container resolves children here, because its box may be their union.
    `frame` is the nearest sized box in this node's coordinates, when it is known."""
    if node.kind == "shape":
        interval = _geometry_extent(node, axis, measure, forced)
        if axis == Y and node.geometry != "text":
            node.baselines = (interval[1], interval[1])
        node.has_text = node.geometry == "text"
    else:
        stated = node.num(node.a, SIZE[axis])
        size = stated if stated is not None else forced
        if size is not None:                    # a frame: its children pin to its own box
            if stated is None:
                node.derived[SIZE[axis]] = size
            interval = (0.0, max(0.0, size))
            node.sized[axis] = node.settled[axis] = True
            _place(node, axis, measure, interval, "all")
            members = node.children
        elif node.pinned(axis):                 # it carries the children that do not lean on the frame
            _place(node, axis, measure, None, "carried")
            plan = _plan(node, axis)
            members = [c for c in node.children if not plan.leans[id(c)]]
            if node.children and not any(c.has_box[axis] for c in members):
                _report(node.diagnostics, f"{node.label()}: every child is pinned to the parent, so its {AXIS[axis]} pins move nothing")
        else:                                   # a plain group: its children pin straight to the frame
            _place(node, axis, measure, frame, "all")
            members = node.children
        if size is None:
            spans = [c.placed(axis) for c in members if c.has_box[axis]]
            node.has_box[axis] = bool(spans)
            interval = (min(s[0] for s in spans), max(s[1] for s in spans)) if spans else (0.0, 0.0)
        if axis == Y:                           # the highest first baseline and the lowest last one inside
            texts = [c for c in members if c.has_text]
            node.has_text = bool(texts)
            node.baselines = ((min(c.baselines[0] + c.ell[Y] for c in texts), max(c.baselines[1] + c.ell[Y] for c in texts))
                              if texts else (interval[1], interval[1]))
    node.local[axis] = interval
    if node.mask is not None:
        # The mask source pins to its owner's box, lines included, and adds nothing to it.
        _place_list([node.mask], _plan_list([node.mask], axis, node.baselines if node.has_text else None),
                    axis, measure, interval, "all")
    return interval


# ------------------------------------------------------------- placement

@dataclass
class Plan:
    """What one sibling list will do on one axis, decided before anything is placed."""

    usable: Dict[int, List[Tuple[Pin, Dict[Optional[str], Optional[Node]]]]]
    order: List[Node]                 # each drawable after the siblings it is pinned to
    leans: Dict[int, bool]            # its pins reach the frame, directly or through siblings
    frame_baselines: Optional[Interval]


def _line(lo: float, hi: float, baselines: Optional[Interval], line: str) -> float:
    share = line_share(line)
    if share is not None:
        return lo + share * (hi - lo)
    if line in BASELINES and baselines is not None:
        return baselines[line == "last-baseline"]
    raise ValueError(f"no line {line!r}")


def _axis_pins(node: Node, axis: int) -> List[Pin]:
    """Edge pins outrank a center pin, which outranks a baseline pin. The choice is made
    from the attributes that are written, so it never depends on what resolves."""
    written = [name for name in PIN_AXIS if name in node.authored and PIN_AXIS[name] == axis]
    edges = [name for name in written if name in (LO_PIN[axis], HI_PIN[axis])]
    middle = [name for name in written if name == MID_PIN[axis]]
    kept = edges or middle or written
    for name in written:
        if name not in kept:
            _report(node.diagnostics, f"{node.label()}: {name} is ignored because {kept[0]} already places this axis")
    return [node.pins[name] for name in kept if name in node.pins]


def _plan(container: Node, axis: int) -> Plan:
    if container.plan[axis] is None:
        container.plan[axis] = _plan_list(container.children, axis, None)
    return container.plan[axis]


def _plan_list(children: List[Node], axis: int, frame_baselines: Optional[Interval]) -> Plan:
    """Nothing here depends on the order of `children`: an ambiguous id resolves to
    nothing, and every pin that lies on a cycle is ignored, whichever came first."""
    by_id: Dict[str, Optional[Node]] = {}
    for child in children:
        if child.id is not None:
            by_id[child.id] = None if child.id in by_id else child

    def targets(child: Node, pin: Pin) -> Optional[Dict[Optional[str], Optional[Node]]]:
        """The sibling behind each reference of a pin and its keys, or None with a report."""
        found: Dict[Optional[str], Optional[Node]] = {}
        for index, part in enumerate(pin.every()):
            what = pin.name if index == 0 else f"a key on {pin.name}"
            problem = None
            if LINE_AXIS.get(part.line, axis) != axis:
                problem = f"cannot use the other axis's line {part.line!r}"
            elif part.ref is None:
                if part.line in BASELINES and part.line_named and frame_baselines is None:
                    problem = "names a baseline of the parent, which has none"
            else:
                sibling = by_id.get(part.ref)
                if part.ref in by_id and sibling is None:
                    problem = f"names {part.ref!r}, which more than one sibling uses"
                elif sibling is None or sibling is child:
                    problem = f"names {part.ref!r}, which is not a sibling"
                found[part.ref] = sibling
            if problem:
                if index == 0:
                    _report(child.diagnostics, f"{child.label()}: {what} {problem}; the pin is ignored")
                    return None
                _report(child.diagnostics, f"{child.label()}: {what} {problem}; its tracks are ignored")
                pin.keys, pin.blend = [], None
                return targets(child, pin)
        return found

    # 1. Keep the pins that can be evaluated at all.
    usable: Dict[int, List[Tuple[Pin, Dict[Optional[str], Optional[Node]]]]] = {}
    for child in children:
        kept = []
        for pin in _axis_pins(child, axis):
            found = targets(child, pin)
            if found is not None:
                kept.append((pin, found))
        usable[id(child)] = kept

    # 2. Ignore every pin inside a cycle (a strongly connected component of the sibling graph).
    edges = {key: [s for _, found in pins for s in found.values()] for key, pins in usable.items()}
    component = _components(children, edges)
    for child in children:
        acyclic = []
        for pin, found in usable[id(child)]:
            looped = [ref for ref, s in found.items() if component[id(s)] == component[id(child)]]
            if looped:
                _report(child.diagnostics, f"{child.label()}: {pin.name} is part of a cycle through {looped[0]!r}; the pin is ignored")
            else:
                acyclic.append((pin, found))
        usable[id(child)] = acyclic
    edges = {key: [s for _, found in pins for s in found.values()] for key, pins in usable.items()}

    # 3. Order: each drawable after the siblings it is pinned to. An explicit stack,
    #    so a chain of any length is one pass and not a recursion.
    order: List[Node] = []
    seen: Set[int] = set()
    for root in children:
        if id(root) in seen:
            continue
        seen.add(id(root))
        stack = [(root, iter(edges[id(root)]))]
        while stack:
            node, pending = stack[-1]
            for sibling in pending:
                if id(sibling) not in seen:
                    seen.add(id(sibling))
                    stack.append((sibling, iter(edges[id(sibling)])))
                    break
            else:
                stack.pop()
                order.append(node)

    # 4. Which drawables lean on the frame. A plain group leans if anything inside it does.
    leans: Dict[int, bool] = {}
    for node in order:
        direct = any(part.ref is None for pin, _ in usable[id(node)] for part in pin.every())
        through = any(leans[id(s)] for s in edges[id(node)])
        inside = (node.kind != "shape" and not node.pinned(axis)
                  and number(node.a.get(SIZE[axis])) is None and any(_plan(node, axis).leans.values()))
        leans[id(node)] = node.leans[axis] = direct or through or inside
    return Plan(usable, order, leans, frame_baselines)


def _components(nodes: List[Node], edges: Dict[int, List[Node]]) -> Dict[int, int]:
    """Tarjan's strongly connected components, iteratively. Two nodes share a
    component exactly when each can reach the other, which is what a cycle is."""
    index: Dict[int, int] = {}
    low: Dict[int, int] = {}
    component: Dict[int, int] = {}
    stack: List[Node] = []
    on_stack: Dict[int, bool] = {}
    counter = 0
    for root in nodes:
        if id(root) in index:
            continue
        work = [(root, 0)]
        while work:
            node, i = work.pop()
            key = id(node)
            if i == 0:
                index[key] = low[key] = counter
                counter += 1
                stack.append(node)
                on_stack[key] = True
            targets = edges.get(key, [])
            if i < len(targets):
                work.append((node, i + 1))
                nxt = targets[i]
                if id(nxt) not in index:
                    work.append((nxt, 0))
                elif on_stack.get(id(nxt)):
                    low[key] = min(low[key], index[id(nxt)])
                continue
            if low[key] == index[key]:
                while True:
                    member = stack.pop()
                    on_stack[id(member)] = False
                    component[id(member)] = key
                    if member is node:
                        break
            if work:
                parent_key = id(work[-1][0])
                low[parent_key] = min(low[parent_key], low[key])
    return component


def _place(container: Node, axis: int, measure, frame: Optional[Interval], which: str) -> None:
    _place_list(container.children, _plan(container, axis), axis, measure, frame, which)


def _place_list(children: List[Node], plan: Plan, axis: int, measure, frame: Optional[Interval], which: str) -> None:
    """Place the drawables of one sibling list on one axis.

    `which` is "all", or "carried" / "leaning" for the two halves of a pinned group
    without a size. `frame` is the nearest sized box in these children's coordinates.
    It may be unknown only while nothing being placed leans on it."""
    for node in plan.order:
        if which != "all" and plan.leans[id(node)] != (which == "leaning"):
            continue
        at: Dict[str, float] = {}
        for pin, found in plan.usable[id(node)]:
            def where(part: Pin, with_gap: bool) -> float:
                line = part.line
                if part.ref is None:
                    lo, hi = frame
                    baselines = plan.frame_baselines
                    if line in BASELINES and not part.line_named:
                        line = "top"            # `baseline="150"` reads like a text's y: 150 below the top
                else:
                    sibling = found[part.ref]
                    lo, hi = sibling.placed(axis)
                    baselines = (sibling.baselines[0] + sibling.ell[Y], sibling.baselines[1] + sibling.ell[Y])
                return _line(lo, hi, baselines, line) + (part.sign * part.gap if with_gap else 0.0)

            a, b, u = pin.blend or (pin, pin, 0.0)
            at[pin.name] = where(a, True) + (where(b, True) - where(a, True)) * u
            node.resolved.append((axis, pin.name, where(a, False) + (where(b, False) - where(a, False)) * u, at[pin.name]))
        lo, hi = at.get(LO_PIN[axis]), at.get(HI_PIN[axis])
        if lo is not None and hi is not None:
            if stretchable(node, axis):
                interval = _extent(node, axis, measure, max(0.0, hi - lo), frame)
                node.ell[axis], node.mode[axis] = lo - interval[0], "stretch"
            else:
                interval = _extent(node, axis, measure, None, frame)
                node.ell[axis], node.mode[axis] = (lo + hi) / 2 - (interval[0] + interval[1]) / 2, "slot"
        elif at:
            interval = _extent(node, axis, measure, None, frame)
            name, coordinate = next(iter(at.items()))
            own = _line(interval[0], interval[1], node.baselines, name)
            node.ell[axis], node.mode[axis] = coordinate - own, "pin"
        else:
            _extent(node, axis, measure, None, frame)
            node.ell[axis], node.mode[axis] = 0.0, "free"
        if frame is not None:
            _settle(node, axis, measure, frame)


def _settle(node: Node, axis: int, measure, frame: Interval) -> None:
    """Once a group without a size has been placed, the frame is known in its
    coordinates, and whatever inside it leans on the frame can be placed."""
    if node.kind == "shape" or node.settled[axis]:
        return
    node.settled[axis] = True
    local = (frame[0] - node.ell[axis], frame[1] - node.ell[axis])
    if node.pinned(axis):
        _place(node, axis, measure, local, "leaning")
    for child in node.children:
        _settle(child, axis, measure, local)


# ------------------------------------------------------------- transform

def _mul(m, n):
    a, b, c, d, e, f = m
    g, h, i, j, k, l = n
    return (a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f)


def apply(m, x: float, y: float) -> Tuple[float, float]:
    return (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])


def _pivot(node: Node, key: str, interval: Interval) -> float:
    text = node.a.get(key)
    share = percent(text)
    if share is not None:
        return interval[0] + share / 100 * (interval[1] - interval[0])
    return node.num(node.a, key, 0.0)


def local_matrix(node: Node) -> Tuple[float, ...]:
    """ℓ + d + p + R·K·S·(v − p). The layout offset ℓ is the only new term."""
    get = lambda key, default=0.0: node.num(node.a, key, default)
    px, py = _pivot(node, "pivot-x", node.local[X]), _pivot(node, "pivot-y", node.local[Y])
    theta, skew = math.radians(get("rotate")), get("skew-x")
    shear = math.tan(math.radians(skew)) if -90 < skew < 90 else 0.0
    cos, sin = math.cos(theta), math.sin(theta)
    m = (1.0, 0.0, 0.0, 1.0, node.ell[X] + get("translate-x") + px, node.ell[Y] + get("translate-y") + py)
    m = _mul(m, (cos, sin, -sin, cos, 0.0, 0.0))
    m = _mul(m, (1.0, 0.0, shear, 1.0, 0.0, 0.0))
    m = _mul(m, (get("scale-x", 1.0), 0.0, 0.0, get("scale-y", 1.0), 0.0, 0.0))
    return _mul(m, (1.0, 0.0, 0.0, 1.0, -px, -py))


def _finish(node: Node) -> None:
    for child in node.children + ([node.mask] if node.mask is not None else []):
        child.origin = (node.origin[X] + child.ell[X], node.origin[Y] + child.ell[Y])
        child.matrix = _mul(node.matrix, local_matrix(child))
        _finish(child)


def painted(node: Node) -> Tuple[Interval, Interval]:
    """Bounds of the transformed layout box in scene pixels: what the eye sees."""
    (x0, x1), (y0, y1) = node.local
    corners = [apply(node.matrix, x, y) for x in (x0, x1) for y in (y0, y1)]
    return ((min(c[0] for c in corners), max(c[0] for c in corners)),
            (min(c[1] for c in corners), max(c[1] for c in corners)))


# ------------------------------------------------------------------ entry

def resolve(scene: Node, measure, viewport: Optional[Tuple[float, float]] = None) -> Node:
    width, height = scene.num(scene.a, "width"), scene.num(scene.a, "height")
    if width is not None and height is not None:
        viewport = (width, height)
    if viewport is None:
        raise ValueError("a scene without dimensions needs a caller-supplied viewport")
    scene.local = [(0.0, max(0.0, float(viewport[X]))), (0.0, max(0.0, float(viewport[Y])))]
    for axis in (X, Y):                         # widths never depend on heights
        scene.sized[axis] = scene.settled[axis] = True
        _place(scene, axis, measure, scene.local[axis], "all")
    _finish(scene)
    return scene


def find(scene: Node, path: str) -> Node:
    """Address a drawable by sibling ids from the scene: `card/title`. `x/mask` is its mask source."""
    node = scene
    for part in path.split("/"):
        if part == "mask" and node.mask is not None:
            node = node.mask
            continue
        matches = [c for c in node.children if c.id == part]
        if not matches:
            raise KeyError(f"no drawable {path!r}")
        node = matches[0]
    return node
