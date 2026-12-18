"""Keep the bee, skin, constraints and cover bound to the edited flower."""

from pathlib import Path
from xml.etree import ElementTree as ET


WRITERS = ("Python",)
FRAMES = (54, 66, 76, 96)
COLUMNS = ("Frame", "First target y", "Gentle target y")


def check(folder: Path, rows):
    entries = {"First": folder / "first", "Gentle": folder / "gentle"}
    protected = []
    for take, entry in entries.items():
        scene = ET.parse(entry / "flower.nothing")
        if (scene.find(".//ik[@bones='root stem'][@target='flower']") is None
                or len(scene.findall(".//skin[@bones='root stem']")) != 3
                or scene.find(".//morph[@id='bend']/drive[@from='root'][@to='stem']") is None
                or scene.find(".//group[@id='flower']/spring[@bones='petals']") is None):
            raise ValueError(f"{take}: keep the flower rig connected")
        motion, = scene.findall(".//group[@id='flower']/animate[@attributeName='translate-y']")
        for row in rows:
            frame = row["Frame"]
            key, = motion.findall(f"key[@frame='{frame}']")
            target = row[f"{take} target y"]
            if int(key.attrib["value"]) != target:
                raise ValueError(f"{take} frame {frame}: expected target y = {target}")
            if frame != 54:
                del key.attrib["value"]
        files = ("composition.timeline", "main.nothing", "thumbnail.nothing")
        protected.append((ET.tostring(scene.getroot()), [(entry / name).read_bytes() for name in files]))
    if protected[0] != protected[1]:
        raise ValueError("only the three landing keys may change")
    return entries


def pictures(entries, rows, sample):
    frames = [54, 66, 74, 76, 96]
    first, gentle = [sample(entry, frames, seek=74) for entry in entries.values()]
    if first[0] != gentle[0] or any(a == b for a, b in zip(first[1:], gentle[1:], strict=True)):
        raise ValueError("keep the approach and change the landing")
    for entry, cover in zip(entries.values(), (first[2], gentle[2]), strict=True):
        if sample(entry / "thumbnail.nothing", [0])[0] != cover:
            raise ValueError(f"{entry.name}: the cover must match film frame 74")
