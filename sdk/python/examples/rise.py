"""Rise and Shine. Try --late to give the robot on the right a little more sleep."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.edit import Composition, Shot
from _short import save


def box(parent, x, y, w, h, r, paint):
    return parent.rect(at=(x, y), width=w, height=h, radius=r, fill=paint)


def robot():
    ink, shell, honey = "#222143FF", "#FFF2CDFF", "#FAB56DFF"
    aqua, mint, peach = "#45B7B0FF", "#AEFFDDFF", "#FF8076FF"
    room = n.Scene(640, 720, fps=24, background="#49487AFF")

    # A starry window above a shared worktop.
    for x, y, s in [(98, 207, 1), (544, 117, .65), (193, 91, .46), (574, 364, .8)]:
        star = room.group(at=(x, y), scale=(s, s))
        star.path("M0 -23 Q2 -2 16 0 Q2 2 0 23 Q-2 2 -16 0 Q-2 -2 0 -23 Z", fill=shell)
    box(room, 320, 612, 640, 216, 0, "#CF7962FF")
    box(room, 320, 509, 640, 10, 0, honey)
    for x, y, w in [(90, 610, 86), (142, 632, 46), (524, 562, 106), (410, 661, 126)]:
        box(room, x, y, w, 6, 3, "#FFA17AFF")
    room.ellipse(at=(320, 583), rx=175, ry=26, fill="#75394D88")

    # Little boots, mittens and a heart-shaped grille.
    bot = room.group(at=(320, 0), name="Pip")
    wake = bot.morph("wake", min=0, max=1)
    for side in (-1, 1):
        box(bot, side*66, 560, 95, 55, 25, ink)
        box(bot, side*66, 552, 95, 46, 22, aqua)
        bot.circle(at=(side*119, 481), r=36, fill=ink)
        bot.circle(at=(side*125, 473), r=33, fill=aqua)
    box(bot, 0, 478, 222, 145, 48, honey)
    box(bot, 0, 465, 222, 145, 48, shell)
    bot.path("M0 520 L-24 496 C-44 474 -12 455 0 478 C12 455 44 474 24 496 Z", fill=peach)

    # The head lifts as the eyelids open.
    head = bot.group(at=(0, 337))
    head.y.target(wake, 295)
    box(head, 0, -144, 14, 80, 7, ink)
    head.circle(at=(0, -186), r=25, fill=peach)
    head.circle(at=(-6, -193), r=8, fill=shell)
    box(head, 0, 5, 404, 92, 42, ink)
    box(head, 0, -6, 404, 92, 42, aqua)
    box(head, 0, 5, 352, 242, 79, honey)
    box(head, 0, -9, 352, 236, 79, shell)
    box(head, 0, 0, 306, 168, 58, ink)
    for side in (-1, 1):
        box(head, side*103, 29, 39, 15, 7, peach)
        eye = head.ellipse(at=(side*72, 0), rx=25, ry=5, fill=mint)
        eye.rx.target(wake, 19)
        eye.ry.target(wake, 32)
        eye.ry.target(wake, 7, at=.4)
        eye.y.target(wake, -10)
    head.path("M-15 23 Q0 41 15 23").stroke(mint, width=7, cap="round")
    return Shot("pip", room.freeze(), frames=96)


def pair():
    pip = robot()
    film = Composition(1280, 720, fps=24)
    left = film.place(pip, start=0, duration=96)
    right = film.place(pip, start=0, duration=96, at=(640, 0))
    for copy in (left, right):
        copy.parameter("wake", [(0, 0), (48, 1)])
    return film, right


def take(*, late=False):
    film, right = pair()
    if late:
        right.parameter("wake", [(48, 0), (80, 1)])
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--late", action="store_true")
    args = parser.parse_args()
    save(args.folder, take(late=args.late))
