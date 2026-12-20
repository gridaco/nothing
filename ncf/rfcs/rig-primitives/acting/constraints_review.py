"""Build and check the Wren follow and aim shots. Run from ncf/ with Python 3.9+."""

import argparse
from bisect import bisect_right
import json
import math
from pathlib import Path
import runpy
import subprocess
import tempfile
from xml.etree import ElementTree as ET

from corrections.follow import variants
from props import DROP, GRIP, HAND, HERE, PICK, TAIL, aim_scene, cup_scene, point, probe, shape, track

NCF = HERE.parents[2]
Sub = ET.SubElement
CREAM = "#FEF4EAFF"
INK = "#20324BFF"
TEAL = "#14786BFF"
MINT = "#6BD1B3FF"
GOLD = "#FFCA66FF"
RED = "#E75B4BFF"
# The two vector components reach zero together at 48.
ORBIT = [(0, -124, 0), (8, -124, 0), (18, -72, 105), (28, 98, 80),
         (38, 108, -72), (58, -108, 72), (68, -84, -93),
         (78, 60, -112), (88, 119, -27), (95, -124, 0)]
MIX = [(0, 0), (16, 1), (80, 1), (94, 0)]


def group(parent, x=0, y=0, **attrs):
    return Sub(parent, "group", {"translate-x": str(x), "translate-y": str(y)}, **attrs)


def disk(node, x, y, r, color):
    dot = Sub(node, "shape")
    Sub(dot, "ellipse", {"offset-x": str(x), "offset-y": str(y), "rx": str(r), "ry": str(r)})
    Sub(Sub(Sub(dot, "fill"), "paint"), "solid", color=color)


def ball(node, size):
    disk(node, 0, 0, size, "#C8493CFF")
    disk(node, 0, -1, size-1, RED)
    disk(node, -size*.3, -size*.4, size*.23, "#FFE0AFFF")


def frame(scene, foot=False):
    scene.getroot().attrib.update(width="816", height="432" if foot else "768")
    camera = scene.find("camera")
    camera[:] = []
    camera.attrib.update({"center-x": "348" if foot else "380",
                          "center-y": "889" if foot else "365", "zoom": "1"})


def cup(out):
    cup_scene(out)
    scene = ET.parse(out / "cup.nothing")
    frame(scene)
    stage = scene.find("group")
    mug = stage.find("group[@id='cup']")
    for part in mug.findall("shape"):
        mug.remove(part)
    shape(mug, "M38 -20 C-17 -34 -17 38 40 27 L40 15 C1 23 1 -16 38 -8 Z", TEAL)
    shape(mug, "M28 -32 H124 L117 35 Q115 52 98 52 H54 Q37 52 35 35 Z", TEAL)
    shape(mug, "M28 -32 H124 L123 -22 H29 Z", MINT)
    shape(mug, "M37 -15 H43 L46 16 H40 Z", "#39A692FF")
    disk(mug, 78, 11, 14, GOLD)
    disk(mug, 78, 11, 7, CREAM)
    # Allow the withdrawing hand to clear the near edge of each stand.
    for stand in list(stage)[-2:]:
        stand[:] = []
        shape(stand, "M69 64 H83 L89 600 H63 Z", "#985038FF")
        shape(stand, "M55 62 H97 Q97 83 76 83 Q55 83 55 62 Z", "#BA6442FF")
        shape(stand, "M23 52 H129 V60 Q129 66 123 66 H29 Q23 66 23 60 Z", "#C97046FF")
        shape(stand, "M23 52 H129 V57 H23 Z", "#EF9B5DFF")
        shape(stand, "M68 83 H84 V89 H68 Z", GOLD)
    scene.write(out / "cup.nothing", encoding="unicode")
    # Release onto the same stand, but with the resting x coordinate keyed too far left.
    mug.find("animate[@attributeName='translate-x']/key[@frame='241']").set("value", str(DROP[0]-64))
    scene.write(out / "cup-miss.nothing", encoding="unicode")


