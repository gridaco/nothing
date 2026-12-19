"""Check both sunset placements, the four-frame gap and the independent ending."""

from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python",)
FRAMES = (0, 11, 12, 15, 16, 27)
COLUMNS = ("Film frame", "Source frame", "Ending frame")
GAP = "–"


def check(folder: Path, rows):
    root = folder / "sunset"
    first, review = root / "first", root / "review"
    ending = review / "ending"
    approved = review / "takes/final.nothing"
    if approved.read_bytes() != (root / "approved.nothing").read_bytes():
        raise ValueError("the received sunset must reach review unchanged")

    for cut, source, color in ((first, "sketch.nothing", "#DBD1E7FF"),
                               (review, "takes/final.nothing", "#FFAB54FF"),
                               (ending, "../takes/final.nothing", "#FFAB54FF")):
        lines = (cut / "composition.timeline").read_text(encoding="utf-8").splitlines()
        if cut == ending:
            wanted = ["marker return at 0f", f"[0,12) V1 {source} in 24"]
        else:
            wanted = ["marker return at 16f", f"[0,12) V1 {source}", f"[16,28) V1 {source} in 24"]
        if lines != ["#timeline 0.9", "composition fps 24/1 size 320x180", *wanted]:
            raise ValueError(f"{cut.name}: check both windows and the return marker")
        sun, = ET.parse(cut / source).findall("shape[circle]/fill/paint/solid")
        if sun.get("color") != color:
            raise ValueError(f"{cut.name}: unexpected sun color")
    for frame, row in zip(FRAMES, rows, strict=True):
        head, excerpt = (frame, GAP) if frame < 12 else (GAP, GAP)
        if frame >= 16:
            head, excerpt = 24 + frame - 16, frame - 16
        if row["Source frame"] != head or row["Ending frame"] != excerpt:
            raise ValueError(f"frame {frame}: check the source and the rebased ending")
    return {"First": first, "Review": review, "Ending": ending}


def pictures(entries, rows, sample):
    with TemporaryDirectory() as tmp:
        empty = Path(tmp) / "gap.nothing"
        empty.write_bytes(b'<scene width="320" height="180" frame-rate="24" background="#000000FF"/>')
        gap, = sample(empty, [0])
    heads = [r["Source frame"] for r in rows if r["Source frame"] != GAP]
    for take, source in (("First", "sketch.nothing"), ("Review", "takes/final.nothing")):
        cut = entries[take]
        images = dict(zip(heads, sample(cut / source, heads), strict=True))
        images[GAP] = gap
        if len(set(images.values())) != len(images):
            raise ValueError(f"{take}: the sunset must be moving in both windows")
        for picture, row in zip(sample(cut, FRAMES, seek=11), rows, strict=True):
            if picture != images[row["Source frame"]]:
                raise ValueError(f"{take} frame {row['Film frame']}: expected source {row['Source frame']}")
        if take == "Review" and sample(entries["Ending"], [0, 11]) != (images[24], images[35]):
            raise ValueError("the recipient's excerpt lost its source head")
