"""The carriage, harbor and moon. Original scenery for Nothing, CC0."""

from math import cos, pi, sin, tau
from random import Random

import nothing as n

from _lucky_cat import fill, line, move, oval, shine

NIGHT, INK, HONEY = "#191536FF", "#281931FF", "#FFDB8BFF"


def bar(g, x, y, w, h, color, radius=0):
    g.rect(at=(x, y), width=w, height=h, fill=color, radius=radius)


def glow(g, x, y, r, color):
    for size, alpha in [(r, "0C"), (.73*r, "13"), (.46*r, "20"), (.25*r, "39")]:
        g.circle(at=(x, y), r=size, fill=color+alpha)


def pan(scene, distance):
    layer = scene.group()
    move(layer.x, (0, 0), (192, -distance))
    return layer


def sky(scene):
    stops = [(0, "131337"), (158, "29265C"), (368, "584292"), (514, "B165A5"),
             (610, "FF9289"), (680, "FFD194"), (695, "985689"), (816, "2E2357")]
    for (y0, a), (y1, b) in zip(stops, stops[1:]):
        for y in range(y0, y1, 2):
            t = (y-y0)/(y1-y0)
            rgb = bytes(round(u + t*(v-u)) for u, v in zip(bytes.fromhex(a), bytes.fromhex(b)))
            bar(scene, 960, y+1, 1920, 2.2, "#" + rgb.hex() + "FF")
    rng = Random(13)
    for i in range(122):
        x, y = rng.randint(360, 1850), rng.randint(65, 451)
        if (x-1477)**2 + (y-264)**2 < 130**2:
            continue
        if i % 9:
            scene.circle(at=(x, y), r=rng.uniform(1, 3), fill="#FFFBDD99")
        else:
            s = shine(scene, x, y, rng.randint(6, 12), HONEY)
            move(s.opacity, *((f, .64+.35*sin(f/7+i)) for f in range(0, 193, 6)))

    moon = scene.group(at=(1477, 245))
    for r in range(260, 91, -7):
        moon.circle(at=(0, 0), r=r, fill="#FFA26207")
    for r, color in [(100, "#FFBE79FF"), (97, "#FFE4A3FF"), (91, "#FFF6C9FF")]:
        moon.circle(at=(0, 0), r=r, fill=color)
    for x, y, r in [(-56, -29, 17), (-37, -58, 7), (-24, -31, 5), (24, 57, 12),
                    (51, 49, 7), (60, 16, 13), (-50, 37, 8)]:
        moon.circle(at=(x, y), r=r, fill="#FFC97F69")
    clouds = pan(scene, 124)
    for x, y, size in [(855, 342, .62), (1230, 413, .83), (1722, 330, 1.13),
                       (1720, 374, .52), (2040, 244, .8), (705, 352, 1.42)]:
        cloud = clouds.group(at=(x, y), scale=(size, size))
        fill(cloud, "M-247 0 Q-169 -17 -81 -16 Q-49 -54 16 -39 Q87 -73 150 -19 "
                    "Q191 -22 252 0Z", "#FFABBA6A")
        fill(cloud, "M-299 0 L243 -4 L108 3 L-165 4Z", "#FFE0A7C9")
        fill(cloud, "M-15 13 L152 8 L196 13Z", "#FFB7989F")
    streak = scene.group(opacity=0)
    move(streak.x, (132, 1470), (155, 858))
    move(streak.y, (132, 60), (155, 413))
    move(streak.opacity, (132, 0), (136, 1), (146, 1), (154, 0))
    fill(streak, "M-2 -3 L276 -159 L2 4Z", "#FFF8BEAA")
    shine(streak, 0, 0, 13, "#FFFDE7FF")
    glow(streak, 0, 0, 38, "#FFE4AC")


