"""Pop. Switch to --lime for a second flavor, keeping the same choreography."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.edit import Composition, Shot

import _pop_art as art


STAR = """<svg xmlns="http://www.w3.org/2000/svg" width="36" height="48">
  <path d="M18 0Q19 22 36 24Q19 26 18 48Q17 26 0 24Q17 22 18 0Z"/>
</svg>
"""


def fizz(scene, spacing):
    trail = scene.path("M74 915C329 995 1054 532 998 349")
    ink = trail.stroke(art.CREAM, width=35, end=0)
    stars = ink.brush("./spark.svg", type="scatter", spacing=spacing, seed=18, size_variation=.62)
    ink.end.linear([(0, 0), (18, 0), (42, 1)], fill="freeze")
    ink.start.linear([(56, 0), (82, 1)], fill="freeze")
    stars.phase.linear([(0, -120), (120, 240)])


def spot(*, lime=False, spacing=95):
    scene = n.Scene(1080, 1080, fps=24)
    art.studio(scene)
    fruit = art.LIME if lime else art.YUZU
    far = scene.group(at=(208, 273), scale=(1.02, .9))
    far.x.linear([(0, -190), (14, -75), (26, 167), (38, 225), (68, 162), (94, -190)], fill="freeze")
    far.y.linear([(0, 700), (23, 340), (41, 218), (65, 284), (94, 680)], fill="freeze")
    far.rotation.linear([(0, -80), (120, 130)])
    art.fruit(far, fruit)
    sprig = art.leaf(scene, 822, 226, 1.17, -11)
    sprig.rotation.linear([(0, 10), (39, -18), (75, 12), (120, 10)])

    can = scene.group(at=(540, 510))
    can.rotation.linear([(0, -10), (14, -16), (32, 9), (44, 14), (76, 6), (104, -14), (120, -10)])
    can.y.linear([(0, 517), (12, 560), (28, 473), (40, 451), (55, 478), (86, 536), (120, 517)])
    art.can(can, lime=lime)

    near = scene.group(at=(858, 805), scale=(1.29, 1.12))
    near.x.linear([(0, 1310), (16, 1190), (36, 854), (55, 877), (76, 1005), (93, 1310)], fill="freeze")
    near.y.linear([(0, 191), (22, 528), (42, 764), (62, 806), (93, 642)], fill="freeze")
    near.rotation.linear([(0, 94), (120, -142)])
    art.fruit(near, fruit)
    art.leaf(scene, 261, 788, 1.1, -131).rotation.linear([(0, -163), (45, -123), (120, -163)])
    fizz(scene, spacing)
    return scene.freeze()


def save(folder, drawing):
    shot = Shot("spot", drawing, frames=120)
    film = Composition(1080, 1080, fps=24)
    film.place(shot, start=0, duration=120)
    cover = Composition(1080, 1080, fps=24)
    cover.place(shot, start=0, duration=1, source_start=48)

    folder.mkdir(parents=True)
    (folder / "spark.svg").write_text(STAR, encoding="utf-8")
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    (folder / "thumbnail.nothing").write_bytes(cover.files()["main.nothing"])
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1080x1080\n"
        'marker lift at 18f "Lift"\nmarker label at 48f "Check the label"\n'
        'marker settle at 104f "Settle"\n[0,120) V1 main.nothing\n', encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--lime", action="store_true")
    parser.add_argument("--spacing", type=float, default=95, help="distance between sparkles")
    args = parser.parse_args()
    save(args.folder, spot(lime=args.lime, spacing=args.spacing))
