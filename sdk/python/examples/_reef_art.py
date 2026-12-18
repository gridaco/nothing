"""Original reef artwork for a four-second swim. Coordinates are in the world."""

INK = "#241635FF"
GOLD = "#FFB628FF"
MELON = "#FF6134FF"
LEMON = "#FFF4A7FF"


def coral(parent, x, y, size, color, tip):
    fan = parent.group(at=(x, y), scale=(size, size))
    for branch in [
        "M 0 40 C 35 -37 -37 -93 7 -189",
        "M 8 -20 C -24 -72 -92 -36 -97 -122",
        "M -57 -53 Q -42 -78 -61 -105",
        "M -5 -96 C 50 -79 61 -147 52 -169",
        "M 50 -124 Q 99 -121 97 -171",
        "M -5 -134 Q -51 -138 -43 -172",
    ]:
        fan.path(branch).stroke(color, width=20, cap="round")
    for point in [(7, -189), (-97, -122), (-61, -105), (52, -169), (97, -171), (-43, -172)]:
        fan.circle(at=point, r=12, fill=tip)


def water(parent):
    # Extend the water beyond both views to leave room for the roll.
    parent.rect(at=(1050, 360), width=2700, height=1200, fill="#101A50FF")
    for i in range(46):
        y = 550 - 13 * i
        parent.path(f"M -300 -250 L 2400 -250 L 2400 {y} Q 1020 {y + 150} -300 {y} Z",
                    fill="#00C9FF05")
    for x, width in [(200, 60), (475, 135), (655, 34), (1100, 75),
                     (1680, 170), (1890, 45), (2170, 65)]:
        parent.path(f"M {x} -200 L {x + width} -200 L {x + width - 230} 800 L {x - 440} 800 Z",
                    fill="#89FBFD12")
    for x, y, size in [(10, 640, 1.9), (340, 640, 0.9), (980, 695, 1.3),
                       (1180, 640, 1.0), (1540, 650, 0.82), (2050, 660, 2.1)]:
        coral(parent, x, y, size, "#0D316DFF", "#0D316DFF")
    for i in range(112):
        parent.circle(at=(i * 557 % 2081, i * i * 79 % 631), r=1.5 + i % 3, fill="#8FFFFF62")
    for x, y, r in [(92, 315, 18), (129, 255, 8), (750, 313, 12), (805, 245, 29),
                    (858, 192, 9), (1070, 331, 16), (1120, 375, 8), (1360, 245, 25),
                    (1720, 319, 11), (1793, 381, 24), (1840, 397, 8)]:
        bubble = parent.group(at=(x, y))
        bubble.y.linear([(0, y), (95, y - 125 - 4 * r)], fill="freeze")
        bubble.circle(at=(0, 0), r=r, fill="#56EBF255")
        bubble.circle(at=(0, -r * 0.06), r=r * 0.86, fill="#05467077")
        bubble.circle(at=(-r * 0.36, -r * 0.54), r=r / 5, fill="#CAFFFFFF")


def puffer(parent, blink, *, blow=False):
    tail = parent.group(at=(-85, 0))
    tail.rotation.linear([(i, 15 if i % 12 else -15) for i in range(0, 96, 6)], fill="freeze")
    tail.path("M 0 0 Q -89 -103 -77 0 Q -89 103 0 0 Z", fill=MELON)
    for y in (-19, 19):
        tail.path(f"M -60 {y} L -38 {y / 2}").stroke(GOLD, width=7, cap="round")
    for angle in (47, 72, 97, 122, 147, 212, 237, 262, 287, 312):
        thorn = parent.group(rotation=angle)
        thorn.path("M 95 -14 Q 147 0 95 14 Z", fill="#FFDC65FF")
    parent.circle(at=(0, 0), r=107, fill=MELON)
    parent.circle(at=(3, -5), r=102, fill=GOLD)
    parent.path("M -94 31 Q 16 82 103 12 C 89 120 -55 141 -94 31 Z", fill=LEMON)
    for x, y, r in [(-75, -43, 9), (-48, -67, 11), (-66, -17, 6), (-17, -81, 5)]:
        parent.circle(at=(x, y), r=r, fill=MELON)
    parent.path("M 11 -92 Q 38 -91 55 -77").stroke(LEMON, width=9, cap="round")
    fin = parent.group(at=(-42, 15))
    fin.rotation.linear([(i, 18 if i % 10 else -26) for i in range(0, 96, 5)], fill="freeze")
    fin.path("M 0 0 C -95 -58 -76 76 0 0 Z", fill=MELON)
    fin.path("M -20 0 L -47 5").stroke("#FFB646FF", width=7, cap="round")
    for x in (-12, 68):
        parent.rect(at=(x, 16), width=35, height=17, radius=9, fill="#FF7058FF")
        eye = parent.group(at=(x, -15))
        eye.scale_y.linear([(blink, 1), (blink + 2, 0.09), (blink + 4, 1)], fill="freeze")
        eye.circle(at=(0, 0), r=23, fill=INK)
        eye.circle(at=(-6, -8), r=7, fill="white")
        eye.circle(at=(9, 7), r=3, fill="white")
    smile = parent.group()
    smile.path("M 16 12 Q 28 29 40 12").stroke(INK, width=7, cap="round")
    if blow:
        lips = parent.group(opacity=0)
        lips.circle(at=(28, 15), r=11, fill=INK)
        lips.opacity.hold([(70, 1), (80, 0)], fill="freeze")
        smile.opacity.hold([(70, 0), (80, 1)], fill="freeze")


