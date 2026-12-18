"""From afternoon to night. Try --fade 0 for a hard cut."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

import _camp_art as art
from _short import save


def edit(*, fade=12, daylight=54):
    # Reserve six extra frames after the day shot and before the night shot.
    day = Shot("day", art.drawing(), frames=daylight)
    night = Shot("night", art.drawing(night=True), frames=54)

    film = Composition(1280, 720, fps=24)
    a = film.place(day, start=0, duration=48)
    b = film.place(night, start=48, duration=48, source_start=6)
    film.dissolve(a, b, frames=fade)
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--fade", type=int, default=12, help="dissolve length in frames")
    parser.add_argument("--daylight", type=int, default=54, help="usable day frames, try 53")
    args = parser.parse_args()
    try:
        save(args.folder, edit(fade=args.fade, daylight=args.daylight))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
