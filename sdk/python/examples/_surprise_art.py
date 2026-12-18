"""Original paper, packaging and a floppy-eared puppy for Open Me!"""

from random import Random

from nothing import paint
from nothing.animation import Spline

INK = "#442039FF"
RED = "#F33858FF"
CHERRY = "#C91D4CFF"
BLUSH = "#FF7892FF"
SUN = "#FFCA34FF"
CREAM = "#FFF3D3FF"
WHITE = "#FFFFF0FF"
FUR = "#FFB445FF"
EAR = "#AD4D32FF"
SHINE = "M0 -19 Q3 -2 15 0 Q2 3 0 19 Q-3 2 -15 0 Q-2 -3 0 -19Z"
HEART = "M0 31 C-8 22 -44 2 -35 -19 C-28 -36 -8 -32 0 -17 C9 -32 30 -35 36 -17 C42 3 9 25 0 31Z"


def line(g, path, color=INK, width=4):
    g.path(path).stroke(color, width=width, cap="round", join="round")


def cut(g, path, color, width=5):
    g.path(path, fill=color).stroke(INK, width=width, join="round")


def oval(g, x, y, w, h, ink):
    g.ellipse(at=(x, y), rx=w, ry=h, fill=ink)


def tween(prop, *keys):
    prop.animate(list(keys), ease=Spline(.33, .06, .41, 1), fill="freeze")


def heart(g):
    g.path(HEART, fill=RED).stroke(WHITE, width=5)
    line(g, "M-26 -12 Q-24 -21 -15 -21", WHITE, 5)


def scrap(g, ticket):
    paper = Random(f"paper/{ticket}")
    color = paper.choice((CREAM, RED, SUN, "#FF7F5CFF", "#8A429EFF", "#275DB6FF"))
    if ticket % 7 == 0:
        g.path(SHINE, fill=WHITE)
    elif ticket % 6 == 0:
        g.circle(at=(0, 0), r=8, fill=color)
    else:
        g.rect(at=(0, 0), width=12, height=24, radius=2, fill=color)
        g.rect(at=(0, -8), width=12, height=6, fill="#FFFFFF48")


def stage(s):
    sky = paint.linear((0, -270), (0, 270), [(0, "#13B4B7FF"), (1, "#A4F0D7FF")])
    s.rect(at=(480, 270), width=960, height=540, fill=sky)
    sun = s.group(at=(480, 356))
    sun.rotation.linear([(0, -8), (95, 7)], fill="freeze")
    for i in range(23):
        sun.group(rotation=i*360/23).path("M0 0 L-55 -700 H55Z", fill="#F2FFCD25")
    for side in (-1, 1):
        sidewall = s.group(at=(480, 0), scale=(side, 1))
        for i in range(7):
            for j in range(7-i):
                sidewall.circle(at=(472-i*23, 14+j*23 + i % 2*11), r=4.5-.55*(i+j),
                                fill="#08789544")
        for x, y, size in [(350, 220, .66), (245, 92, .45), (428, 306, .42)]:
            glint = sidewall.group(at=(x, y+side*11))
            glint.path(SHINE, fill="#FFFFE8B3")
            for axis in glint.scale_x, glint.scale_y:
                tween(axis, (0, size), (19, size*.4), (46, size), (74, .14), (95, size))
    s.path("M0 435 Q422 400 960 443 V540 H0Z", fill="#7DDFCAFF")
    oval(s, 480, 478, 255, 25, "#258F9177")
    oval(s, 476, 476, 187, 13, "#276A8277")


