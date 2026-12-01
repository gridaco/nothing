"""Pictures for attached drawables: the scene, with what an inspector would show drawn over it.

Overlay: a dashed cyan line is a host's contour or bounds. A ring is the
point of the host a drawable is attached to, with its locator beside it. A
cross is the drawable's origin, and a thin line joins the two when the
drawable is offset. Small dots are where the point is at every other frame.
A short arrow is the tangent the drawable faces.

Pictures are lossy WebP at quality 90. Lower qualities dull the one-pixel
trail dots, and an animated GIF of the same frames is three times larger.
"""

from __future__ import annotations

import math
import os
from typing import Dict, List, Optional, Tuple

from PIL import Image, ImageChops, ImageDraw, ImageFont

import sketch as S
from measure import Faces

GUIDE, POINT, TRAIL, INK = (64, 200, 255, 200), (255, 90, 120, 255), (255, 90, 120, 110), (235, 238, 245, 255)
_FACES: Optional[Faces] = None
_LABEL: Dict[int, ImageFont.FreeTypeFont] = {}


def faces() -> Faces:
    global _FACES
    if _FACES is None:
        _FACES = Faces()
    return _FACES


def label_font(size: int):
    if size not in _LABEL:
        try:
            _LABEL[size] = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", size)
        except OSError:
            _LABEL[size] = ImageFont.load_default(size)
    return _LABEL[size]


def rgba(text: Optional[str], opacity: float = 1.0):
    if not text:
        return None
    r, g, b, a = (int(text[i:i + 2], 16) for i in (1, 3, 5, 7))
    return (r, g, b, round(a * opacity))


def _solid(owner, t, rate, opacity):
    solid = owner.find("paint/solid") if owner is not None else None
    return rgba(S.sample(solid, "color", t, rate), opacity) if solid is not None else None


def _dashed(draw, pts, color, width, on=10.0, off=7.0):
    carry, pen = 0.0, True
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        length = math.hypot(x1 - x0, y1 - y0)
        at = 0.0
        while at < length:
            step = min((on if pen else off) - carry, length - at)
            if pen:
                a, b = at / length, (at + step) / length
                draw.line([(x0 + (x1 - x0) * a, y0 + (y1 - y0) * a), (x0 + (x1 - x0) * b, y0 + (y1 - y0) * b)], fill=color, width=width)
            at += step
            carry += step
            if carry >= (on if pen else off) - 1e-9:
                carry, pen = 0.0, not pen


def _text_mask(node, view, size) -> Optional[Image.Image]:
    """Coverage of a text shape's glyphs on the canvas."""
    text = node.geo.text
    left, top, right, bottom = node.geo.box
    m = S.mul(view, node.world)
    k = max(0.25, min(8.0, math.sqrt(abs(m[0] * m[3] - m[1] * m[2]))))
    pad = 4
    width, height = int(math.ceil((right - left) * k)) + 2 * pad, int(math.ceil((bottom - top) * k)) + 2 * pad
    ink = Image.new("L", (max(width, 1), max(height, 1)), 0)
    pen = ImageDraw.Draw(ink)
    face = faces().face(text["font"], k)
    for i, (line, w) in enumerate(zip(text["lines"], text["widths"])):
        x = text["x"] - text["share"] * w
        pen.text(((x - left) * k + pad, (text["y"] + i * text["lead"] - top) * k + pad), line, font=face, fill=255, anchor="ls")
    forward = S.mul(m, S.mul(S.translate(left, top), S.mul((1 / k, 0, 0, 1 / k, 0, 0), S.translate(-pad, -pad))))
    back = S.invert(forward)
    if back is None:
        return None
    return ink.transform(size, Image.AFFINE, (back[0], back[2], back[4], back[1], back[3], back[5]), resample=Image.BICUBIC)


def _coverage(node, view, size) -> Image.Image:
    """The filled interior of a mask source, as a geometry mask uses it."""
    if node.geo is not None and node.geo.text is not None:
        return _text_mask(node, view, size) or Image.new("L", size, 0)
    cover = Image.new("L", size, 0)
    if node.geo is not None and len(node.geo.pts) > 2:
        m = S.mul(view, node.world)
        ImageDraw.Draw(cover).polygon([S.apply(m, p) for p in node.geo.pts], fill=255)
    return cover