def aim(out):
    aim_scene(out)
    scene = ET.parse(out / "aim.nothing")
    frame(scene)
    stage = scene.find("group")
    arrow = stage.find(".//aim/..")
    arrow.remove(arrow.find("shape"))
    shape(arrow, "M689 945 H768 V934 L804 954 L768 974 V963 H689 Z", TEAL)
    shape(arrow, "M706 952 H767 V956 H706 Z", MINT)
    disk(arrow, *TAIL, 15, INK)
    disk(arrow, *TAIL, 8, GOLD)
    target = stage.find("group[@id='ball']")
    target[:] = []
    track(target, "translate-x", [(196, 832), (205, 1002), (217, 768),
                                  (230, 1002), (240, 916)], "linear")
    track(target, "translate-y", [(196, 138), (205, 334), (217, 117),
                                  (230, 262), (240, 148)], "linear")
    ball(target, 31)
    scene.write(out / "aim.nothing", encoding="unicode")
    stage.attrib.update({"translate-x": "760", "scale-x": "-0.703125"})
    # A mirrored rig reverses signed world-angle differences. Mirror the
    # driver's abscissas too so the same sleeve and knee correctives fire.
    for drive in stage.iter("drive"):
        if "angle" in drive.attrib:
            drive.set("angle", " ".join(str(-float(a)) for a in reversed(drive.get("angle").split())))
            drive.set("weight", " ".join(reversed(drive.get("weight").split())))
    scene.write(out / "aim-mirror.nothing", encoding="unicode")


def feet(out):
    sources = variants()
    for suffix, variant in (("", "follow"), ("-stale", "stale"), ("-reference", "copied")):
        scene = ET.ElementTree(ET.fromstring(sources[variant]))
        frame(scene, foot=True)
        # Distinguish the moving contact shadow from the broad ambient shadow.
        scene.find("group/shape[@translate-x='-25.3']").set("opacity", "0.22")
        shadow = scene.find(".//ellipse[@offset-x='372']/..")
        shadow.find("fill/paint/solid").set("color", "#987558FF")
        shadow.find("filter/blur").set("sigma", "2")
        for key in shadow.findall("animate[@attributeName='opacity']/key"):
            key.set("value", str(0.4 + 0.6*float(key.get("value"))))
        scene.write(out / f"foot{suffix}.nothing", encoding="unicode")


def pointer(out):
    scene = ET.Element("scene", {"width": "816", "height": "408",
                                 "background": CREAM, "frame-rate": "24"})
    for side, x, sign in (("east", 204, 1), ("west", 612, -1)):
        dial = group(scene, x, 204, **{"scale-x": str(sign)})
        disk(dial, 0, 6, 171, "#E6D3B9FF")
        disk(dial, 0, 0, 171, INK)
        disk(dial, 0, 0, 161, "#FFF9EDFF")
        for i in range(36):
            tick = group(dial, rotate=str(10*i))
            if i % 3:
                shape(tick, "M146 -1 H152 V1 H146 Z", "#D8BD95FF")
            else:
                shape(tick, "M140 -2 H154 V2 H140 Z", TEAL)
        disk(dial, 0, 0, 118, "#F1E4CFFF")
        disk(dial, 0, 0, 115, "#FFF9EDFF")
        arm = group(dial, id=side, **{"scale-x": str(sign), "rotate": str(0 if sign == 1 else 180)})
        mix = Sub(arm, "aim", target=side+"-ball")
        track(mix, "mix", MIX, "linear")
        shape(arm, "M-46 -8 H59 V-19 L99 0 L59 19 V8 H-46 Z", TEAL)
        shape(arm, "M22 -3 H65 L76 0 L65 3 H22 Z", MINT)
        disk(arm, -41, 0, 6, GOLD)
        disk(dial, 0, 0, 19, INK)
        disk(dial, 0, 0, 11, GOLD)
        target = group(scene, id=side+"-ball")
        track(target, "translate-x", [(f, x+sign*u) for f, u, v in ORBIT], "linear")
        track(target, "translate-y", [(f, 204+v) for f, u, v in ORBIT], "linear")
        ball(target, 16)
    ET.indent(scene)
    ET.ElementTree(scene).write(out / "pointer.nothing", encoding="unicode")


def linear(keys, x):
    hi = bisect_right([k[0] for k in keys], x)
    if hi == 0 or hi == len(keys):
        return keys[0 if hi == 0 else -1][1]
    a, u = keys[hi-1]
    b, v = keys[hi]
    return u + (v-u)*(x-a)/(b-a)


