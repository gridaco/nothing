"""Original vector stationery for By Air."""

from nothing import paint
from nothing.animation import Spline

NIB = (159, 353)
SEAL = (740, 312)
BLUE = "#244B74FF"
CORAL = "#F54835FF"
GOLD = "#FFBD47FF"
CREAM = "#FFFBEAFF"
SHADOW = "#4E252448"
POP = Spline(.18, .82, .32, 1)
STAR = "M0 -24 Q2 -2 17 0 Q2 2 0 24 Q-2 2 -17 0 Q-2 -2 0 -24Z"


def wash(a, b, light, dark):
    return paint.linear(a, b, [(0, light), (1, dark)])


def pulse(g, keys):
    for axis in g.scale_x, g.scale_y:
        axis.animate(keys, ease=POP, fill="freeze")


def sparkle(g, at, time, size, color):
    star = g.group(at=at, scale=(0, 0))
    star.path(STAR, fill=color)
    pulse(star, [(time-4, 0), (time, size), (time+2, size*.87), (time+9, 0)])
    star.rotation.linear([(time-4, -25), (time+9, 40)], fill="freeze")


def desk(s, glint):
    s.rect(at=(480, 270), width=960, height=540,
           fill=wash((-320, -270), (360, 270), "#7FC8B2FF", "#226367FF"))
    sheet = s.group(at=(479, 271), rotation=-5)
    for x, y, angle, color in [(-8, 11, 3, "#EDD2A3FF"), (0, 0, 0, "#FFFAE3FF")]:
        page = sheet.group(at=(x, y), rotation=angle)
        paper = page.rect(at=(0, 0), width=760, height=445, fill=color)
        paper.box_shadow("#20394359", dx=4, dy=8, sigma=7)
    for y in range(-147, 218, 27):
        sheet.line((-380, y), (380, y)).stroke("#5596A636", width=1.5)
    for x in (-310, -305):
        sheet.line((x, -222), (x, 222)).stroke("#CA52434A", width=1.5)
    for y in (-162, -54, 54, 162):
        sheet.circle(at=(-354, y), r=9, fill="#D9BB8EFF")
        sheet.circle(at=(-354, y-2), r=8, fill="#A88C6EFF")
    tape = sheet.group(at=(320, -200), rotation=28)
    tape.rect(at=(0, 0), width=121, height=37, fill="#F4BB45C9")
    for x in range(-54, 55, 12):
        tape.line((x-4, -18), (x+4, 18)).stroke("#FFEFAC66", width=5)
    for x, width in [(-220, 326), (168, 42), (490, 128), (684, 366)]:
        light = s.polygon([(x, -20), (x+width, -20), (x+width+278, 560), (x+278, 560)],
                          fill="#EFAD5728")
        light.blur(8)
    coffee(s.group(at=(74, 39)))
    pen(s.group(at=NIB, rotation=-53))
    sparkle(s, (132, 377), glint, 1.12, "white")
    envelope(s.group(at=SEAL, rotation=9))


def pen(g):
    g.drop_shadow(SHADOW, dx=-5, dy=8, sigma=4)
    steel = wash((0, -14), (0, 14), "#FFF1A3FF", "#CB7219FF")
    g.path("M0 0 L-42 -14 Q-52 0 -72 0 Q-50 0 -42 14 Z", fill=steel)
    g.line((-31, 0), (0, 0)).stroke(BLUE, width=1.5)
    g.circle(at=(-27, 0), r=3.5, fill=BLUE)
    g.path("M-55 -7 L-43 -12 L-21 -6 Q-43 -8 -55 0 Z", fill="#FFE289FF")
    g.rect(at=(-89, 0), width=72, height=29, radius=4, fill="#202A43FF")
    g.rect(at=(-186, 0), width=174, height=45, radius=7,
           fill=wash((0, -20), (0, 14), "#477587FF", "#142139FF"))
    for x, h in [(-58, 32), (-108, 45), (-119, 45)]:
        g.rect(at=(x, 0), width=6, height=h, radius=2, fill=steel)
    g.line((-259, -12), (-132, -12)).stroke("#93D1CAAA", width=4, cap="round")


def coffee(g):
    g.drop_shadow("#1E2C4959", dx=10, dy=16, sigma=8)
    g.circle(at=(0, 0), r=111, fill="#FFFBEBFF")
    for r, w, ink in [(102, 3, BLUE), (95, 1, BLUE), (74, 9, "#E8D9C2FF")]:
        g.circle(at=(0, 0), r=r).stroke(ink, width=w)
    cup = g.group(rotation=28)
    cup.drop_shadow("#6136284D", dx=7, dy=5, sigma=4)
    cup.ellipse(at=(82, 0), rx=26, ry=14).stroke(CREAM, width=14)
    cup.circle(at=(0, 0), r=71, fill="#FFFDF3FF")
    cup.circle(at=(0, 0), r=62, fill="#C27540FF")
    cup.circle(at=(0, 1), r=58, fill=wash((-20, -52), (8, 72), "#462435FF", "#9C4D2DFF"))
    cup.path("M-38 -21 Q-9 -55 28 -33").stroke("#E88E55FF", width=5, cap="round")
    cup.path("M-27 11 Q4 38 31 7 Q10 39 -14 29", fill="#F9B866FF")
    for x, y, r in [(5, 46, 3), (17, 46, 2), (-41, 5, 4), (-45, -7, 2)]:
        cup.circle(at=(x, y), r=r, fill="#EFA76BFF")


