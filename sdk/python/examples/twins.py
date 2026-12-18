"""Two copies of Miso. The right cat blinks later and waves in sync."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

from booth import take


def rehearsal(*, delay=6):
    cat = Shot("miso", take(), frames=96)
    film = Composition(1440, 720, fps=24)
    film.place(cat, start=0, duration=96, scale=(2/3, 2/3))
    right = film.place(cat, start=0, duration=96, at=(720, 0), scale=(2/3, 2/3))
    right.delay("blink", frames=delay)
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--delay", type=int, default=6)
    args = parser.parse_args()
    files = rehearsal(delay=args.delay).files()
    args.folder.mkdir(parents=True)
    for name, data in files.items():
        (args.folder / name).write_bytes(data)
    (args.folder / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 24/1 size 1440x720\n'
        'marker quick at 20f "Quick blink"\n'
        'marker slow at 70f "Slow blink"\n'
        '[0,96) V1 main.nothing\n', encoding="utf-8")
