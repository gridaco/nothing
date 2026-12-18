"""Miso's night-train cels. Original character artwork for Nothing, CC0."""

import nothing as n

from _lucky_cat import (AMBER, COATS, CREAM, DARK, GOLD, INK, LEMON, MILK, PINK,
                        RED, ROSE, TOAST, WHITE, WINE, coat, fill, line, oval, shine)


# Each drawing is a still. A change of expression also shifts the weight,
# flattens the ears and changes how tightly Miso holds the star.
#             x    y   tilt  eyes  gape  ears  pillow compression
POSES = {
    "watch": (607, 539, -7, 1, 0, 0, 0),
    "lower": (609, 543, -6, .45, 0, 4, 0),
    "blink": (609, 550, -5, 0, 0, 9, 0),
    "gaze": (614, 537, -6, .88, 0, 3, 0),
    "tired": (621, 551, -3, .59, 0, 6, 0),
    "doze": (628, 564, 2, .30, 0, 12, 0),
    "dip": (634, 583, 4, 0, 0, 18, 0),
    "inhale": (632, 568, 3, .10, .17, 12, 0),
    "part": (626, 544, 1, 0, .33, 13, 0),
    "rise": (612, 512, -3, 0, .60, 18, 0),
    "stretch": (595, 481, -6, 0, .84, 23, 0),
    "yawn": (581, 461, -9, 0, 1, 28, 0),
    "sigh": (606, 498, -3, 0, .75, 20, 0),
    "close": (626, 541, 1, 0, .40, 12, 0),
    "pout": (639, 566, 4, 0, .12, 9, 0),
    "droop": (645, 576, 6, .23, 0, 5, 0),
    "lean": (656, 592, 9, .16, 0, 7, 0),
    "fall": (679, 622, 13, 0, 0, 9, 0),
    "land": (719, 708, 22, 0, 0, 18, 19),
    "bounce": (702, 669, 17, 0, 0, 4, 4),
    "sleep": (711, 686, 19, 0, 0, 11, 11),
    "breathe": (709, 681, 19, 0, 0, 10, 9),
    "purr": (708, 676, 18, 0, 0, 8, 7),
}


def face(g, eyes, gape, flop):
    c = COATS["miso"]
    for side in (-1, 1):
        outer = g.group(at=(side*122, -77), scale=(side, 1))
        ear = outer.group(rotation=flop + (6 if side == 1 else -2))
        fill(ear, "M-83 -12 C-60 -67 6 -139 33 -132 C56 -126 63 -37 52 65Z",
             c.stripe if side == -1 else c.ear, 7)
        fill(ear, "M-26 -38 Q5 -103 27 -104 Q46 -98 39 22Z", PINK, 4)
        fill(ear, "M-11 -39 Q1 -70 22 -85 Q5 -42 30 -16Z", ROSE)
        fill(ear, "M-28 -27 Q-4 -60 8 -58 L4 -43 L26 -50 L18 -29 L36 -31 L20 -7Z", MILK)
        line(ear, "M0 -101 Q20 -124 29 -122", 6, "#FFD790B3")
    coat(g, "miso", c)
    line(g, "M40 -141 Q136 -128 165 -64", 5, "#FFCF8DCC")
    look = g.group(at=(16*eyes, -13*gape))
    for side in (-1, 1):
        eye = look.group(at=(80*side, -6))
        brow = eye.group(scale=(side, 1), at=(0, -41-21*eyes))
        line(brow, "M-13 -9 Q0 2 17 1" if gape or 0 < eyes < .6 else "M-16 1 Q3 -10 18 0", 6)
        if eyes >= .7:
            iris = eye.group(scale=(1, eyes))
            oval(iris, 0, 0, 39, 44, DARK)
            oval(iris, 1, 2, 34, 38, "#61C4BEFF")
            oval(iris, 1, -4, 34, 34, "#633C6FFF")
            oval(iris, 5, -5, 27, 34, DARK)
            iris.circle(at=(18, -20), r=11, fill=WHITE)
            iris.circle(at=(28, -5), r=4, fill=WHITE)
            shine(iris, -12, 15, 9, LEMON)
            line(iris, "M-16 26 Q-5 35 12 30", 4, "#CCF4C8FF")
        elif eyes >= .2:
            # A heavy lid covers the pupil instead of scaling down the whole eye.
            lid = round(26-74*eyes)
            fill(eye, f"M-35 {lid} Q-6 {lid+7} 35 {lid} C34 52 -33 52 -35 {lid}Z", DARK)
            line(eye, f"M-39 {lid-1} Q0 {lid+7} 39 {lid-1}", 8)
            line(eye, "M-17 26 Q-4 35 14 28", 4, "#7BCFBBFF")
            eye.circle(at=(17, lid+9), r=5, fill=MILK)
        else:
            line(eye, "M-29 6 Q-4 -18 29 6" if gape > .3 else "M-32 -5 Q0 19 30 -6", 9)
            if gape > .8:
                oval(eye, side*31, 15, 7, 5, WHITE)
    muzzle = look.group(at=(0, 31))
    for side in (-1, 1):
        oval(muzzle, side*19, 4, 29, 20, MILK)
    if gape:
        mouth = muzzle.group(at=(0, 5), scale=(.55+.45*gape, gape))
        fill(mouth, "M-32 2 C-47 104 45 104 32 2 L0 -8Z", "#812040FF", 6)
        fill(mouth, "M-26 44 Q-8 26 27 45 Q5 106 -26 44Z", "#FF6C7EFF")
        fill(mouth, "M-26 6 L-14 8 L-22 20Z", MILK)
        fill(mouth, "M25 6 L15 8 L21 18Z", MILK)
    line(muzzle, "M-36 -3 C-34 15 -13 13 0 -2 C13 13 34 15 36 -3", 6)
    line(muzzle, "M0 -2 L0 -14", 5)
    fill(muzzle, "M-13 -17 C-14 -26 14 -26 13 -17 Q13 -12 0 -5 Q-13 -12 -13 -17Z", INK)
    oval(muzzle, -5, -19, 3, 1.7, PINK)