def check_pointer(binary, path):
    names = ["0/41/0", "2/41/0"]
    frames = [*range(96), 48, 8]
    request = dict(path=str(path), headless=True, sets=[],
                   probes=[dict(frame=f, shapes=names, pixels=[], render=False) for f in frames])
    reply = json.loads(subprocess.check_output([binary], input=json.dumps(request)+"\n", text=True))
    assert len(reply["results"]) == len(frames)
    for f, row in zip(frames, reply["results"]):
        dx, dy = [linear([(k[0], k[i]) for k in ORBIT], f) for i in (1, 2)]
        # At coincidence retain the authored pose. At the seam turn toward +180.
        angle = math.atan2(dy, dx) if dx or dy else 0
        turn = linear(MIX, f)*angle
        for name, cx, sign in zip(names, [204, 612], [1, -1]):
            maps = row["shapes"][name]["maps"]
            expected = cx + sign*99*math.cos(turn), 204 + 99*math.sin(turn)
            assert math.dist(point(maps, (99, 0)), expected) < 1e-6, (name, f, expected)


def mark(node):
    shape(node, "M0 0 H1 V1 Z", "#00000000")


def instrument(scene, shot):
    # rig_cases reads contour transforms. Add invisible witnesses only in
    # disposable copies. Leave the actual shots clear of diagnostic geometry.
    stage = scene.find("group")
    mark(stage.find(".//group[@id='ankle-L']"))
    solved = Sub(stage.find(".//group[@id='shin-L']"), "group",
                 {"id": "tip", "pivot-x": "402", "pivot-y": "1396"})
    meter = group(solved)
    Sub(meter, "morph-target", {"morph": "knee-L-depth", "translate-x": "1"})
    mark(meter)
    elbow = group(stage.find(".//group[@id='chest']"))
    for morph, axis in (("elbow-R-in", "x"), ("elbow-R-out", "y")):
        Sub(elbow, "morph-target", {"morph": morph, "translate-"+axis: "1"})
    mark(elbow)
    # A second receiver must take the horizontal half-displacement of the
    # solved tip even with its own parent turned by a quarter turn.
    follower = group(group(stage, rotate="90"))
    Sub(follower, "follow", target="tip", axis="x", mix="0.5")
    mark(follower)
    last = 14 if shot == "foot" else 17 if shot == "cup" else 15
    addresses = ["0/7/0/0/0", "0/13/1/0/0/0/0", HAND+"/0/0", "0/13/2/0/14/0",
                 f"0/{last}/0/0"]
    if shot == "foot":
        mark(stage.find("group/follow/.."))
        return addresses + ["0/3/1"]
    if shot == "cup":
        return addresses + ["0/14/0"]
    mark(stage.find("group[@id='ball']"))
    return addresses + [HAND+"/5/0", "0/14/3"]


def check_chain(f, ankle, leg, hand, elbow, follower):
    # Construct the ccw triangle using only the sampled hip and target maps.
    a = point(leg[:1], (494, 884))
    g = point(ankle, (402, 1396))
    d = math.dist(g, a)
    u, v = ((g[i]-a[i])/d for i in range(2))
    l, r = math.hypot(42, 256), math.hypot(50, 256)
    reach = min(l+r, max(abs(l-r), d))
    x = (l*l - r*r + reach*reach)/(2*reach)
    y = math.sqrt(max(0, l*l - x*x))
    knee = a[0]+x*u+y*v, a[1]+x*v-y*u
    tip = a[0]+reach*u, a[1]+reach*v
    assert math.dist(point(leg[:2], (452, 1140)), knee) < 1e-5, ("joint", f)
    assert math.dist(point(leg[:3], (402, 1396)), tip) < 1e-5, ("tip", f)
    assert math.dist(point(follower, (0, 0)), (tip[0]/2, 0)) < 1e-5, ("mix", f)
    # Read the corrective weights as translations and independently
    # evaluate the original signed angle curves in rig coordinates.
    bend = math.degrees(math.atan2(leg[2][1], leg[2][0]))
    depth = linear(list(zip([-1.727, 4.891, 11.509, 18.126, 24.744, 31.362, 37.98, 44.598],
                            [0, .1429, .2857, .4286, .5714, .7143, .8571, 1])), bend)
    assert abs(leg[-2][4] - depth) < 1e-6, ("knee depth", f)
    forearm = math.degrees(math.atan2(hand[5][1], hand[5][0]))
    curve = [(0, 0), (100, 1), (140, 1), (180, 0)]
    weights = [linear(curve, sign*forearm) for sign in (-1, 1)]
    assert math.dist(elbow[-2][4:], weights) < 1e-6, ("elbow", f)


