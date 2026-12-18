"""One bookcase, a light sleeper and a very small snack."""

PLUM = "#472449FF"
WOOD = "#B45047FF"
CREAM = "#FFE8B3FF"
GOLD = "#FFB044FF"
ROSE = "#EA5D56FF"
TEAL = "#39B6A3FF"
GRAPE = "#8763AAFF"
PAGES = "#FFF2D6FF"


def box(g, x, y, w, h, color, radius=0):
    g.rect(at=(x, y), width=w, height=h, radius=radius, fill=color)


def books(g, x, base, colors):
    for i, color in enumerate(colors):
        height = [185, 209, 178, 212, 163, 200][i % 6]
        spine = g.group(at=(x + 52*i, base))
        box(spine, 0, -height/2, 50, height, color, 6)
        for offset in (13, 21, height-16):
            box(spine, 0, -offset, 44, 4, CREAM)
        box(spine, 0, 23-height, 19, 19, PLUM, 9)
        if i % 2:
            box(spine, 0, 70-height, 13, 48, CREAM, 6)


def stack(g, x, y, width, colors):
    for i, color in enumerate(colors):
        book = g.group(at=(x+(-1)**i*12, y-19-i*38))
        box(book, 0, 0, width, 38, color, 9)
        box(book, 5, 0, width-17, 23, CREAM, 6)
        box(book, 6, 3, width-22, 4, "#EDBD89FF", 2)
        book.path("M-65 -2 L-40 -2 L-40 24 L-52 15 L-65 24 Z", fill=ROSE)


def cat(g):
    orange = "#FC893CFF"
    dark = "#CD4E2EFF"
    tail = g.group(at=(104, -36))
    tail.rotation.linear([(0, -4), (32, 8), (56, -3), (83, 12), (96, 4)])
    tail.path("M0 0 Q70 -6 58 64 Q49 98 72 110").stroke(orange, width=35, cap="round")
    tail.path("M57 68 Q51 98 72 110").stroke(CREAM, width=35, cap="round")

    body = g.group()
    body.scale_y.linear([(0, 1), (24, 1.06), (48, 1), (72, 1.06), (96, 1)])
    box(body, 32, -53, 209, 111, orange, 55)
    for x in (26, 53, 80):
        box(body, x, -93, 15, 31, dark, 7)
    head = body.group(at=(-66, -51))
    for sign in (-1, 1):
        ear = head.group(scale=(sign, 1))
        ear.path("M24 -32 L57 -78 Q63 -82 61 -18 Z", fill=orange)
        ear.path("M39 -39 L54 -61 L55 -27 Z", fill="#D84A47FF")
    box(head, 0, 0, 143, 107, orange, 51)
    for x in (-18, 0, 18):
        box(head, x, -43, 9, 21, dark, 4)
    for sign in (-1, 1):
        head.circle(at=(sign*12, 23), r=18, fill=CREAM)
        head.circle(at=(sign*46, 14), r=8, fill="#EE6051FF")
        lid = head.group(at=(sign*31, 0))
        lid.path("M-10 0 Q0 12 10 0").stroke(PLUM, width=5, cap="round")
        if sign < 0:
            lid.opacity.hold([(0, 1), (67, 0), (88, 1)], fill="freeze")
            peek = head.group(at=(-31, 0), scale=(1, 0))
            peek.scale_y.linear([(66, 0), (69, 1), (85, 1), (88, 0)], fill="freeze")
            peek.circle(at=(0, 0), r=12, fill=PAGES)
            peek.circle(at=(-4, 0), r=8, fill=PLUM)
            peek.circle(at=(-6, -3), r=2, fill="white")
        box(g, -66+sign*51, -4, 42, 20, PAGES, 10)
    head.path("M-8 11 Q0 6 8 11 Q0 26 -8 11 Z", fill=PLUM)


def snack(g):
    mouse = g.group(at=(-87, 0))
    mouse.x.linear([(42, -87), (66, -45), (73, -55), (78, -45)], fill="freeze")
    mouse.path("M-47 -9 Q-65 -31 -71 -7 Q-75 8 -90 3").stroke(
        "#F39C98FF", width=6, cap="round")
    box(mouse, -6, -23, 93, 48, "#B891D1FF", 24)
    mouse.circle(at=(26, -30), r=26, fill="#D9BAE2FF")
    mouse.circle(at=(13, -54), r=18, fill="#B891D1FF")
    mouse.circle(at=(13, -54), r=11, fill="#FF9C98FF")
    mouse.circle(at=(35, -36), r=4, fill=PLUM)
    mouse.circle(at=(51, -22), r=5, fill="#FF8A8AFF")
    g.path("M8 0 L8 -50 L89 -35 L89 0 Z", fill="#FFDA50FF")
    for x, y, r in [(24, -19, 9), (48, -30, 6), (73, -13, 8)]:
        g.circle(at=(x, y), r=r, fill="#E9882AFF")


def paint(g):
    for y in (267, 585):
        box(g, 640, y, 1360, 52, WOOD)
        box(g, 640, y-16, 1360, 20, "#F99057FF")
        box(g, 640, y+31, 1360, 12, "#331A3FFF")
    books(g, 0, 241, [ROSE, GOLD, TEAL, GRAPE, ROSE, TEAL])
    stack(g, 468, 241, 278, [TEAL, GRAPE, GOLD])
    box(g, 500, 84, 84, 87, TEAL, 42)
    for i in range(8):
        petal = g.group(at=(500, 82), rotation=i*45)
        petal.circle(at=(0, 16), r=9, fill=CREAM)
    g.circle(at=(500, 82), r=10, fill=ROSE)
    books(g, 665, 241, [GOLD, TEAL, ROSE, GRAPE, GOLD, ROSE])
    box(g, 1115, 171, 132, 140, "#FE7C70FF", 31)
    for i in range(-2, 3):
        sprig = g.group(at=(1115, 108), rotation=i*34)
        sprig.path("M0 0 Q-70 -51 0 -144 Q55 -53 0 0 Z", fill=TEAL if i%2 else "#77D391FF")
    books(g, 0, 559, [TEAL, ROSE, GRAPE, GOLD])
    books(g, 1174, 559, [GRAPE, TEAL, ROSE, GOLD])
    stack(g, 873, 559, 350, [TEAL, ROSE])
    stack(g, 451, 559, 336, [GRAPE])
    cat(g.group(at=(856, 483)))
    snack(g.group(at=(498, 521)))
    books(g, 0, 811, [ROSE, GOLD, TEAL, GRAPE, ROSE, TEAL] * 5)
    for x, y in [(302, 419), (545, 403), (687, 380), (1070, 448), (1060, 343), (365, 63)]:
        glint = g.group(at=(x, y))
        glint.path("M0 -14 Q1 -2 10 0 Q1 2 0 14 Q-1 2 -10 0 Q-1 -2 0 -14 Z", fill=CREAM)
        glint.opacity.linear([(0, 1), (x % 39 + 21, 0.1), (96, 1)])
