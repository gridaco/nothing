"""Twist. A three-second loop with staggered turns and one shared return."""

from pathlib import Path
import sys

import nothing as n
from nothing.timing import beat, parallel, sequence, wait


def twist():
    turns = [sequence(wait(2 * i), beat(f"tile{i}", 24)) for i in range(12)]
    times = sequence(parallel(*turns), beat("return", 20)).at(3, by=71)

    scene = n.Scene(720, 720, fps=24, background="#FF928DFF")
    stack = scene.group(at=(360, 360))
    a, b = times["return"]
    stack.rotation.linear([(a, 0), (b, -90)], fill="freeze")
    colors = ["#231445FF", "#FFF4C8FF", "#FA493EFF", "#FFAA9FFF"]
    for i in range(12):
        start, end = times[f"tile{i}"]
        layer = stack.group()
        layer.rotation.linear([(start, 0), (end, 90)], fill="freeze")
        side = 500 - 40 * i
        layer.rect(at=(0, 0), width=side, height=side, radius=side / 7,
                   fill=colors[i % len(colors)])
    return scene.freeze()


def write_film(folder: Path):
    drawing = twist()
    folder.mkdir(parents=True)
    (folder / "twist.nothing").write_bytes(drawing.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 720x720\n[0,72) V1 twist.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    write_film(Path(sys.argv[1]))
