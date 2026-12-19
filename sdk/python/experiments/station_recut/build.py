"""Write the five-shot Station controls into one fresh directory."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.delivery import deliver

import art
from cut import EARLY, ORIGINAL, assemble, chapters, hold, shorten


def build(root):
    root.mkdir(parents=True)
    drawings = {
        "crossing.nothing": art.crossing(False),
        "express.nothing": art.crossing(True),
        "window.nothing": art.window(),
        "caption.nothing": art.caption(),
        "harbor.nothing": art.harbor(),
    }
    audio = {"bed.wav": art.noise(air=False), "air.wav": art.noise(air=True)}

    def save(name, draft, keys, *, sound=True):
        film = chapters(*draft)
        files = film.files(drawings={**drawings, "sign.nothing": art.sign(keys)})
        if sound:
            files.update(audio)
        return deliver(root / name, files)

    approved = save("original", assemble(), ORIGINAL)
    save("crop", assemble(48), ORIGINAL)
    listed = save("list", assemble(48), EARLY)

    draft = assemble()
    shorten(draft[1], 48)
    revised = hold(ORIGINAL, old=60, new=48, tail=9)
    handled = save("handles", draft, revised)
    assert handled.sha256 == listed.sha256

    save("silent-original", assemble(sound=False), ORIGINAL, sound=False)
    save("silent-recut", assemble(48, sound=False), EARLY, sound=False)
    approved.verify(root / "original")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    build(parser.parse_args().root)
