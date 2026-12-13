"""Build the Arcade portrait and five focused examples with Python 3.9+.

The PNGs are the source artwork. parts.txt registers each texture to the same
960 × 920 stage. Coordinates and pivots are in this space, left as seen on screen.
"""

import argparse
import math
import struct
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
SIDES = ("left", "right")
PARTS = {}
for line in (HERE / "art/parts.txt").read_text().splitlines():
    name, *box = line.split()
    PARTS[name] = tuple(map(int, box))


def child(parent, tag, **attrs):
    return ET.SubElement(parent, tag, {k.replace("_", "-"): str(v) for k, v in attrs.items()})


def points(xy):
    def fmt(x):
        return f"{x:.2f}".rstrip("0").rstrip(".")

    return " ".join(f"{fmt(x)},{fmt(y)}" for x, y in xy)


def grid(x, y, w, h, cols, rows):
    return [(x + w * i / cols, y + h * j / rows)
            for j in range(rows + 1) for i in range(cols + 1)]


def target(node, name, **values):
    child(node, "morph-target", morph=name, **values)


def mesh(parent, name, order=None, *, clip=None, step=44, **attrs):
    x, y, w, h = PARTS[name]
    cols, rows = math.ceil(w / step), math.ceil(h / step)
    tris = []
    for j in range(rows):
        for i in range(cols):
            a = j * (cols + 1) + i
            b = a + cols + 1
            tris.extend((a, a + 1, b + 1, a, b + 1, b))
    if order is not None:
        attrs["order"] = order
    item = child(parent, "mesh", href=f"art/{name}.png", x=x, y=y, **attrs,
                 points=points(grid(0, 0, w, h, cols, rows)), triangles=" ".join(map(str, tris)))
    if clip:
        child(item, "clip", by=clip)
    return item


def warp(parent, rect, cols, rows, changes):
    x, y, w, h = rect
    rest = grid(*rect, cols, rows)
    lattice = child(parent, "warp", x=x, y=y, width=w, height=h, columns=cols, rows=rows,
                    points=points(rest))
    for name, transform in changes.items():
        target(lattice, name, points=points(transform(u, v) for u, v in rest))
    return lattice


def smooth(a, b, x):
    u = min(1, max(0, (x - a) / (b - a)))
    return u * u * (3 - 2 * u)


def turn_map(plane, direction):
    """Positive turn looks right. Compress the far cheek and widen the near one.
    Buns follow the crown at the ties. The ends of the tails travel in reverse.
    """
    def move(x, y):
        u = direction * (x - 480) / 158
        edge = smooth(0.55, 1, u)
        squeeze = min(1.2, abs(u)) * (22 if u > 0 else 6)
        if plane == "face":
            depth = math.sqrt(max(0, 1 - u * u - ((y - 404) / 180)**2))
            dx = 32 * depth - squeeze - 11 * edge + 3 * smooth(-0.55, -1, u)
        elif plane == "front":
            depth = math.sqrt(max(0, 1 - (u * .74)**2 - ((y - 344) / 255)**2))
            dx = 12 + 29 * depth - squeeze - 12 * edge
        else:
            tie = 14 - (abs(x - 480) - 174) * (.08 if u > 0 else -.025)
            dx = -10 + (tie + 10) * smooth(440, 220, y) * smooth(80, 265, abs(x - 480))
        return x + direction * dx, y
    return move


def plane(head, label, box):
    head.append(ET.Comment(f" {label} "))
    return warp(head, box, 8, 6, {"right": turn_map(label, 1), "left": turn_map(label, -1)})


