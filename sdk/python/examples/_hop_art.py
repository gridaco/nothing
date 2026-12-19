"""Mochi and the daisy. Original vector artwork for Nothing, CC0."""

from random import Random

import nothing as n

from _hop_cels import EARS, LIMBS, OUTLINES, POSES


INK, FUR, SHADE = "#381E3AFF", "#FFFBEAFF", "#FACAB7FF"
ROSE, BERRY, WHITE = "#FF8D93FF", "#D54453FF", "#FFFFFFFF"
GOLD, JUICE, MINT = "#FFBD27FF", "#FF6732FF", "#029E76FF"


def paint(g, path, color, weight=0, ink=INK):
    p = g.path(path, fill=color)
    if weight:
        p.stroke(ink, width=weight, cap="round", join="round")


def line(g, path, width, color=INK):
    g.path(path).stroke(color, width=width, cap="round", join="round")


def oval(g, x, y, w, h, color):
    g.group(at=(x, y), scale=(w, h)).circle(at=(0, 0), r=1, fill=color)


def glint(g, x, y, r, color):
    paint(g.group(at=(x, y), scale=(r, r)),
          "M0 -1 Q.1 -.12 .86 0 Q.1 .11 0 1 Q-.14 .11 -.86 0 Q-.16 -.13 0 -1Z", color)


def face(g, expression, compressed):
    cheek = g.group(at=(-31, 17 if compressed else 33),
                    scale=(.78, .67) if compressed else (1, 1))
    oval(cheek, 0, 0, 26, 13, ROSE)
    for i in (-1, 0, 1):
        line(cheek, f"M{10*i-3} 4 L{10*i+2} -5", 3, "#D85468FF")
    if expression in ("look", "up"):
        oval(g, 0, 0, 19, 24, INK)
        oval(g, 0, 10, 13, 9, "#995060FF")
        g.circle(at=(5, -9), r=8, fill=WHITE)
        g.circle(at=(-6, 4), r=3, fill=WHITE)
        line(g, "M-17 -36 Q-8 -44 2 -40", 4)
    elif expression == "shut":
        line(g, "M-13 -8 L12 2 L-13 9", 7)
    elif expression == "squint":
        line(g, "M-15 -2 Q-2 12 14 -1", 7)
    else:
        line(g, "M-18 4 Q-1 -22 14 1", 8)

    g = g.group(at=(9, -1))
    if expression == "joy":
        paint(g, "M19 18 Q28 23 42 16 Q42 42 32 42 Q20 40 19 18Z", INK)
        oval(g, 32, 33, 6, 5, ROSE)
    elif expression == "up":
        oval(g, 34, 21, 5, 7, INK)
    else:
        line(g, "M19 19 Q23 27 32 18 Q36 23 41 17", 4.5)
    paint(g, "M25 7 Q32 4 39 7 Q38 12 32 15 Q25 12 25 7Z", INK)


def clip(g):
    """A little carrot barrette at the base of the near ear."""
    paint(g, "M-9 -7 C-33 -12 -30 -32 -17 -27 C-26 -47 -5 -45 0 -26 "
             "C12 -43 26 -22 4 -6Z", MINT, 4)
    paint(g, "M-22 -8 Q-3 -24 17 -11 Q26 -3 4 29 Q0 35 -5 29 Q-29 9 -22 -8Z",
          JUICE, 5)
    line(g, "M-17 0 L-6 -3", 4, GOLD)
    line(g, "M2 10 L12 7", 4, GOLD)
    g.circle(at=(7, -6), r=3, fill=WHITE)


def foot(g, rear, airborne, tall, color):
    if airborne:
        if rear:
            d = "M-21 -23 Q-36 7 -22 40 C-23 93 13 96 19 67 Q18 24 27 10"
        else:
            d = "M-21 -7 Q-27 22 -19 46 C-15 79 24 78 22 41 L24 -11"
    elif rear:
        toe = 56
        d = (f"M-45 -15 Q-74 {tall} -5 {tall} L56 {tall} "
             f"C82 {tall} 75 {tall-32} 46 {tall-32} L37 {tall-32} "
             "C63 -43 18 -84 -25 -52")
    else:
        toe = 32
        d = (f"M-28 -14 Q-42 {tall} -9 {tall} L{toe} {tall} "
             f"C{toe+30} {tall} {toe+17} {tall-36} {toe-10} {tall-32} "
             f"Q{toe-28} {tall-31} {toe-22} -8")
    paint(g, d, color, 7)
    if airborne and rear and color == FUR:
        oval(g, -1, 57, 10, 14, ROSE)
    if not airborne:
        line(g, f"M{toe-4} {tall-11} L{toe-6} {tall-2}", 3.5)


