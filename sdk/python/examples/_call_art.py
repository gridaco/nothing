"""Two continuous takes for a video call. All motion uses the caller's clock."""

import nothing as n

INK = "#332143FF"
PAPER = "#FFF5DBFF"
ROSE = "#FF537EFF"
ORANGE = "#FF7C32FF"
PLUM = "#6548ACFF"
TEAL = "#01857EFF"


def box(g, x, y, w, h, color, r=0):
    g.rect(at=(x, y), width=w, height=h, radius=r, fill=color)


def room(g, rabbit):
    wall, sun = ("#8DDACCFF", "#FFDA73FF") if rabbit else ("#BDABF9FF", "#FFECA6FF")
    box(g, 640, 360, 1280, 720, wall)
    box(g, 154, 338, 360, 630, PAPER, 180)
    box(g, 154, 338, 326, 596, "#85D9FAFF" if rabbit else "#FFB598FF", 163)
    g.circle(at=(141, 196), r=78, fill=sun)
    for x, y in [(46, 246), (224, 388)]:
        box(g, x, y, 171, 32, PAPER, 16)
        g.circle(at=(x+20, y-12), r=31, fill=PAPER)
        g.circle(at=(x-20, y-4), r=22, fill=PAPER)
    box(g, 640, 664, 1280, 130, "#FFA576FF" if rabbit else PLUM)
    box(g, 640, 602, 1280, 19, "#FFE8A4FF")
    for x, y in [(1170, 483), (112, 536)]:
        pot = g.group(at=(x, y))
        for angle in (-55, 0, 55):
            leaf = pot.group(rotation=angle)
            leaf.path("M0 18 Q-83 -43 0 -140 Q75 -55 0 18 Z", fill=TEAL)
            leaf.path("M0 18 Q-4 -38 0 -140 Q75 -55 0 18 Z", fill="#37BC81FF")
        box(pot, 0, 57, 152, 115, PAPER, 35)
        box(pot, 0, 6, 164, 29, ROSE, 11)


def ears(head, rabbit, fur):
    for side in (-1, 1):
        ear = head.group(at=(side*128, -113), scale=(side, 1))
        if rabbit:
            ear.rotation.linear([(0, 16), (29, 10), (51, 18), (58, 33), (67, 11),
                                 (96, 16)])
            box(ear, 0, -80, 106, 273, fur, 53)
            box(ear, 0, -97, 61, 182, "#FF9A9AFF", 30)
        else:
            ear.path("M-100 9 Q-34 -108 64 -157 Q101 -103 69 105 Z", fill=fur)
            ear.path("M-29 -23 Q0 -66 45 -96 Q61 -47 42 -8 Z", fill="#BF3B45FF")


def face(head, rabbit, fur):
    ears(head, rabbit, fur)
    box(head, 0, 0, 457, 353, fur, 176)
    if not rabbit:
        for sign in (-1, 1):
            head.group(scale=(sign, 1)).path(
                "M0 84 Q113 -5 249 13 Q195 164 0 179 Z", fill=PAPER)
        head.circle(at=(0, 103), r=73, fill=PAPER)

    blink = 26 if rabbit else 61
    for sign in (-1, 1):
        eye = head.group(at=(sign*90, 1))
        eye.scale_y.linear([(blink, 1), (blink+2, 0.1), (blink+4, 0.1), (blink+6, 1)])
        eye.circle(at=(0, 0), r=26, fill=INK)
        eye.circle(at=(7, -8), r=8, fill="white")
        head.circle(at=(sign*149, 52), r=26, fill="#FF9B88FF")
    box(head, 0, 36, 49, 33, ROSE if rabbit else INK, 16)
    mouth = head.group(at=(0, 87))
    start = 56 if rabbit else 8
    mouth.scale_y.linear([(start+i*4, 0.45 if i%2 == 0 else 1.16)
                          for i in range(9)])
    mouth.path("M-39 -9 Q0 2 39 -9 C30 62 -30 62 -39 -9 Z", fill=INK)
    mouth.path("M-22 26 Q0 4 22 26 Q0 45 -22 26 Z", fill=ROSE)


def drawing(*, rabbit=False):
    page = n.Scene(1280, 720, fps=24)
    room(page, rabbit)
    fur = PAPER if rabbit else ORANGE
    pal = page.group(at=(525, 375))
    pal.y.linear([(i, 375 if i % 32 == 0 else 366) for i in range(0, 97, 16)])
    box(pal, 0, 334, 520, 383, PLUM if rabbit else TEAL, 186)
    for y in [243, 299]:
        box(pal, 0, y, 456, 22, PAPER, 11)
    head = pal.group()
    head.rotation.linear([(0, 2), (24, -5), (48, 3), (72, -6), (96, 2)])
    face(head, rabbit, fur)

    arm = pal.group(at=(257, 295), rotation=42)
    wave = 51 if rabbit else 3
    arm.rotation.linear([(wave, 42), (wave+6, 23), (wave+12, -4), (wave+18, 22),
                         (wave+24, -3), (wave+30, 23), (wave+36, 40)], fill="freeze")
    box(arm, 0, -73, 112, 285, PLUM if rabbit else TEAL, 55)
    paw = arm.group(at=(0, -220))
    box(paw, 0, 0, 144, 148, fur, 72)
    paw.circle(at=(0, 17), r=29, fill="#FFABA0FF")
    for x in (-35, 0, 35):
        paw.circle(at=(x, -29 if x else -41), r=13, fill="#FFABA0FF")

    for i in range(2):
        start = wave + 9 + i*10
        heart = pal.group(at=(300 + i*135, -28), opacity=0)
        heart.y.linear([(start, -28), (start+21, -213 + i*130)], fill="freeze")
        heart.opacity.linear([(start, 0), (start+4, 1), (start+15, 1), (start+21, 0)])
        heart.path("M0 42 C-94 -12 -34 -73 0 -30 C34 -73 94 -12 0 42 Z", fill=ROSE)

    # The border stays with the picture when the call shrinks into the corner.
    page.path("M0 0 L1280 0 L1280 720 L0 720 Z").stroke(PAPER, width=32)
    return page.freeze()
