"""First visitor. Use --gentle for a lighter landing on the same flower."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.animation import Spline
from nothing.edit import Composition, Shot

import _visit_art as art

SOFT = Spline(.42, 0, .58, 1)


def visit(*, gentle=False):
    page = n.Scene(1200, 1200, fps=24)
    art.meadow(page)
    plant = page.group()
    root = plant.group(name="root", pivot=(540, 1220))
    stem = root.group(name="stem", pivot=(540, 820))
    bend = plant.morph("bend")
    bend.drive_angle(root, stem, [(0, 0), (47, 0), (80, 1)])
    art.stalk(plant, root, stem, bend)

    # Bind straight. Only the tip gets position keys.
    flower = plant.group(name="flower", at=(540, 420))
    plant.ik((root, stem), tip=(540, 420), target=flower, bend="ccw")
    flower.x.animate([(0, 510), (32, 555), (54, 590), (80, 626),
                      (96, 616), (119, 474), (144, 510)], ease=SOFT)
    landing = 511 if gentle else 624
    flower.y.animate([(0, 478), (32, 454), (54, 466), (66, landing),
                      (76, landing-22), (96, landing), (116, 434), (144, 478)], ease=SOFT)

    petals = flower.group(name="petals")
    art.daisy(petals, bend)
    flower.spring([petals], frequency=1.55, damping=.38, reach=208)
    eyes = petals.group(name="watch")
    shut = petals.group(name="happy")
    smile = petals.morph("smile")
    smile.weight.hold([(0, 0), (63, 1), (102, 0)])
    petals.pose(smile, parts=[eyes, shut], fade=2)

    bee = flower.group(name="bee")
    bee.x.animate([(0, 845), (28, 402), (43, 358), (60, 124),
                   (96, 124), (113, 337), (144, 894)], ease=SOFT)
    bee.y.animate([(0, -110), (22, -259), (36, -169), (48, -348),
                   (60, -274), (96, -274), (115, -313), (144, -130)], ease=SOFT)
    art.visitor(bee)
    art.gaze(eyes, shut, bee)
    art.foreground(page)
    return page.freeze()


def save(folder, *, gentle=False):
    shot = Shot("flower", visit(gentle=gentle), frames=144)
    film = Composition(1200, 1200, fps=24)
    film.place(shot, start=0, duration=144)
    cover = Composition(1200, 1200, fps=24)
    cover.place(shot, start=0, duration=1, source_start=74)
    folder.mkdir(parents=True)
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    (folder / "thumbnail.nothing").write_bytes(cover.files()["main.nothing"])
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1200x1200\n"
        'marker touch at 60f "Touchdown"\nmarker cover at 74f "Smile"\n'
        'marker departure at 102f "Departure"\n[0,144) V1 main.nothing\n',
        encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--gentle", action="store_true")
    args = parser.parse_args()
    save(args.folder, gentle=args.gentle)
