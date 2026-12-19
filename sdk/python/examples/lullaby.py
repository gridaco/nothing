"""Sleep Tight. Try --dense to double the density of the stars."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing import paint
from _short import save_scene

SPARK = """<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
  <path fill="#000000" d="M16 0 Q18 14 32 16 Q18 18 16 32 Q14 18 0 16 Q14 14 16 0 Z"/>
</svg>
"""


def sky(*, spacing: float = 59):
    night = n.Scene(1280, 720, fps=24)
    dusk = paint.linear((0, 0), (0, 720), [
        (0, "#101438FF"), (.45, "#343778FF"), (.78, "#876DAEFF"), (1, "#F5AAC4FF"),
    ])
    night.rect(at=(0, 0), anchor=(0, 0), width=1280, height=720, fill=dusk)

    # Two low banks of cloud leave the middle of the sky open.
    night.path("M0 506 Q92 478 164 558 Q271 524 328 621 Q432 592 527 666 "
               "Q704 609 832 651 Q887 562 997 586 Q1049 492 1155 515 "
               "Q1205 431 1280 444 V720 H0 Z", fill="#625498FF")
    night.path("M0 570 Q121 544 204 643 Q336 608 425 687 Q545 662 653 706 "
               "Q774 634 901 672 Q982 594 1080 622 Q1130 536 1280 548 "
               "V720 H0 Z", fill="#36346DFF")

    pillow = night.group(at=(306, 310))
    halo = paint.radial((0, 0), 280, [
        (0, "#FFBB8070"), (.4, "#FFAF7936"), (1, "#FFAB8000"),
    ])
    pillow.circle(at=(0, 0), r=280, fill=halo)
    moon = pillow.boolean("subtraction", fill=paint.linear(
        (0, -108), (0, 108), [(0, "#FFFDE0FF"), (1, "#FFCF86FF")]))
    moon.circle(at=(0, 0), r=108)
    moon.circle(at=(55, -39), r=102)
    moon.drop_shadow("#FFDC89AA", sigma=16)
    pillow.path("M-87 -9 Q-74 3 -61 -9 Q-74 13 -87 -9 Z", fill="#7A4B50FF")
    pillow.ellipse(at=(-79, 13), rx=13, ry=7, fill="#FF977DAA")

    # Reveal whole stamps along the arc. Keep the sky still for the last beat.
    arc = night.path("M388 301 C552 80 903 95 1084 410")
    ink = arc.stroke("#FFF3BCFF", width=28, end=0)
    stars = ink.brush("spark.svg", type="scatter", spacing=spacing, seed=7,
                      size_variation=.28, angle_variation=10)
    ink.end.linear([(6, 0), (90, 1)], fill="freeze")
    arc.drop_shadow("#FFD594AA", sigma=6)
    return night, stars


def save(folder, *, dense=False):
    night, _ = sky(spacing=29.5 if dense else 59)
    save_scene(folder, night.freeze())
    (folder / "spark.svg").write_text(SPARK, encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--dense", action="store_true")
    args = parser.parse_args()
    save(args.folder, dense=args.dense)