def check_performance(binary, out, tmp, shot, frames):
    scene = ET.parse(out / (shot+".nothing"))
    names = instrument(scene, shot)
    test = tmp / (shot+".nothing")
    scene.write(test, encoding="unicode")
    for f, maps in probe(binary, test, frames, names):
        check_chain(f, *maps[:5])
        hand, prop = maps[2], maps[5]
        if shot == "foot":
            x, _ = point(maps[0][:1], (300, 1500))
            assert math.dist(point(prop, (300, 0)), (x, 0)) < 1e-6, f
            if f == 26:
                assert abs(x - 372) < 1e-6
        elif shot == "cup":
            grip = point(hand, GRIP)
            expected = PICK if f < 192 else DROP if f >= 241 else grip
            assert math.dist(point(prop, (0, 0)), expected) < 1e-6, f
            assert math.dist(point(prop, (1, 0)), (expected[0]+1, expected[1])) < 1e-6, f
            if f in (192, 241):
                assert math.dist(grip, PICK if f == 192 else DROP) < 1e-6, f
        else:
            base = point(prop, TAIL)
            target = point(maps[6], (0, 0))
            length = math.dist(target, base)
            expected = [a + 115*(b-a)/length for a, b in zip(base, target)]
            assert math.dist(point(prop, (804, 954)), expected) < 1e-6, (shot, f)
    print(shot, len(frames), "poses passed", flush=True)


def check_pictures(binary, out):
    read_png = runpy.run_path(str(NCF / "conformance/check_shape_keys.py"))["read_png"]
    preview = NCF / "target/release/ncf-preview"

    def sample(name, f, points):
        path = out / (name+".nothing")
        png = subprocess.check_output([preview, path, "--frame", str(f), "--png", "-o", "-"])
        rows = read_png(png)
        request = dict(path=str(path), headless=True, sets=[],
                       probes=[dict(frame=f, shapes=[], pixels=points, render=True)])
        data = subprocess.check_output([binary], input=json.dumps(request)+"\n", text=True)
        native, = json.loads(data)["results"]
        assert native["painter"] == "headless-cpu"
        return [[rows[y][x] for x, y in points], [tuple(block[0]) for block in native["pixels"]]]

    # A wrong release misses the right stand. Probe an interior on each side.
    for name, slot in (("cup", 1), ("cup-miss", 0)):
        for pixels in sample(name, 241, [(635, 579), (719, 579)]):
            assert pixels[slot] == (20, 120, 107, 255), (name, pixels)
            assert pixels[1-slot] != pixels[slot]
    for name, f, points in [("aim", 217, [(568, 101)]), ("aim-mirror", 217, [(248, 101)]),
                            ("pointer", 48, [(204, 204), (612, 204)])]:
        for pixels in sample(name, f, points):
            assert all(p == (231, 91, 75, 255) for p in pixels), (name, pixels)
    # The copied track is an unconstrained reference. Sample the complete
    # moving edge at frame 26, then the return to the shared pose.
    points = [(x, 388) for x in range(264, 453, 2)]
    for f in (26, 42):
        expected = sample("foot-reference", f, points)
        assert sample("foot", f, points) == expected, f
        stale = sample("foot-stale", f, points)
        assert all((a == b) == (f == 42) for a, b in zip(stale, expected)), f
    print("Preview and N4 CPU contact, ball and shadow samples passed")


def verify(out):
    binary = NCF.parent / "runtime/target/release/examples/rig_cases"
    check_pointer(binary, out / "pointer.nothing")
    print("Double pointer passed 96 frames and two backward seeks")
    with tempfile.TemporaryDirectory() as d:
        for name, lo, hi in (("foot", 12, 60), ("cup", 184, 248),
                             ("aim", 196, 240), ("aim-mirror", 196, 240)):
            check_performance(binary, out, Path(d), name, range(lo, hi+1))
    check_pictures(binary, out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=NCF / "target/ratification/helpers")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(exist_ok=True, parents=True)
    cup(out)
    aim(out)
    feet(out)
    pointer(out)
    if args.check:
        verify(out)


if __name__ == "__main__":
    main()
