"""The bookcase. Push in on the cat, or follow the crumbs with --mouse."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n

import _shelf_art as art


def drawing(*, mouse=False):
    scene = n.Scene(1280, 720, fps=24, background=art.PLUM)
    art.paint(scene)
    lens = scene.camera("shelf")
    x, y, zoom = (447, 485, 3.45) if mouse else (890, 458, 2.55)

    # Settle on the subject, then hold for a moment.
    for prop, start, end in [
        (lens.center_x, 640, x), (lens.center_y, 360, y), (lens.zoom, 1, zoom)
    ]:
        step = (end - start) * 0.08
        prop.linear([(8, start), (18, start + step), (50, end - step), (60, end)],
                    fill="freeze")
    return scene.freeze()


def write_film(folder: Path, *, mouse=False):
    film = drawing(mouse=mouse)
    folder.mkdir(parents=True)
    (folder / "shelf.nothing").write_bytes(film.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker rest at 60f "Which visitor did you notice?"\n'
        "[0,96) V1 shelf.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--mouse", action="store_true", help="show the tiny visitor")
    write_film(**vars(parser.parse_args()))
