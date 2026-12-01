"""Review pictures for the layout study: the scene, with its layout boxes and pins drawn over it.

Solid fills and strokes only. A geometry mask clips its owner. Each shape is
rasterized in its own coordinates and composited through its full matrix, so
a picture shows where a transform takes a box that layout left in place.

Overlay: a blue box is pinned on at least one axis, a gray box is free, a
dashed box is a group, an orange quad is the box after transforms, and a red
segment runs from a pin's reference line to the pinned line.

Pictures are lossy WebP at quality 90, the setting the attached-drawables
renderer uses: lower qualities dull thin lines.
"""

from __future__ import annotations

import math
from typing import List, Optional, Tuple

from PIL import Image, ImageChops, ImageDraw, ImageFont

import ncf_layout as L
from measure import Faces

PINNED, FREE, MOVED, PIN = (47, 107, 255, 255), (150, 150, 150, 255), (255, 138, 0, 255), (230, 50, 60, 255)
_FACES: Optional[Faces] = None


def _faces() -> Faces:
    global _FACES
    if _FACES is None:
        _FACES = Faces()
    return _FACES


def _rgba(text: Optional[str], opacity: float = 1.0) -> Optional[Tuple[int, int, int, int]]:
    if not text:
        return None
    v = text.lstrip("#")
    r, g, b, a = (int(v[i:i + 2], 16) for i in (0, 2, 4, 6))
    return (r, g, b, round(a * opacity))


def _invert(m):
    a, b, c, d, e, f = m
    det = a * d - b * c
    if abs(det) < 1e-12:
        return None
    return (d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det)


def _contours(d: str) -> List[List[Tuple[float, float]]]:
    from fontTools.pens.recordingPen import RecordingPen
    from fontTools.svgLib.path import parse_path
    pen = RecordingPen()
    parse_path(d, pen)
    contours, current, here = [], [], (0.0, 0.0)
    for op, args in pen.value:
        if op == "moveTo":
            if current:
                contours.append(current)
            current, here = [args[0]], args[0]
        elif op == "lineTo":
            current.append(args[0])
            here = args[0]
        elif op in ("curveTo", "qCurveTo"):
            points = [here] + list(args)
            for i in range(1, 17):
                s = i / 16
                level = points
                while len(level) > 1:       # de Casteljau works for both orders
                    level = [((1 - s) * p[0] + s * q[0], (1 - s) * p[1] + s * q[1]) for p, q in zip(level, level[1:])]
                current.append(level[0])
            here = args[-1]
    if current:
        contours.append(current)
    return contours


def _draw_shape(node: L.Node, measure, device: float, size: Tuple[int, int], opacity: float) -> Optional[Image.Image]:
    """One shape on a transparent canvas of the output size."""
    (x0, x1), (y0, y1) = node.local
    stroke_width = float(node.paint.get("stroke-width", "0")) if "stroke" in node.paint else 0.0
    pad = stroke_width + 2
    a, b, c, d = node.matrix[:4]
    stretch = max(math.hypot(a, b), math.hypot(c, d), 1e-3)
    rs = min(8.0, max(0.5, device * stretch * 2))
    rs = min(rs, 6000 / max(x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, 1))
    layer = Image.new("RGBA", (math.ceil((x1 - x0 + 2 * pad) * rs) + 1, math.ceil((y1 - y0 + 2 * pad) * rs) + 1))
    draw = ImageDraw.Draw(layer)
    px = lambda x: (x - (x0 - pad)) * rs
    py = lambda y: (y - (y0 - pad)) * rs
    fill, stroke = _rgba(node.paint.get("fill")), _rgba(node.paint.get("stroke"))
    width = max(1, round(stroke_width * rs)) if stroke else 0
    g, kind = node.g, node.geometry
    if x1 - x0 <= 0 and kind not in ("line", "polyline", "text"):
        return None
    if kind == "rect":
        radius = min(float(g.get("corner-radius", "0")), (x1 - x0) / 2, (y1 - y0) / 2) * rs
        draw.rounded_rectangle([px(x0), py(y0), px(x1), py(y1)], radius=radius, fill=fill, outline=stroke, width=width)
    elif kind in ("ellipse", "circle"):
        draw.ellipse([px(x0), py(y0), px(x1), py(y1)], fill=fill, outline=stroke, width=width)
    elif kind == "line":
        draw.line([px(float(g.get("x1", 0))), py(float(g.get("y1", 0))), px(float(g.get("x2", 0))), py(float(g.get("y2", 0)))],
                  fill=stroke, width=width)
    elif kind in ("polyline", "polygon"):
        points = [(px(float(p.split(",")[0])), py(float(p.split(",")[1]))) for p in g.get("points", "").split()]
        if kind == "polygon" and fill:
            draw.polygon(points, fill=fill)
        if stroke:
            draw.line(points + (points[:1] if kind == "polygon" else []), fill=stroke, width=width, joint="curve")
    elif kind == "path":
        for contour in _contours(g.get("d", "")):
            points = [(px(x), py(y)) for x, y in contour]
            if fill and len(points) > 2:
                draw.polygon(points, fill=fill)
            if stroke:
                draw.line(points, fill=stroke, width=width, joint="curve")
    elif kind == "text" and fill:
        font = node.font()
        face = ImageFont.truetype(_faces().path(font), font.size * rs)
        x, y = float(g.get("x", 0)), float(g.get("y", 0))
        step = float(g.get("line-height", 1.2 * font.size))
        anchor = g.get("text-anchor", "start")
        for i, (line, advance) in enumerate(node.lines):
            start = {"start": x, "middle": x - advance / 2, "end": x - advance}[anchor]
            if measure.name == "mono":      # one glyph per arithmetic cell
                for j, ch in enumerate(line):
                    draw.text((px(start + 0.6 * font.size * j), py(y + i * step)), ch, font=face, anchor="ls", fill=fill)
            else:
                draw.text((px(start), py(y + i * step)), line, font=face, anchor="ls", fill=fill)
    # layer pixel → output pixel, then inverted for PIL
    to_output = L._mul((device, 0, 0, device, 0, 0),
                       L._mul(node.matrix, (1 / rs, 0, 0, 1 / rs, x0 - pad, y0 - pad)))
    inverse = _invert(to_output)
    if inverse is None:
        return None
    ia, ib, ic, id_, ie, if_ = inverse
    placed = layer.transform(size, Image.AFFINE, (ia, ic, ie, ib, id_, if_), resample=Image.BICUBIC)
    if opacity < 1:
        placed.putalpha(placed.getchannel("A").point(lambda v: round(v * opacity)))
    return placed


