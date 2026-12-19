"""Last Lift. Original CC0 artwork. Coordinates on a 1200-unit travel poster."""

from random import Random

import nothing as n
from nothing import paint
from nothing.animation import Spline, seconds


CREAM, SNOW, INK = "#FFF1C8FF", "#FFEADDFF", "#141534FF"
BRICK, RED = "#930F39FF", "#FF4234FF"
BRASS, GOLD = "#FFAA35FF", "#FFDA55FF"
SOFT = Spline(.42, 0, .58, 1)


def stripe(start, end, *colors):
    return paint.linear(start, end, [(i/(len(colors)-1), color) for i, color in enumerate(colors)])


def line(g, d, color, width):
    return g.path(d).stroke(color, width=width, cap="round", join="round")


def tree(g, x, y, h, tint):
    pine = g.group(at=(x, y), scale=(h/100, h/100))
    pine.path("M0 -100L-13 -70L-7 -72L-20 -46L-11 -49L-27 -20L-16 -23L-30 -4"
              "L-3 -10V0H3V-10L29 -5L15 -26L24 -23L10 -50L19 -46L7 -74L12 -70Z", fill=tint)


def alpine_sky(page):
    sky = stripe((0, -600), (0, 135), "#5148A0FF", "#BE75C1FF", "#FF9A86FF", "#FFDD91FF")
    page.rect(at=(600, 600), width=1200, height=1200, fill=sky)
    page.circle(at=(254, 322), r=190, fill="#FFBF697F").blur(95)
    page.circle(at=(254, 322), r=143,
                fill=stripe((0, -143), (0, 140), "#FFFDD9FF", "#FFDF79FF"))

    # Wisps are drawn behind the far peaks. Leave the top of the sky open.
    clouds = page.group()
    clouds.x.linear([(0, 10), (144, -62)])
    for x, y, length in [(20, 288, 147), (104, 356, 204), (892, 197, 214),
                         (572, 333, 187), (424, 403, 365), (881, 399, 284)]:
        clouds.path("M0 0Q46 -4 97 -2L154 0Q101 4 0 0Z", fill="#FFF1CF87").transform(
            at=(x, y), scale=(length/154, 1.7))
    rng = Random(805)
    for _ in range(29):
        page.circle(at=(rng.randrange(1200), rng.randrange(245)), r=rng.uniform(.8, 2), fill="#FFF6DDCD")
    for x, y in [(125, 93), (544, 168), (873, 72), (694, 223)]:
        star = page.path("M0 -14Q1 0 10 0Q0 1 0 14Q-1 0 -10 0Q-1 -1 0 -14Z", fill=CREAM)
        star.transform(at=(x, y))
        star.opacity.linear([(0, .45), (18, 1), (36, .45)], repeat=4)


