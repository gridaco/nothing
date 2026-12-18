"""A whale, a school of fish and a shower of stars. Original artwork, CC0."""

from math import cos
from random import Random

from _keyhole_art import (
    PAPER, SUN, TEAL, WHITE, cycle, glow, gradient, line, move, oval,
    page, paint, star,
)


SURF, INK = "#CBFFF5FF", "#191642FF"


def spring(g):
    """Push off with the tail, hang briefly at the top, fall nose first."""
    move(g.y, (0, 535), (6, 540), (11, 567), (17, 680), (24, 855), (27, 829),
         (33, 690), (40, 579), (47, 502), (53, 463), (59, 436), (65, 426),
         (71, 429), (77, 442), (83, 471), (89, 516), (95, 581), (102, 705),
         (108, 853), (114, 837), (120, 758), (126, 620), (132, 554),
         (138, 535), (144, 535))
    move(g.x, (0, 600), (17, 636), (23, 608), (31, 603), (45, 669), (65, 758),
         (83, 781), (96, 755), (107, 706), (115, 629), (121, 514),
         (127, 539), (139, 581), (144, 600))
    move(g.rotation, (0, -7), (7, -3), (17, 34), (23, 32), (29, -38),
         (39, -28), (59, -9), (69, -4), (85, 8), (94, 21), (104, 46),
         (109, 29), (116, -22), (129, -16), (137, -9), (144, -7))


def whale(scene):
    body = scene.group()
    spring(body)
    # Forked tail. The hinge stays inside the narrow end of the body.
    tail = body.group(at=(-146, -1))
    cycle(tail.rotation, -5, 20, turns=4)
    paint(tail, "M21 -15 Q-28 -17 -44 -55 C-28 -89 -57 -128 -108 -133 "
          "C-112 -94 -107 -81 -90 -64 Q-143 -87 -183 -41 "
          "Q-126 3 -76 -23 Q-50 40 27 36Z", "#304499FF", 7, INK)
    paint(tail, "M-104 -128 Q-58 -123 -47 -61 Q-82 -83 -104 -128Z", "#459DE2FF")
    paint(tail, "M-175 -41 Q-133 -78 -88 -58 Q-140 -51 -175 -41Z", "#58CEEEFF")
    line(tail, "M-154 -41 Q-123 -59 -92 -49", 3, SURF)
    paint(body, "M-90 -43 Q-86 -99 -123 -112 Q-58 -125 -24 -71Z", "#3859B4FF", 6, INK)
    paint(body, "M30 68 Q-3 147 -83 122 Q-42 56 -2 51Z", "#303378FF", 6, INK)
    outline = ("M-164 -16 C-107 -21 -85 -86 -6 -110 C110 -146 211 -98 213 -5 "
               "C215 99 103 139 -10 117 Q-95 103 -164 31")
    paint(body, outline, "#3558BAFF")
    paint(body, "M-164 4 Q-93 -14 -42 -66 C38 -133 164 -119 195 -51 "
          "C164 -132 31 -145 -46 -89 Q-121 -19 -162 -14Z", "#4EB6E7FF")
    paint(body, "M-157 23 Q-109 27 -38 8 Q90 -30 185 0 L211 -6 "
          "C216 85 109 137 -12 115 Q-101 93 -157 23Z", "#2C3992FF")
    paint(body, "M-126 62 C-8 130 62 63 130 56 Q183 50 211 5 "
          "C204 104 86 140 -10 117 Q-70 109 -126 62Z", "#FFE2BFFF")
    paint(body, "M-12 95 Q71 62 130 56 Q188 50 209 7 Q193 86 92 98 "
          "Q28 107 -12 95Z", PAPER)
    for x, y, v in [(59, 78, 42), (88, 67, 45), (117, 60, 48),
                    (145, 54, 39), (171, 43, 30), (191, 27, 23)]:
        line(body, f"M{x} {y} Q{x+8} {y+15} {x+1} {y+v}",
             3, "#D69587FF")
    line(body, outline, 7, INK)
    line(body, "M117 54 Q176 61 211 7", 6, INK)
    line(body, "M114 60 Q116 50 125 48", 5, INK)
    line(body, "M-99 -44 Q12 -149 119 -110", 4, SURF)
    line(body, "M130 -107 Q149 -102 158 -94", 6, SURF)
    for x, y, r in [(-73, -31, 5), (-39, -50, 9), (-17, -39, 4), (8, -76, 6),
                    (42, -69, 5), (140, -65, 4), (153, -48, 3), (161, -60, 5)]:
        body.circle(at=(x, y), r=r, fill="#69E7E2FF")
    star(body, -47, -21, 14, PAPER)
    star(body, 27, -86, 10, WHITE)
    fin = body.group(at=(6, 48))
    cycle(fin.rotation, -3, 25, turns=3, phase=-1)
    paint(fin, "M-30 -8 Q-57 20 -111 48 C-75 87 6 73 17 14", "#3957B6FF", 6, INK)
    paint(fin, "M-100 47 Q-50 24 -29 0 Q-41 36 -100 47Z", "#5D94DEFF")
    line(fin, "M-94 51 Q-62 62 -40 53", 3, "#91F2EBFF")
    face = body.group(at=(95, -6))
    oval(face, -33, 36, 29, 13, "#FF8F9FFF")
    for j in range(3):
        line(face, f"M{-46+10*j} 38 L{-41+10*j} 31", 3, "#C74E77FF")
    eye = face.group()
    eye.opacity.hold([(0, 1), (49, 0), (85, 1), (96, 0), (124, 1)], fill="freeze")
    move(eye.scale_y, (0, 1), (6, 1), (8, .08), (10, 1), (45, 1), (49, .05),
         (83, .05), (87, 1), (94, 1), (96, .08), (122, .08), (126, 1), (144, 1))
    oval(eye, 0, 0, 22, 26, INK)
    oval(eye, 0, 10, 15, 11, "#6E4C88FF")
    oval(eye, 6, -10, 8, 9, WHITE)
    eye.circle(at=(-8, 4), r=4, fill=WHITE)
    shut = face.group(opacity=0)
    shut.opacity.hold([(0, 0), (49, 1), (85, 0), (96, 1), (124, 0)], fill="freeze")
    line(shut, "M-24 4 Q-1 -26 23 3", 9, INK)
    line(face, "M-14 -38 Q-4 -45 9 -39", 5, INK)
    return body


