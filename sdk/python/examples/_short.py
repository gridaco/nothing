"""Save one four-second example in a fresh folder."""

from pathlib import Path

from nothing import Drawing
from nothing.edit import Composition


def save(folder: Path, film: Composition):
    _write(folder, film.files())


def save_scene(folder: Path, drawing: Drawing):
    _write(folder, {"main.nothing": drawing.ncf()})


def _write(folder, files):
    folder.mkdir(parents=True)
    for name, payload in files.items():
        (folder / name).write_bytes(payload)
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        'marker middle at 48f "Compare the two edits"\n'
        "[0,96) V1 main.nothing\n",
        encoding="utf-8",
    )
