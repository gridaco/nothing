"""The brass cover and two skies for Star Tide. Original artwork, CC0."""

from math import sin, tau
from random import Random

import nothing as n


SIZE, FRAMES, FPS = 1280, 144, 24
PAPER, BRASS, SUN, WHITE = "#FFF6CBFF", "#DB974AFF", "#FFE48BFF", "#FFFFFFFF"
DEEP, TEAL = "#10112EFF", "#37DECEFF"


def page(background=None):
    return n.Scene(SIZE, SIZE, fps=FPS, background=background)


def paint(g, d, color, width=0, edge=DEEP):
    p = g.path(d, fill=color)
    if width:
        p.stroke(edge, width=width, join="round", cap="round")


def line(g, d, width, color):
    g.path(d).stroke(color, width=width, join="round", cap="round")


def oval(g, x, y, rx, ry, color):
    g.group(at=(x, y), scale=(rx, ry)).circle(at=(0, 0), r=1, fill=color)


def gradient(g, stops):
    for (y0, a), (y1, b) in zip(stops, stops[1:]):
        for y in range(y0, y1, 4):
            t = (y-y0)/(y1-y0)
            rgb = bytes(round(u + t*(v-u)) for u, v in zip(bytes.fromhex(a), bytes.fromhex(b)))
            g.rect(at=(640, y+2), width=1480, height=4, fill="#" + rgb.hex() + "FF")


def move(prop, *keys):
    prop.linear(keys, fill="freeze")


def cycle(prop, center, radius, *, phase=0, turns=1, end=FRAMES):
    move(prop, *((f, center+radius*sin(tau*f*turns/FRAMES+phase))
                 for f in range(0, end+1, 4)))


def glow(g, x, y, radius, rgb):
    for size, opacity in ((1, "09"), (.78, "0C"), (.55, "15"), (.31, "21")):
        g.circle(at=(x, y), r=radius*size, fill=rgb+opacity)


def star(g, x, y, radius, color):
    mark = g.group(at=(x, y), scale=(radius, radius))
    paint(mark, "M0 -1 Q.12 -.12 .86 0 Q.11 .11 0 1 Q-.1 .11 -.86 0 Q-.12 -.13 0 -1Z",
          color)
    return mark


def compass(g, x, y, size):
    rose = g.group(at=(x, y), scale=(size, size))
    for i in range(8):
        ray = rose.group(rotation=i*45, scale=(1, .57 if i%2 else 1))
        paint(ray, "M0 -63 L10 -10 L0 0 L-10 -10Z", BRASS)
        paint(ray, "M0 -63 L0 0 L-10 -10Z", SUN)
    for r, color in [(14, DEEP), (11, BRASS), (8, "#0C756FFF"), (5, TEAL)]:
        rose.circle(at=(0, 0), r=r, fill=color)
    rose.circle(at=(-2, -3), r=2.5, fill=WHITE)


def engraving(g):
    """An etched breaking wave and its reflection on either side of the lock."""
    edge = "#986244FF"
    for i in range(7):
        y = i*14
        line(g, f"M80 {1012+y} C183 {887+y} 171 {902+y} 260 {882+y} "
             f"Q329 {873+y} 394 {921+y}", 2.4, edge)
    line(g, "M80 993 C157 947 143 793 280 774 C330 766 372 780 406 831 "
         "C362 798 328 835 353 854 Q317 852 318 817 "
         "C280 832 288 875 325 884 Q246 852 174 901", 4, BRASS)
    for i in range(4):
        line(g, f"M{90+18*i} {968-15*i} Q{202+18*i} {754+12*i} {311-13*i} {792+14*i}",
             2.8, BRASS)
    line(g, "M203 895 C267 838 237 810 311 793 Q372 778 400 824", 3, SUN)
    line(g, "M85 842 Q149 859 205 791", 4, BRASS)
    line(g, "M89 856 Q126 910 171 836", 3, edge)
    for x, y, r in [(139, 768, 9), (188, 747, 6), (314, 732, 8), (360, 762, 4),
                    (116, 813, 5), (260, 1074, 7), (323, 1123, 5)]:
        g.circle(at=(x, y), r=r, fill=BRASS)
        g.circle(at=(x, y), r=r-2.5, fill=DEEP)
    star(g, 231, 714, 20, SUN)
    star(g, 367, 1091, 12, BRASS)


