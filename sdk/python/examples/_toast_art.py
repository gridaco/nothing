"""Original shapes and motion for Perfect toast, drawn in local coordinates."""

from math import cos, radians, sin

import nothing as n

CREAM = "#FFF0C9FF"
INK = "#391923FF"
JAM = "#FC4A36FF"
GOLD = "#FFB327FF"
BUTTER = "#FFDF71FF"


def box(parent, x, y, w, h, color, radius=0):
    parent.rect(at=(x, y), width=w, height=h, radius=radius, fill=color)


def headline(parent, copy, *, at=(640, 157), size=158, color=INK, shadow=GOLD):
    label = parent.group(at=at, rotation=-5)
    for y, ink in [(7, shadow), (0, color)]:
        label.text(copy, font="Georgia", weight=700, size=size, anchor="middle",
                   at=(0, y), fill=ink)


def bread(parent, *, charred=False, wink=None):
    if charred:
        crust, edge, center, face = "#D66131FF", "#893A27FF", "#351D26FF", BUTTER
    else:
        crust, edge, center, face = "#B75021FF", GOLD, CREAM, INK
    for inset, color in [(0, INK), (7, crust), (17, edge), (27, center)]:
        d = 2 * inset
        box(parent, 0, 16, 224 - d, 198 - d, color, 34 - inset)
        box(parent, 0, -52, 268 - d, 120 - d, color, 60 - inset)

    for x, y, r in [(-67, -53, 7), (-48, -62, 4), (46, -34, 4), (67, 57, 5),
                    (-58, 71, 4), (-64, 45, 3), (62, -66, 6), (12, -62, 3)]:
        parent.circle(at=(x, y), r=r, fill="#633328FF" if charred else "#FFD185FF")

    for side in [-1, 1]:
        x = side * 44
        if charred:
            for angle in [-45, 45]:
                box(parent.group(at=(x, -9), rotation=angle), 0, 0, 8, 32, face, 4)
        else:
            eye = parent.group(at=(x, -9))
            box(eye, 0, 0, 15, 26, face, 7.5)
            eye.circle(at=(-2, -6), r=3, fill="white")
            if side == 1 and wink is not None:
                eye.scale_y.linear([(wink, 1), (wink + 2, 0.2),
                                    (wink + 7, 0.2), (wink + 9, 1)], fill="freeze")
                eye.scale_x.linear([(wink, 1), (wink + 2, 1.6),
                                    (wink + 7, 1.6), (wink + 9, 1)], fill="freeze")
            box(parent, x + side * 13, 13, 24, 12, "#FF9684FF", 6)
    if charred:
        box(parent, 0, 22, 31, 7, face, 3.5)
    else:
        parent.circle(at=(0, 5), r=17, fill=face)
        box(parent, 0, -6, 36, 20, center)
        box(parent, 0, 15, 17, 7, JAM, 3.5)


def toaster(parent, rise):
    # Coordinates are relative to the center of the front panel.
    for x in [-142, 142]:
        box(parent, x, 103, 65, 31, INK, 11)
    box(parent, 0, 1, 452, 210, INK, 64)
    box(parent, 0, 1, 434, 192, "#BD2631FF", 56)
    box(parent, -7, -11, 420, 168, JAM, 52)
    box(parent, 0, -71, 312, 12, INK, 6)
    box(parent, -150, -44, 67, 10, "#FFAB83FF", 5)
    box(parent, -99, -44, 15, 10, "#FFAB83FF", 5)
    for x in range(-150, -40, 22):
        box(parent, x, 21, 11, 48, INK, 5.5)

    # Brass dial, ticks and a sprung side lever.
    for angle in range(-120, 121, 30):
        tick = parent.group(at=(129, 13), rotation=angle)
        box(tick, 0, -54, 5, 10, INK, 2.5)
    for r, color in [(41, INK), (34, GOLD), (26, CREAM)]:
        parent.circle(at=(129, 13), r=r, fill=color)
    start, end = rise
    dial = parent.group(at=(129, 13), rotation=-60)
    dial.rotation.linear([(0, -60), (start + 1, 115), (start + 4, 25), (end, 45)],
                         fill="freeze")
    box(dial, 0, -16, 7, 25, INK, 3.5)
    box(parent, 9, 14, 62, 31, INK, 15)
    box(parent, 9, 14, 48, 17, BUTTER, 8)
    lever = parent.group(at=(235, 41))
    lever.y.linear([(start, 41), (start + 3, -63), (start + 6, -38), (end, -43)],
                   fill="freeze")
    box(lever, 0, 0, 42, 14, INK)
    box(lever, 29, 0, 64, 41, INK, 20)
    box(lever, 29, -1, 48, 24, GOLD, 12)


