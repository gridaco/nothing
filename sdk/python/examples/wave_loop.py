"""Ask for the cover first. Deliver a self-contained two-second loop."""

import sys
from fractions import Fraction
from math import sin, tau
from pathlib import Path

import nothing as n


def wave(t: Fraction, amplitude=40) -> n.Drawing:
    page = n.Scene(320, 200, background="#101820FF")
    for i in range(16):
        y = 100 + amplitude * sin(tau * (i / 16 + t / 2))
        page.circle(r=5, at=(10 + 20 * i, y), fill="white")
    return page.freeze()


def write_film(folder: Path):
    loop = n.Source(duration=2, fps=24, sample=wave)
    (cover,) = loop.request(frames=[36])
    folder.mkdir(parents=True)
    (folder / "cover.nothing").write_bytes(cover.ncf())

    # The film uses one still per frame. Keep the cover we already computed.
    rows = ["#timeline 0.9", "composition fps 24/1 size 320x200"]
    for frame in range(48):
        name = "cover.nothing"
        if frame != 36:
            (drawing,) = loop.request(frames=[frame])
            name = f"wave-{frame:02}.nothing"
            (folder / name).write_bytes(drawing.ncf())
        rows.append(f"[{frame},{frame + 1}) V1 {name}")
    (folder / "composition.timeline").write_text(
        "\n".join(rows) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    write_film(Path(sys.argv[1]))