def cover():
    scene = page(DEEP)
    gradient(scene, [(0, "0D142B"), (548, "24204B"), (908, "191735"), (1280, "0C122C")])
    # A field of engraved stars remains still as the hole sweeps past it.
    rng = Random(172)
    for _ in range(228):
        x, y = rng.randrange(78, 1202), rng.randrange(74, 1204)
        if y < 700 or (y > 1090 and 254 < x < 1026):
            scene.circle(at=(x, y), r=rng.choice((1.3, 2, 3)), fill="#EBC38787")
    for side in (1, -1):
        panel = scene.group(at=(0 if side == 1 else SIZE, 0), scale=(side, 1))
        engraving(panel)
        for x, y, r in [(184, 263, 16), (302, 125, 10), (208, 469, 17),
                        (341, 663, 12), (134, 618, 29), (97, 343, 7), (407, 132, 7)]:
            star(panel, x, y, r, SUN)
        line(panel, "M80 603 Q129 588 136 521 Q142 587 181 599", 2.2, BRASS)
        line(panel, "M94 637 Q131 644 136 695 Q141 646 180 635", 2.2, BRASS)
        for bottom in (False, True):
            corner = panel.group(at=(0, SIZE if bottom else 0), scale=(1, -1 if bottom else 1))
            for pad, width, ink in [(19, 7, BRASS), (23, 3, SUN), (32, 4, "#76452CFF"),
                                    (40, 2, BRASS), (46, 2, "#BC8657FF")]:
                line(corner, f"M{pad} 642 L{pad} 155 Q{pad} {pad} 155 {pad} L642 {pad}",
                     width, ink)
            line(corner, "M641 47 L298 47 C198 47 171 65 128 138 Q66 181 47 289 L47 647",
                 4, BRASS)
            for turn in (0, 1):
                curl = corner.group(at=(134, 134), rotation=90*turn,
                                    scale=(1, -1 if turn else 1))
                line(curl, "M-62 13 C-62 -50 6 -68 82 -66 C150 -64 128 1 98 -15 "
                     "C81 -24 104 -47 110 -29", 4, BRASS)
                paint(curl, "M29 -49 Q48 -37 84 -53 Q61 -26 29 -49Z", SUN)
            compass(corner, 135, 135, 1.15)
    return scene.freeze()


def glints():
    """An unmasked layer of sparks and the two brass clasps."""
    scene = page()
    for bottom in (False, True):
        rim = scene.group(at=(640, SIZE if bottom else 0), scale=(1, -1 if bottom else 1))
        paint(rim, "M-161 29 Q-56 29 -27 15 Q0 -1 27 15 Q56 29 161 29 "
              "Q57 39 32 57 L0 80 L-32 57 Q-57 39 -161 29Z", DEEP, 4, BRASS)
        for s in (-1, 1):
            line(rim, f"M{92*s} 29 Q{29*s} 28 {17*s} 52", 3, SUN)
        compass(rim, 0, 37, .58)
    for i, (x, y) in enumerate([(136, 618), (1071, 469), (302, 125), (1144, 618),
                                 (210, 469), (1150, 1143), (134, 137), (230, 712)]):
        sparkle = star(scene, x, y, 23, PAPER)
        cycle(sparkle.opacity, .58, .4, phase=1.4*i, turns=3)
        cycle(sparkle.rotation, 0, 26, phase=i, turns=2)
    return scene.freeze()


def sky(*, dawn=False):
    scene = page(DEEP)
    if dawn:
        stops = [(0, "732B82"), (204, "E45089"), (412, "FF9864"), (612, "FFEB96"),
                 (740, "FFF7D3")]
    else:
        stops = [(0, "222773"), (208, "4641B1"), (380, "9354D7"), (520, "EA83BD"),
                 (684, "FFD384"), (740, "FFEBC2")]
    gradient(scene, stops)
    rng = Random(252)
    for i in range(109):
        x, y = rng.randrange(156, 1124), rng.randrange(90, 560)
        if i%5:
            scene.circle(at=(x, y), r=rng.uniform(.9, 3.2), fill=PAPER)
        else:
            s = star(scene, x, y, rng.uniform(5, 14), PAPER)
            cycle(s.opacity, .53, .47, turns=i%3+1, phase=i, end=156)
    halo = scene.group(at=(552, 230))
    cycle(halo.y, 234, 18, end=156)
    glow(halo, 0, 0, 210, "#FFF4B9")
    if dawn:
        for j in range(16):
            ray = halo.group(rotation=22.5*j)
            line(ray, "M0 -110 L0 -128", 5, SUN)
        for r, color in [(95, SUN), (87, "#FFFEBCFF"), (79, PAPER)]:
            halo.circle(at=(0, 0), r=r, fill=color)
    else:
        paint(halo, "M27 -88 C-27 -28 23 58 93 19 C69 132 -85 113 -90 8 "
              "C-94 -49 -42 -109 27 -88Z", SUN)
        paint(halo, "M23 -87 Q-13 -38 13 5 C-20 -25 -5 -62 23 -87Z", PAPER)
        star(halo, 51, -38, 21, PAPER)
        star(halo, 83, -69, 9, SUN)
    for i, (x, y, size) in enumerate([(820, 300, .73), (388, 313, .7), (958, 398, .83),
                                       (507, 383, .5), (760, 525, 1), (405, 500, 1)]):
        mist = scene.group(at=(x, y), scale=(size, size))
        cycle(mist.x, x, 54, phase=i, end=156)
        paint(mist, "M-256 0 Q-190 -8 -131 -10 Q-82 -46 -47 -27 C-9 -92 56 -51 "
              "68 -20 Q94 -33 127 -9 L246 2Z", "#FFCAD3A8" if not dawn else "#FFF2CBA8")
        paint(mist, "M-269 1 L232 0 L186 8 L-186 7Z", "#FFEFD89A")
        oval(mist, -57, 21, 111, 3, "#FFEFD884")
    return scene.freeze()
