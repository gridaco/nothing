"""Miso and friends. Original vector drawings and motion for Nothing, CC0."""

from fractions import Fraction
from math import sin, tau
from typing import NamedTuple

import nothing as n

INK, DARK, WHITE = "#362135FF", "#24182BFF", "#FFFFF7FF"
CREAM, MILK, TOAST = "#FFF1D3FF", "#FFFBEBFF", "#F5BD89FF"
PINK, ROSE, RED, WINE = "#FF999AFF", "#F55570FF", "#F93441FF", "#AE1B43FF"
GOLD, LEMON, AMBER = "#FFBD24FF", "#FFEB76FF", "#DA6222FF"


class Coat(NamedTuple):
    fur: str
    shade: str
    ear: str
    stripe: str
    iris: str
    ribbon: str
    lining: str


COATS = {
    "miso": Coat(CREAM, TOAST, "#59445AFF", "#FF8A2EFF", "#65DAC8FF", RED, WINE),
    "bean": Coat("#443850FF", "#30253FFF", "#41354AFF", "#625673FF", GOLD, RED, WINE),
    "peach": Coat("#FFAA48FF", "#EC6D31FF", "#FF973FFF", "#D75C2DFF", "#82CF76FF",
                  "#12B9A5FF", "#137486FF"),
    "rice": Coat("#FFFDF4FF", "#E5D2E4FF", "#FFFDF4FF", "#E8D8E8FF", "#75C8FFFF",
                 "#FF638BFF", "#B82C6AFF"),
    "sesame": Coat("#A9BCD8FF", "#7C8FB9FF", "#92A8C8FF", "#5F6D94FF", GOLD,
                   "#4D8BEFFF", "#33438EFF"),
    "chai": Coat("#FFE0AAFF", "#EDA677FF", "#764548FF", "#AC5C42FF", "#60DBEDFF",
                 "#14B39AFF", "#106B73FF"),
}


def oval(g, x, y, rx, ry, color):
    g.group(at=(x, y), scale=(rx, ry)).circle(at=(0, 0), r=1, fill=color)


def line(g, d, width, color=INK):
    g.path(d).stroke(color, width=width, cap="round", join="round")


def fill(g, d, color, weight=0):
    p = g.path(d, fill=color)
    if weight:
        p.stroke(INK, width=weight, cap="round", join="round")


def shine(g, x, y, r, color=WHITE):
    star = g.group(at=(x, y), scale=(r, r))
    fill(star, "M0 -1 Q.11 -.12 .87 0 Q.11 .13 0 1 Q-.11 .13 -.87 0 Q-.11 -.12 0 -1Z", color)
    return star


def flower(g, x, y, r, color):
    bloom = g.group(at=(x, y), scale=(r/25, r/25))
    for i in range(5):
        petal = bloom.group(rotation=i*72)
        fill(petal, "M0 1 C-25 -15 -6 -32 0 -22 C6 -32 25 -15 0 1Z", color)
    bloom.circle(at=(0, 0), r=6, fill=GOLD)
    return bloom


def move(prop, *keys):
    prop.linear(keys, fill="freeze")


def ears(g, name, c, wave, twitch):
    for side in (-1, 1):
        outer = g.group(at=(122*side, -77), scale=(side, 1))
        ear = outer.group()
        wave.linear(ear.rotation, [(0, 0), (5, 17), (9, -9), (13, 6), (17, -2), (24, 0)])
        hinge = ear.group()
        if side == -1:
            twitch.linear(hinge.rotation, [(0, 0), (2, 19), (4, -6), (7, 10), (10, 0)])
        color = c.stripe if name == "miso" and side == -1 else c.ear
        fill(hinge, "M-83 -12 C-60 -67 6 -139 33 -132 C56 -126 63 -37 52 65Z", color, 7)
        fill(hinge, "M-26 -38 Q5 -103 27 -104 Q46 -98 39 22Z", PINK, 4)
        fill(hinge, "M-11 -39 Q1 -70 22 -85 Q5 -42 30 -16Z", ROSE)
        fill(hinge, "M-28 -27 Q-4 -60 8 -58 L4 -43 L26 -50 L18 -29 L36 -31 L20 -7Z", MILK)
        line(hinge, "M0 -101 Q20 -124 29 -122", 5, "#FFFFFF70")


BROW = "M-174 -55 C-146 -135 -58 -148 0 -148 C58 -148 146 -135 174 -55 "
FACE = BROW + ("Q182 -30 202 -6 L190 -5 L208 13 L192 17 L202 32 L188 33 "
               "C177 115 76 134 0 134 C-76 134 -177 115 -188 33 "
               "L-202 32 L-192 17 L-208 13 L-190 -5 L-202 -6 Q-182 -30 -174 -55Z")