def _shape(canvas, node, scene, view):
    el, geo, t, rate = node.el, node.geo, node.t, scene.rate
    if geo is None:
        return
    m = S.mul(view, node.world)
    scale = math.sqrt(abs(m[0] * m[3] - m[1] * m[2]))
    fill = _solid(el.find("fill"), t, rate, 1.0)
    if geo.text is not None:
        mask = _text_mask(node, view, canvas.size) if fill else None
        if mask is not None:
            if fill[3] < 255:
                mask = mask.point(lambda v: v * fill[3] // 255)
            canvas.paste(Image.new("RGB", canvas.size, fill[:3]), mask=mask)
        return
    draw = ImageDraw.Draw(canvas, "RGBA")
    pts = [S.apply(m, p) for p in geo.pts]
    if fill and len(pts) > 2:
        draw.polygon(pts, fill=fill)
    for stroke in el.findall("stroke"):
        color = _solid(stroke, t, rate, 1.0)
        width = max(1, round(float(S.sample(stroke, "stroke-width", t, rate) or 1) * scale))
        trim = stroke.find("trim")
        line = pts
        if trim is not None:
            line = [S.apply(m, p) for p in geo.slice(float(S.sample(trim, "start", t, rate) or 0), float(S.sample(trim, "end", t, rate) or 1))]
        elif geo.closed and len(pts) > 2:
            line = pts + [pts[1]]
        if color and len(line) > 1:
            draw.line(line, fill=color, width=width, joint="curve")


def _paint(canvas, node, scene, view):
    """Under, own paint, over; then the mask and the opacity once, on the assembled picture."""
    if not node.active:
        return
    layered = node.parent is not None and (node.opacity < 1 or node.mask is not None)
    target = canvas.copy() if layered else canvas
    if node.kind == "shape":
        for child in node.children:
            if child.under:
                _paint(target, child, scene, view)
        _shape(target, node, scene, view)
    for child in node.children:
        if not (node.kind == "shape" and child.under):
            _paint(target, child, scene, view)
    if layered:
        cover = Image.new("L", canvas.size, round(255 * min(max(node.opacity, 0.0), 1.0)))
        if node.mask is not None:
            cover = ImageChops.multiply(cover, _coverage(node.mask, view, canvas.size))
        canvas.paste(target, mask=cover)


def _locator_label(locator) -> str:
    if locator["kind"] == "uv":
        return "  ".join(f"{k} {locator[k]:.2f}".rstrip("0").rstrip(".") for k in ("u", "v") if k in locator)
    value = locator[locator["kind"]]
    return f"{locator['kind']} {value:.2f}".rstrip("0").rstrip(".")


def _overlay(draw, scene, view, trails, unit):
    hosts, attached = [], [n for n in scene.top.walk() if n.locator and n.active]
    for node in attached:
        if node.host not in hosts:
            hosts.append(node.host)
    line = max(1, round(unit))
    for host in hosts:
        m = S.mul(view, host.world)
        kinds = {n.locator["kind"] for n in attached if n.host is host}
        if kinds & {"vertex", "along"} and host.geo.pts:
            _dashed(draw, [S.apply(m, p) for p in host.geo.pts], GUIDE, line, 8 * unit, 6 * unit)
            for index, mark in enumerate(host.geo.marks):
                x, y = S.apply(m, host.geo.pts[mark])
                draw.rectangle([x - 2.5 * unit, y - 2.5 * unit, x + 2.5 * unit, y + 2.5 * unit], outline=GUIDE, width=line)
        if "uv" in kinds and host.parent is not None:
            x0, y0, x1, y1 = host.geo.box
            quad = [S.apply(m, p) for p in ((x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0))]
            _dashed(draw, quad, GUIDE, line, 8 * unit, 6 * unit)
    font = label_font(round(10 * unit))
    for node in attached:
        # An `along` point travels the host's contour, which is already drawn.
        for x, y in ([] if node.locator["kind"] == "along" else trails.get(node.path, [])[::2]):
            draw.ellipse([x - unit, y - unit, x + unit, y + unit], fill=TRAIL)
        ax, ay = S.apply(view, node.point)
        ox, oy = S.apply(view, node.origin)
        if math.hypot(ox - ax, oy - ay) > 2 * unit:
            draw.line([(ax, ay), (ox, oy)], fill=POINT, width=line)
            draw.line([(ox - 4 * unit, oy), (ox + 4 * unit, oy)], fill=POINT, width=line)
            draw.line([(ox, oy - 4 * unit), (ox, oy + 4 * unit)], fill=POINT, width=line)
        draw.ellipse([ax - 3 * unit, ay - 3 * unit, ax + 3 * unit, ay + 3 * unit], outline=POINT, width=max(1, round(1.5 * unit)))
        if node.locator.get("orient"):
            angle = math.radians(node.parent.angle + node.at[2])
            tip = (ax + 22 * unit * math.cos(angle), ay + 22 * unit * math.sin(angle))
            draw.line([(ax, ay), tip], fill=POINT, width=line)
            for turn in (150, -150):
                wing = angle + math.radians(turn)
                draw.line([tip, (tip[0] + 6 * unit * math.cos(wing), tip[1] + 6 * unit * math.sin(wing))], fill=POINT, width=line)
        below = node.locator["kind"] == "uv"   # keep the label off the text a box point usually sits beside
        draw.text((ax + 7 * unit, ay + (6 if below else -15) * unit), _locator_label(node.locator), font=font, fill=INK,
                  stroke_width=max(1, round(2 * unit)), stroke_fill=(10, 12, 16, 255))


def frame(root, t: float, zoom: float, overlay: bool = True, trails=None, supersample: int = 2, viewport=None) -> Image.Image:
    scene = S.resolve(root, t, faces(), viewport)
    k = zoom * supersample
    view = (k, 0.0, 0.0, k, 0.0, 0.0)
    size = (round(scene.width * k), round(scene.height * k))
    background = rgba(S.sample(root, "background", t, scene.rate) or "#101216FF")
    canvas = Image.new("RGB", size, background[:3])
    _paint(canvas, scene.top, scene, view)
    if overlay:
        scaled = {path: [S.apply(view, p) for p in pts] for path, pts in (trails or {}).items()}
        _overlay(ImageDraw.Draw(canvas, "RGBA"), scene, view, scaled, float(supersample))
        ImageDraw.Draw(canvas).text((8 * supersample, size[1] - 20 * supersample), f"frame {t:g}",
                                    font=label_font(10 * supersample), fill=(150, 156, 170))
    return canvas.resize((round(scene.width * zoom), round(scene.height * zoom)), Image.LANCZOS)


def trails(root, frames: List[float], viewport=None) -> Dict[str, List[Tuple[float, float]]]:
    """Where each attached drawable's point is over the whole scene, when it moves."""
    seen: Dict[str, List[Tuple[float, float]]] = {}
    for t in frames:
        for node in S.resolve(root, t, faces(), viewport).top.walk():
            if node.locator:
                seen.setdefault(node.path, []).append(node.point)
    return {path: pts for path, pts in seen.items()
            if max(math.hypot(p[0] - pts[0][0], p[1] - pts[0][1]) for p in pts) > 0.5}


WEBP = dict(quality=90, method=6)


def render(root, out: str, name: str, zoom: float, overlay: bool = True, viewport=None):
    """Write <name>.webp, animated at the scene's frame rate, and <name>-strip.webp, five frames side by side."""
    rate = float(root.get("frame-rate", "24"))
    count = int(math.ceil(S.last_frame(root, rate))) + 1
    times = [float(f) for f in range(count)]
    path = trails(root, times, viewport) if overlay else {}
    frames = [frame(root, t, zoom, overlay, path, viewport=viewport) for t in times]
    os.makedirs(out, exist_ok=True)
    hold = [round(1000 / rate)] * len(frames)
    hold[-1] = 900
    frames[0].save(os.path.join(out, f"{name}.webp"), save_all=True, append_images=frames[1:], duration=hold, loop=0,
                   minimize_size=True, **WEBP)
    picks = [frames[round(i * (count - 1) / 4)] for i in range(5)]
    w, h = picks[0].size
    w2, h2 = 400, round(400 * h / w)
    strip = Image.new("RGB", (5 * w2 + 4 * 6, h2), (40, 44, 52))
    for i, pick in enumerate(picks):
        strip.paste(pick.resize((w2, h2), Image.LANCZOS), (i * (w2 + 6), 0))
    strip.save(os.path.join(out, f"{name}-strip.webp"), **WEBP)
