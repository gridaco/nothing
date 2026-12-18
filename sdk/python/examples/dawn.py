"""Dawn. Grow a skyline from one baseline and keep the sunset in place."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing import paint
from _short import save_scene


def dawn(*, peak=320):
    page = n.Scene(1280, 720, fps=24, background="#1C103DFF")
    page.circle(at=(640, 358), r=284, fill="#FF583980").blur(96)
    sun = paint.linear((0, -208), (0, 208), [(0, "#FFF8B7FF"), (1, "#FF773DFF")])
    page.circle(at=(640, 358), r=208, fill=sun)
    for x, y in [(303, 251), (408, 116), (858, 190), (953, 322)]:
        page.path("M0 -14Q0 0 10 0Q0 0 0 14Q0 0 -10 0Q0 0 0 -14Z",
                  fill="white").transform(at=(x, y))

    dusk = paint.linear((0, -340), (0, 0), [(0, "#F93266FF"), (1, "#301041FF")])
    for i, height in enumerate([92, 153, 107, 205, 130, 97, 216, peak, 232, 142, 89]):
        bar = page.rect(at=(290+70*i, 590), anchor=(.5, 1), width=62, height=16,
                        corners=(31, 31, 4, 4), fill=dusk)
        start = 3*i
        bar.height.linear([(start, 16), (start+12, height), (start+16, .94*height),
                           (start+20, height), (80-i, height), (94-i, 16)])
    return page.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--peak", type=int, default=320)
    args = parser.parse_args()
    save_scene(args.folder, dawn(peak=args.peak))
