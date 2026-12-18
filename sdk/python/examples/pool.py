"""Match a doughnut to a pool float. Try --slide for an alternate transition."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

import _pool_art as art
from _short import save


def edit(*, slide=False):
    doughnut = Shot("doughnut", art.breakfast(), frames=60)
    floatie = Shot("floatie", art.pool(), frames=60)
    film = Composition(1280, 720, fps=24)

    # At frame 48 both rings share the same position, size and rotation.
    if slide:
        film.place(doughnut, start=0, duration=60)
        reveal = film.place(floatie, start=36, duration=60, at=(1280, 0))
        reveal.x.linear([(36, 1280), (42, 1120), (54, 160), (60, 0)], fill="freeze")
    else:
        film.place(doughnut, start=0, duration=48)
        film.place(floatie, start=48, duration=48, source_start=12)
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--slide", action="store_true", help="bring the pool in from the right")
    args = parser.parse_args()
    save(args.folder, edit(slide=args.slide))