def _paint(node: L.Node, canvas: Image.Image, measure, device: float, opacity: float) -> None:
    if not node.active:
        return
    opacity *= float(node.a.get("opacity", "1")) if node.kind != "scene" else 1.0
    target = canvas
    if node.mask is not None:
        target = Image.new("RGBA", canvas.size)
    if node.kind == "shape":
        drawn = _draw_shape(node, measure, device, canvas.size, opacity)
        if drawn is not None:
            target.alpha_composite(drawn)
    elif "background" in node.paint and node.local[0] is not None:
        # A placed scene paints its own background over its viewport.
        plate = L.Node("shape", None, {}, {}, geometry="rect", paint={"fill": node.paint["background"]})
        plate.local, plate.matrix = node.local, node.matrix
        drawn = _draw_shape(plate, measure, device, canvas.size, opacity)
        if drawn is not None:
            target.alpha_composite(drawn)
    for child in node.children:
        _paint(child, target, measure, device, opacity)
    if node.mask is not None:
        source = node.mask
        saved = dict(source.paint)
        source.paint = {"fill": "#FFFFFFFF"}                 # geometry coverage: the filled interior
        coverage = _draw_shape(source, measure, device, canvas.size, 1.0)
        source.paint = saved
        alpha = coverage.getchannel("A") if coverage is not None else Image.new("L", canvas.size)
        target.putalpha(ImageChops.multiply(target.getchannel("A"), alpha))
        canvas.alpha_composite(target)


def _dashed(draw: ImageDraw.ImageDraw, box, color, dash: int = 6) -> None:
    x0, y0, x1, y1 = box
    for (ax, ay), (bx, by) in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        length = math.hypot(bx - ax, by - ay)
        for i in range(0, int(length), dash * 2):
            s, e = i / max(length, 1), min(i + dash, length) / max(length, 1)
            draw.line([ax + (bx - ax) * s, ay + (by - ay) * s, ax + (bx - ax) * e, ay + (by - ay) * e], fill=color, width=1)


def _overlay(scene: L.Node, canvas: Image.Image, device: float) -> None:
    draw = ImageDraw.Draw(canvas)
    try:
        label = ImageFont.truetype(_faces().path(L.Font("PT Serif", 400, 12)), 12)
    except Exception:
        label = ImageFont.load_default()
    for node in scene.walk():
        if node.kind == "scene" or node.local[0] is None:
            continue
        (x0, x1), (y0, y1) = node.box()
        box = [x0 * device, y0 * device, x1 * device, y1 * device]
        pinned = any(mode != "free" for mode in node.mode)
        color = PINNED if pinned else FREE
        if node.kind == "shape":
            draw.rectangle(box, outline=color, width=2)
        else:
            _dashed(draw, box, color)
        quad = [L.apply(node.matrix, x, y) for x, y in
                ((node.local[0][0], node.local[1][0]), (node.local[0][1], node.local[1][0]),
                 (node.local[0][1], node.local[1][1]), (node.local[0][0], node.local[1][1]))]
        if any(abs(qx - bx) > 0.01 or abs(qy - by) > 0.01
               for (qx, qy), (bx, by) in zip(quad, ((x0, y0), (x1, y0), (x1, y1), (x0, y1)))):
            draw.line([(qx * device, qy * device) for qx, qy in quad + quad[:1]], fill=MOVED, width=2)
        parent_origin = node.parent.origin if node.parent is not None else (0.0, 0.0)
        for axis, name, reference, own in node.resolved:
            cross = ((y0 + y1) / 2, (x0 + x1) / 2)[axis]
            a, b = reference + parent_origin[axis], own + parent_origin[axis]
            if axis == L.X:
                draw.line([a * device, cross * device, b * device, cross * device], fill=PIN, width=2)
                draw.line([a * device, cross * device - 4, a * device, cross * device + 4], fill=PIN, width=2)
            else:
                draw.line([cross * device, a * device, cross * device, b * device], fill=PIN, width=2)
                draw.line([cross * device - 4, a * device, cross * device + 4, a * device], fill=PIN, width=2)
        if node.id:
            draw.text((box[0] + 2, box[1] - 14), node.id, font=label, fill=color)


WEBP = dict(quality=90, method=6)


def render(scene: L.Node, out_path: str, measure, overlay: bool = True, width: int = 1280) -> None:
    (_, w), (_, h) = scene.local
    device = min(4.0, width / w)
    canvas = Image.new("RGBA", (max(1, round(w * device)), max(1, round(h * device))),
                       _rgba(scene.a.get("background", "#F4F1EAFF")))
    _paint(scene, canvas, measure, device, 1.0)
    if overlay:
        _overlay(scene, canvas, device)
    canvas.save(out_path, **WEBP)
