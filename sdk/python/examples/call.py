"""Two friends wave on a video call. Change speakers later with --swap 60."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

import _call_art as art
from _short import save


def edit(*, swap=48):
    fox = Shot("fox", art.drawing(), frames=96)
    bunny = Shot("bunny", art.drawing(rabbit=True), frames=96)
    film = Composition(1280, 720, fps=24)

    def speaker(main, other, start, end):
        # Both calls keep running. Only their size and position change.
        timing = dict(start=start, duration=end-start, source_start=start)
        film.place(main, **timing)
        return film.place(other, **timing, at=(884, 44), scale=(0.275, 0.275))

    preview = speaker(fox, bunny, 0, swap)
    speaker(bunny, fox, swap, 96)
    preview.x.linear([(0, 1280), (6, 868), (9, 884)], fill="freeze")
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--swap", type=int, default=48, help="first frame with the bunny in front")
    args = parser.parse_args()
    try:
        save(args.folder, edit(swap=args.swap))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