def coat(g, name, c):
    fill(g, FACE, c.fur)
    if name == "miso":
        fill(g, "M-174 -55 C-146 -135 -58 -148 0 -148 "
                "C-19 -94 -55 -67 -97 -65 Q-161 -60 -183 -34Z", c.stripe)
        fill(g, "M-139 -106 Q-96 -85 -89 -87 Q-79 -95 -115 -123Z", "#DA561FFF")
        fill(g, "M-79 -137 Q-58 -98 -48 -105 Q-42 -115 -52 -144Z", "#DA561FFF")
        fill(g, "M67 -143 Q146 -127 174 -55 L184 -34 C148 -69 105 -44 67 -143Z", c.ear)
        fill(g, "M109 -104 Q127 -98 138 -84 Q120 -88 109 -104Z", "#8C6D77FF")
    elif name == "bean":
        fill(g, "M-162 73 Q-133 47 -68 25 C-22 11 -26 -54 0 -55 "
                "C26 -54 22 11 68 25 Q133 47 162 73 Q120 134 0 133 Q-120 134 -162 73Z", MILK)
    elif name == "chai":
        fill(g, "M0 -46 C61 -74 123 -74 136 -28 C164 50 44 51 44 86 "
                "Q0 113 -44 86 C-44 51 -164 50 -136 -28 C-123 -74 -61 -74 0 -46Z", c.ear)
    elif name in ("peach", "sesame"):
        fill(g, "M-173 66 Q-154 36 -84 35 C-33 34 -27 -1 0 0 "
                "C27 -1 33 34 84 35 Q154 36 173 66 Q120 134 0 133 Q-120 134 -173 66Z", MILK)
        fill(g, "M-16 -148 Q0 -35 16 -148Z", c.stripe)
        for side in (-1, 1):
            half = g.group(scale=(side, 1))
            fill(half, "M42 -145 Q37 -59 72 -140Z", c.stripe)
            fill(half, "M187 -29 Q109 -14 194 -9Z", c.stripe)
            fill(half, "M195 5 Q118 9 192 19Z", c.stripe)
    fill(g, "M-187 33 Q-161 105 -42 105 L-53 101 Q-14 107 5 106 "
            "Q131 111 187 33 C177 115 76 134 0 134 C-76 134 -177 115 -187 33Z",
         TOAST if name in ("bean", "peach", "sesame") else c.shade)
    line(g, FACE, 7)
    # A tuft interrupts the top outline, between the ears.
    tuft = c.stripe if name == "miso" else c.fur
    lock = g.group(at=(-21 if name == "miso" else 0, -144))
    fill(lock, "M-24 7 Q-18 -12 -37 -18 Q-19 -24 -3 -10 Q-2 -21 -8 -26 Q15 -22 21 6Z", tuft)
    line(lock, "M-24 -3 Q-26 -12 -37 -18 Q-19 -24 -3 -10 Q-2 -21 -8 -26 Q10 -23 18 -6", 6)
    if name == "rice":
        bloom = flower(g, 135, -91, 36, RED)
        flower(g, 162, -61, 18, ROSE)
        move(bloom.rotation, (0, -7), (84, 27), (168, -7))
    for side in (-1, 1):
        half = g.group(scale=(side, 1))
        oval(half, 129, 39, 34, 17, "#FF8387FF" if name != "bean" else "#DB6B79FF")
        for x in (117, 128, 139):
            line(half, f"M{x} 34 L{x-4} 43", 3.5, "#FB5166FF" if name != "bean" else "#FFB485FF")
        for x, y in [(66, 41), (82, 52), (71, 60)]:
            half.circle(at=(x, y), r=2.5, fill="#76294577")
        for d in ("M153 28 Q186 8 224 10 Q189 13 154 33Z",
                  "M155 41 Q202 35 220 51 Q196 42 157 47Z",
                  "M153 55 Q189 58 207 76 Q177 61 152 60Z"):
            fill(half, d, INK if name != "bean" else CREAM)