# Each time is a frame at 24 fps. Frame 96 is the end of the loop, not an extra held frame.
TURN = [(0, 0), (24, 1), (60, -1), (96, 0)]
LOOK = [(0, 0), (16, 1), (40, 1), (64, -1), (84, -1), (96, 0)]
MOUTH = [(0, 0), (14, 2), (30, 1), (46, 0), (62, 2), (78, 0)]
HOST = {
    "turn": [(0, 0), (20, 1), (30, 1), (56, -1), (64, -1), (84, 0)],
    "look": [(0, 0), (12, 1), (26, 1), (50, -1), (70, -1), (86, 0)],
    "mouth": [(0, 0), (15, 0), (16, 2), (31, 2), (32, 1), (47, 1),
              (48, 0), (61, 0), (62, 2), (77, 2), (78, 0)],
}
# The glance leads the turn. She notices something, turns back and smiles.
TAKE = {
    "turn": [(0, 0), (7, -.04), (24, .92), (32, .84), (51, -.78), (60, -.7),
             (76, .09), (86, 0), (96, 0)],
    "look": [(0, 0), (4, 0), (8, 1), (18, .84), (24, .38), (29, .4), (34, -.92),
             (47, -.78), (53, -.39), (57, -.39), (62, .49), (74, 0), (96, 0)],
    "mouth": [(0, 0), (16, 2), (32, 0), (58, 1), (78, 0)],
    "jaw": [(0, 0), (15, 0), (19, .92), (25, .72), (28, .8), (32, 0), (57, 0),
            (61, .85), (64, .7), (68, 1), (72, .79), (78, 0), (96, 0)],
    "tilt": [(0, 0), (9, -.12), (25, .45), (40, .12), (54, -.34), (68, -.86),
             (82, .09), (94, 0), (96, 0)],
    "blink": [(0, 0), (35, 0), (38, 1), (39, 1), (43, 0), (96, 0)],
    "lift": [(0, 0), (12, .1), (17, .9), (28, .6), (38, -.35), (50, .25),
             (56, .1), (65, .82), (77, .45), (88, 0), (96, 0)],
    "breath": [(0, 0), (22, .75), (46, .12), (63, 1), (96, 0)],
}


def controls(root, scene):
    host = scene in ("host", "physics")
    tracks = {"draw-order": {"turn": TURN}, "clips": {"turn": TURN, "look": LOOK},
              "poses": {"turn": TURN, "mouth": MOUTH}, "arcade": TAKE}
    source = {k: [] for k in TAKE if k != "jaw"} if host else tracks[scene]
    for name, keys in source.items():
        lo = 0 if name in ("mouth", "blink", "breath", "jaw") else -1
        node = child(root, "morph", id=name, min=lo, max=2 if name == "mouth" else 1)
        if not host:
            track = child(node, "animate", attributeName="weight", fill="freeze")
            for frame, value in keys:
                key = child(track, "key", frame=frame, value=value)
                if frame != keys[-1][0]:
                    if name == "mouth":
                        key.set("ease", "hold")
                    else:
                        key.attrib.update(ease="spline", keySplines="0.42 0 0.58 1")
    for name, stops, weights in [("right", "0 1", "0 1"), ("left", "-1 0", "1 0")]:
        child(child(root, "morph", id=name), "drive", morph="turn", weight_at=stops, weight=weights)
    if "mouth" in source:
        fade = {"poses": "0.2s", "arcade": "0s"}.get(scene, "0.08s")
        child(root, "pose", morph="mouth", parts="smile open o", fade=fade)
    return source


def springs(root):
    for side, frequency in zip(SIDES, ("1.55 2.3", "1.4 2.1")):
        links = [f"{side}-sway", f"{side}-tip"]
        for link in links:
            child(root, "morph", id=link)
        spring = child(root, "spring", morphs=" ".join(links), frequency=frequency,
                       reach="82 68", damping="0.39", scale="0.08")
        child(spring, "input", morph="turn", x="54")
        child(spring, "input", morph="tilt", x="29", angle="6")


def swing(layer, name, side, travel):
    rect = PARTS[f"{name}-{side}"]

    def bend(start):
        def move(x, y):
            along = (y - rect[1]) / rect[3]
            return x - travel * max(0, along - start) ** 1.45, y
        return move
    return warp(layer, rect, 1, 4, {f"{side}-sway": bend(0), f"{side}-tip": bend(.34)})


