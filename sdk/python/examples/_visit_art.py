"""First visitor. Original CC0 illustrations in a 1200-unit square."""

from math import cos, pi, sin
from random import Random

from nothing import paint
from nothing.animation import Spline


INK = "#392235FF"
WHITE = "#FFFFEAFF"
GOLD = "#FFB62AFF"
GREEN = "#064F41FF"
EASE = Spline(.42, 0, .58, 1)


def wash(y, height, top, bottom):
    return paint.linear((0, y), (0, y+height), [(0, top), (1, bottom)])


def meadow(page):
    sky = paint.linear((0, -600), (0, 290),
                       [(0, "#51C1F5FF"), (.64, "#AAF2F1FF"), (1, "#FFFBD3FF")])
    page.rect(at=(600, 600), width=1200, height=1200, fill=sky)
    page.circle(at=(202, 198), r=122, fill="#FFFFDC55")
    page.circle(at=(202, 198), r=99, fill=wash(-99, 198, "#FFFFD7FF", "#FFE583FF"))
    for i in range(15):
        a = i*2*pi/15
        page.line((202+139*cos(a), 198+139*sin(a)),
                  (202+154*cos(a), 198+154*sin(a))).stroke(WHITE, width=6, cap="round")

    clouds = page.group(opacity=.75)
    clouds.x.linear([(0, -40), (144, 40)], fill="freeze")
    for x, y, size in [(92, 405, 1.3), (998, 490, 1), (1193, 143, .7), (234, 229, .4)]:
        cloud = clouds.group(at=(x, y), scale=(size, size))
        cloud.path("M-208 0Q-184 -22 -141 -19Q-108 -71 -43 -45"
                   "C-17 -168 109 -124 118 -51Q152 -58 182 -27Q222 -20 232 0Z",
                   fill=WHITE)
    page.path("M0 682 Q185 582 499 727 Q896 883 1200 628 V1200 H0Z", fill="#A3DB8AFF")
    page.path("M0 872 Q430 828 790 696 Q1005 615 1200 649 V1200 H0Z",
              fill=wash(660, 432, "#DDEC66FF", "#32AB73FF"))
    page.path("M0 738 Q230 739 613 873 Q962 979 1200 851 V1200 H0Z",
              fill=wash(756, 454, "#9ADD57FF", "#169564FF"))
    rng = Random(748)
    for i in range(96):
        x = rng.randrange(1200)
        y = rng.randrange(790 if x < 260 else 728 if x > 915 else 880, 1100)
        size = (y-540)/550
        if i % 4 == 0:
            floret(page, x, y, .35*size, WHITE)
        else:
            page.ellipse(at=(x, y), rx=14*size, ry=4*size, fill="#EEFF97CC")
    for i in range(18):
        x, y = rng.randrange(1200), rng.randrange(225, 890)
        dust = page.circle(at=(x, y), r=rng.choice([2, 3, 5]), fill="#FFFDEDC5")
        dust.y.linear([(0, y), (144, y-128)], fill="freeze")


def leaf(parent, x, y, angle, size):
    leaf = parent.group(at=(x, y), rotation=angle, scale=(size, abs(size)))
    edge = leaf.path("M0 0 Q34 -220 292 -155 Q216 48 0 0Z",
                     fill=wash(-180, 190, "#B9E932FF", "#1AA556FF"))
    edge.stroke(GREEN, width=8, join="round")
    leaf.path("M7 -2 Q143 -17 283 -151 Q210 44 7 -2Z", fill="#118458FF")
    leaf.path("M5 -3 Q134 -81 241 -126 M99 -57 L134 -124 M134 -75 L212 -66").stroke(
        GREEN, width=6, cap="round")
    leaf.ellipse(at=(109, -119), rx=10, ry=6, fill="#FFFDB077")


def stalk(plant, root, stem, bend):
    for color, width in [(GREEN, 61), ("#33BC62FF", 42), ("#BCF277FF", 9)]:
        stem_line = plant.path("M540 1220 Q540 820 540 420")
        stem_line.skin(root, stem, weights=[(1, 0), (.5, .5), (0, 1)])
        stem_line.d.target(bend, "M540 1220 Q482 820 540 420")
        stem_line.stroke(color, width=width, cap="round")
        if color == GREEN:
            # The stem itself carries both leaves through the bend.
            leaf(stem_line.attached(along=.33, orient="auto", behind=True), 0, 0, 123, -1)
            leaf(stem_line.attached(along=.49, orient="auto", behind=True), 0, 0, 94, 1.17)


