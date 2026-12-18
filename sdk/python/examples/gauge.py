"""Put two revisions of the same animated gauge next to each other in time."""

import sys
from pathlib import Path

import nothing as n


def add_gauge(page):
    left, y = 40, 100
    initial = 80
    bar = page.rect(
        at=(left, y), anchor=(0, 0.5), width=initial, height=40, fill="#009988FF"
    )
    width = bar.width.linear([(8, initial), (20, 140)], fill="freeze")
    bar.circle(r=8, uv=(1, 0.5), fill="white")
    page.circle(r=3, at=(left + initial, y), fill="red")
    return width


def versions():
    page = n.Scene(320, 200, fps=24, background="#101820FF")
    width = add_gauge(page)
    original = page.freeze()
    width.set_key(frame=20, value=180)
    return original, page.freeze()


def write_film(folder: Path):
    original, revised = versions()
    folder.mkdir(parents=True)
    (folder / "original.nothing").write_bytes(original.ncf())
    (folder / "revised.nothing").write_bytes(revised.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 320x200\n"
        "[0,24) V1 original.nothing\n"
        "[24,48) V1 revised.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    write_film(Path(sys.argv[1]))