def kick(page, number):
    """A few blades leave the turf on takeoff and on impact."""
    if 7 <= number <= 11:
        stage = number-7
        tuft = page.group(at=(180, 731), scale=(-1, 1))
    elif 19 <= number <= 23:
        stage = number-19
        tuft = page.group(at=(1290, 731))
    else:
        return
    for i, color in enumerate(("#208C46FF", "#008654FF", "#76BA26FF")):
        x = (15, 29, 42)[i] + (6, 13, 16)[i]*stage
        y = (-24, -73, -95, -72, -23)[stage] + (4, -19, 16)[i]
        s = (.6, .95, 1, .83, .35)[stage]
        blade = tuft.group(at=(x, y), rotation=i*42+stage*29-28, scale=(s, s))
        paint(blade, "M0 9 Q-21 0 4 -19 Q13 -4 0 9Z", color)


def rabbit(number):
    """Return a single transparent exposure in register over the field."""
    i = number - 1
    (x, y), (ear_x, ear_y), (far, near, fold), (eye_x, eye_y, mood) = POSES[i]
    (hx, hy, ha), (fx, fy, fa), (tx, ty) = LIMBS[i]
    crown, belly, shade = OUTLINES[i]
    page = n.Scene(1440, 900, fps=24)
    height = min(1, max(0, (600-y)/344))
    oval(page, x, 734, 165-86*height, 23-12*height, "#28595338")
    kick(page, number)
    g = page.group(at=(x, y))
    tail = g.group(at=(tx, ty))
    paint(tail, "M31 6 C34 49 -32 50 -32 21 C-59 7 -45 -32 -24 -32 "
                "Q-12 -51 11 -30 Q37 -32 31 6Z", FUR, 7)
    paint(tail, "M-36 8 Q-6 30 16 -5 L18 25 Q-15 50 -29 17Z", SHADE)
    ear = g.group(at=(ear_x+33, ear_y), rotation=far, scale=(.91, .9))
    paint(ear, EARS[fold][0], SHADE, 8)
    paint(ear, EARS[fold][1], "#F17B85FF")
    ear = g.group(at=(ear_x-15, ear_y), rotation=near)
    paint(ear, EARS[fold][0], FUR, 8)
    paint(ear, EARS[fold][1], ROSE)
    rear_up, front_up = 7 <= number <= 18, 6 <= number <= 18
    if rear_up:
        foot(g.group(at=(hx+26, hy-14), rotation=ha-22), True, True, 0, SHADE)
    if front_up:
        foot(g.group(at=(fx+8, fy-20), rotation=fa-27), False, True, 0, SHADE)

    paint(g, crown + " " + belly + "Z", FUR)
    cheek = " ".join(crown.split()[-2:])
    paint(g, f"M{cheek} {belly} {shade}Z", SHADE)
    line(g, crown + " " + belly + "Z", 8)
    foot(g.group(at=(hx, hy), rotation=ha if rear_up else 0), True, rear_up, 731-y-hy, FUR)
    foot(g.group(at=(fx, fy), rotation=fa if front_up else 0), False, front_up, 731-y-fy, FUR)
    face(g.group(at=(eye_x-8, eye_y)), mood, number in (4, 5, 6, 19, 20))
    clip(g.group(at=(ear_x-10, ear_y-2), rotation=near+16))
    if 10 <= number <= 15:
        size = (9, 20, 32, 28, 17, 11)[number-10]
        glint(g, 185, -83, size, "#FFAE13FF")
        glint(g, 212, -125, size*.52, WHITE)
        glint(g, -207, 75, size*.64, WHITE)
    return page.freeze()


def daisy(field):
    bud = field.group(at=(720, 560))
    green = "#156049FF"
    line(bud, "M0 0 Q-17 70 1 150", 19, green)
    line(bud, "M0 0 Q-15 70 2 150", 9, "#7EC735FF")
    for side in (-1, 1):
        leaf = bud.group(at=(-6, 138+6*side), scale=(side, 1))
        paint(leaf, "M0 0 Q15 -57 78 -52 Q62 4 0 0Z", "#58C44EFF", 5, green)
        line(leaf, "M0 0 Q22 -20 48 -30", 5, green)
    for i in range(9):
        petal = bud.group(rotation=40*i+5)
        paint(petal, "M-12 -21 C-80 -113 78 -119 13 -21Z", FUR, 5, "#883E42FF")
    for radius, color in [(44, "#883E42FF"), (39, "#FF9320FF")]:
        bud.circle(at=(0, 0), r=radius, fill=color)
    oval(bud, 0, -5, 38, 33, "#FFCF27FF")
    for side in (-1, 1):
        oval(bud, 24*side, 7, 8, 5, JUICE)
        line(bud.group(at=(16*side, -4)), "M-6 0 Q-1 9 6 0", 4)
    line(bud, "M-6 6 Q-1 13 6 6", 4)