def daisy(petals, bend):
    for i in range(12):
        petal = petals.group(rotation=30*i)
        lobe = petal.path("M-39 -93 C-153 -289 145 -329 44 -92Z",
                          fill=wash(-267, 149, WHITE, "#FFE6B7FF"))
        lobe.stroke(INK, width=8, join="round")
        petal.path("M-18 -142 Q-28 -176 -25 -199 M-1 -136 L8 -172").stroke(
            "#F5CC8DFF", width=6, cap="round")
    center = paint.radial((-51, -60), 223,
                          [(0, "#FFF783FF"), (.5, "#FFD442FF"), (1, "#FF941CFF")])
    petals.circle(at=(0, 0), r=162, fill=center).stroke(INK, width=10)
    petals.path("M-120 -71Q-103 -108 -61 -125").stroke("#FFF8B5FF", width=11, cap="round")
    for side in (-1, 1):
        cheek = petals.ellipse(at=(side*96, 31), rx=30, ry=17, fill="#FF7755C9")
        cheek.ry.target(bend, 24)
        for x in (-8, 5):
            petals.line((side*96+x, 36), (side*96+x+5, 27)).stroke(
                "#DF5241FF", width=4, cap="round")
    mouth = petals.path("M-44 44 Q-3 68 44 44 Q0 82 -44 44Z", fill=INK)
    mouth.d.target(bend, "M-44 44 Q-3 56 44 44 Q0 143 -44 44Z")
    mouth.stroke(INK, width=7, join="round")
    for x, y, size in [(-294, -136, 1), (-275, -202, .56), (322, -55, .74)]:
        mote = petals.group(at=(x, y), scale=(size, size), opacity=0)
        mote.opacity.target(bend, 1)
        mote.path("M0 -44Q3 -4 28 0Q3 4 0 44Q-3 4 -28 0Q-3 -4 0 -44Z", fill=WHITE)
        mote.y.animate([(59, y+40), (76, y), (106, y-60)], ease=EASE, fill="freeze")


def gaze(eyes, shut, bee):
    for x in (-64, 64):
        eyes.ellipse(at=(x, -21), rx=33, ry=42, fill=WHITE).stroke(INK, width=6)
        pupil = eyes.group(at=(x, -21))
        pupil.aim(bee)
        pupil.circle(at=(10, 0), r=20, fill=INK)
        pupil.circle(at=(16, -5), r=7, fill=WHITE)
        lid = shut.group(at=(x, -20))
        lid.path("M-24 4 Q0 -32 24 4").stroke(INK, width=12, cap="round")


def visitor(bee):
    bee.rotation.animate([(0, -9), (26, 13), (53, -7), (61, -25), (98, -25),
                          (114, -4), (144, 15)], ease=EASE)
    body = bee.group()
    body.scale_x.hold([(0, 1), (105, -1)], fill="freeze")
    for x, angle in [(-8, -25), (17, 25)]:
        wing = body.group(at=(x, -26), rotation=angle)
        wing.scale_y.animate([(0, 1), (2, .28), (4, 1)], ease=EASE, repeat=15)
        wing.scale_y.animate([(100, 1), (102, .28), (104, 1)], ease=EASE, repeat=11,
                             overlap=True)
        wing.ellipse(at=(0, -32), rx=24, ry=44, fill="#F4FFFFDD").stroke(INK, width=6)
        wing.line((0, -26), (0, -55)).stroke("#9FE2FFFF", width=6, cap="round")
    body.path("M59 -12L97 2L57 17Z", fill=INK)
    for x in (-50, -28):
        body.path(f"M{x} -22 q-2 -24 -15 -34").stroke(INK, width=5)
        body.circle(at=(x-15, -56), r=6, fill=INK)
    body.ellipse(at=(0, 0), rx=73, ry=48, fill=wash(-48, 96, "#FFED61FF", GOLD))
    bands = body.group()
    bands.mask().ellipse(at=(0, 0), rx=73, ry=48)
    bands.path("M-10 -55 Q15 0 -10 55 M27 -55 Q57 0 27 55").stroke(INK, width=21)
    body.ellipse(at=(0, 0), rx=73, ry=48).stroke(INK, width=8)
    body.ellipse(at=(-44, -6), rx=7, ry=10, fill=INK)
    body.ellipse(at=(-29, 10), rx=10, ry=6, fill="#FF7670FF")
    body.path("M-60 9Q-53 17 -46 11").stroke(INK, width=4, cap="round")


def floret(page, x, y, size, color):
    flower = page.group(at=(x, y), scale=(size, size))
    for k in range(5):
        a = k*2*pi/5
        flower.circle(at=(cos(a)*20, sin(a)*20), r=16, fill=color)
    flower.circle(at=(0, 0), r=14, fill=GOLD)


def foreground(page):
    rng = Random(801)
    for depth, color in [(0, "#1A9860FF"), (1, "#0D7357FF"), (2, "#05524AFF")]:
        for x in range(-90, 1360, 94):
            y = 952+depth*92 + 142*sin(x*pi/1200) + rng.randrange(-38, 32)
            for sign in (-1, 1):
                blade = page.group(at=(x, y+66), rotation=sign*rng.randint(9, 47))
                blade.ellipse(at=(0, -50), rx=rng.randrange(25, 54), ry=99, fill=color)
            page.circle(at=(x, y+155), r=149, fill=color)
    for i, (x, y, size) in enumerate([(28, 1037, 1.3), (181, 958, .62), (271, 1083, 1),
                                      (114, 1188, 1.4), (682, 1138, .64), (958, 1022, .82),
                                      (1192, 916, .7), (1114, 1136, 1.5)]):
        floret(page, x, y, size, "#FF8894FF" if i % 3 == 0 else WHITE)
