"""Interrupt Wren's second wave. Generate ordinary-key controls and two action trials."""
import argparse
from fractions import Fraction
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

import trial
from props import HAND, point, probe, shape


# The forearm carries the wag. The wrist counter-rotates during each wag.
ARM = ("near-R", "upper-R", "fore-R", "wag-R", "hand-R", "wrist")
HANDS = ("curl", "fist", "hip", "relaxed", "wave")
CONTACT = (953, 676)
# A short check, extension and recovery. Values are absolute local rotations
# on Wren's original branch of the angle, including the forearm past 180°.
REACH = {
    "near-R":  (.245, .235, .20, .23, .255),
    "upper-R": (-26, -23, -20, -23, -28),
    "fore-R":  (291, 297, 301, 297, 289),
    "wag-R":   (0, 0, 0, 0, 0),
    "hand-R":  (3, 1, -2, -5, 3),
    "wrist":   (0, -3, 0, 4, 0),
}


def keys(owner, name, points, ease="linear", **attrs):
    track = ET.SubElement(owner, "animate", attributeName=name, **attrs)
    for at, value in points:
        key = ET.SubElement(track, "key", value=str(value))
        if at == int(at):
            key.set("frame", str(int(at)))
        else:
            key.set("time", f"{at / 24}s")
        if ease == "spline":
            key.set("keySplines", "0.333 0 0.667 1")
        key.set("ease", ease)
    key.attrib.pop("ease")
    key.attrib.pop("keySplines", None)


def parts(root):
    nodes = {name: root.find(f'.//*[@id="{name}"]') for name in ARM[:-1]}
    nodes["wrist"] = nodes["hand-R"].find("group")
    nodes.update(zip(HANDS, nodes["wrist"].findall("group")))
    nodes["light"] = root.find('.//group[@id="light"]')
    return nodes


def button(root):
    # Fixed in the room. Only the light and the little rays react to the reach.
    stage = root.find("group[@id='stage']")
    pin = ET.SubElement(stage, "group", **dict(zip(("translate-x", "translate-y"), map(str, CONTACT))))
    pop = ET.SubElement(pin, "group", **{"scale-x": "0.01", "scale-y": "0.01", "opacity": "0"})
    for axis in "xy":
        keys(pop, "scale-" + axis, [(193, .01), (198, 1.13), (201, 1),
                                   (229, 1), (232, .01)], "spline", fill="freeze")
    keys(pop, "opacity", [(193, 1), (232, 0)], "hold", fill="freeze")
    circle = "M-37 0 C-37 -49 37 -49 37 0 C37 49 -37 49 -37 0 Z"
    shape(pop, circle, "#BD433AFF")
    shape(pop, "M-37 0 C-37 -49 37 -49 37 0 C27 36 -35 39 -37 0 Z", "#F36150FF")
    light = ET.SubElement(pop, "group", id="light", opacity="0")
    shape(light, circle, "#FFAA19FF")
    shape(light, "M-32 -34 L-53 -50 Q-56 -57 -49 -55 L-29 -36 Z "
                 "M-6 -48 L-10 -76 Q-7 -82 -3 -76 L-2 -48 Z "
                 "M21 -41 L31 -60 Q38 -63 37 -56 L25 -39 Z "
                 "M-28 38 L-48 59 Q-56 60 -53 53 L-32 36 Z "
                 "M-1 47 L2 72 Q6 79 10 71 L4 47 Z", "#F4932AFF")
    shape(pop, "M-24 -17 Q-15 -31 -4 -29 Q3 -27 -3 -21 Q-12 -20 -17 -12 Q-24 -9 -24 -17 Z",
          "#FFF2CAFF")


def march():
    root = ET.fromstring(trial.march(trial.action_scene(trial.WREN.read_text())))
    root.find("action/play").attrib.pop("rate")
    # Fold back from the resting pose between waves. Zero and 360° are the
    # same forearm direction at 152. Let the original action take over at 184.
    nodes = parts(root)
    for name, middle, end in (("near-R", .18, .2152), ("upper-R", -29, -21.353),
                              ("fore-R", 95, 135.026), ("hand-R", -16, -10)):
        prop = "weight" if name == "near-R" else "rotate"
        keys(nodes[name], prop, [(152, 0), (163, middle), (173, end)], "spline", fill="freeze")
    for name, a, b in (("relaxed", 1, 0), ("fist", 0, 1)):
        keys(nodes[name], "opacity", [(152, a), (159, b)], "hold", fill="freeze")
    button(root)
    return trial.xml(root)