def body(g, squash):
    oval(g, 607, 980, 565, 67, "#21122DB3")
    fill(g, "M154 821 C166 652 316 655 415 683 C688 609 866 652 935 965 "
            "Q731 1046 297 984 Q78 954 154 821Z", CREAM, 14)
    fill(g, "M326 681 Q408 629 533 653 Q492 875 404 871 Q359 844 326 681Z", TOAST)
    tail = g.group(at=(380, 944), rotation=-squash*.45)
    curl = ("M-1 51 C-319 120 -410 -205 -241 -253 C-167 -274 -119 -205 -174 -157 "
            "C-223 -63 -82 -92 22 -84 Q156 -23 -1 51Z")
    fill(tail, curl, "#F27B30FF")
    fill(tail, "M-286 -221 Q-219 -286 -170 -219 Q-143 -173 -188 -155 "
               "Q-229 -222 -286 -221Z", MILK)
    fill(tail, "M-286 -29 Q-280 -97 -184 -103 L-164 -88 Q-221 -52 -218 27Z", "#C54C2AFF")
    fill(tail, "M-133 53 Q-137 -22 -86 -77 L-35 -77 Q-70 -15 -65 54Z", "#C54C2AFF")
    line(tail, curl, 14)
    fill(g, "M338 701 Q650 778 886 645 L901 752 Q778 918 356 838Z", WINE, 13)
    fill(g, "M337 697 Q637 748 875 658 L885 710 Q775 818 362 798Z", RED)
    bow = g.group(at=(548, 806), rotation=9)
    for side in (-1, 1):
        wing = bow.group(scale=(side, 1))
        fill(wing, "M0 -22 Q116 -89 140 -46 Q176 23 130 60 Q93 72 0 25Z", RED, 11)
        fill(wing, "M16 1 L95 -13 L47 9 L85 24Z", WINE)
    bow.circle(at=(0, 0), r=54, fill=INK)
    bow.circle(at=(0, 0), r=44, fill=AMBER)
    bow.circle(at=(0, -6), r=39, fill=GOLD)
    oval(bow, -3, -19, 29, 20, LEMON)
    line(bow, "M-38 -2 Q0 -19 41 -6", 7)
    line(bow, "M-25 -19 L-14 -27", 8, WHITE)
    bow.circle(at=(1, 15), r=10, fill=INK)
    line(bow, "M1 15 L1 42", 7)


def pillow(g, squash):
    star = g.group(at=(1046, 850+squash), rotation=10, scale=(1+squash/300, 1-squash/180))
    fill(star, "M-87 -123 Q-20 -312 66 -113 L190 -106 Q283 -85 143 43 "
               "Q210 238 19 138 Q-187 251 -141 68 Q-319 -63 -167 -94Z", GOLD, 13)
    fill(star, "M-144 59 Q-245 -7 -191 -73 L-63 -97 Q-6 -258 58 -82 L181 -83 "
               "Q230 -75 114 37 Q174 198 10 106 Q-132 192 -110 43Z", LEMON)
    line(star, "M83 -97 L167 -93", 9, "#FFF6C8FF")
    line(star, "M133 69 Q162 183 56 138", 10, "#F88439FF")
    star = star.group(at=(66, 21), scale=(.73, .73))
    for side in (-1, 1):
        x = 54*side
        line(star, f"M{x-15} 0 Q{x} 15 {x+15} 0", 8, "#87432AFF")
        oval(star, x*1.45, 24, 18, 9, "#FF9964FF")
    line(star, "M-10 22 Q0 35 10 22", 6, "#87432AFF")


def paw(g, gape, squash):
    elbow = g.group(at=(423+27*gape, 927+squash), rotation=3-45*gape)
    paw = elbow.group(at=(267, 0))
    fill(paw, "M-250 -47 C-321 48 -205 78 2 64 Q109 63 75 -18 Q70 -50 34 -53 "
              "Q-8 -91 -46 -50 Q-148 -78 -250 -47Z", MILK, 13)
    fill(paw, "M-256 5 Q-204 57 42 50 Q-2 67 -166 54 Q-239 48 -256 5Z", TOAST)
    line(paw, "M64 -41 Q41 -43 32 -13", 8)
    line(paw, "M20 -60 Q-4 -57 -12 -32", 8)


def cel(name):
    x, y, tilt, opening, gape, flop, squash = POSES[name]
    scene = n.Scene(1920, 1080, fps=24)
    body(scene, squash)
    pillow(scene, squash)
    head = scene.group(at=(x, y), rotation=tilt, scale=(1.87, 1.87 + .12*gape-squash/160))
    face(head, opening, gape, flop)
    paw(scene, gape, squash)
    return scene.freeze()
