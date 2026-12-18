"""By Air. Try --detour for a longer first leg or --late to land ten frames later."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.animation import Spline
from nothing.recipes import vertex_progress
from nothing.timeline import Timeline
from nothing.timing import beat, sequence

import _by_air_art as art


def flight(detour):
    """Sample each cubic, keeping both visits to the same crossing."""
    points = [art.NIB]

    def arc(b, c, d):
        a = points[-1]
        for step in range(1, 81):
            t = step / 80
            u = 1 - t
            points.append(tuple(round(u**3*w + 3*u*u*t*x + 3*u*t*t*y + t**3*z, 3)
                                for w, x, y, z in zip(a, b, c, d)))

    crossing = (449, 260)
    if detour:
        arc((272, 237), (318, 219), (318, 173))
        arc((318, 90), (195, 115), (195, 215))
        arc((195, 390), (289, 399), crossing)
    else:
        arc((282, 155), (320, 372), crossing)
    first = len(points) - 1
    arc((566, 158), (565, 84), (511, 84))
    arc((480, 84), (472, 118), (449, 118))
    arc((426, 118), (418, 84), (387, 84))
    arc((333, 84), (332, 158), crossing)
    second = len(points) - 1
    arc((569, 364), (603, 76), art.SEAL)
    return points, first, second


def by_air(*, detour=False, late=False):
    times = sequence(beat("launch", 29), beat("heart", 27),
                     beat("glide", 25 if late else 15), beat("press", 19)).at(7, by=107)
    start, cross = times["launch"]
    back, land = times["glide"]
    glint = 55

    scene = n.Scene(960, 540, fps=24)
    art.desk(scene, glint)
    points, first, second = flight(detour)
    route = scene.polyline(points)
    ink = route.stroke(art.BLUE, width=4, join="round", cap="round", end=0)
    art.bloom(route.at_vertex(first), cross)
    # Cast the shadow from an unrotated parent so it keeps falling to the right.
    flight_layer = route.attached().group()
    plane = flight_layer.group().locate(along=0, orient="auto")
    art.fold(flight_layer, plane, start, cross, back, land)

    distance = vertex_progress(points)
    keys = [(start, 0), (cross, distance[first]), (back, distance[second]), (land, 1)]
    ease = [Spline(.23, 0, .8, .76), Spline(.15, .29, .85, .71), Spline(.31, .3, .68, 1)]
    for prop in ink.end, plane.along:
        prop.animate(keys, ease=ease, fill="freeze")

    art.press(route.at_vertex(len(points) - 1), land)
    film = Timeline(960, 540, fps=24, name="By Air")
    film.place("letter.nothing", start=0, duration=108)
    film.marker("crossing", at=cross, label="Plane meets the ink star")
    film.marker("glint", at=glint, label="Nib catches the light")
    film.marker("return", at=back, label="Plane closes the heart at the same star")
    film.marker("delivery", at=land, label="Press the seal")
    return film.files(drawings={"letter.nothing": scene.freeze()})


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--detour", action="store_true")
    parser.add_argument("--late", action="store_true")
    args = parser.parse_args()
    files = by_air(detour=args.detour, late=args.late)
    args.folder.mkdir(parents=True)
    for name, data in files.items():
        (args.folder / name).write_bytes(data)
