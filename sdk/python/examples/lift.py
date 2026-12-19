"""Last Lift. Try --early to wave one second sooner, keeping the cable car on time."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot

import _lift_art as art


CABLE = "M-160 397Q600 367 1360 40"


def ride(*, early=False):
    page = n.Scene(1200, 1200, fps=24)
    art.alpine_sky(page)
    art.peaks(page)
    art.snow(page, 136, 396, 3)

    cable = page.path(CABLE)
    cable.stroke(art.INK, width=14)
    cable.stroke("#62647EFF", width=4)
    wheels = art.hanger(cable)
    car = cable.attached(along=.5).group()
    for part in (wheels, car):
        part.along.animate([(0, .18), (68, .5), (144, .83)], ease=art.SOFT)
    car.rotation.animate([(0, -4), (24, 4), (48, -4)], ease=art.SOFT, repeat=3)
    art.cabin_shell(car)

    window = car.sequence("./cub.nothing", start=0, duration=144, at=(-255, 269))
    window.mask().rect(at=(255, 130), width=510, height=260, radius=40)
    if early:
        window.slip(source_start=seconds(1))

    art.cabin_trim(car)
    art.foreground(page)
    return page.freeze()


def save(folder, *, early=False):
    shot = Shot("ride", ride(early=early), frames=144)
    film = Composition(1200, 1200, fps=24)
    film.place(shot, start=0, duration=144)
    cover = Composition(1200, 1200, fps=24)
    cover.place(shot, start=0, duration=1, source_start=72)

    folder.mkdir(parents=True)
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    (folder / "cub.nothing").write_bytes(art.passenger().ncf())
    (folder / "thumbnail.nothing").write_bytes(cover.files()["main.nothing"])
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1200x1200\n"
        'marker arrival at 0f "Arrival"\nmarker paw at 30f "Compare the wave"\n'
        'marker cover at 72f "Cover"\nmarker exit at 138f "Departure"\n'
        "[0,144) V1 main.nothing\n", encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--early", action="store_true")
    args = parser.parse_args()
    save(args.folder, early=args.early)
