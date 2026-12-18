"""Check Station's cut points against the saved placements and direct source samples."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python", "TypeScript")
CUTS = {"Short cut": "first.nothing", "Long cut": "main.nothing"}
FRAMES = (1, 2, 8, 9, 26, 27, 28, 32, 39)
COLUMNS = ("Film frame", *CUTS)
GAP = "—"


def frames(path: Path) -> dict[int, int]:
    """Map each active film frame to its train frame without asking either SDK."""
    root = ET.parse(path).getroot()
    if root.tag != "scene" or root.get("frame-rate") != "24" or len(root) != 2:
        raise ValueError("expected a 24 fps scene with two placements")
    active = {}
    for index, sequence in enumerate(root):
        if sequence.tag != "sequence" or sequence.get("href") != "./train.nothing":
            raise ValueError("both placements must share train.nothing")
        begin, duration, head = (sequence.attrib[key] for key in ("begin", "dur", "source-start"))
        if not (begin.endswith("f") and duration.endswith("f") and head.endswith("s")):
            raise ValueError("expected placement frames and an exact source time")
        start, count, source = int(begin[:-1]), int(duration[:-1]), 24 * Fraction(head[:-1])
        if source.denominator != 1 or not (0 <= source < source + count <= 48):
            raise ValueError("expected whole source frames within the 48-frame train")
        if index == 1 and (start, count, source) != (32, 8, 0):
            raise ValueError("the return must play source frames 0 through 7 at film frames 32 through 39")
        for offset in range(count):
            if start + offset in active:
                raise ValueError("arrival overlaps the return")
            active[start + offset] = int(source) + offset
    return active


def check(folder: Path, rows):
    if any(row[cut] != GAP and type(row[cut]) is not int for row in rows for cut in CUTS):
        raise ValueError("expected a source frame or a dash for both cuts")
    entries = {"train": folder / "train.nothing", **{cut: folder / name for cut, name in CUTS.items()}}
    train = ET.parse(entries["train"]).getroot()
    motion, = train.findall("group/animate[@attributeName='translate-x']")
    if (train.get("frame-rate") != "24" or len(motion) != 2 or motion[0].get("ease") != "linear"
            or [(k.get("frame"), k.get("value")) for k in motion] != [("0", "26"), ("47", "214")]):
        raise ValueError("train.nothing must move four pixels per frame at 24 fps")
    for cut in CUTS:
        active = frames(entries[cut])
        for row in rows:
            at = row["Film frame"]
            actual = active.get(at, GAP)
            if actual != row[cut]:
                raise ValueError(f"{entries[cut].name} frame {at}: expected source {row[cut]}, got {actual}")
    return entries


def pictures(entries, rows, sample):
    heads = sorted({row[cut] for row in rows for cut in CUTS if row[cut] != GAP})
    controls = dict(zip(heads, sample(entries["train"], heads), strict=True))
    with TemporaryDirectory() as tmp:
        blank = Path(tmp) / "blank.nothing"
        blank.write_bytes(b'<scene width="240" height="120" frame-rate="24"/>')
        controls[GAP], = sample(blank, [0])
    if len(set(controls.values())) != len(controls):
        raise ValueError("the train must visibly move between the selected source frames")
    for cut in CUTS:
        # Seek back to the arrival after the return.
        images = sample(entries[cut], FRAMES, seek=9)
        for row, image in zip(rows, images, strict=True):
            if image != controls[row[cut]]:
                raise ValueError(f"{entries[cut].name} frame {row['Film frame']} differs from source {row[cut]}")
