"""Cross the river. Try --detour, then --detour --keep-speed."""

from argparse import ArgumentParser
from math import dist
from pathlib import Path

import nothing as n

import _delivery_art as art


def streets(bridge):
    return [(160, 280), (360, 280), (360, bridge),
            (920, bridge), (920, 280), (1120, 280)]


def drawing(*, detour=False, keep_speed=False):
    points = streets(520 if detour else 160)
    length = sum(dist(a, b) for a, b in zip(points, points[1:]))
    travel = round(length / 20) if keep_speed else 60
    arrival = 8 + travel
    progress = [(8, 0), (arrival, 1)]

    page = n.Scene(1280, 720, fps=24, background=art.MILK)
    art.town(page.group())
    route = page.polyline(points)
    route.stroke("#D6CEC0FF", width=22, join="round", cap="round")
    stripe = route.stroke(art.BLUE, width=16, join="round", end=0)
    stripe.end.linear(progress, fill="freeze")
    stripe.color.linear([(arrival, art.BLUE), (arrival + 6, art.LEAF)], fill="freeze")
    stripe.width.linear([(arrival, 16), (arrival + 4, 25), (arrival + 10, 16)], fill="freeze")

    for i in (0, 2, 3, 5):
        art.stop(route.at_vertex(i))
    arrow = route.attach(orient="auto")
    arrow.along.linear(progress, fill="freeze")
    art.arrowhead(arrow)
    art.delivered(page, arrival)
    return page.freeze()


def write_film(folder: Path, *, detour=False, keep_speed=False):
    film = drawing(detour=detour, keep_speed=keep_speed)
    folder.mkdir(parents=True)
    (folder / "delivery.nothing").write_bytes(film.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker crossing at 38f "Compare the river crossing"\n'
        "[0,96) V1 delivery.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--detour", action="store_true", help="use the south bridge")
    parser.add_argument("--keep-speed", action="store_true", help="travel 20 units per frame")
    write_film(**vars(parser.parse_args()))