def candidate(scene, fade):
    root = ET.fromstring(scene)
    action = ET.Element("action", id="reach", dur="12f")
    play = ET.SubElement(action, "play", begin="210f")
    if fade:
        play.attrib.update({"fade-in": "4f", "fade-out": "4f"})
    root.insert(1, action)
    nodes = parts(root)
    for name, values in REACH.items():
        prop = "weight" if name == "near-R" else "rotate"
        keys(nodes[name], prop, zip((0, 4, 6, 8, 12), values), action="reach")
    for name, on, off in (("wave", 0, 1), ("fist", 1, 0)):
        keys(nodes[name], "opacity", [(0, off), (3, on), (9, off), (12, off)], "hold", action="reach")
    keys(nodes["light"], "opacity", [(0, 0), (6, 1), (9, 0), (12, 0)], "hold", action="reach")
    return trial.xml(root)


def wave_value(node, t):
    """Solve the original Wren splines by bisection, independently of both readers."""
    x = trial.sample(node, t)
    if not isinstance(x, tuple):
        return x
    a, b, u, ease, curve = x
    assert ease == "spline" and curve == "0.4 0 0.6 1"
    lo, hi = 0., 1.
    for _ in range(54):
        s = (lo + hi) / 2
        if (1.2 + (-.6 + .4 * s) * s) * s < float(u):
            lo = s
        else:
            hi = s
    return a + (b - a) * s * s * (3 - 2 * s)


def control(scene, start, fade, original):
    """Author ordinary tracks on the scene clock from a separate pose sheet."""
    root = ET.fromstring(trial.plain(scene))
    nodes = parts(root)
    # Absolute arm poses. These are specified separately from the action
    # curves, so a change in the candidate is visible in the comparisons.
    poses = [(0, (.245, -26, 291, 0, 3, 0)), (4, (.235, -23, 297, 0, 1, -3)),
             (6, (.20, -20, 301, 0, -2, 0)), (8, (.23, -23, 297, 0, -5, 4)),
             (12, (.255, -28, 289, 0, 3, 0))]
    for i, name in enumerate(ARM):
        prop = "weight" if i == 0 else "rotate"
        points = []
        for tick in range(49):
            f = Fraction(tick, 4)
            for (a, left), (b, right) in zip(poses, poses[1:]):
                if a <= f <= b:
                    value = left[i] + (right[i] - left[i]) * float((f - a) / (b - a))
                    break
            if fade:
                base = wave_value(original[name], start + f)
                amount = float(min(1, f / 4, (12 - f) / 4))
                value = base + amount * (value - base)
            points.append((start + f, value))
        keys(nodes[name], prop, points)
    for name, a, b in (("wave", 0, 1), ("fist", 1, 0)):
        keys(nodes[name], "opacity", [(start + 3, a), (start + 9, b)], "hold")
    keys(nodes["light"], "opacity", [(start + 6, 1), (start + 9, 0)], "hold")
    return trial.xml(root)


def study(out):
    out.mkdir(parents=True, exist_ok=True)
    scene = march()
    original = trial.owners(trial.WREN.read_text())
    (out / "march.nothing").write_text(scene)
    for name in ("cut", "fade"):
        fade = name == "fade"
        direct = candidate(scene, fade)
        assert direct.count('begin="210f"') == 1
        for shift in (0, 6):
            start = 210 + shift
            tag = name + ("-late" if shift else "")
            placed = direct.replace('begin="210f"', f'begin="{start}f"')
            (out / f"{tag}.nothing").write_text(placed)
            ref = control(scene, start, fade, original)
            (out / f"{tag}-control.nothing").write_text(ref)
            nodes = parts(ET.fromstring(ref))
            for tick in range(288 * 4):
                t = Fraction(tick, 4)
                drawn = [trial.sample(nodes[key], t) for key in HANDS]
                assert sorted(drawn) == [0, 0, 0, 0, 1], (tag, t, drawn)
                if 205 <= t < 235:
                    assert drawn[1] == int(start + 3 <= t < start + 9)
                if 208 <= t <= 232 and not start <= t < start + 12:
                    for key in ARM:
                        assert trial.sample(nodes[key], t) == trial.sample(original[key], t)
            print(tag, "validated all five hands at 1,152 quarter frames")


