"""Verify a single completion cue shared by the copy, geometry and check mark."""

from pathlib import Path
from xml.etree import ElementTree as ET


WRITERS = ("Python",)
FRAMES = (0, 48, 54, 60, 72, 78, 84)
COLUMNS = ("Frame", "First", "Width", "Late", "Late width")


def check(folder: Path, rows):
    entries = {"First": folder / "first", "Late": folder / "late"}
    for take, width, done in (("First", "Width", 48), ("Late", "Late width", 72)):
        scene = ET.parse(entries[take] / "main.nothing")
        pill, = scene.findall("shape[group]")
        label, = pill.findall("shape[@u='0'][@v='0.5']/text")
        icon, = pill.findall("group[@u='1'][@v='0.5']")
        if label.get("x") != "58" or icon.get("translate-x") != "-84":
            raise ValueError(f"{take}: keep the label and icon anchored at opposite edges")
        cue = f"{done // 24}s"
        if [key.get("time") for key in pill.iter("key") if "time" in key.attrib] != [cue] * 5:
            raise ValueError(f"{take}: all five tracks must share the cue at {cue}")
        words = label.findall("animate[@attributeName='value'][@fill='freeze']/key")
        if [(k.get("value"), k.get("time"), k.get("ease")) for k in words] != [
            ("Sending", None, "hold"), ("Sent", cue, None)
        ]:
            raise ValueError(f"{take}: hold Sending until {cue}, then hold Sent")
        keys = pill.findall("rect/animate[@attributeName='width'][@fill='freeze']/key")
        if [(k.get("time") or k.get("frame"), k.get("value")) for k in keys] != [
            (cue, "528"), (str(done + 6), "375"), (str(done + 12), "402")
        ]:
            raise ValueError(f"{take}: preserve the twelve-frame bounce")
        for row in rows:
            frame = row["Frame"]
            word = "Sending" if frame < done else "Sent"
            size = 528 if frame <= done else 375 if frame == done + 6 else 402
            if (row[take], row[width]) != (word, size):
                raise ValueError(f"{take} frame {frame}: expected {word} at width {size}")
    return entries


def pictures(entries, rows, sample):
    first, late = [sample(entry, FRAMES, seek=54) for entry in entries.values()]
    if first[0] != late[0] or first[3] == late[3] or first[3] != late[-1]:
        raise ValueError("keep the opening and final picture, change frame 60")
    if first[1:4] != late[4:] or len(set(first[1:4])) != 3:
        raise ValueError("the same three states should arrive 24 frames later")
