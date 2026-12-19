"""The lucky cat shop. Original scenery and motion for Nothing, CC0."""

from math import sin, tau
from random import Random

import nothing as n
from nothing.edit import Shot

from _lucky_cat import GOLD, INK, LEMON, MILK, PINK, RED, WHITE, WINE
from _lucky_cat import fill, line, move, oval, shine

AQUA = "#059D9DFF"
# A close-up on Miso, pull back to see the wave, and match the opening pose.
ZOOM = [(0, 1.85), (17, 1.85), (21, 1.78), (25, 1.51), (31, 1.11),
        (35, 1.01), (39, 1), (137, 1), (143, 1.04), (151, 1.41),
        (159, 1.78), (165, 1.85), (168, 1.85)]


def camera(layer, x, y, scale=1, flip=1, *, row=2):
    # Interpolate both the position and zoom with the same keys.
    move(layer.x, *((f, 960 + (x-960)*z) for f, z in ZOOM))
    # The rear two rows come up from behind Miso as the lens pulls back.
    offsets = [
        [1620, 1620, 1200, 536, -18, 6, 0, 0, 33, 632, 1570, 1620, 1620],
        [1160, 1160, 1100, 575, 42, -19, 0, 0, 71, 616, 1160, 1160, 1160],
        [0]*len(ZOOM),
    ]
    move(layer.y, *((f, y*z - (z-1)*1062 + dy)
                    for (f, z), dy in zip(ZOOM, offsets[row], strict=True)))
    move(layer.scale_x, *((f, scale*flip*z) for f, z in ZOOM))
    move(layer.scale_y, *((f, scale*z) for f, z in ZOOM))


def frame(layer, row, col):
    scale = [.79, .86, .91][row]
    x = 960 + (col-2) * [365, 380, 393][row]
    y = [248, 536, 846][row] + [5, -6, 0, 6, -4][(row+col) % 5]
    if (row, col) == (1, 2):
        y, scale = 508, .80
    if (row, col) == (2, 2):
        y, scale = 806, 1.11
    flip = -1 if (col + row) % 2 else 1
    camera(layer, x-300*scale*flip, y-320*scale, scale, flip, row=row)


def lantern(scene, x, drop):
    lamp = scene.group(at=(x, -9))
    move(lamp.rotation, *((t, 5*sin((t % 84)/84*tau + x)) for t in range(0, 169, 7)))
    line(lamp, f"M0 0 L0 {drop+85}", 4)
    body = lamp.group(at=(0, drop))
    fill(body, "M-7 53 L7 53 L16 91 Q0 96 -16 91Z", RED, 4)
    line(body, "M-6 57 L6 57", 6, LEMON)
    body.rect(at=(0, 0), width=51, height=111, radius=7, fill=INK)
    fill(body, "M-23 -44 C-58 -26 -58 26 -23 44 L23 44 C58 26 58 -26 23 -44Z", RED, 5)
    oval(body, 0, 0, 30, 44, "#FF5A35FF")
    for y in (-28, -10, 10, 28):
        w = 37 if abs(y) == 28 else 46
        line(body, f"M{-w} {y} Q0 {y+9} {w} {y}", 3, "#BF154C99")
    shine(body, 0, 2, 23, LEMON)
    line(body, "M-32 -21 L-36 -13", 5, MILK)


def open_shop(film):
    scene = n.Scene(1920, 1080, fps=24, background=AQUA)
    # Overlapping scallops in the cloth behind the cats.
    for row in range(8):
        for x in range(-96+(row % 2)*96, 2050, 192):
            wave = scene.group(at=(x, 44+row*138))
            for r in (94, 70, 46):
                line(wave, f"M{-r} 0 Q0 {2*r} {r} 0", 6, "#77E0C951")
    for i, x in enumerate((40, 412, 777, 1143, 1508, 1880)):
        lantern(scene, x, 107 if i in (0, 5) else 77)
    for x in range(220, 1800, 365):
        shine(scene, x, 53, 21, LEMON)
        shine(scene, x-32, 72, 8, WHITE)
        scene.circle(at=(x+31, 40), r=5, fill=MILK)
    for x in (552, 1368):
        lantern(scene, x, 540)
    for x, y, size in [(688, 589, 19), (1240, 573, 22), (827, 503, 12), (1081, 504, 10),
                       (647, 675, 9), (1221, 686, 10), (945, 550, 24)]:
        star = shine(scene, x, y, size)
        move(star.opacity, *((t, .66+.32*sin((t % 42)/42*tau + x)) for t in range(0, 169, 3)))
    camera(film.place(Shot("shop", scene.freeze(), frames=168), start=0, duration=168), 0, 0)


def burst(scene):
    rng = Random(252)
    for i in range(44):
        start = 106 + i % 8
        end = start + rng.randint(23, 39)
        gravity = .9
        side = (-1, 1)[i % 2]
        speed = rng.uniform(7, 38) * side
        x = rng.uniform(-50, 110) if side == 1 else rng.uniform(1810, 1970)
        y = rng.uniform(80, 1020)
        piece = scene.group(opacity=0)
        color = rng.choice([LEMON, RED, WHITE, PINK, GOLD])
        if i % 4:
            piece.rect(at=(0, 0), width=9, height=25, radius=2, fill=color)
        else:
            shine(piece, 0, 0, 21, color)
        piece.opacity.linear([(start, 0), (start+3, 1), (end-6, 1), (end, 0)])
        piece.x.linear([(start, x), (end, x+speed*(end-start))])
        velocity = rng.uniform(19, 46)
        piece.y.linear([(start+t, y-velocity*t+gravity*t*t)
                        for t in [*range(0, end-start, 3), end-start]])
        piece.rotation.linear([(start, 0), (end, rng.randint(240, 740)*side)])


def finish(film):
    scene = n.Scene(1920, 1080, fps=24)
    for y, color in [(1046, INK), (1052, GOLD), (1058, WINE), (1063, RED)]:
        scene.rect(at=(960, y), width=1920, height=40, anchor=(.5, 0), fill=color)
    heart = scene.group(at=(731, 681), rotation=-16, scale=(0, 0))
    fill(heart, "M0 32 C-100 -30 -26 -73 0 -25 C27 -73 92 -24 0 32Z", RED, 5)
    line(heart, "M-30 -18 Q-29 -26 -21 -26", 6, MILK)
    heart.y.linear([(6, 695), (11, 613), (17, 593), (22, 555)])
    heart.x.linear([(6, 706), (12, 631), (21, 671)])
    for axis in (heart.scale_x, heart.scale_y):
        axis.linear([(6, 0), (10, 1.18), (13, .87), (16, 1), (21, 0)])
    burst(scene)
    camera(film.place(Shot("rail", scene.freeze(), frames=168), start=0, duration=168), 0, 0)


def save(folder, film, *, together=False, sound=False):
    folder.mkdir(parents=True)
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    if sound:
        from _lucky_foley import record
        record(folder / "paws.wav", together=together)
    (folder / "thumbnail.nothing").write_text(
        '<scene width="1920" height="1080" frame-rate="24">\n'
        '  <sequence href="./main.nothing" begin="0f" dur="1f" source-start="55/12s" />\n'
        '</scene>\n', encoding="utf-8")
    (folder / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 24/1 size 1920x1080\n'
        'marker wink at 12f "Miso"\n'
        'marker wave at 54f "Pass it on"\n'
        'marker cheer at 110f "All paws up"\n'
        '[0,168) V1 main.nothing\n'
        + ('[0,168) A1 paws.wav\n' if sound else ''), encoding="utf-8")
