"""Replace a sunset in both cuts, keeping the pause and the later in-point."""

from argparse import ArgumentParser
import os
from pathlib import Path

import nothing as n
from nothing.delivery import deliver, inspect
from nothing.timeline import Timeline


def sunset(color):
    sky = n.Scene(320, 180, fps=24, background="#422D65FF")
    sun = sky.circle(at=(160, 38), r=30, fill=color)
    sun.y.linear([(0, 38), (35, 108)], fill="freeze")
    sky.rect(at=(160, 148), width=320, height=64, fill="#1B1A40FF")
    return sky.freeze()


def save(folder, files):
    for name, data in files.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


parser = ArgumentParser(description=__doc__)
parser.add_argument("--folder", type=Path, default=Path("sunset"))
parser.add_argument("--take", type=Path, help="trusted 320 × 180 drawing or silent movie at 24 fps")
args = parser.parse_args()
if args.take and args.take.suffix not in (".nothing", ".mp4"):
    parser.error("use a .nothing drawing or .mp4 movie")
root = args.folder
root.mkdir()
cut = Timeline(320, 180, fps=24)
cut.place("sketch.nothing", start=0, duration=12)
cut.place("sketch.nothing", start=16, duration=12, source_start=24)
cut.marker("return", at=16)
save(root / "first", cut.files(drawings={"sketch.nothing": sunset("#DBD1E7FF")}))

incoming = args.take
if incoming is None:
    incoming = root / "approved.nothing"
    incoming.write_bytes(sunset("#FFAB54FF").ncf())
source = "takes/final" + incoming.suffix
revision = cut.replace_source("sketch.nothing", source)
ending = revision.excerpt(start=16, duration=12)
files = revision.files(timelines={"ending": ending})

folder = root / "review"
cli = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")
if cli:
    receipt = deliver(folder, files, assets={source: incoming}, executable=cli)
    receipt.verify(folder, executable=cli)
    first, again = inspect(folder, executable=cli).uses(source)
    print("Source heads", first.source_start, again.source_start)
else:
    save(folder, {**files, source: incoming.read_bytes()})
    print("Draft only. Set NOTHING_BIN to check the delivery with the native CLI.")
