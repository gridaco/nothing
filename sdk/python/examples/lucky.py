"""Fifteen lucky cats do the wave. Try --together to change the middle cue."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

import _lucky_stage as stage
from _lucky_cat import COATS, kitten


def parade(*, together=False):
    rows = [
        "rice peach bean sesame chai",
        "sesame chai rice peach bean",
        "peach bean miso chai rice",
    ]
    cats = {name: Shot(name, kitten(name), frames=168) for name in COATS}
    film = Composition(1920, 1080, fps=24)
    stage.open_shop(film)
    for row, names in enumerate(rows):
        for col, name in enumerate(names.split()):
            seat = 3*col + row  # left to right, back to front
            # A delay applies to all plays. Limit it to the middle cue.
            for start, end in [(0, 40), (40, 96), (96, 168)]:
                cat = film.place(cats[name], start=start, source_start=start, duration=end-start)
                stage.frame(cat, row, col)
                cat.delay("blink", frames=(7*seat) % 17)
                cat.delay("twitch", frames=(11*seat) % 19)
                if start == 40 and not together:
                    cat.delay("wave", frames=2*seat)
    stage.finish(film)
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--together", action="store_true")
    parser.add_argument("--sound", action="store_true")
    args = parser.parse_args()
    stage.save(args.folder, parade(together=args.together), sound=args.sound,
               together=args.together)
