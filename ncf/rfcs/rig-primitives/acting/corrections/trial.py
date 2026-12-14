"""Measure candidate motion drivers on the 288 authored Wren frames."""

from fractions import Fraction
from math import isclose
from pathlib import Path
import subprocess
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
WREN = HERE.parents[1] / "wren.nothing"
FRAMES = range(288)


def address(k):
    return (
        float(k.get("frame")) if "frame" in k.attrib else float(Fraction(k.get("time")[:-1]) * 24)
    )


def value(node, name, f):
    track = node.find(f'animate[@attributeName="{name}"]')
    if f < address(track[0]):
        return float(node.get(name, "0"))
    if "repeatCount" in track.attrib:
        start, period = address(track[0]), address(track[-1]) - address(track[0])
        if f < start + period * int(track.get("repeatCount")):
            f = start + (f - start) % period
    if f >= address(track[-1]):
        assert track.get("fill") == "freeze"
        return float(track[-1].get("value"))
    i = next(i for i, k in enumerate(track) if address(k) > f)
    a, b = track[i - 1], track[i]
    u = (f - address(a)) / (address(b) - address(a))
    if a.get("ease") == "spline":
        x1, y1, x2, y2 = map(float, a.get("keySplines").split())

        def cubic(t, p, q):
            return 3 * t * (1 - t) ** 2 * p + 3 * t * t * (1 - t) * q + t**3

        lo, hi = 0.0, 1.0
        for _ in range(50):
            mid = (lo + hi) / 2
            if cubic(mid, x1, x2) < u:
                lo = mid
            else:
                hi = mid
        u = cubic(mid, y1, y2)
    else:
        assert a.get("ease") == "linear"
    return float(a.get("value")) * (1 - u) + float(b.get("value")) * u


def pupil(doc):
    # The group adds a baked offset to a pupil already following two eyelid weights.
    group = doc.find('.//group[@translate-y="0.4"]')
    pupil = group.find("shape")
    wide, heavy, look = [doc.find(f'.//morph[@id="{name}"]') for name in ("wide", "heavy", "look")]

    def lid(f):
        return 10 - 42 * value(wide, "weight", f) + 24 * value(heavy, "weight", f)

    assert pupil.get("translate-y") == "10"
    assert dict(
        (m.get("morph"), m.get("translate-y"))
        for m in pupil.findall("morph-target")
        if m.get("translate-y")
    ) == {"wide": "-32", "heavy": "34"}
    offsets = [value(group, "translate-y", f) for f in FRAMES]
    print(
        "Pupil extra height",
        len(group.find("animate")),
        "keys.",
        sum(d > 1e-6 for d in offsets),
        "frames affected. Maximum",
        max(offsets),
    )
    for f in (101, 106, 114):
        print(
            f,
            "horizontal look, lid, correction, result",
            *[
                round(n, 4)
                for n in (value(look, "weight", f), lid(f), offsets[f], lid(f) + offsets[f])
            ],
        )


def max_trial(preview):
    # The negative target slope restores the sign after min. Keep values inside
    # the drive's defined range to avoid clamping the input.
    path = HERE / "maximum.nothing"
    for x, y in ((-1, -0.5), (0.25, -0.5), (0.25, 0.25), (0.5, 1)):
        svg = subprocess.check_output(
            [preview, path, "--frame", "0", "--set", f"x={x}", "--set", f"y={y}"]
        )
        outline = ET.fromstring(svg).find(".//{*}path").get("d")
        width = float(outline.split("L")[1].split()[0])
        assert isclose(width, 20 + 10 * max(x, y)), (x, y, svg)
    print("Inverted min matched all four maximum samples.")


# Inferred pose envelope for Wren only. Each segment maps the authored foot
# position to the directed part of the lift. The extra lift depends on speed.
POSES = {
    "L": [
        (0, 0, 42, 0, 22),
        (42, 42, -22, 22, 0),
        (157, -22, 26, 0, 8),
        (184, 26, 24, 8, 14),
        (232, 24, 0, 14, 0),
        (264, 0, 34, 0, 18),
    ],
    "R": [
        (0, -44, -35.2, 22, 12),
        (16, -35.2, 0, 12, 0),
        (42, 0, 22, 0, 0),
        (157, 22, -14, 0, 0),
        (184, -14, 0, 0, 0),
        (232, 0, -18, 0, 8),
        (264, -18, 0, 8, 0),
    ],
}