def ribbon(g):
    for side in (-1, 1):
        loop = g.group(scale=(side, 1))
        cut(loop, "M5 -8 C44 -98 117 -98 112 -46 Q109 -7 8 0Z", SUN)
        loop.path("M16 -11 C53 -56 98 -65 102 -45 Q109 -17 16 -11Z", fill="#F08224FF")
        line(loop, "M16 -11 C58 -61 99 -60 102 -43", INK, 4)
        line(loop, "M35 -38 Q63 -73 85 -69", "#FFF6A6FF", 7)
        line(loop, "M47 -22 Q69 -31 83 -30", "#FFD347FF", 5)
    g.rect(at=(0, -10), width=52, height=46, radius=15, fill=SUN).stroke(INK, width=5)
    line(g, "M-14 -13 Q-17 -26 -6 -25", WHITE, 5)


def lid(s):
    shade = s.group(at=(159, 468), opacity=0)
    oval(shade, 0, 0, 156, 13, "#2DA09399")
    tween(shade.opacity, (36, 0), (43, 1))
    g = s.group(name="lid", at=(480, 319))
    g.x.linear([(23, 480), (34, 261), (43, 166), (51, 157)], fill="freeze")
    g.y.linear([(0, 319), (7, 319), (10, 305), (13, 319), (17, 308), (19, 319),
                (23, 338), (26, 202), (29, 120), (31, 99), (33, 102), (36, 142),
                (39, 234), (43, 426), (46, 382), (49, 401), (51, 418),
                (53, 413), (55, 418)], fill="freeze")
    tween(g.rotation, (0, 0), (7, 0), (10, 5), (13, -3), (17, -5), (20, 0),
          (23, 0), (29, -21), (36, -48), (43, -7), (47, -18), (51, -11))
    tween(g.scale_x, (0, 1), (20, 1), (23, 1.07), (26, 1), (43, .82))
    bow = g.group(at=(0, -26))
    tween(bow.rotation, (0, 0), (11, 6), (17, -8), (23, 0), (31, 16),
          (43, -9), (48, 8), (57, 0))
    ribbon(bow)
    g.rect(at=(0, 0), width=354, height=62, radius=9, fill=RED).stroke(INK, width=6)
    line(g, "M-166 -18 H165", BLUSH, 7)
    line(g, "M-169 20 H168", CHERRY, 10)
    g.rect(at=(0, 0), width=65, height=62, fill=SUN).stroke(INK, width=5)
    line(g, "M-20 -22 V14", "#FFF292FF", 7)
    line(g, "M-28 21 H28", "#EE8825FF", 9)


def box(s):
    g = s.group(at=(480, 478), name="parcel")
    tween(g.scale_x, (0, 1), (19, 1), (23, 1.07), (26, .97), (33, 1),
          (40, 1.035), (45, 1))
    tween(g.scale_y, (0, 1), (19, 1), (23, .86), (26, 1.05), (33, 1),
          (40, .93), (45, 1))
    g.rect(at=(0, -72), width=320, height=144, radius=11, fill=RED).stroke(INK, width=6)
    for side in (-1, 1):
        panel = g.group(scale=(side, 1))
        for y in range(3):
            for x in range(3):
                p = panel.group(at=(56+37*x + y % 2*12, -27-41*y), scale=(.44, .44))
                p.path(SHINE, fill="#FFB9A5FF")
        line(panel, "M150 -124 V-15", CHERRY, 12)
    line(g, "M-151 -133 H151", "#C81643FF", 14)
    line(g, "M-150 -9 H146", "#DC2048FF", 10)
    g.rect(at=(0, -72), width=57, height=144, fill=SUN).stroke(INK, width=5)
    line(g, "M-18 -135 V-10", "#FFED83FF", 7)
    tag = g.group(at=(0, -111), rotation=-13)
    tween(tag.rotation, (0, -13), (10, -17), (18, 5), (25, -24), (34, 13),
          (42, -19), (56, -9), (73, -13))
    line(tag, "M0 0 V21", INK, 4)
    tag.circle(at=(0, 48), r=34, fill=CREAM).stroke(INK, width=5)
    paw = tag.group(at=(0, 50))
    oval(paw, 0, 6, 14, 10, RED)
    for x, y in [(-15, -5), (0, -13), (15, -5)]:
        oval(paw, x, y, 5, 6, RED)

