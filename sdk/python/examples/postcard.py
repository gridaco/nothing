"""Three seeds fall in turn and bloom together. Try --delay 20.

The right seed normally lands last. Delaying the middle one moves the
whole bloom from frame 36 to 44. Compare frames 15, 40 and 72.
"""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.timing import beat, parallel, sequence, wait

from _postcard_art import garden, plant


def timing(delay=6):
    drops = parallel(
        beat("left", 24),
        sequence(wait(delay), beat("middle", 24)),
        sequence(wait(12), beat("right", 24)),
    )
    return sequence(drops, beat("bloom", 20), wait(6), beat("wink", 6)).at(0, by=95)


def write_film(folder: Path, *, delay=6):
    times = timing(delay)
    page = n.Scene(1280, 720, fps=24, background="#282373FF")
    garden(page)
    for name, x, height, color in [
        ("left", 276, 255, "#FF667EFF"),
        ("middle", 640, 352, "#FFB613FF"),
        ("right", 1004, 255, "#ACA1FFFF"),
    ]:
        plant(page, x, height, color, times[name], times["bloom"], times["wink"])

    folder.mkdir(parents=True)
    (folder / "postcard.nothing").write_bytes(page.freeze().ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        "[0,96) V1 postcard.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--delay", type=int, default=6, help="middle seed's start frame")
    args = parser.parse_args()
    try:
        write_film(args.directory, delay=args.delay)
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
