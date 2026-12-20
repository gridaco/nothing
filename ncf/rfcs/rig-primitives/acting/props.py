"""Two prop edits on Wren. Keep both arm chains and all their corrective readers intact."""

import argparse
import json
import math
from pathlib import Path
import subprocess
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
GRIP = (716, 986)
TAIL = (689, 954)
# Place two shelves under the hand at the chosen contact frames. These
# coordinates are fixed in stage space. A different performance needs a
# new pair of authored contact points.
PICK = (558.37618590, 831.88525195)
DROP = (877.35570313, 785.07372187)
HAND = "0/13/2/0/10/0/3/0/1/0"


def shape(parent, path, color):
    node = ET.SubElement(parent, "shape")
    ET.SubElement(node, "path", d=path)
    ET.SubElement(
        ET.SubElement(ET.SubElement(node, "fill"), "paint"), "solid", color=color
    )


def track(parent, name, keys, ease="hold"):
    node = ET.SubElement(parent, "animate", attributeName=name, fill="freeze")
    for i, (frame, value) in enumerate(keys):
        key = ET.SubElement(node, "key", frame=str(frame), value=str(value))
        if i < len(keys) - 1:
            key.set("ease", ease)


def stage_and_wrist():
    root = ET.parse(HERE.parent / "wren.nothing")
    stage = root.find("group[@id='stage']")
    wrist = stage.find(".//group[@id='hand-R']/group")
    assert wrist.get("pivot-x") == "689" and wrist.get("pivot-y") == "926"
    return root, stage, wrist


def cup_scene(out):
    root, stage, wrist = stage_and_wrist()
    # Keep the curled grip during the lift, suppress the open wave.
    for i in (0, 4):
        part = wrist.findall("group")[i]
        part.remove(part.find("animate"))
        if i == 0:
            track(part, "opacity", [(189, 1), (242, 0)])
    wrist.findall("group")[3].find("animate/key[@frame='239']").set("frame", "242")
    ET.SubElement(
        wrist, "group", id="grip", **{"pivot-x": str(GRIP[0]), "pivot-y": str(GRIP[1])}
    )
    cup = ET.SubElement(
        stage,
        "group",
        id="cup",
        **{"translate-x": str(PICK[0]), "translate-y": str(PICK[1])}
    )
    for axis, first, last in zip("xy", PICK, DROP):
        track(cup, "translate-" + axis, [(0, first), (241, last)])
    follow = ET.SubElement(cup, "follow", target="grip", mix="0")
    track(follow, "mix", [(192, 1), (241, 0)])
    shape(
        cup, "M29 -21 C-16 -31 -16 30 30 21 L30 12 C-4 20 -4 -20 29 -12 Z", "#11766CFF"
    )
    shape(
        cup, "M22 -31 L102 -31 L96 22 Q95 36 81 36 L43 36 Q29 36 28 22 Z", "#188878FF"
    )
    shape(cup, "M22 -31 L102 -31 L101 -23 L23 -23 Z", "#63D4B5FF")
    shape(cup, "M54 -4 L66 -4 L66 9 L54 9 Z", "#FFE2A0FF")
    for x, y in (PICK, DROP):
        shelf = ET.SubElement(
            stage, "group", **{"translate-x": str(x), "translate-y": str(y)}
        )
        shape(shelf, "M56 40 L71 40 L79 726 L48 726 Z", "#9B5037FF")
        shape(shelf, "M-4 36 L133 36 L125 49 L4 49 Z", "#BD663DFF")
        shape(shelf, "M-4 36 L133 36 L132 40 L-3 40 Z", "#DB8A4FFF")
    root.write(out / "cup.nothing", encoding="unicode")


def aim_scene(out):
    root, stage, wrist = stage_and_wrist()
    needle = ET.SubElement(wrist, "group", **{"pivot-x": "689", "pivot-y": "954"})
    ET.SubElement(needle, "aim", target="ball")
    shape(
        needle,
        "M689 954 L702 947 L764 947 L764 937 L796 954 L764 971 L764 961 L702 961 Z",
        "#11766CFF",
    )
    ball = ET.SubElement(stage, "group", id="ball")
    track(ball, "translate-x", [(205, 970), (217, 786), (234, 935)], "linear")
    track(ball, "translate-y", [(205, 325), (217, 194), (234, 280)], "linear")
    shape(ball, "M0 -23 C30 -23 30 23 0 23 C-30 23 -30 -23 0 -23 Z", "#E75952FF")
    shape(ball, "M-12 -10 Q-6 -18 3 -16 L4 -11 Q-4 -12 -8 -6 Z", "#FFDBAFFF")
    root.write(out / "aim.nothing", encoding="unicode")


def probe(binary, scene, frames, names):
    request = dict(
        path=str(scene.resolve()),
        sets=[],
        headless=True,
        probes=[dict(frame=f, shapes=names, pixels=[], render=False) for f in frames],
    )
    data = subprocess.check_output(
        [binary], input=json.dumps(request) + "\n", text=True
    )
    results = json.loads(data)["results"]
    assert len(results) == len(frames)
    for f, result in zip(frames, results):
        yield f, [result["shapes"][name]["maps"][2:] for name in names]


def point(maps, xy):
    x, y = xy
    for a, b, c, d, e, f in reversed(maps):
        x, y = a * x + c * y + e, b * x + d * y + f
    return x, y


def verify(binary, out):
    for f, (hand, cup) in probe(
        binary, out / "cup.nothing", range(184, 249), [HAND + "/0/0", "0/14/0"]
    ):
        grip = point(hand, GRIP)
        expected = PICK if f < 192 else grip if f < 241 else DROP
        origin = point(cup, (0, 0))
        assert math.dist(origin, expected) < 1e-6, f
        if f in (192, 241):
            assert math.dist(grip, origin) < 1e-6, f
        assert math.dist(point(cup, (1, 0)), (origin[0] + 1, origin[1])) < 1e-6
    for f, (arrow, ball) in probe(
        binary, out / "aim.nothing", range(205, 235), [HAND + "/5/0", "0/14/0"]
    ):
        x, y = point(arrow, TAIL)
        u, v = point(arrow, (796, 954))
        a, b = point(ball, (0, 0))
        assert abs((u - x) * (b - y) - (v - y) * (a - x)) < 1e-6, f
        assert (u - x) * (a - x) + (v - y) * (b - y) > 0, f
    print(
        "Cup upright and contact checked over 65 frames. Arrow points toward the ball on 30 frames."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--nothing", dest="n4", metavar="EXECUTABLE", type=Path)
    args = parser.parse_args()
    args.out.mkdir(exist_ok=False, parents=True)
    cup_scene(args.out)
    aim_scene(args.out)
    (args.out / "props.nothing").write_text(
        '''<scene width="1440" height="1080" frame-rate="24">
  <sequence href="cup.nothing" begin="0f" dur="65f" source-start="23/3s"/>
  <sequence href="aim.nothing" begin="0f" dur="65f" source-start="23/3s" translate-x="720"/>
</scene>
'''
    )
    if args.n4:
        verify(args.n4, args.out)