def eyes(face, source):
    # Compress the white to the closing line. The iris keeps its height behind that aperture.
    def lid(name, order, **attrs):
        item = mesh(face, name, order, step=14, **attrs)
        if "blink" in source:
            x, y, _, _ = PARTS[name]

            def fold(u, v):
                # Match the curved line of the shut lashes. The raised wing folds flat
                # before swapping drawings. Keep the two sides slightly asymmetric.
                dx = abs(x + u - 480)
                line = 395 + .0033 * (dx - 83)**2 + (3 if x + u > 480 else 0)
                if name == "lashes":
                    band = 361 + .014 * (dx - 81)**2
                    thickness = .55 * smooth(122, 102, dx)
                    line += (y + v - band) * thickness
                return u, line - y

            shape = [map(float, xy.split(",")) for xy in item.get("points").split()]
            end = points(fold(*pair) for pair in shape)
            target(item, "blink", at=".9", opacity=1)
            target(item, "blink", points=end, opacity=0)

    lid("eye-whites", 24, id="eye-whites")
    lid("eye-shade", 25, clip="eye-whites")
    for name, shift in (("irises", 11), ("eye-shine", 8)):
        item = mesh(face, name, 26, clip="eye-whites")
        if "look" in source:
            target(item, "look", x=PARTS[name][0] + shift)
    lids = mesh(face, "lids", 27)
    if "blink" in source:
        target(lids, "blink", at=".55", opacity=0)
        target(lids, "blink", opacity=0)
    lid("lashes", 28)
    lid("lower-lashes", 28)
    if "blink" in source:
        shut = mesh(face, "closed", 29, opacity=0)
        target(shut, "blink", at=".88", opacity=0)
        target(shut, "blink", opacity=1)


