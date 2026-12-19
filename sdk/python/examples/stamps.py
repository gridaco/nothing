"""Two stamps, one punch. Switch to --tabs to keep the opaque black dots."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.edit import Composition, Shot

from _keyhole_art import FPS, FRAMES, move, sky
from _keyhole_sea import sea
from _stationery import paper, postmark


def punch(count):
    """Black dots grow across the boundary of an opaque white square."""
    scene = n.Scene(640, 640, fps=FPS)
    scene.rect(at=(320, 320), width=600, height=600, fill="white")
    step = 600 / count
    for side in range(4):
        row = scene.group(at=(320, 320), rotation=90*side)
        for i in range(count):
            dot = row.group(at=((i+.5)*step-300, -300))
            dot.circle(at=(0, 0), r=step*.31, fill="#000000FF")
            f = 18 + 10*side + round(10*i/count)
            for prop in (dot.scale_x, dot.scale_y):
                move(prop, (0, 0), (f, 0), (f+3, 1), (118, 1), (132, 0))
    return scene.freeze()


def pair(*, mode="luminance", fine=False):
    film = Composition(1600, 960, fps=FPS)
    film.place(Shot("paper", paper(), frames=FRAMES), start=0, duration=FRAMES)

    die = Shot("punch", punch(18 if fine else 12), frames=FRAMES+16)
    whale = Shot("ocean", sea(), frames=FRAMES)
    for name, left, slip, facing in [("day", 120, 16, 1), ("night", 840, 0, -1)]:
        stamp = film.matte(die, mode=mode, at=(left, 160),
                           start=0, duration=FRAMES, source_start=slip)
        light = Shot(name, sky(dawn=name == "day"), frames=FRAMES)
        for picture in (light, whale):
            stamp.place(picture, start=0, duration=FRAMES,
                        at=(left+320-480*facing, 146), scale=(.75*facing, .75))

    film.place(Shot("postmark", postmark(), frames=FRAMES), start=0, duration=FRAMES)
    return film


def save(folder, film):
    files = film.files()
    folder.mkdir(parents=True)
    for name, data in files.items():
        (folder / name).write_bytes(data)
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\ncomposition fps 24/1 size 1600x960\n"
        'marker first at 13f "First edge"\n'
        'marker both at 66f "Both stamps"\n'
        '[0,144) V1 main.nothing\n', encoding="utf-8")
    (folder / "thumbnail.nothing").write_text(
        '<scene width="1600" height="960" frame-rate="24">\n'
        '  <sequence href="./main.nothing" begin="0f" dur="1f" source-start="11/4s" />\n'
        '</scene>\n', encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--tabs", action="store_true", help="read alpha instead of luminance")
    parser.add_argument("--fine", action="store_true", help="make more, smaller perforations")
    args = parser.parse_args()
    save(args.folder, pair(mode="alpha" if args.tabs else "luminance", fine=args.fine))
