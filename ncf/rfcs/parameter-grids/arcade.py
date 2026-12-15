"""Four drawing owners on Arcade. The 30 painted layers stay in their source tree."""

from itertools import product
from pathlib import Path
import xml.etree.ElementTree as ET


RIG = Path(__file__).resolve().parents[1] / "rig-primitives"
CHEEK = 41  # zero-based pair indices in the face lattice and far ear mesh
EAR_RIM = 5


def pairs(node):
    return [tuple(map(float, xy.split(","))) for xy in node.get("points").split()]


def drawing(name, rest, turned, turn, pitch):
    """Author nine fixed drawings per owner. No part of this recipe runs at playback."""
    result = []
    for (x, y), (u, v) in zip(rest, turned):
        if name == "face":
            # Same 63 points as portrait/study.py. Fade the pitch toward the rim.
            depth = max(0, 1 - ((x - 480) / 168)**2 - ((y - 398) / 174)**2)
            u -= 4 * turn * pitch * depth
            v -= 22 * pitch * depth
        elif name == "fringe":
            # The central bangs follow the eyes. Pin the crown and side locks.
            lift = max(0, 1 - ((x - 480) / 206)**2 - ((y - 310) / 225)**2)
            v -= 15 * pitch * lift
        elif name == "back":
            # The nape travels opposite the fringe. Keep the ends of the tails still.
            v += 9 * pitch * max(0, 1 - abs(x - 480) / 400 - abs(y - 370) / 330)
        elif name == "ear":
            # Local mesh coordinates. The existing group carries the earring,
            # so fold the upper rim and leave the pierced lobe where it was.
            rim = max(0, 1 - y / 68)
            u -= 3 * turn * pitch * rim
            v += 8 * pitch * rim
        result.extend((round(u, 2), round(v, 2)))
    return {"points": result}


def build():
    """Return a scene template and absolute lattice or mesh drawings indexed by pose."""
    parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
    scene = ET.parse(RIG / "arcade.nothing", parser).getroot()
    root = scene.find("group")
    # Keep the original take. A host can pose either axis independently at any frame.
    pitch = ET.Element("morph", id="pitch", min="-1", max="1")
    root.insert(1, pitch)
    track = ET.SubElement(pitch, "animate", attributeName="weight", fill="freeze")
    for frame, value in [(0, 0), (24, 1), (51, -1), (76, 0)]:
        key = ET.SubElement(track, "key", frame=str(frame), value=str(value))
        if frame != 76:
            key.set("ease", "linear")
    root.insert(2, ET.Comment("grid"))

    owners = {}
    for warp in root.iter("warp"):
        if warp.find("mesh[@id='face']") is not None:
            owners["face"] = warp
        if warp.find("mesh[@href='art/back-hair.png']") is not None:
            owners["back"] = warp
        if warp.find("warp/mesh[@href='art/bangs.png']") is not None:
            owners["fringe"] = warp
    owners["ear"] = root.find(".//mesh[@href='art/ear-right.png']")
    assert set(owners) == {"face", "back", "fringe", "ear"}

    drawings = {}
    for name, owner in owners.items():
        rest = pairs(owner)
        turns = {0: rest}
        if name == "ear":
            turns.update({-1: rest, 1: rest})
        else:
            for x, side in ((-1, "left"), (1, "right")):
                target = owner.find(f"morph-target[@morph='{side}']")
                turns[x] = pairs(target)
                owner.remove(target)
        owner.insert(0, ET.Comment(f"grid:{name}"))
        drawings[name] = {(x, y): drawing(name, rest, turns[x], x, y)
                          for x, y in product((-1, 0, 1), repeat=2)}
    ET.indent(scene, "  ")
    return ET.tostring(scene, encoding="unicode") + "\n", drawings
