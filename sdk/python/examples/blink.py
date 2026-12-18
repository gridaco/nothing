"""The cat tries not to blink. Use --together to put both waits on one page."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.recipes import Word, cue, during, pages

import _blink_art as art
from _short import save_scene


WORDS = (
    Word("first", "Wait…", 0, 16),
    Word("second", "Wait…", 22, 37),
    Word("warning", "Don't", 44, 57),
    Word("blink", "blink!", 60, 82),
)


def drawing(*, together=False):
    scene = art.backdrop()
    breaks = ("warning",) if together else ("second", "warning")
    for page in pages(WORDS, break_before=breaks):
        layer = during(scene, start=page[0].start, end=page[-1].end)
        line = layer.text("", at=(640, 619), font="Avenir Next", size=95,
                          anchor="middle", weight=800, fill=art.PAPER)
        for i, word in enumerate(page):
            copy = (" " if i else "") + word.text
            span = cue(line, copy, start=word.start, end=word.end,
                       active=art.HONEY, idle=art.PAPER)
            if word.id == "blink":
                span.size.linear([(60, 95), (67, 117), (74, 95)])
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--together", action="store_true")
    args = parser.parse_args()
    save_scene(args.folder, drawing(together=args.together))
