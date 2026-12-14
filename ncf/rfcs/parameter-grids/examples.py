"""Write the same drawings in all three study representations."""

from copy import deepcopy
from pathlib import Path
import sys

import arcade
import fold
from table import Axis, blend, encode, lower

HERE = Path(__file__).resolve().parent
KINDS = ("ordinary", "sdk", "table")
INPUTS = {"arcade": ("turn", "pitch"), "map": ("fold-x", "fold-y")}


def move_pair(drawings, owner, xy, point, delta):
    data = drawings[owner][xy]["points"]
    for i, change in enumerate(delta, point * 2):
        data[i] += change


def versions(subject):
    a, b = INPUTS[subject]
    axes = Axis(a, (-1, 0, 1), ("left", "center", "right")), Axis(b, (-1, 0, 1), ("down", "level", "up"))
    if subject == "arcade":
        source, drawings = arcade.build()
        first, point = "face", arcade.CHEEK
        second, rim, delta = "ear", arcade.EAR_RIM, (-8, -8)
    else:
        source, drawings = fold.build()
        first, point = "paper", 3
        second, rim, delta = "route", 5, (12, -12)
    yield "base", source, drawings, axes
    for name, xy in (("corner", (1, 1)), ("neutral", (0, 0))):
        copy = deepcopy(drawings)
        move_pair(copy, first, xy, point, (8, -8))
        yield name, source, copy, axes

    # Only this one column is new. Never rebuild a drawing already in the file.
    expanded = deepcopy(drawings)
    for owner, table in drawings.items():
        for y in axes[1].stops:
            expanded[owner][.25, y] = {"points": [round(n, 8) for n in blend(axes, table, .25, y)]}
    axes = Axis(a, (-1, 0, .25, 1), ("left", "center", "extra", "right")), axes[1]
    yield "inserted", source, expanded, axes
    edited = deepcopy(expanded)
    move_pair(edited, second, (.25, 1), rim, delta)
    yield "ear", source, edited, axes


def save(folder, kind, stage, source):
    if kind == "table":
        (folder / f"table-{stage}.xml").write_text(source)
        source = lower(source)
    (folder / f"{kind}-{stage}.nothing").write_text(source)


def generate(out):
    for subject in INPUTS:
        folder = out / subject
        folder.mkdir(parents=True)
        if subject == "arcade":
            (folder / "art").symlink_to(arcade.RIG / "art", target_is_directory=True)
        for name, template, drawings, axes in versions(subject):
            for kind in KINDS:
                save(folder, kind, name, encode(template, drawings, axes, kind))


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
