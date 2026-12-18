"""A send confirmation. Try --late to give the transfer one more second."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing import paint
from nothing.animation import Spline, seconds
from _short import save_scene


def sent(*, late=False):
    page = n.Scene(1280, 720, fps=24)
    paper = paint.radial((0, -100), 780, [(0, "#FFFFCFFF"), (1, "#FFD633FF")])
    page.rect(at=(640, 360), width=1280, height=720, fill=paper)

    duration = 3 if late else 2
    done, frame = seconds(duration), 24 * duration
    pill = page.rect(at=(640, 360), width=528, height=164, radius=82, fill="#191738FF")
    pill.box_shadow("#7B481F55", dy=24, sigma=19)
    pill.width.animate([(done, 528), (frame+6, 375), (frame+12, 402)],
                       ease=Spline(.2, .8, .25, 1), fill="freeze")

    label = pill.attached(u=0, v=.5).text("Sending", at=(58, 26), font="Arial",
                                         size=78, weight=700, fill="white")
    label.value.hold([(0, "Sending"), (done, "Sent")], fill="freeze")

    icon = pill.attached(u=1, v=.5).group(at=(-84, 0))
    ring = icon.circle(at=(0, 0), r=46, fill="#403C67FF")
    ring.paints[0].color.hold([(0, "#403C67FF"), (done, "#5BF3BBFF")], fill="freeze")
    progress = ring.stroke("#5BF3BBFF", width=8, cap="round", end=0)
    progress.end.linear([(0, 0), (done, 1)], fill="freeze")
    check = icon.path("M-21 1L-6 16L23 -15").stroke("#191738FF", width=11,
                                                     cap="round", join="round", end=0)
    check.end.linear([(done, 0), (frame+8, 1)], fill="freeze")
    return page.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--late", action="store_true")
    args = parser.parse_args()
    save_scene(args.folder, sent(late=args.late))