def clouds(page):
    for x, y, scale in [(12, 203, 1), (1400, 258, -1), (479, 384, .43),
                        (1194, 402, .33)]:
        cloud = page.group(at=(x, y), scale=(scale, abs(scale)))
        paint(cloud, "M-120 7 L-132 -85 Q-125 -151 -43 -136 "
              "C-4 -232 97 -206 119 -128 Q212 -155 220 -74 Q318 -80 321 -18 "
              "Q466 0 331 7Z", "#D6F9F8FF")
        paint(cloud, "M-125 -47 L-125 -125 Q-95 -160 -40 -139 "
              "C-4 -230 98 -207 119 -127 Q217 -156 220 -75 Q286 -90 321 -18 "
              "Q197 -31 145 -15 Q93 -82 49 -46 Q-34 -100 -125 -47Z", "#FFFDE7FF")
        oval(cloud, 318, 32, 106, 7, "#EBFFFFB0")
        oval(cloud, 430, 0, 26, 5, "#EBFFFFD0")


def wildflowers(page, rng):
    for i in range(195):
        x, y = rng.randrange(1440), rng.randint(618, 900)
        size = (y-490)/230
        oval(page, x, y, size*rng.randint(2, 13), size*2, rng.choice(
            ["#FFEF80FF", "#CFE948FF", "#5CB85AFF", "#FFF699FF"]))
    for i in range(45):
        x, y = rng.randrange(1440), rng.randrange(629, 895)
        if y < 777 and (x < 466 or x > 955 or abs(x-720) < 112):
            continue
        scale = rng.uniform(.5, 1.3)
        tuft = page.group(at=(x, y), scale=(scale, scale))
        line(tuft, "M-6 -5 L-10 -13", 5, "#4BB14DFF")
        line(tuft, "M4 -5 L8 -17", 5, "#4BB14DFF")
    for x, y, size, color in [(8, 759, 1.4, GOLD), (1393, 765, 1, WHITE),
                              (497, 674, .38, WHITE), (892, 681, .35, GOLD),
                              (551, 794, .6, WHITE), (902, 876, .91, WHITE),
                              (350, 868, .66, GOLD), (1029, 793, .5, WHITE),
                              (136, 820, .94, WHITE), (1210, 877, 1.1, GOLD),
                              (50, 888, 1.6, ROSE), (1385, 901, 1.7, ROSE)]:
        flower = page.group(at=(x, y), scale=(size, size))
        line(flower, "M0 0 Q28 48 20 104", 10, "#18955BFF")
        paint(flower, "M18 68 Q-16 76 -42 32 Q-1 25 18 68Z", "#239B56FF")
        paint(flower, "M16 47 Q22 0 62 6 Q56 45 16 47Z", "#50B740FF")
        for i in range(6):
            oval(flower.group(rotation=60*i+17), 0, 22, 12, 21, color)
        flower.circle(at=(0, 0), r=15, fill=GOLD if color == WHITE else JUICE)


def meadow():
    page = n.Scene(1440, 900, fps=24, background="#50C5F8FF")
    for y in range(0, 600, 4):
        t = y/600
        rgb = bytes(round(a*(1-t)+b*t) for a, b in zip((68, 185, 246), (246, 255, 207)))
        page.rect(at=(720, y+2), width=1440, height=4, fill="#" + rgb.hex() + "FF")
    clouds(page)
    for x, y, r in [(434, 77, 6), (494, 117, 13), (964, 199, 10),
                    (337, 271, 8), (1123, 89, 8), (389, 286, 4), (1014, 127, 4)]:
        glint(page, x, y, r, WHITE)
    paint(page, "M0 492 Q271 300 577 538 Q869 466 974 513 "
          "Q1256 318 1440 429 L1440 650 L0 650Z", "#87D8B8FF")
    paint(page, "M0 458 Q276 445 521 597 Q1118 463 1440 533 "
          "L1440 654 L0 654Z", "#85CA70FF")
    rng = Random(64)
    for i in range(37):
        x = rng.choice([rng.randrange(546), rng.randrange(893, 1440)])
        y = (90-abs(720-x)*.13) + 513
        tree = page.group(at=(x, y))
        h = rng.randint(31, 73)
        oval(tree, 0, 0, h*.49, h, rng.choice(["#58BD91FF", "#50AF85FF", "#60CA8DFF"]))
        line(tree, f"M0 105 L0 {-h//3}", 5, "#389E79FF")
    paint(page, "M0 572 Q710 628 1440 567 L1440 900 L0 900Z", "#A7DB4FFF")
    paint(page, "M0 614 Q445 661 785 629 Q1213 591 1440 635 L1440 761 "
          "Q622 696 0 798Z", "#D6ED67FF")
    paint(page, "M0 757 Q559 733 1460 750 L1440 922 L0 911Z", "#9DD94AFF")
    paint(page, "M0 775 Q386 891 888 830 Q1256 788 1440 796 L1440 900 L0 900Z",
          "#79CE4FFF")
    wildflowers(page, rng)
    oval(page, 720, 709, 82, 12, "#58843E77")
    daisy(page)
    return page.freeze()