def eyes(g, name, c, blink, wave):
    # Eyelids work inside the expression so a blink cannot reopen a smiling eye.
    for side in (-1, 1):
        eye = g.group(at=(80*side, -7))
        brow = eye.group(scale=(side, 1))
        if name == "sesame":
            line(brow, "M-17 -52 Q-2 -48 16 -63", 7)
        elif name == "bean":
            oval(brow, 1, -64, 13, 5, MILK)
        else:
            line(brow, "M-18 -60 Q0 -72 16 -62", 6)
        happy = name in ("peach", "rice") or (name == "miso" and side < 0)
        lids = shut(eye, wave, 5, 18, 24) if happy else eye
        iris = shut(lids, blink, 2, 4, 7)
        if name == "sesame":
            iris = iris.group(scale=(.89, .85))
        oval(iris, 0, 0, 39, 45, DARK)
        oval(iris, 0, 1, 33, 38, c.iris)
        oval(iris, 0, -5, 33, 33, "#5E2F42A8")
        pupil = iris.group()
        move(pupil.x, (0, 0), (12, 0), (16, -6), (37, -6), (46, -6), (73, 6),
             (82, 6), (87, 0), (140, 0), (145, 5), (153, 5), (159, 0), (168, 0))
        oval(pupil, 0, -5, 25, 33, DARK)
        iris.circle(at=(-12, -20), r=11, fill=WHITE)
        iris.circle(at=(-24, -6), r=4, fill=WHITE)
        shine(iris, 14, 14, 8)
        line(iris, "M-18 26 Q-9 33 -1 32", 4, "#FFFDC499")


def shut(g, action, a, b, end):
    # The curve and the open eye live on opposite sides of the same switch.
    closed = g.group(opacity=0)
    line(closed, "M-29 7 Q-3 -27 28 7", 11)
    action.hold(closed.opacity, [(0, 0), (a, 1), (b, 0), (end, 0)])
    upper = g.group()
    action.linear(upper.scale_y, [(0, 1), (a, .15), (b-1, .15), (b+1, 1.08), (end, 1)])
    action.hold(upper.opacity, [(0, 1), (a, 0), (b, 1), (end, 1)])
    return upper


def smile(g, name, wave):
    muzzle = g.group(at=(0, 37))
    for side in (-1, 1):
        oval(muzzle, side*18, 4, 29, 20, MILK)
    rest = {"bean": .15, "chai": .27, "miso": .82}.get(name, .64)
    grin = muzzle.group(at=(0, 7), scale=(1, rest), opacity=0 if name == "bean" else 1)
    if name == "bean":
        wave.hold(grin.opacity, [(0, 0), (3, 1), (23, 0), (24, 0)])
    wave.linear(grin.scale_y, [(0, rest), (4, .15), (8, 1.22), (17, 1), (22, .3), (24, rest)])
    fill(grin, "M-21 0 Q-19 36 0 36 Q19 36 21 0 L0 -9Z", "#8C2545FF", 5)
    fill(grin, "M-15 20 Q-3 9 15 18 Q11 33 0 33 Q-9 33 -15 20Z", "#FF7585FF")
    line(muzzle, "M-36 -3 C-34 15 -13 13 0 -2 C13 13 34 15 36 -3", 6)
    line(muzzle, "M0 -2 L0 -14", 5)
    fill(muzzle, "M-13 -17 C-14 -26 14 -26 13 -17 Q13 -12 0 -5 Q-13 -12 -13 -17Z", INK)
    oval(muzzle, -5, -19, 3, 1.7, PINK)


def bow(g, c, wave):
    ribbon = g.group(at=(0, 157))
    wave.linear(ribbon.rotation, [(0, 0), (8, -12), (15, 9), (20, -4), (24, 0)])
    for side in (-1, 1):
        wing = ribbon.group(scale=(side, 1))
        fill(wing, "M0 -10 Q74 -64 86 -31 Q103 11 78 38 Q60 48 0 14Z", c.ribbon, 6)
        fill(wing, "M5 13 Q79 22 85 -7 Q85 22 75 34 Q62 42 5 13Z", c.lining)
        fill(wing, "M14 2 Q38 -11 66 -10 L31 1 L54 15Z", c.lining)
        line(wing, "M48 -28 Q60 -34 69 -32", 5, "#FFFFFF86")
    bell = ribbon.group(at=(0, 4))
    wave.linear(bell.x, [(0, 0), (6, 8), (11, -9), (16, 6), (21, -3), (24, 0)])
    for radius, color in [(32, INK), (26, AMBER)]:
        bell.circle(at=(0, 0), r=radius, fill=color)
    bell.circle(at=(0, -4), r=23, fill=GOLD)
    oval(bell, -4, -10, 18, 13, LEMON)
    line(bell, "M-16 -10 Q-12 -17 -6 -18", 5, WHITE)
    line(bell, "M-25 -2 Q0 -12 25 -2", 4)
    bell.circle(at=(0, 10), r=6, fill=INK)
    line(bell, "M0 10 L0 25", 4)