def bay(scene):
    mountains = pan(scene, 210)
    fill(mountains, "M0 622 L0 485 L665 393 L923 514 L1144 481 L1365 535 "
                    "L1566 450 L1649 460 L1855 376 L2203 474 L2203 671 L0 671Z", "#664C91FF")
    fill(mountains, "M1328 536 L1550 455 L1607 485 L1773 440 L1682 512 L1616 526Z", "#745599FF")
    fill(mountains, "M0 675 L0 516 L933 536 L1112 516 L1198 551 L1548 492 L1705 551 "
                    "L1820 518 L2200 464 L2200 675Z", "#4B3A76FF")

    town = pan(scene, 550)
    rng = Random(64)
    for x in range(300, 2560, 47):
        height = rng.randint(52, 125)
        if x % 8 == 0:
            height += 70
        bar(town, x, 658-height/2, 54, height, rng.choice(["#443162FF", "#352B5BFF", "#453164FF"]))
        bar(town, x-5, 657-height, 38, 10, "#3C2C5FFF")
        for j in range(height//22):
            for k in (-15, 0, 14):
                if rng.random() < .46:
                    bar(town, x+k, 651-21*j, 8, 6, rng.choice(
                        ["#FFB673FF", "#FFD691FF", "#E37581FF", "#9890D7FF"]))
    # A lit observation tower on the opposite shore.
    tower = town.group(at=(1774, 649))
    fill(tower, "M-57 0 Q-11 -93 -13 -206 L13 -206 Q11 -93 57 0Z", "#312046FF")
    for side in (-1, 1):
        line(tower, f"M{side*56} 0 Q{side*16} -90 {side*12} -200", 5, "#FF9364FF")
    for y in range(0, 160, 22):
        w = 49-y//4
        line(tower, f"M{-w} {-y} L{w} {-y-22} L{-w} {-y-22} L{w} {-y}", 2.5, "#F9906FFF")
    for y, w, h, color in [(-224, 7, 110, INK), (-178, 58, 20, INK),
                            (-181, 61, 7, HONEY), (-106, 70, 7, "#FFAA71FF")]:
        bar(tower, 0, y, w, h, color, 3)
    glow(tower, 0, -278, 24, "#FF6038")
    tower.circle(at=(0, -278), r=4, fill="#FFB492FF")

    bar(town, 1470, 651, 2200, 18, NIGHT)
    water = pan(scene, 780)
    for i in range(146):
        x, y = rng.randrange(320, 2780), rng.randrange(667, 798)
        bar(water, x, y, rng.randrange(5, 52), 3,
            rng.choice(["#FFD58B8F", "#F4888DCC", "#C999D3A1"]), 1)
    for x in range(320, 2620, 64):
        glow(town, x, 643, 28, "#FF8C3A")
        bar(town, x, 643, 13, 6, HONEY, 3)
        for i in range(1, rng.randrange(3, 9)):
            bar(town, x+rng.randint(-10, 10), 655+10*i, rng.randrange(8, 33), 4,
                "#FFCF7C99", 1)
    rail = pan(scene, 4080)
    bar(rail, 3280, 745, 6200, 19, NIGHT)
    bar(rail, 3280, 737, 6200, 3, "#91517CFF")
    for x in range(360, 6240, 366):
        bar(rail, x, 776, 28, 70, NIGHT)
        glow(rail, x, 738, 36, "#FF8F42")
        bar(rail, x, 736, 24, 6, HONEY, 3)
    poles = pan(scene, 10560)
    for x in (2500, 6440, 11500):
        bar(poles, x, 442, 39, 871, "#191637FF")
        bar(poles, x+16, 442, 4, 871, "#764969FF")
        line(poles, f"M{x} 400 L{x+240} 92", 18, NIGHT)
        bar(poles, x, 111, 70, 29, NIGHT)


def cabin(scene):
    # Window frame. A moving view sits behind the fixed cabin.
    frame = "M461 38 L1671 38 Q1874 38 1874 242 L1874 655 Q1874 853 1671 853 " \
            "L461 853 Q240 853 240 655 L240 242 Q240 38 461 38Z"
    fill(scene, "M1176 0 L1354 0 L913 876 L735 876Z", "#FFE5DD12")
    fill(scene, "M1384 0 L1420 0 L979 876 L943 876Z", "#FFEACC12")
    fill(scene, "M1838 0 L1960 0 L1519 876 L1397 876Z", "#FFFCD711")
    bar(scene, 124, 520, 273, 1100, INK)
    bar(scene, 960, 982, 1920, 298, "#472B53FF")
    for width, color in [(176, NIGHT), (148, "#BD6965FF"), (130, "#74404DFF"),
                         (103, "#F4AD76FF"), (92, "#472845FF"), (82, NIGHT)]:
        line(scene, frame, width, color)
    bar(scene, 964, 864, 1920, 75, "#713D51FF")
    bar(scene, 964, 840, 1920, 10, "#FFB877FF")
    bar(scene, 964, 903, 1920, 20, INK)

    # Heavy velvet curtain with a gold tie.
    fill(scene, "M0 0 L536 0 Q478 315 284 568 L435 1079 L0 1079Z", "#842444FF", 9)
    for i, color in enumerate(("#AC3052FF", "#CB3A51FF", "#AB2B44FF", "#FA685BFF")):
        x = 119 + 91*i
        fill(scene, f"M{x} 0 L{x+66} 0 Q{x+1} 390 220 565Z", color)
    line(scene, "M525 0 Q469 348 266 572", 13, "#FFA570FF")
    fill(scene, "M0 492 Q181 518 332 467 L341 536 Q228 612 0 575Z", "#F39A46FF", 8)
    line(scene, "M0 507 Q182 533 330 482", 7, HONEY)
    for y, height, color in [(989, 212, INK), (999, 209, "#BA655EFF"), (1015, 214, "#663254FF"),
                             (1046, 228, "#4D2848FF")]:
        bar(scene, 625, y, 1280, height, color, 48)
    fill(scene, "M0 316 Q159 296 211 436 Q232 626 354 1012 L0 1115Z", "#713055FF", 10)
    line(scene, "M0 350 Q132 324 184 468 Q238 741 309 967", 8, "#D96168FF")
    for y in (455, 635, 815):
        line(scene, f"M0 {y} Q85 {y+30} 152 {y-8}", 7, "#53244BFF")
    # The little folding table.
    bar(scene, 1620, 1065, 770, 185, INK, 48)
    bar(scene, 1620, 984, 770, 93, "#A55554FF", 36)
    bar(scene, 1620, 967, 770, 51, "#EF9865FF", 24)
    bar(scene, 1620, 952, 770, 13, HONEY, 6)


def mug(scene):
    cup = scene.group(at=(1575, 970))
    oval(cup, 30, 5, 181, 15, "#64324688")
    line(cup, "M87 -161 C232 -202 206 -48 88 -37", 41, INK)
    line(cup, "M87 -161 C232 -202 206 -48 88 -37", 24, "#DE5348FF")
    fill(cup, "M-122 -197 L122 -197 L107 -32 Q105 10 0 8 Q-105 10 -107 -32Z", "#EF5448FF", 9)
    fill(cup, "M63 -179 L116 -185 L104 -36 Q98 3 0 2 Q57 -1 63 -179Z", "#B42741FF")
    line(cup, "M-92 -155 L-87 -96", 10, "#FF9C6DFF")
    for w, h, ink in [(126, 31, INK), (120, 25, "#FFF2CAFF"), (107, 16, "#63293CFF")]:
        oval(cup, 0, -196, w, h, ink)
    oval(cup, -12, -192, 87, 9, "#AE5D49FF")
    paw = cup.group(at=(-8, -92), rotation=-10)
    fill(paw, "M-35 17 Q0 -47 35 17 Q52 46 0 38 Q-53 46 -35 17Z", "#FFEEB5FF")
    for x, y in [(-38, -16), (-14, -36), (14, -36), (38, -16)]:
        oval(paw, x, y, 10, 13, "#FFEEB5FF")


def steam(i):
    scene = n.Scene(1920, 1080, fps=24)
    vapor = scene.group(at=(1575, 750))
    for j in (-1, 1):
        p = tau*i/18 + j*2.5
        a, b = round(31*cos(p)), round(35*sin(p))
        x = j*27
        fill(vapor, f"M{x} -4 C{x+28+a} -51 {x-23+b} -74 {x+a} -145 "
             f"C{x-51+b} -82 {x+8+a} -38 {x} -4Z", "#FFF2CDAC")
    return scene.freeze()


def snore(i):
    """Redraw the contour and its chalk flecks on three alternating cels."""
    scene = n.Scene(140, 140, fps=24)
    z = scene.group(at=(70, 70))
    d = [
        "M-39 -36 Q4 -43 33 -39 L-35 36 Q0 32 39 34",
        "M-37 -36 Q1 -41 37 -37 L-37 38 Q-7 33 36 37",
        "M-37 -39 Q-3 -41 35 -41 L-38 37 Q4 31 38 35",
    ][i]
    for width, color in [(27, "#3E244AFF"), (18, HONEY), (11, "#FFF2B6FF")]:
        line(z, d, width, color)
    rng = Random(156+i)
    for j in range(14):
        x = rng.randrange(-33, 34)
        y = rng.choice((-39, -x, 35)) + rng.randrange(-4, 5)
        oval(z, x, y, rng.uniform(1, 3), 1.5, "#D3753AB5")
    return scene.freeze()


def drift(film, marks):
    """Float each Z away from the sleeping cat over one and a half seconds."""
    for frame, length, drawing in marks.spans():
        t = frame / marks.duration
        size = .36 + .45*sin(t*pi)
        for start in (116, 128, 140, 152):
            film.place(drawing, start=start+frame, duration=length,
                       at=(890+202*t-70*size, 353-264*t),
                       rotation=-17+27*t, scale=(size, size), opacity=4*t*(1-t))


def window():
    scene = n.Scene(1920, 1080, fps=24, background=NIGHT)
    sky(scene)
    bay(scene)
    cabin(scene)
    mug(scene)
    return scene.freeze()


VIEWS = [
    (0, 67, (0, 0), 1),
    (67, 101, (-70, -52), 1.455),
    (101, 192, (0, 0), 1),
]


def save(folder, film, *, sound=False):
    files = film.files()
    folder.mkdir(parents=True)
    for name, data in files.items():
        (folder / name).write_bytes(data)
    if sound:
        from _sleeper_sound import record

        record(folder / "train.wav")
    (folder / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 24/1 size 1920x1080\n'
        'marker blink at 18f "Blink"\n'
        'marker detail at 67f "Close-up"\n'
        'marker compare at 76f "Compare the two yawns"\n'
        'marker land at 103f "Pillow"\n'
        'marker star at 142f "Shooting star"\n'
        '[0,192) V1 main.nothing\n'
        + ('[0,192) A1 train.wav\n' if sound else ''), encoding="utf-8")
    (folder / "thumbnail.nothing").write_text(
        '<scene width="1920" height="1080" frame-rate="24">\n'
        '  <sequence href="./main.nothing" begin="0f" dur="1f" source-start="71/12s" />\n'
        '</scene>\n', encoding="utf-8")
