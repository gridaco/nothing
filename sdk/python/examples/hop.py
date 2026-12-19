"""Mochi's leap. Change how long each drawing stays on screen."""

from argparse import ArgumentParser
from fractions import Fraction
from pathlib import Path

from nothing.edit import Composition, Shot
from nothing.exposure import Sheet

import _hop_art as art


# Read left to right. Each number holds one drawing for that many frames.
DIRECTED = (
    6, 3, 2, 2, 2, 1,         # look up, then crouch
    1, 1, 1, 2, 2, 2,         # spring off the ground
    2, 2, 2, 1, 1, 1,         # float, then reach for the grass
    1, 2, 2, 2, 3, 4,         # squash, bounce, settle
)
TIMING = {"directed": DIRECTED, "twos": (2,) * 24, "ones": (1,) * 24}


def hop(holds=DIRECTED):
    sheet = Sheet(zip(range(1, 25), holds, strict=True))
    film = Composition(1440, 900, fps=24)
    field = Shot("meadow", art.meadow(), frames=sheet.duration)
    film.place(field, start=0, duration=sheet.duration)
    for start, length, number in sheet.spans():
        cel = Shot(f"cel-{number:02}", art.rabbit(number), frames=length)
        film.place(cel, start=start, duration=length)
    return film, sheet


def save(folder, holds=DIRECTED):
    film, sheet = hop(holds)
    starts = {number: start for start, _, number in sheet.spans()}
    folder.mkdir(parents=True)
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1440x900\n"
        f'marker crouch at {starts[5]}f "Crouch"\n'
        f'marker leap at {starts[13]}f "Over the daisy"\n'
        f'marker touch at {starts[18]}f "Touch down"\n'
        f"[0,{sheet.duration}) V1 main.nothing\n", encoding="utf-8")
    (folder / "thumbnail.nothing").write_text(
        '<scene width="1440" height="900" frame-rate="24">\n'
        '  <sequence href="./main.nothing" begin="0f" dur="1f" '
        f'source-start="{Fraction(starts[13], 24)}s" />\n</scene>\n', encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--timing", choices=TIMING, default="directed")
    args = parser.parse_args()
    save(args.folder, TIMING[args.timing])