def speed(foot, f):
    # At 24 fps a centered 1/12-second window yields source units/second.
    a, b = [value(foot, "translate-x", f + k) for k in (-1, 1)]
    return abs(b - a) * 12


def heels(doc):
    for side in "LR":
        foot = doc.find(f'.//group[@id="foot-{side}"]')
        poses = []
        for f in FRAMES:
            _, x0, x1, y0, y1 = next(p for p in reversed(POSES[side]) if p[0] <= f)
            x = value(foot, "translate-x", f)
            poses.append(max(0, y0 + (x - x0) / (x1 - x0) * (y1 - y0)))
        angles = [abs(value(foot, "rotate", f)) for f in FRAMES]
        fit = [poses[f] + min(14, speed(foot, f) * 2.2 / 24) for f in FRAMES]
        print(
            side,
            "lift keys",
            len(foot.find('animate[@attributeName="rotate"]')),
            "peak angle error without speed, with speed",
            *[round(max(abs(a - b) for a, b in zip(angles, test)), 4) for test in (poses, fit)],
        )
        if side == "L":
            for attr, new in (("value", "72"), ("frame", "32")):
                other = ET.fromstring(ET.tostring(foot))
                key = other.find('animate[@attributeName="translate-x"]/key[@frame="26"]')
                key.set(attr, new)
                print(
                    "Edit",
                    attr,
                    new,
                    "at 26. Speed contribution at frame 24",
                    *[round(min(14, speed(n, 24) * 2.2 / 24), 4) for n in (foot, other)],
                )


def shadows(doc, dest):
    # Existing Level 1 syntax. Keep the authored foot keys, including toe taps.
    stage = doc.find('group[@id="stage"]')
    toe = stage.find('.//group[@id="tap-L"]')
    for side, base in (("L", "1"), ("R", "0.25")):
        foot = stage.find(f'group[@id="foot-{side}"]')
        shadow = stage.find(f'shape[@blend-mode="multiply"][@opacity="{base}"]')
        track = shadow.find('animate[@attributeName="opacity"]')
        diffs = []
        for f in FRAMES:
            lift = abs(value(foot, "rotate", f))
            alpha = max(0.25, 1 - lift * 0.04)
            if side == "L":
                alpha -= value(toe, "rotate", f) * 0.03
            diffs.append(abs(alpha - value(shadow, "opacity", f)))
        print(
            side,
            "shadow",
            len(track),
            "keys. Peak and mean opacity differences",
            round(max(diffs), 5),
            round(sum(diffs) / len(diffs), 5),
        )
        shadow.remove(track)
        shadow.set("opacity", "1")
        m = ET.SubElement(stage, "morph", id=f"lift-{side}")
        targets = ("foot-L", "stage") if side == "L" else ("stage", "foot-R")
        ET.SubElement(
            m, "drive", {"from": targets[0], "to": targets[1], "angle": "0 18.75", "weight": "0 1"}
        )
        ET.SubElement(shadow, "morph-target", morph=f"lift-{side}", opacity="0.25")
        if side == "L":
            tap = ET.SubElement(stage, "morph", id="toe")
            ET.SubElement(
                tap, "drive", {"from": "foot-L", "to": "tap-L", "angle": "0 15", "weight": "0 1"}
            )
            ET.SubElement(shadow, "morph-target", morph="toe", opacity="0.55")
    doc.write(dest, encoding="unicode")


if __name__ == "__main__":
    ncf = HERE.parents[3]
    dest = ncf / "target/performers"
    dest.mkdir(parents=True, exist_ok=True)
    preview = ncf / "target/release/ncf-preview"
    doc = ET.parse(WREN)
    pupil(doc)
    heels(doc)
    shadows(doc, dest / "wren-shadows.nothing")
    max_trial(preview)
