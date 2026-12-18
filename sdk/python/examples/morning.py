"""A word wakes up. Try --word sunshine --at 32."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.timing import beat

import _morning_art as art
from _short import save_scene


def drawing(*, word="morning", at=16):
    # Leave room for the word to settle before both words fade away.
    start, end = beat("greeting", 16).at(at, by=76)["greeting"]
    scene = art.backdrop()
    title = scene.group()
    title.opacity.linear([(76, 1), (88, 0)], fill="freeze")
    line = title.text("", at=(640, 552), anchor="middle", font="Avenir Next",
                      size=126, weight=800, fill=art.INK)
    first = line.span("Good", fill="#233D3B00")
    first.fill.linear([(0, "#233D3B00"), (8, art.INK)], fill="freeze")

    last = line.span(" " + word + "!", fill="#EB4A2100")
    last.fill.linear([(start, "#EB4A2100"), (start+8, "#EB4A21FF")], fill="freeze")
    last.size.linear([(start, 126), (start+7, 142), (start+12, 122), (end, 126)])
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--word", default="morning")
    parser.add_argument("--at", type=int, default=16)
    args = parser.parse_args()
    try:
        save_scene(args.folder, drawing(word=args.word, at=args.at))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