def hat(head):
    g = head.group(at=(-44, -91), scale=(.79, .79))
    tween(g.rotation, (24, -24), (34, -6), (39, -24), (46, -15), (59, -22),
          (66, -12), (76, -17), (92, -16))
    cut(g, "M-44 2 L-4 -92 Q0 -99 4 -92 L44 2 Q5 16 -44 2Z", RED)
    g.path("M-33 -18 L-24 -39 L18 -54 L26 -35Z M-16 -57 L-7 -78 L6 -83 L13 -67Z",
           fill=CREAM)
    line(g, "M-42 0 Q-8 11 40 0", INK, 13)
    line(g, "M-42 0 Q-8 11 40 0", SUN, 7)
    g.circle(at=(0, -94), r=16, fill=SUN).stroke(INK, width=5)
    oval(g, -4, -100, 6, 4, WHITE)


def face(head):
    cut(head, "M0 -104 C77 -104 118 -64 124 -6 C149 25 131 83 65 99 "
              "Q0 117 -65 99 C-131 83 -149 25 -124 -6 C-118 -64 -77 -104 0 -104Z", FUR, 6)
    head.path("M-114 64 Q-68 91 -48 71 Q0 53 48 71 Q68 91 114 64 "
              "Q83 101 0 104 Q-83 101 -114 64Z", fill="#F48B34FF")
    # Blaze, cheeks and muzzle.
    head.path("M-54 38 C-2 21 -28 -60 0 -60 C28 -60 2 21 54 38Z", fill=CREAM)
    for side in (-1, 1):
        cheek = head.group(scale=(side, 1))
        oval(cheek, 86, 38, 22, 12, "#FF7E5BFF")
        line(cheek, "M78 40 l3 -6 M88 40 l3 -6", "#E76041FF", 3)
        eye = cheek.group(at=(56, -3))
        tween(eye.scale_y, (0, 1), (38, 1), (40, .09), (43, 1),
              (76, 1), (78, .07), (81, 1))
        oval(eye, 0, 0, 15, 20, INK)
        oval(eye, 5*side, -7, 5.5, 6, WHITE)
        oval(eye, -5*side, 8, 2.8, 3, "#EE9478FF")
        line(cheek, "M43 -40 Q57 -52 68 -40", INK, 6)
        oval(cheek, 32, 51, 40, 31, CREAM)
        for x, y in [(46, 42), (55, 50), (42, 54)]:
            oval(cheek, x, y, 2.4, 2.3, EAR)
    cut(head, "M-31 51 Q0 34 31 51 C32 102 -32 102 -31 51Z", INK)
    tongue = head.group(at=(0, 63))
    tween(tongue.scale_y, (25, .35), (35, .83), (40, .55), (45, 1), (52, .80),
          (59, 1.08), (67, .84), (74, 1), (81, .76), (91, 1))
    cut(tongue, "M-18 0 Q0 -8 18 0 V20 C18 46 -18 46 -18 20Z", BLUSH, 4)
    line(tongue, "M0 2 V18", CHERRY, 3)
    head.path("M-38 32 Q0 12 38 32 Q44 63 0 43 Q-44 63 -38 32Z", fill=CREAM)
    line(head, "M-36 47 Q-16 62 0 41 Q16 62 36 47 M0 41 V31", INK, 5)
    head.path("M0 33 C-19 33 -35 7 -15 3 Q0 -1 15 3 C35 7 19 33 0 33Z", fill=INK)
    oval(head, -7, 9, 7, 3.4, "#916575FF")


