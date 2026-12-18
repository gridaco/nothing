"""Follow the bubbles. Try --level to keep the horizon still."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n

import _reef_art as art


def drawing(*, level=False):
    scene = n.Scene(1280, 720, fps=24)
    art.paint(scene)
    view = scene.camera("swim")

    view.center_x.linear([(12, 640), (24, 760), (40, 1110), (54, 1400), (68, 1550)],
                         fill="freeze")
    view.center_y.linear([(12, 360), (24, 335), (40, 315), (54, 340), (68, 360)],
                         fill="freeze")
    view.zoom.linear([(12, 1), (24, 1.05), (40, 1.16), (54, 1.33), (68, 1.45)],
                     fill="freeze")
    if not level:
        view.roll.linear([(12, 0), (24, -3), (40, -7), (54, 3), (68, 0)], fill="freeze")
    return scene.freeze()


def write_film(folder: Path, *, level=False):
    film = drawing(level=level)
    folder.mkdir(parents=True)
    (folder / "reef.nothing").write_bytes(film.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker drift at 40f "Check the roll"\n'
        "[0,96) V1 reef.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--level", action="store_true", help="remove only the roll")
    write_film(**vars(parser.parse_args()))
