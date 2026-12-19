"""Write a note in one continuous stroke. Try --finish 62."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.timing import beat, sequence, wait

import _hello_art as art


# One cubic path. Each line continues from the endpoint above it.
HELLO = (
    "M 222 417 "
    "C 323 374 432 162 369 175 C 308 188 288 422 286 434 "
    "C 316 352 396 268 386 362 C 369 502 557 361 509 315 "
    "C 458 267 394 487 558 416 C 668 371 752 143 678 178 "
    "C 608 211 556 496 702 413 C 811 350 876 148 811 181 "
    "C 744 215 688 502 854 394 C 854 323 935 278 958 333 "
    "C 992 410 868 473 860 393 C 854 332 923 286 951 331 "
    "C 973 364 1000 363 1043 326"
)


def drawing(finish=72):
    if type(finish) is not int or finish <= 6:
        raise ValueError("finish must be an integer frame after 6")
    times = sequence(beat("write", finish - 6), wait(4), beat("swash", 14)).at(6, by=95)
    start, end = times["write"]
    progress = [(start, 0), (end, 1)]

    page = n.Scene(1280, 720, fps=24, background="#456CE9FF")
    paper = art.notebook(page)
    word = paper.group(at=(0, 14)).path(HELLO)
    ink = word.stroke(art.INK, width=26, cap="round", join="round", end=0)
    ink.end.linear(progress, fill="freeze")

    # Keep the pencil at a comfortable writing angle through every turn.
    hand = word.attach()
    hand.along.linear(progress, fill="freeze")
    art.pencil(hand, end)

    a, b = times["swash"]
    underline = paper.path("M 312 505 Q 557 452 935 493")
    underline.stroke(art.PINK, width=15, cap="round", end=0).end.linear(
        [(a, 0), (b, 1)], fill="freeze"
    )
    return page.freeze()


def write_film(folder: Path, *, finish=72):
    film = drawing(finish)
    folder.mkdir(parents=True)
    (folder / "hello.nothing").write_bytes(film.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker lettering at 48f "Check the pencil tip"\n'
        "[0,96) V1 hello.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--finish", type=int, default=72, help="last writing frame")
    try:
        write_film(**vars(parser.parse_args()))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