def ear(head, side):
    g = head.group(at=(97*side, -67), scale=(side, 1))
    flaps = [(25, 18), (33, -55), (36, -29), (40, 12), (46, -13),
             (55, 2), (65, -10), (73, 2), (82, -7), (92, 0)]
    tween(g.rotation, *((t, angle*side) for t, angle in flaps))
    cut(g, "M-19 16 C-38 -20 15 -37 50 -2 C71 19 85 52 77 83 "
           "C72 107 48 111 31 90 C5 54 3 27 -19 16Z", EAR, 6)
    g.path("M-8 19 Q21 18 37 57 Q53 103 72 85 Q56 116 33 87 Q5 40 -8 19Z",
           fill="#803037FF")
    line(g, "M19 -10 Q43 -3 56 24", "#DC753AFF", 9)


def puppy(s):
    pup = s.group(name="pup", at=(480, 349), opacity=0)
    pup.opacity.hold([(0, 0), (25, 1)], fill="freeze")
    tween(pup.scale_y, (24, .1), (34, 1.06), (40, .89), (46, 1.03), (52, 1))
    tween(pup.scale_x, (24, .53), (34, .95), (40, 1.06), (46, 1), (52, 1))
    cut(pup, "M-93 4 Q-95 -92 0 -96 Q95 -92 93 4Z", FUR)
    collar = pup.group(at=(0, -31))
    collar.rect(at=(0, 0), width=186, height=30, radius=14, fill="#24B9ADFF").stroke(INK, width=5)
    collar.circle(at=(0, 15), r=15, fill=SUN).stroke(INK, width=4)
    head = pup.group(at=(0, -132))
    tween(head.rotation, (24, -18), (36, 5), (44, -7), (56, 1), (64, -11),
          (77, -7), (85, 9), (95, 6))
    tween(head.y, (24, -92), (34, -132), (40, -118), (47, -135), (56, -128),
          (64, -134), (72, -129), (86, -136), (95, -130))
    face(head)
    for side in (-1, 1):
        ear(head, side)
    hat(head)


def wave(s, *, foreleg=False):
    # The elbow stays inside the box. The wrist follows the end of the leg.
    joint = s.group(at=(574, 355))
    tween(joint.rotation, (53, 32), (61, 31), (65, 49), (69, 28), (73, 44), (81, 32))
    reach = [(53, 22), (61, 104), (65, 119), (69, 107), (73, 91), (81, 22)]
    if foreleg:
        leg = joint.group(opacity=0)
        leg.opacity.hold([(0, 0), (54, 1), (81, 0)], fill="freeze")
        tween(leg.scale_y, *((t, distance/100) for t, distance in reach))
        cut(leg, "M-34 10 Q-34 -30 -24 -100 L24 -100 Q30 -60 29 0Z", FUR)
    else:
        hand = joint.group(at=(0, -22))
        tween(hand.y, *((t, -distance) for t, distance in reach))
        tween(hand.rotation, (53, -32), (61, -4), (65, 9), (69, -8), (73, 6), (81, -32))
        mitten(hand, 35)


def mitten(paw, first):
    paw.transform(opacity=0)
    paw.opacity.linear([(first, 0), (first+1, 1)], fill="freeze")
    for axis in paw.scale_x, paw.scale_y:
        tween(axis, (first, 0), (first+4, 1.1), (first+7, 1))
    cut(paw, "M-35 5 C-36 -33 36 -33 35 5 Q34 30 16 23 Q0 34 -15 23 Q-32 29 -35 5Z",
        CREAM, 5)
    line(paw, "M-15 23 L-15 9 M16 23 L16 9", INK, 4)


def present(s):
    for side in (-1, 1):
        marks = s.group(at=(480+212*side, 297), scale=(side, 1), opacity=0)
        marks.opacity.hold([(0, 0), (9, 1), (13, 0), (16, 1), (20, 0)], fill="freeze")
        line(marks, "M-6 -38 L14 -70 M11 -24 L47 -45 M13 -2 L39 -5", CREAM, 9)
    wave(s, foreleg=True)
    puppy(s)
    box(s)
    lid(s)
    mitten(s.group(at=(374, 336)), 33)
    wave(s)