def fountain(body):
    jet = body.group(at=(24, -115), opacity=0)
    move(jet.opacity, (55, 0), (57, 1), (64, 1), (71, 0))
    move(jet.scale_y, (55, .04), (59, .89), (61, 1), (68, .32), (72, .01))
    for side in (-1, 1):
        h = jet.group(scale=(side, 1))
        paint(h, "M-3 0 C-9 -136 81 -187 107 -117 Q71 -153 48 -121 Q8 -70 6 0Z",
              SURF, 2, "#38D6E4FF")
        line(h, "M7 -27 Q29 -115 93 -88", 4, WHITE)
    rng = Random(196)
    for i in range(19):
        dx, dy = (i-9)*22, rng.randrange(95, 164)
        size, start = rng.randrange(6, 21), 56+i%6
        particle = body.group(at=(24, -115), opacity=0)
        move(particle.opacity, (start, 0), (start+3, 1), (start+16, 1), (start+28, 0))
        move(particle.x, (start, 24), (start+12, 24+dx*.83), (start+28, 24+dx*1.22))
        move(particle.y, *((start+j, -115-dy*j*(25-j)/156) for j in range(0, 29, 2)))
        if i%2:
            glow(particle, 0, 0, size*2.9, "#FFCC37")
            star(particle, 0, 0, size, SUN if i%3 else WHITE)
            move(particle.rotation, (start, 0), (start+28, 150))
        else:
            oval(particle, 0, 0, size*.43, size*.7, SURF)


def splash(scene, x, start, power):
    rng = Random(9)
    for i in range(20):
        pos = (i%2*2-1)*rng.randint(40, 236)
        height = rng.randint(44, 180)*power
        f = start+i%4
        drop = scene.group(opacity=0)
        move(drop.opacity, (f, 0), (f+2, 1), (f+14, 1), (f+20, 0))
        move(drop.x, (f, x+pos*.3), (f+20, x+pos*1.55))
        move(drop.y, *((f+j, 669-height*j*(18-j)/81) for j in range(0, 21, 2)))
        move(drop.rotation, (f, 25 if pos>0 else -25), (f+18, 160 if pos>0 else -160))
        oval(drop, 0, 0, 4+i%4, 9+i%8, SURF if i%2 else WHITE)


