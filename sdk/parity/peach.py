"""Check the two downloaded Peach projects against the guide's eye poses."""

from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


# (rx, ry) in screen order. The first blink narrows an eye vertically.
# The second beat also widens it. These values are independent of peach.py.
OPEN, BLINK, SQUEEZE = (13, 28), (13, 5), (21, 5)
POSES = {
    "Both blink": (BLINK, BLINK),
    "Both squeeze shut": (SQUEEZE, SQUEEZE),
    "Right eye winks": (OPEN, SQUEEZE),
    "Both open": (OPEN, OPEN),
}
WRITERS = ("Python",)
COLUMNS = ("Frame", "First", "Revised")
FRAMES = {14: "blink", 55: "squeeze", 66: None}


def eyes(scene):
    pair = [scene.find(f"./group/group/shape[@translate-x='{x}']/ellipse") for x in (-71, 71)]
    if None in pair:
        raise ValueError("expected one eye on each side of the face")
    return pair


def radii(eye, control):
    attrs = eye.attrib
    if control:
        target = eye.find(f"morph-target[@morph='{control}'][@at='1']")
        if target is not None:
            attrs = attrs | target.attrib
    return int(attrs["rx"]), int(attrs["ry"])


def check_edit(first, revised):
    # The sampled weights are endpoints or a flat hold. No interpolation required.
    for name, keys in (("blink", [(12, 0), (14, 1), (16, 0)]),
                       ("squeeze", [(44, 0), (48, 1), (62, 1), (66, 0)])):
        track = first.find(f".//morph[@id='{name}']/animate[@attributeName='weight']")
        if track is None or [(int(k.attrib["frame"]), int(k.attrib["value"])) for k in track] != keys:
            raise ValueError(f"first: check {name} timing")
    left = eyes(first)[0]
    target = left.find("morph-target[@morph='squeeze']")
    if target is None:
        raise ValueError("first: the left eye must squeeze")
    left.remove(target)
    # Removing the child changes indentation only within this ellipse.
    ET.indent(left)
    ET.indent(eyes(revised)[0])
    if ET.tostring(first) != ET.tostring(revised):
        raise ValueError("revised: only the left eye's squeeze target should change")


def check(folder: Path, rows):
    takes = {"First": folder / "first", "Revised": folder / "revised"}
    first, revised = [ET.parse(take / "main.nothing").getroot() for take in takes.values()]
    timeline, retake = [(take / "composition.timeline").read_text(encoding="utf-8") for take in takes.values()]
    if (timeline != retake or "composition fps 24/1 size 1280x720" not in timeline.splitlines()
            or "[0,96) V1 main.nothing" not in timeline.splitlines()):
        raise ValueError("keep the same 96-frame timeline at 24 fps in both projects")
    for row in rows:
        frame = row["Frame"]
        for take, scene in (("First", first), ("Revised", revised)):
            pose = row[take]
            actual = tuple(radii(eye, FRAMES[frame]) for eye in eyes(scene))
            if not isinstance(pose, str) or actual != POSES.get(pose):
                raise ValueError(f"{take} frame {frame}: expected {pose}, got eye radii {actual}")
    check_edit(first, revised)
    return takes


def pictures(takes, rows, sample):
    scene = ET.parse(takes["First"] / "main.nothing").getroot()
    # Keep the rest of the shot moving. Place static eyes at each reviewed
    # size so two equally broken renders cannot pass by agreeing.
    original, wink = [sample(take, list(FRAMES)) for take in takes.values()]
    with TemporaryDirectory() as tmp:
        control = Path(tmp) / "eyes.nothing"
        for row, a, b in zip(rows, original, wink, strict=True):
            frame = row["Frame"]
            if (a != b) != (frame == 55):
                raise ValueError(f"only frame 55 should differ among the samples, check frame {frame}")
            for take, actual in (("First", a), ("Revised", b)):
                if take == "Revised" and a == b:
                    continue
                for eye, (rx, ry) in zip(eyes(scene), POSES[row[take]], strict=True):
                    eye.clear()
                    eye.attrib.update(rx=str(rx), ry=str(ry))
                control.write_bytes(ET.tostring(scene))
                if sample(control, [frame])[0] != actual:
                    raise ValueError(f"{take} frame {frame} differs from static control: {row[take]}")