def envelope(g):
    g.drop_shadow("#63303255", dx=7, dy=11, sigma=7)
    g.rect(at=(0, -7), width=304, height=189, radius=3, fill="#FFE8BBFF")
    for sign in (-1, 1):
        for i in range(-6, 6):
            x, y = i*24+12, -7+sign*89
            g.polygon([(x-2, y-5), (x+10, y-5), (x+2, y+5), (x-10, y+5)],
                      fill=[CORAL, BLUE][i%2])
        for i in range(-4, 4):
            x, y = sign*146, i*20+3
            g.polygon([(x-6, y-2), (x+6, y-10), (x+6, y+2), (x-6, y+10)],
                      fill=[CORAL, BLUE][i%2])
    g.rect(at=(0, -7), width=286, height=170, fill="#FFE8BFFF")
    g.path("M-143 78 L-20 -18 Q0 -34 20 -18 L143 78Z",
           fill=wash((0, -10), (15, 78), "#E4AA78FF", "#FFF0CBFF"))
    g.path("M-143 -92 L143 -92 L15 12 Q0 26 -15 12 Z", fill=CREAM).drop_shadow(
        SHADOW, dx=2, dy=6, sigma=3)


def bloom(g, when):
    star = g.group(rotation=15, scale=(.45, .45))
    star.path(STAR, fill=GOLD).stroke("#AB5F1AFF", width=1)
    pulse(star, [(when-2, .45), (when+5, 1.4), (when+12, .78)])
    circle = g.circle(at=(0, 0), r=7)
    circle.r.animate([(when, 7), (when+12, 42)], ease=POP, fill="freeze")
    ring = circle.stroke(BLUE, width=0)
    ring.width.linear([(when, 0), (when+2, 3), (when+12, 0)], fill="freeze")
    for deg in range(10, 360, 60):
        ray = g.group(rotation=deg)
        speck = ray.circle(at=(0, 0), r=3.5, fill=BLUE)
        speck.y.animate([(when, 2), (when+13, 52)], ease=POP, fill="freeze")
        speck.transform(opacity=0)
        speck.opacity.linear([(when, 0), (when+3, 1), (when+6, 1), (when+13, 0)],
                             fill="freeze")


def fold(layer, wing, start, cross, back, land):
    shadow = layer.drop_shadow("#6A22295C", dx=7, dy=6, sigma=3)
    shadow.dy.linear([(start, 6), (cross-9, 21), (cross, 10), (back, 25),
                      (land, 3)], fill="freeze")
    shadow.sigma.linear([(start, 3), (cross, 5), (back, 9), (land, 1)], fill="freeze")
    wing.path("M76 0 L-52 -45 L-25 -4 L-39 21 L-14 11 L-50 42Z", fill="#A52232FF")
    wing.path("M76 0 L-52 -45 L-25 -4Z", fill="#FF8561FF")
    wing.path("M76 0 L-25 -4 L-39 21Z", fill="#BD2134FF")
    wing.path("M76 0 L-39 21 L-14 11Z", fill="#791E34FF")
    wing.path("M76 0 L-15 3 L-50 42Z", fill=CORAL)
    wing.path("M76 0 L-15 3 L-22 11Z", fill="#FFB27EFF")
    wing.path("M76 0 L-45 -35 L-52 -45Z", fill="#FFF0C7FF")
    pulse(wing, [(0, .83), (start, 1), (cross-10, 1.11), (cross, .9),
                 (back, 1.10), (land-6, .88), (land+1, 0)])


def press(g, when):
    seal = g.group(scale=(0, 0), rotation=10)
    seal.drop_shadow(SHADOW, dy=5, dx=3, sigma=2)
    seal.circle(at=(0, 0), r=36, fill="#B52535FF")
    seal.circle(at=(0, -4), r=35, fill=CORAL)
    seal.circle(at=(0, -4), r=28).stroke("#FF925FFF", width=2)
    seal.path("M0 15 C-36 -9 -15 -29 0 -14 C15 -29 36 -9 0 15Z", fill=CREAM)
    pulse(seal, [(when-1, 0), (when+4, 1.32), (when+9, .92), (when+15, 1)])
    for x, y, delay, size in [(-65, 23, 6, .8), (40, -53, 8, 1), (69, -39, 10, .45)]:
        sparkle(g, (x, y), when+delay, size, GOLD)