def heart_bubble(parent):
    heart = parent.group(opacity=0)
    heart.opacity.hold([(0, 0), (74, 1)], fill="freeze")
    heart.x.linear([(74, 1696), (78, 1603), (84, 1550), (95, 1545)], fill="freeze")
    heart.y.linear([(74, 394), (76, 405), (78, 386), (84, 290), (95, 255)], fill="freeze")
    for axis in (heart.scale_x, heart.scale_y):
        axis.linear([(74, 0.12), (76, 0.21), (78, 0.45), (84, 1.16),
                     (89, 0.95), (95, 1)], fill="freeze")
    heart.path("M 0 51 C -118 -26 -36 -85 0 -40 C 36 -85 118 -26 0 51 Z",
               fill="#FF4C82F0").stroke("#FFB4D2FF", width=5, join="round")
    heart.path("M -44 -19 Q -45 -33 -32 -36").stroke("white", width=9, cap="round")
    for x, y, size in [(-83, -53, 0.68), (88, -38, 1), (56, 37, 0.53)]:
        star = heart.group(at=(x, y), scale=(size, size), opacity=0)
        star.opacity.linear([(83, 0), (87, 1)], fill="freeze")
        star.path("M 0 -21 Q 2 -2 15 0 Q 2 2 0 21 Q -2 2 -15 0 Q -2 -2 0 -21 Z", fill=LEMON)


def paint(parent):
    water(parent)
    fish = parent.group()
    fish.x.linear([(0, 514), (12, 476), (17, 510), (24, 624), (40, 955), (54, 1260),
                   (61, 1378), (64, 1395), (74, 1344), (95, 1360)], fill="freeze")
    fish.y.linear([(0, 356), (12, 379), (31, 290), (49, 331), (64, 365),
                   (78, 323), (95, 356)], fill="freeze")
    fish.rotation.linear([(0, -8), (12, 8), (28, -14), (55, 9), (78, -12), (95, 2)], fill="freeze")
    puffer(fish, 9)

    # The smaller fish rises from behind the ledge and puffs up to blow a heart.
    baby = parent.group(at=(1718, 725))
    baby.y.linear([(49, 725), (63, 361), (66, 337), (72, 385), (83, 360), (95, 377)], fill="freeze")
    baby.rotation.linear([(54, -17), (69, 15), (74, -4), (95, 9)], fill="freeze")
    for axis in (baby.scale_x, baby.scale_y):
        axis.linear([(0, 0.58), (68, 0.58), (73, 0.81), (78, 0.65), (95, 0.72)], fill="freeze")
    puffer(baby.group(scale=(-1, 1)), 70, blow=True)
    heart_bubble(parent)

    parent.path("M -250 354 Q 214 466 576 648 Q 1060 480 1540 511 Q 1890 561 2350 166 "
                "L 2350 940 L -250 940 Z", fill="#0D1845FF")
    for x, y, size in [(174, 580, 1.1), (1010, 664, 0.7), (1176, 638, 0.8), (1960, 527, 0.98)]:
        coral(parent, x, y, size, "#D03E73FF", "#FF7E82FF")
    for x, y, size in [(4, 742, 1.9), (360, 747, 1), (918, 752, 1), (1110, 726, 1.27),
                       (1535, 664, 0.82), (1864, 661, 1.08), (2140, 612, 1.7)]:
        kelp = parent.group(at=(x, y), scale=(size, size))
        kelp.rotation.linear([(0, -4), (26, 4), (55, -3), (79, 3), (95, -1)], fill="freeze")
        for angle in (-54, -13, 22, 56):
            leaf = kelp.group(rotation=angle)
            leaf.path("M 0 0 C -72 -99 10 -98 -16 -180 Q 82 -115 0 0 Z", fill="#017E92FF")
            leaf.path("M 0 0 Q 27 -109 -16 -180 Q 82 -115 0 0 Z", fill="#00C7B9FF")