def waves(scene):
    gradient(scene, [(680, "41DED5"), (796, "41DED5"), (944, "1653AD"),
                     (1100, "172D79"), (1280, "131B54")])
    for i in range(3):
        layer = scene.group(at=(0, 655+24*i))
        cycle(layer.x, 0, 36+i*20, turns=2, phase=i*2)
        cycle(layer.y, 655+24*i, 8, turns=3, phase=i*2)
        rim = "M-175 0 " + " ".join(f"Q{x+80} {-30 if j%2 else 30} {x+160} 0"
                                   for j, x in enumerate(range(-175, 1460, 160)))
        paint(layer, rim+" L1600 80 L-175 80Z", ("#2EB2EDFF", "#0CC8D1FF", "#41DED5FF")[i])
        line(layer, rim, 8-i*2, (WHITE, "#99FCFEFF", "#9EFFF4FF")[i])
    for x, width in [(380, 100), (532, 98), (687, 57), (809, 52)]:
        paint(scene, f"M{x} 720 L{x+width} 720 L{x+width+172} 1210 L{x+125} 1210Z",
              "#ABFFE41D")
    rng = Random(94)
    for i in range(80):
        x, y = rng.randrange(287, 955), rng.randrange(705, 1191)
        if y < 800:
            oval(scene, x, y, rng.randrange(5, 41), rng.uniform(.6, 2.1), "#C6FFF577")
        else:
            scene.circle(at=(x, y), r=rng.uniform(1, 3), fill="#D4F6FF9B")
    for i in range(13):
        x, y = rng.randrange(422, 857), rng.randrange(838, 1128)
        b = scene.group(at=(x, y))
        cycle(b.y, y, 57, phase=i)
        cycle(b.x, x, 17, phase=i, turns=2)
        r = rng.randrange(5, 13)
        b.circle(at=(0, 0), r=r, fill="#80FFF681")
        b.circle(at=(0, 2), r=r-2, fill="#0F66A7CF")
        b.circle(at=(-r*.35, -r*.6), r=2, fill=WHITE)


def shoal(scene):
    for i, (x, y, s) in enumerate([(535, 968, .76), (620, 912, .87), (690, 980, 1.1),
                                    (584, 1034, .8), (750, 924, .5)]):
        fish = scene.group(at=(x, y), scale=(s, s))
        cycle(fish.x, x, 146, phase=-.36+i*.18)
        cycle(fish.y, y, 32, phase=i, turns=2)
        # Turn the school at either end of its swim.
        turn = 44-4*i
        move(fish.scale_x, (0, s), (turn-3, s), (turn+3, -s),
             (turn+69, -s), (turn+75, s), (144, s))
        cycle(fish.rotation, 0, 10, phase=i, turns=3)
        paint(fish, "M-22 0 Q7 -32 36 0 Q8 28 -22 0 L-45 14 Q-38 0 -45 -14Z",
              "#FF8863FF" if i%2 else "#FFCB52FF")
        paint(fish, "M-15 -1 Q3 -21 34 0 Q6 7 -15 -1Z", "#FFF196FF")
        oval(fish, 19, -2, 3, 3, INK)
    for x, size, color in [(400, .92, "#102353FF"), (540, .7, "#0A8EAAFF"),
                            (820, 1, "#0788A5FF"), (905, 1.25, "#13164AFF"),
                            (650, .53, "#0B4B83FF"), (740, .42, "#0DBAB5FF")]:
        weed = scene.group(at=(x, 1200), scale=(size, size))
        cycle(weed.rotation, 0, 9, phase=x, turns=2)
        for j in range(-2, 3):
            frond = weed.group(rotation=j*20)
            paint(frond, "M-13 0 C-55 -86 28 -126 -34 -180 C39 -136 -9 -91 13 0Z", color)
    for i in range(13):
        oval(scene, 302+i*57, 1202, 67, 31+19*cos(i*3.7), "#151848FF")


def sea():
    scene = page()
    fountain(whale(scene))
    for x, f, power in [(634, 13, .45), (610, 31, .77), (743, 96, 1.2), (511, 121, .44)]:
        splash(scene, x, f, power)
    waves(scene)
    shoal(scene)
    return scene.freeze()