def portrait(scene):
    doc = ET.Element("scene", {"width": "960", "height": "920", "frame-rate": "24"})
    bg = child(doc, "shape")
    child(bg, "rect", width=960, height=920, anchor_u=0, anchor_v=0)
    ramp = child(child(child(bg, "fill"), "paint"), "gradient", type="radial",
                 gradientUnits="userSpaceOnUse", cx=480, cy=360, r=680)
    child(ramp, "stop", offset=0, stop_color="#FFFAF4FF")
    child(ramp, "stop", offset=1, stop_color="#C6C6F4FF")

    root = child(doc, "group")
    source = controls(root, scene)
    physics = scene in ("arcade", "physics")
    if physics:
        springs(root)
    shoulders = child(root, "group")
    target(shoulders, "turn", translate_x=4)
    if "breath" in source:
        target(shoulders, "breath", translate_y=-5)
    if "breath" in source:
        # Keep the lower shirt anchored. The collar rises with the head while
        # the shoulders widen a little. The artwork extends below the canvas.
        def inhale(x, y):
            return (x + (x - 480) * .009 * smooth(545, 720, y),
                    y + 5 * smooth(670, 918, y) - 2 * smooth(100, 280, abs(x - 480)))
        body = warp(shoulders, PARTS["jacket"], 4, 4, {"breath": inhale})
        mesh(body, "jacket", 2, step=100)
    else:
        mesh(shoulders, "jacket", 2, step=960)
    head = child(shoulders, "group", pivot_x=480, pivot_y=550)
    target(head, "turn", translate_x=5)
    if "tilt" in source:
        target(head, "tilt", rotate=6)

    back = plane(head, "back", (80, 40, 800, 660))
    mesh(back, "back-hair", 1)
    for side, sign in zip(SIDES, (-1, 1)):
        tail = swing(back, "tail", side, 52) if physics else back
        mesh(tail, f"tail-{side}", 3)
        mesh(back, f"bun-{side}", 4)
        ear = child(head, "group", pivot_x=480 + sign * 133, pivot_y=477)
        target(ear, side, translate_x=-sign * 42, scale_x=.81)
        mesh(ear, f"ear-{side}", 5)
        heart = child(ear, "group", pivot_x=480 + sign * 129, pivot_y=478)
        if physics:
            target(heart, f"{side}-tip", rotate=18)
        mesh(heart, f"heart-{side}", 6)

    face = plane(head, "face", (312, 224, 336, 348))
    mesh(face, "face", 20, id="face", step=27)
    eyes(face, source)
    if "mouth" in source:
        for part in ("smile", "open", "o"):
            pose = child(face, "group", id=part, order=27)
            if "jaw" in source and part != "smile":
                # The switch happens with the lips together. The jaw opens the selected
                # mouth from the resting lip line, without two outlines showing at once.
                pose = child(pose, "group", pivot_x=480, pivot_y=484, scale_y=.13)
                target(pose, "jaw", scale_y=1)
            mesh(pose, f"mouth-{part}")
    else:
        mesh(face, "mouth-smile", 27)
    base = mesh(face, "brow-base", 29)
    tint = mesh(face, "brows", 50, blend_mode="multiply")
    if "lift" in source:
        for brow in (base, tint):
            target(brow, "lift", y=PARTS["brows"][1] - 8)

    front = plane(head, "front", (220, 96, 520, 480))
    fringe = front
    if physics:
        # The crown and hair clips are fastened. Only the tips between them swing.
        def sway(x, y):
            return x - 12 * smooth(230, 360, y) * smooth(142, 65, abs(x - 480)), y
        fringe = warp(front, (280, 100, 400, 370), 6, 4, {"left-sway": sway})
    mesh(fringe, "bang-shadow", 21, clip="face", blend_mode="multiply")
    mesh(fringe, "bangs", 40, step=31)
    for side in SIDES:
        layer = swing(front, "lock", side, 24) if physics else front
        shadow = mesh(layer, f"shade-{side}", 22, clip="face", blend_mode="multiply")
        target(shadow, side, at=".6", opacity=1)
        target(shadow, side, at=".7", opacity=0)
        target(shadow, side, opacity=0)
        lock = mesh(layer, f"lock-{side}", 30)
        target(lock, side, order=15)
    ET.indent(doc, "  ")
    return ET.tostring(doc, encoding="unicode") + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="check the art and generated scenes")
    args = parser.parse_args()
    art = {path.stem for path in (HERE / "art").glob("*.png")}
    if art != PARTS.keys():
        raise SystemExit(f"Check the textures in art/: {sorted(art ^ PARTS.keys())}")
    for name, (_, _, width, height) in PARTS.items():
        image = HERE / "art" / f"{name}.png"
        with image.open("rb") as f:
            header = f.read(24)
        if not header.startswith(b"\x89PNG\r\n\x1a\n") or struct.unpack(">II", header[16:]) != (width, height):
            raise SystemExit(f"Check the dimensions of {image}")
    examples = {f"{name}.nothing": portrait(name)
                for name in ("arcade", "draw-order", "poses", "clips", "host", "physics")}
    used = {m.get("href") for xml in examples.values() for m in ET.fromstring(xml).iter("mesh")}
    registered = {f"art/{name}.png" for name in PARTS}
    if used != registered:
        raise SystemExit(f"Check the entries in parts.txt: {sorted(registered ^ used)}")
    examples["host.args"] = " ".join(
        f"--set {name}=" + ",".join(f"{v}@{f}f" for f, v in keys)
        for name, keys in HOST.items()) + "\n"
    for name, text in examples.items():
        path = HERE / name
        if args.check:
            if not path.is_file() or path.read_text() != text:
                raise SystemExit(f"Rebuild {name} with {Path(__file__).name}")
        else:
            path.write_text(text)


if __name__ == "__main__":
    main()
