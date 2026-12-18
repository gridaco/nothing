"""One comet, one closed path. Compare frames 0 and 72 in orbit.nothing."""

from pathlib import Path
from random import Random
import sys

import nothing as n


def night(scene):
    stars = Random(17)
    for _ in range(130):
        point = stars.randrange(1280), stars.randrange(720)
        scene.circle(at=point, r=stars.choice([1, 2, 3]), fill="#AAAFFFFF")
    for point in [(120, 138), (410, 101), (876, 605), (1136, 542), (329, 374)]:
        star = scene.group(at=point)
        star.opacity.linear([(0, 1), (stars.randrange(18, 55), 0.25), (72, 1)], fill="freeze")
        star.path("M0 -18 Q1 0 13 0 Q1 0 0 18 Q-1 0 -13 0 Q-1 0 0 -18 Z",
                  fill="#FFEBBFFF")


def saturn(sky):
    # Draw the far side of the ring behind the planet and the near half over it.
    ring = "M270 0 C270 99 -270 99 -270 0 C-270 -99 270 -99 270 0 Z"
    back = sky.path(ring)
    back.stroke("#AD64BCFF", width=32)
    back.stroke("#F582A2FF", width=15)
    sky.circle(at=(0, 0), r=153, fill="#FF895CFF")
    sky.path("M-146 -45 Q0 29 146 -45 Q0 86 -146 -45 Z", fill="#FFB966FF")
    sky.path("M-116 -98 Q0 -42 116 -98 Q0 -26 -116 -98 Z", fill="#FFE588FF")
    sky.path("M0 -153 C85 -153 153 -85 153 0 C153 85 85 153 0 153 "
             "Q-52 153 -99 117 C107 149 145 -83 0 -153 Z", fill="#B92D78AB")
    front = sky.path(ring)
    front.stroke("#FFBA76FF", width=32, cap="round", end=0.5)
    front.stroke("#FFF1B8FF", width=15, cap="round", end=0.5)


def drawing() -> n.Drawing:
    scene = n.Scene(1280, 720, fps=24, background="#10143FFF")
    night(scene)
    sky = scene.group(at=(640, 360), rotation=-17)
    saturn(sky)

    orbit = sky.path(
        "M500 0 C500 127 276 230 0 230 C-276 230 -500 127 -500 0 "
        "C-500 -127 -276 -230 0 -230 C276 -230 500 -127 500 0 Z"
    )
    guide = orbit.stroke("#565EA5FF", width=2)
    guide.color.linear([(0, "#565EA5FF"), (36, "#888EDBFF"), (72, "#565EA5FF")],
                       fill="freeze")

    # Each shorter, brighter streak ends at the same point as the comet.
    lap = [(0, 0), (72, 1)]
    colors = ["#4166DFFF", "#3A95FFFF", "#31BFFFFF", "#41DEFFFF", "#68F8FFFF", "#D2FEFFFF"]
    for i, color in enumerate(colors):
        length = (len(colors) - i) / 32
        tail = orbit.stroke(color, width=4 + 4 * i, cap="round", start=-length, end=0)
        tail.start.linear([(frame, p - length) for frame, p in lap], fill="freeze")
        tail.end.linear(lap, fill="freeze")

    comet = orbit.attach(orient="auto")
    comet.along.linear(lap, fill="freeze")
    for radius in range(68, 15, -6):
        comet.circle(at=(0, 0), r=radius, fill="#60FDFF18")
    comet.path("M40 0 Q4 3 0 30 Q-4 4 -62 0 Q-4 -4 0 -30 Q4 -3 40 0 Z", fill="white")
    return scene.freeze()


def write_film(folder: Path):
    film = drawing()
    folder.mkdir(parents=True)
    (folder / "orbit.nothing").write_bytes(film.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1280x720\n[0,72) V1 orbit.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    write_film(Path(sys.argv[1]))
