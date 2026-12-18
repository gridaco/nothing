"""A bilingual night train title. Try --via daegu."""

from argparse import ArgumentParser
from pathlib import Path

import _express_art as art
from _short import save_scene


STOPS = {"daejeon": "대전  Daejeon", "daegu": "대구  Daegu"}


def drawing(*, via="daejeon"):
    scene = art.backdrop()
    scene.text("N I G H T   E X P R E S S", at=(640, 119), font="Avenir Next",
               size=24, weight=600, anchor="middle", fill="#FFDB94FF")
    stop = scene.text("", at=(640, 234), font="Apple SD Gothic Neo",
                      size=102, weight=700, anchor="middle", fill="#FFF6DFFF")
    stop.value.hold([(0, "서울  Seoul"), (32, STOPS[via]), (64, "부산  Busan")],
                    fill="freeze")
    stop.size.linear([(0, 94), (24, 102), (32, 92), (56, 102),
                      (64, 92), (88, 102)], fill="freeze")
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--via", choices=STOPS, default="daejeon")
    args = parser.parse_args()
    save_scene(args.folder, drawing(via=args.via))