def sparkle(parent, x, y, size, frame, color):
    star = parent.group(at=(x, y), opacity=0)
    star.opacity.hold([(frame, 1), (frame + 14, 0)], fill="freeze")
    star.rotation.linear([(frame, -28), (frame + 14, 28)], fill="freeze")
    for scale in (star.scale_x, star.scale_y):
        scale.linear([(frame, 0.1), (frame + 4, size), (frame + 14, 0.1)], fill="freeze")
    for angle in [0, 90]:
        box(star.group(rotation=angle), 0, 0, 11, 55, color, 5.5)


def steam(parent, x, y, frames, color):
    for i in [-1, 0, 1]:
        plume = parent.group(at=(x + i * 70, y + abs(i) * 32))
        plume.y.linear([(0, y + abs(i) * 32), (frames, y - 65)], fill="freeze")
        plume.opacity.linear([(0, 1), (frames, 0)], fill="freeze")
        for j in range(22):
            plume.circle(at=(10 * sin(j / 3.5 + i), -4 * j), r=7, fill=color)


def breakfast(scene, rise, rattle):
    # A gingham counter and a flat contact shadow.
    box(scene, 640, 647, 1280, 146, "#FFD480FF")
    for x in range(0, 1281, 160):
        box(scene, x, 647, 80, 146, "#F785414C")
    for y in [592, 664]:
        box(scene, 640, y, 1280, 36, "#F785414C")
    box(scene, 640, 626, 594, 32, "#BD441F66", 16)

    start, end = rise
    steam(scene, 640, 300, start + 3, "#F89B3DFF")
    toast = scene.group(at=(640, 489))
    toast.y.linear([(start, 489), (start + 2, 380), (start + 4, 305),
                    (start + 6, 276), (start + 8, 282), (start + 11, 339),
                    (end, 333)], fill="freeze")
    toast.rotation.linear([(start, 0), (start + 6, -12), (end, -5)], fill="freeze")
    bread(toast, wink=end + 17)
    sparkle(scene, 814, 284, 1, end + 17, JAM)

    start, end = rattle
    machine = scene.group(at=(640, 504))
    shake = [(t, 640 + (-1) ** (t - start) * 13 * (end - t) / (end - start))
             for t in range(start + 1, end)]
    machine.x.linear([(start, 640), *shake, (end, 640)], fill="freeze")
    toaster(machine, rise)
    glints = [(211, 267, 1, GOLD), (290, 330, 0.6, JAM), (374, 200, 0.8, GOLD)]
    for side in [-1, 1]:
        for i, (dist, y, scale, color) in enumerate(glints):
            sparkle(scene, 640 + side * dist, y, scale, start + 4 + 5 * i, color)


def burnt():
    scene = n.Scene(1280, 720, fps=24, background="#261521FF")
    steam(scene, 956, 153, 23, "#A67970FF")
    toast = scene.group(at=(944, 478), rotation=9, scale=(2.26, 2.26))
    toast.rotation.linear([(0, 9), (4, 4), (9, 8), (23, 11)], fill="freeze")
    bread(toast, charred=True)
    for i in range(10):
        angle = radians(18 + 12 * i + (28 if i >= 5 else 0))
        ash = scene.group(at=(944, 478))
        for track, base, direction in [(ash.x, 944, cos(angle)), (ash.y, 478, -sin(angle))]:
            track.linear([(0, base + 336 * direction), (23, base + 490 * direction)],
                         fill="freeze")
        ash.circle(at=(0, 0), r=4 + i % 5, fill=GOLD if i % 2 else JAM)
    headline(scene, "Burnt.", at=(340, 413), size=170, color=BUTTER, shadow=JAM)
    return scene.freeze()