def native(binary, out):
    # Include a backward seek into the outgoing ramp, then back to contact.
    frames = [104, 106, 152, 159, 184, *range(205, 236), 223, 216, 219, 222]
    shapes = [HAND + "/1/0", "0/13/2/0/11/6", "0/5/1", "0/7/0/1"]

    def maps(scene):
        poses = {}
        for f, pose in probe(binary, out / f"{scene}.nothing", frames, shapes):
            if f in poses:
                assert poses[f] == pose, (scene, f)
            poses[f] = pose
        return poses

    base = maps("march")
    for shift in (0, 6):
        start = 210 + shift
        previous = {}
        for style in ("cut", "fade"):
            tag = style + ("-late" if shift else "")
            direct, expected = maps(tag), maps(tag + "-control")
            for f, pose in direct.items():
                # Compare every transform on each of the four paths. The last
                # two, the ponytail and planted foot, are outside the action.
                for got, want in zip(pose, expected[f]):
                    assert len(got) == len(want)
                    assert all(math.dist(a, b) < 1e-6 for a, b in zip(got, want)), (tag, f)
                assert pose[2:] == base[f][2:]
                if not start <= f < start + 12:
                    assert pose == base[f], (tag, f)
                if style == "fade":
                    assert (pose != previous[f]) == (f - start in (0, 1, 2, 3, 9, 10, 11)), f
            previous = direct
            # A fixed local point on the fist, even while another drawing
            # paints. Measure in Wren's stage before its scale or camera.
            path = [point(direct[f][0], (690, 1000)) for f in range(start - 1, start + 13)]
            peak = max(math.dist(p, q) for p, q in zip(path, path[1:]))
            gaps = [math.dist(p, CONTACT) for p in path]
            assert gaps[7] == min(gaps) and gaps[7] < 37, (tag, gaps)
            print(f"{tag} matched {len(frames)} native probes. Peak step {peak:.2f}, "
                  f"contact at {start + 6}, distance to center {gaps[7]:.2f}.")


def preview(binary, out):
    with TemporaryDirectory() as tmp:
        for start, suffix in ((210, ""), (216, "-late")):
            for style in ("cut", "fade"):
                tag = style + suffix
                for name in (tag, tag + "-control"):
                    subprocess.run([binary, out / f"{name}.nothing", "--png",
                                    "--frames", f"{start - 1}..{start + 13}",
                                    "-o", Path(tmp) / (name + "-{frame}.png")], check=True)
                for f in range(start - 1, start + 14):
                    picture = (Path(tmp) / f"{tag}-{f}.png").read_bytes()
                    assert picture == (Path(tmp) / f"{tag}-control-{f}.png").read_bytes(), (tag, f)
                    if style == "fade":
                        cut = (Path(tmp) / f"cut{suffix}-{f}.png").read_bytes()
                        assert (picture != cut) == (f - start in (0, 1, 2, 3, 9, 10, 11)), f
                print(tag, "matched 15 preview pictures")

            def fresh(name, frame):
                return subprocess.check_output([binary, out / f"{name}.nothing",
                                                "--time", f"{frame / 24}s", "--png"])

            # Approach the two held switches backwards, a quarter frame
            # either side. Each seek starts a new process with no history.
            for quarter in (37, 35, 13, 11):
                frame = start + Fraction(quarter, 4)
                name = "fade" + suffix
                assert fresh(name, frame) == fresh(name + "-control", frame), frame
            print("Matched fresh seeks around both hand switches.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--nothing", dest="n4", metavar="EXECUTABLE", type=Path, help="Nothing headless rig_cases binary")
    parser.add_argument("--preview", type=Path, help="ncf-preview binary for raster checks")
    args = parser.parse_args()
    study(args.out)
    if args.n4:
        native(args.n4, args.out)
    if args.preview:
        preview(args.preview, args.out)
