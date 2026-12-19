"""Are we there yet? Delay the close-up by half a second with --cut 48."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n

import _coast_art as art


def drawing(cut=36):
    scene = n.Scene(1280, 720, fps=24)
    drive = [(0, 340), (96, 1396)]

    wide = scene.camera("wide")
    wide.center_x.linear([(0, 640), (96, 1216)])
    window = scene.camera("window", center=(340, 402), zoom=3.4)
    window.center_x.linear(drive)
    scene.cut(to=window, at=cut)
    scene.cut(to=wide, at=78)

    art.shore(scene)
    van = scene.group(at=(340, 472))
    van.x.linear(drive)
    art.van(van)
    return scene.freeze()


def caption():
    # A second scene has its own view. The text stays fixed on screen.
    card = n.Scene(1280, 720)
    card.rect(at=(640, 630), width=414, height=76, radius=38, fill=art.INK)
    card.text("Are we there yet?", at=(640, 643), anchor="middle",
              font="Arial", size=40, weight=700, fill=art.CREAM)
    return card.freeze()


def write_film(folder: Path, *, cut=36):
    film = drawing(cut)
    folder.mkdir(parents=True)
    (folder / "drive.nothing").write_bytes(film.ncf())
    (folder / "caption.nothing").write_bytes(caption().ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker compare at 42f "Check the view under the caption"\n'
        "[0,96) V1 drive.nothing\n"
        "[20,72) V2 caption.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--cut", type=int, default=36, help="first frame of the close-up, 1–77")
    try:
        write_film(**vars(parser.parse_args()))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