def paw(g, wave, *, raised):
    leg = g.group(at=(120, 181))
    if raised:
        wave.linear(leg.y, [(0, 181), (3, 194), (7, 6), (9, -9), (12, 8),
                            (16, -3), (18, 14), (22, 189), (24, 181)])
        wave.linear(leg.x, [(0, 120), (3, 127), (7, 157), (11, 143),
                            (15, 161), (18, 144), (22, 126), (24, 120)])
        wave.linear(leg.rotation, [(0, 0), (3, 0), (7, 14), (11, 9),
                                   (15, 16), (18, 8), (22, 2), (24, 0)])
        arm = leg.group(opacity=0)
        wave.hold(arm.opacity, [(0, 0), (4, 1), (22, 0), (24, 0)])
        # Shorten the forearm as the paw comes back down to the ledge.
        wave.linear(arm.scale_y, [(0, 0), (3, 0), (7, 1), (18, 1), (22, 0), (24, 0)])
        fill(arm, "M-43 2 Q-56 68 -56 145 Q-56 205 0 205 Q49 205 49 150 L45 0Z", CREAM, 7)
        fill(arm, "M-43 14 Q-53 99 -48 141 L-31 105 L-21 52Z", TOAST)
        leg = leg.group()
        wave.linear(leg.rotation, [(0, 0), (7, 6), (11, -23), (15, 6), (18, -17), (24, 0)])
    fill(leg, "M-47 15 Q-59 -17 -33 -29 Q-24 -50 0 -41 Q22 -52 34 -30 "
              "Q59 -23 50 14 Q44 42 0 41 Q-39 43 -47 15Z", MILK, 7)
    fill(leg, "M-44 11 Q-24 36 17 29 Q39 25 47 12 Q39 37 0 38 Q-37 38 -44 11Z", TOAST)
    toes = leg.group()
    for x in (-17, 17):
        line(toes, f"M{x} 35 Q{x-2} 22 {x+3} 16", 4)
    if raised:
        pads = leg.group(opacity=0)
        wave.hold(pads.opacity, [(0, 0), (5, 1), (21, 0), (24, 0)])
        wave.hold(toes.opacity, [(0, 1), (5, 0), (21, 1), (24, 1)])
        for x, y in [(-30, -10), (0, -24), (30, -10)]:
            oval(pads, x, y, 9, 11, PINK)
        fill(pads, "M-22 8 C-19 4 -9 -8 0 -7 C10 -8 11 1 21 7 "
                   "Q33 23 12 23 Q0 18 -13 23 Q-34 24 -22 8Z", ROSE)


def kitten(name):
    c = COATS[name]
    scene = n.Scene(600, 680, fps=24)
    wave = scene.action("wave", duration=24)
    if name == "miso":
        # Finish the solo by 24, even a copy delayed by 16 has released at 40.
        wave.play(start=4, rate=Fraction(6, 5))
    wave.play(start=40)
    wave.play(start=100, rate=Fraction(4, 5))
    blink = scene.action("blink", duration=7)
    blink.play(start=15)
    blink.play(start=77)
    blink.play(start=131)
    twitch = scene.action("twitch", duration=10)
    twitch.play(start=1)
    twitch.play(start=70)
    twitch.play(start=138)

    # The eyes sit near (300, 320). Leave room for a hop and both ear tips.
    cat = scene.group(at=(300, 320))
    fill(cat, "M-149 347 Q-161 86 0 72 Q152 75 149 347Z", c.fur, 8)
    fill(cat, "M-109 143 Q0 138 109 143 Q0 360 -109 143Z", MILK)
    bow(cat, c, wave)
    lift = cat.group()
    wave.linear(lift.y, [(0, 0), (3, 13), (7, -39), (10, -32), (16, -26),
                         (21, 4), (24, 0)])
    wave.linear(lift.x, [(0, 0), (3, 4), (9, -26), (16, -19), (22, 4), (24, 0)])
    angle = {"miso": -2, "peach": 3, "chai": 6, "bean": -4, "rice": 2, "sesame": -6}[name]
    head = lift.group(rotation=angle)
    move(head.y, *((f, round(4*sin(tau*(f % 56)/56 + angle), 2)) for f in range(0, 169, 4)))
    wave.linear(head.rotation, [(0, angle), (3, angle+4), (8, -10), (13, -5),
                                (17, -9), (22, angle+2), (24, angle)])
    ears(head, name, c, wave, twitch)
    coat(head, name, c)
    eyes(head, name, c, blink, wave)
    smile(head, name, wave)
    paw(cat.group(scale=(-1, 1)), wave, raised=False)
    paw(cat, wave, raised=True)
    glint = shine(cat, 180, -69, 0, LEMON)
    for axis in (glint.scale_x, glint.scale_y):
        wave.linear(axis, [(0, 0), (6, 0), (9, 23), (12, 11), (15, 17), (19, 0), (24, 0)])
    return scene.freeze()