def peaks(page):
    ridge = page.group()
    ridge.x.linear([(0, 25), (144, -25)])
    ridge.path("M-60 600L67 447L124 469L200 425L242 490L375 400L441 437L561 374L654 463"
               "L776 389L825 407L930 335L1001 395L1173 310L1290 378V920H-60Z",
               fill=stripe((0, 325), (0, 666), "#EA8D9BFF", "#FFD79AFF"))
    for x, y, size in [(470, 418, .82), (1308, 342, .92), (1007, 258, 1.24), (70, 395, 1.07)]:
        peak = ridge.group(at=(x, y), scale=(size, size))
        peak.path("M-370 351L-232 211L-206 209L-120 92L-91 109L-45 40L-20 30L0 0"
                  "L42 55L63 73L96 146L135 131L195 203L310 305L350 486H-370Z",
                  fill=stripe((0, 0), (0, 350), "#A05495FF", "#5C56A1FF", "#756ABEFF"))
        peak.path("M0 0L-20 30L-45 40L-91 109L-120 92L-206 209L-232 211L-286 266"
                  "L-197 224L-114 144L-133 190L-63 135L-22 92L-58 180L-20 125L4 74L-6 61Z",
                  fill=stripe((0, 0), (0, 235), SNOW, "#FFB089FF", "#DF6C93FF"))
        peak.path("M0 0L42 55L63 73L96 146L74 125L48 89L52 117L14 67L4 74L-6 61Z"
                  "M135 131L195 203L143 171L144 199L114 156L96 146Z", fill="#DD9FC5FF")
        peak.path("M-20 30L-62 93L-28 66L0 0Z M-120 92L-184 183L-124 132L-120 152L-91 109Z",
                  fill="#FFF1CCFF")
        peak.path("M17 112L90 186L76 161L154 253L66 205Z M-111 193L-69 159L-192 301Z",
                  fill="#423E9577")
    valley = page.group()
    valley.x.linear([(0, 24), (144, -90)])
    valley.path("M-40 504C124 510 200 638 397 658S829 716 952 612S1196 528 1330 466"
                "V1220H-40Z", fill=stripe((0, 500), (0, 920), "#57478EFF", "#BB78B6FF"))
    valley.path("M-40 782Q612 965 1330 631V1220H-40Z", fill="#403879FF")
    valley.path("M-40 612Q414 753 588 897Q335 802 -40 716Z", fill="#FBAAB3AD")
    # A hamlet in the last light.
    rng = Random(8)
    for i in range(41):
        x = rng.randrange(1320)
        y = int(875 - (x-590)**2/2200) + rng.randrange(-48, 65)
        w = rng.randrange(9, 23)
        valley.rect(at=(x, y), width=w, height=w*.7, fill="#7761A8FF")
        valley.polygon([(x-w*.7, y-w*.3), (x, y-w*.95), (x+w*.7, y-w*.3)], fill="#FAD8DCFF")
        for dx in (-.22, .22):
            valley.rect(at=(x+w*dx, y), width=w*.16, height=w*.32, fill=GOLD)
    for base, speed, height, color in [(1024, 220, 120, "#38336FFF"), (1135, 380, 188, "#241F54FF")]:
        wood = page.group()
        wood.x.linear([(0, 0), (144, -speed)])
        wood.path(f"M-20 {base} Q800 {base+142} 1700 {base-204}V1220H-20Z", fill=color)
        for x in range(-10, 1700, height//4):
            y = base + 80 - int((x-720)**2/3500)
            tree(wood, x, y, rng.uniform(.5, 1.3)*height, color)


def snow(page, count, speed, size):
    rng = Random(count)
    for _ in range(count):
        x, y = rng.randrange(-18, 1410), rng.randrange(-540, 1200)
        radius = rng.uniform(.8, size)
        dot = page.circle(at=(x, y), r=radius, fill="#FFF6E6B8")
        dot.y.linear([(0, y), (144, y+speed*radius/size)])
        dot.x.linear([(0, x), (144, x-rng.uniform(80, 210))])


def foreground(page):
    front = page.group()
    front.x.linear([(0, 0), (144, -760)])
    front.path("M-100 1040Q340 1200 923 1119T2120 931V1320H-100Z", fill=INK)
    for x, y, size in [(49, 1137, 515), (204, 1147, 292), (492, 1244, 321),
                       (1248, 1216, 229), (1410, 1160, 332), (1616, 1126, 352),
                       (1815, 1105, 616), (1918, 1202, 417)]:
        tree(front, x, y, size, INK)
        limb = front.group(at=(x, y), scale=(size/100, size/100))
        limb.path("M0 -100L-13 -70L-7 -72L-3 -81L-4 -76L2 -89Z"
                  "M-8 -71L-20 -46L-14 -49L-7 -62L-9 -54L-2 -67Z", fill="#7374B983")
    snow(page, 53, 565, 5)


def hanger(cable):
    wheel = cable.attached(along=.5, orient="auto").group()
    wheel.rect(at=(0, -6), width=203, height=27, radius=13, fill=INK)
    for x in (-76, -36, 36, 76):
        wheel.circle(at=(x, -8), r=19, fill=INK)
        wheel.circle(at=(x, -8), r=12, fill="#81768EFF")
        wheel.circle(at=(x, -8), r=6, fill=INK)
    wheel.rect(at=(0, 11), width=136, height=19, radius=8, fill=INK)
    return wheel


def cabin_shell(g):
    steel = stripe((-49, 0), (42, 0), INK, "#636187FF", "#283558FF")
    line(g, "M0 9L-70 93Q-73 99 -62 117L-8 191", INK, 36)
    line(g, "M0 9L-70 93Q-73 99 -62 117L-8 191", steel, 24)
    line(g, "M-17 28L-69 92", "#DDD3C5FF", 5)
    g.circle(at=(0, 7), r=24, fill=INK)
    g.circle(at=(0, 7), r=13, fill=CREAM)
    g.circle(at=(0, 7), r=6, fill="#615477FF")
    g.rect(at=(0, 180), width=150, height=53, radius=17, fill=INK)
    g.rect(at=(0, 166), width=116, height=13, radius=7, fill="#807D96FF")

    body = stripe((-277, 0), (277, 0), BRICK, "#FF7146FF", RED, "#EB1C35FF", "#AB1337FF")
    g.rect(at=(0, 650), width=402, height=46, radius=21, fill=INK)
    box = g.rect(at=(0, 410), width=552, height=490, corners=(94, 94, 124, 124), fill=body)
    box.stroke(INK, width=12)
    g.rect(at=(0, 398), width=554, height=305, radius=52, fill=INK)
    glass = stripe((0, -130), (0, 130), "#202F57FF", "#437498FF", "#98D2CCFF")
    g.rect(at=(0, 399), width=511, height=260, radius=41, fill=glass)
    g.path("M-251 478L-147 385L-73 452L41 370L136 463L203 398L253 444V488"
           "Q253 527 215 527H-215Q-251 527 -251 490Z", fill="#B2DCE75C")
    g.path("M-251 325L-187 270H-126L-251 399Z M-252 432L-93 270H-75L-252 457Z",
           fill="#DAF4FA42")


def cabin_trim(g):
    for x in (-205, 205):
        g.rect(at=(x, 399), width=19, height=288, radius=9, fill=INK)
        g.rect(at=(x-5, 399), width=3, height=247, radius=2, fill="#536781FF")
    # Snow on the enamel roof and at the window sill.
    g.path("M-270 249Q-257 156 -166 159H166Q242 153 264 225Q204 185 153 197"
           "H-160Q-226 190 -270 249Z", fill="#DAC8EEFF")
    g.path("M-266 226Q-249 156 -166 157H166Q238 152 262 211Q206 178 154 183"
           "H-167Q-228 177 -266 226Z", fill=SNOW)
    g.rect(at=(0, 245), width=504, height=14, radius=7, fill=CREAM)
    g.path("M-245 542Q-200 529 -136 536L76 537Q122 526 170 532T246 542Z", fill=SNOW)
    g.path("M-269 560L266 560Q264 575 261 577H-265Z", fill=CREAM)
    g.path("M-239 599Q-209 640 -155 640H163Q220 634 240 601Q198 628 144 627H-149Q-210 625 -239 599Z",
           fill="#79093876")
    for x in (-191, 191):
        g.rect(at=(x, 592), width=45, height=18, radius=8, fill=INK)
        g.rect(at=(x, 591), width=34, height=10, radius=5, fill=GOLD)
    g.circle(at=(0, 577), r=57, fill=INK)
    g.circle(at=(0, 577), r=49, fill=CREAM)
    g.path("M-39 595L-12 551L1 572L14 560L39 595Z", fill=INK)
    g.path("M-21 571L-12 556L-4 570L-12 566Z", fill=CREAM)
    g.circle(at=(7, 551), r=7, fill=RED)

def paw(g):
    hand = g.group(at=(351, 418), rotation=18)
    sleeve = hand.path("M-33 12L-35 -87Q-35 -120 0 -120Q35 -120 35 -85L36 14Z", fill="#935032FF")
    sleeve.stroke(INK, width=7)
    hand.ellipse(at=(0, -91), rx=41, ry=47, fill="#C1703AFF").stroke(INK, width=6)
    hand.ellipse(at=(2, -79), rx=18, ry=16, fill="#5B2931FF")
    for x, y in [(-20, -103), (-1, -115), (18, -107)]:
        hand.ellipse(at=(x, y), rx=7, ry=9, fill="#5B2931FF")
    hand.rect(at=(0, -37), width=86, height=25, radius=11, fill="#23B5A1FF").stroke(INK, width=6)
    return hand


def passenger():
    scene = n.Scene(510, 260, fps=24)
    cub = scene.group(at=(202, 147))
    cub.y.animate([(0, 149), (24, 143), (48, 149)], ease=SOFT, repeat=4)
    cub.ellipse(at=(0, 153), rx=118, ry=93, fill="#118484FF").stroke(INK, width=7)
    scarf = cub.rect(at=(0, 99), width=209, height=48, radius=24, fill="#29BEA7FF")
    scarf.stroke(INK, width=7)
    for x in range(-75, 88, 32):
        line(cub, f"M{x} 90l-8 20", "#137788FF", 9)
    for x in (-82, 82):
        cub.circle(at=(x, -48), r=37, fill="#B55D32FF").stroke(INK, width=7)
        cub.circle(at=(x, -48), r=21, fill="#683437FF")
    fur = stripe((0, -64), (0, 65), "#CC733CFF", "#EEA751FF")
    cub.ellipse(at=(0, 2), rx=109, ry=94, fill=fur).stroke(INK, width=7)
    for x in (-65, 65):
        cub.ellipse(at=(x, 32), rx=20, ry=11, fill="#FF735EFF")
    for x in (-45, 45):
        eye = cub.ellipse(at=(x, 11), rx=8, ry=12, fill=INK)
        eye.ry.linear([(0, 12), (24, 12), (26, 1), (28, 1), (30, 12), (84, 12)], repeat=2)
    cub.ellipse(at=(0, 38), rx=45, ry=36, fill=CREAM)
    cub.path("M-17 23C-17 10 17 10 17 23Q15 34 0 36Q-15 34 -17 23Z", fill=INK)
    line(cub, "M0 35V44M-18 45Q-9 57 0 44Q10 57 18 45", INK, 4)
    line(cub, "M-8 21L-3 20", SNOW, 3)
    hat = cub.group(at=(-12, -47), rotation=-7)
    hat.circle(at=(0, -72), r=20, fill=CREAM).stroke(INK, width=6)
    hat.path("M-87 -3Q-83 -74 -8 -74Q82 -80 83 3Z", fill=GOLD).stroke(INK, width=6)
    hat.path("M-67 -45Q-8 -60 62 -43L75 -26Q0 -40 -80 -25Z", fill="#F58327FF")
    hat.rect(at=(0, -2), width=188, height=38, radius=13, fill=BRASS).stroke(INK, width=6)
    for x in range(-79, 85, 16):
        line(hat, f"M{x} -12v19", GOLD, 6)
    hat.rect(at=(45, -1), width=30, height=24, radius=5, fill=CREAM)
    hat.polygon([(35, 5), (45, -8), (55, 5)], fill=INK)

    wave = scene.action("hello", duration=16)
    hand = paw(scene)
    wave.animate(hand.rotation, [(0, 18), (8, -8), (16, 18)], ease=SOFT)
    wave.play(start=seconds(2), repeat=3)
    hand.y.animate([(32, 418), (47, 258), (96, 258), (112, 418)], ease=SOFT)
    return scene.freeze()
