"""Rebuild the Arcade edit study in a fresh folder. Python 3.9 or newer."""

import argparse
from itertools import product
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

from forms import AXES, encode, points

RIG = Path(__file__).resolve().parent.parent
NCF = RIG.parent.parent
Sub = ET.SubElement
POSES = [
    # Frame, turn, pitch. The last look up overlaps the reaction.
    (0, 0, 0), (8, 1, 0), (16, 1, 1), (24, 0, 1), (32, -1, 1),
    (40, -1, 0), (48, -1, -1), (56, 0, -1), (64, 1, -1),
    (72, 1, 1), (80, 1, 1), (96, 0, 0),
]
GRIN = [(56, 0), (68, .6), (72, .6), (74, .2), (76, 0)]
HOST_GRIN = "grin=" + ",".join(f"{v}@{f}f" for f, v in GRIN)


def track(root, name, keys, *, low=0, ease="linear"):
    morph = root.find(f"morph[@id='{name}']")
    if morph is None:
        morph = Sub(root, "morph", id=name, min=str(low), max="1")
    else:
        morph.remove(morph.find("animate"))
    animation = Sub(morph, "animate", attributeName="weight", fill="freeze")
    for frame, value in keys:
        key = Sub(animation, "key", frame=str(frame), value=str(value))
        if frame != keys[-1][0]:
            key.set("ease", ease)


def coords(element):
    return [tuple(map(float, pair.split(","))) for pair in element.get("points").split()]


def expression(root, face):
    # Keep the selected drawing and speech timing. Raise and widen its corners.
    track(root, "grin", GRIN)
    for mesh in face.iter("mesh"):
        name = Path(mesh.get("href")).stem
        if name.startswith("mouth-"):
            center = max(x for x, _ in coords(mesh)) / 2
            smile = [(center + (x-center)*1.24, y - 12*((x-center)/center)**2)
                     for x, y in coords(mesh)]
            Sub(mesh, "morph-target", morph="grin", points=points(smile))
        if name in ("brow-base", "brows"):
            Sub(mesh, "morph-target", morph="grin", y=str(int(mesh.get("y")) - 6))


def portrait(edit, residual):
    scene = ET.parse(RIG / "arcade.nothing").getroot()
    root = scene.find("group")
    track(root, "turn", [(f, x) for f, x, y in POSES], low=-1)
    track(root, "pitch", [(f, y) for f, x, y in POSES], low=-1)
    track(root, "blink", [(0, 0), (68, 0), (71, 1), (72, 1), (75, 0)])
    face = next(w for w in root.iter("warp") if w.find("mesh[@id='face']") is not None)
    expression(root, face)
    rest = coords(face)
    turns = {0: rest}
    for target in face.findall("morph-target"):
        turns[1 if target.get("morph") == "right" else -1] = coords(target)
        face.remove(target)
    forms = {}
    for x, y in product((-1, 0, 1), repeat=2):
        # The center of the face moves most. Ease to zero at the rim.
        drawing = []
        for (u, v), (turned, _) in zip(rest, turns[x]):
            depth = max(0, 1 - ((u-480)/168)**2 - ((v-398)/174)**2)
            drawing.append((round(turned - 4*x*y*depth, 2), round(v - 22*y*depth, 2)))
        forms[x, y] = drawing
    # Column 5, row 4 is just above the right corner of the mouth.
    if edit in ("diagonal", "neutral"):
        drawing = forms[(1, 1) if edit == "diagonal" else (0, 0)]
        u, v = drawing[41]
        drawing[41] = u + 8, v - 8
    encode(root, face, forms, residual)
    if edit == "closed":
        # One three-way correction lifts the right cheek only during the blink.
        Sub(Sub(root, "morph", id="squint"), "combine", by="product",
            morphs="right up blink")
        cheek = rest.copy()
        cheek[32] = (522, 390)
        Sub(face, "morph-target", morph="squint", points=points(cheek))
    if edit == "quiet":
        # Reduce speech amplitude by 25% at full grin. The original jaw
        # scale goes from .13 to 1, so subtract .25 * .87 * jaw * grin.
        Sub(Sub(root, "morph", id="soften"), "combine", by="product", morphs="jaw grin")
        for pose in ("open", "o"):
            jaw = face.find(f"group[@id='{pose}']/group")
            Sub(jaw, "morph-target", morph="soften", **{"scale-y": "-0.0875"})
    return scene


# Marker displacement in 8 px units. Rows run from looking down to looking up.
OPEN = ((-5, -1, 4), (-3, 0, 2), (-2, 2, 3))
SHUT = ((-4, -2, 1), (-1, 1, 3), (-3, 1, 6))


def expected(x, y, z, edited):
    # Interpolate the two bounding rows in each plane, then between planes.
    def row(values):
        return values[1] + abs(x)*(values[0 if x < 0 else 2] - values[1])

    def plane(table):
        mid = row(table[1])
        return mid + abs(y)*(row(table[0 if y < 0 else 2]) - mid)

    offset = plane(OPEN)*(1-z) + plane(SHUT)*z
    if edited:
        offset += max(x, 0)*max(y, 0)*(1-z)
    return 64 + 8*offset


def marker(dimensions, edited, residual):
    scene = ET.Element("scene", width="128", height="16", background="#FFFFFFFF",
                       **{"frame-rate": "24"})
    root = Sub(scene, "group")
    axes = AXES[:dimensions]
    stops = (-1, -.5, 0, .5, 1)
    samples = list(product(*(stops, stops, (0, .5, 1))[:dimensions]))
    for (name, stops), values in zip(axes, zip(*samples)):
        track(root, name, list(enumerate(values)), low=min(stops), ease="hold")

    def patch(dx):
        return [(56+dx, 0), (72+dx, 0), (56+dx, 16), (72+dx, 16)]

    warp = Sub(root, "warp", x="56", y="0", width="16", height="16",
               columns="1", rows="1", points=points(patch(0)))
    forms = {}
    for address in product(*(stops for _, stops in axes)):
        x, y = address[:2]
        table = SHUT if address[2:] == (1,) else OPEN
        move = table[y+1][x+1]
        if edited and x == y == 1 and table is OPEN:
            move += 1
        forms[address] = patch(8 * move)
    encode(root, warp, forms, residual)
    Sub(warp, "mesh", href="half.png", x="61", y="5",
        points="0,0 6,0 6,6 0,6", triangles="0 1 2 0 2 3")
    checks = []
    for frame, sample in enumerate(samples):
        x = expected(*sample[:2], sample[2] if dimensions == 3 else 0, edited)
        for side in (-1, 1):
            checks.append(f"frame {frame}: ink {x+2*side:g} 8 #FF0000")
            checks.append(f"frame {frame}: clear {x+4*side:g} 8")
    return scene, "\n".join(checks) + "\n"


def write(out, name, scene):
    path = out / (name + ".nothing")
    ET.indent(scene, "  ")
    path.write_text(ET.tostring(scene, encoding="unicode") + "\n")
    return path


def comparison(out):
    """Frame the two versions side by side at 150% for visual review."""
    shot = ET.Element("scene", width="1028", height="380", background="#FAF8FBFF",
                      **{"frame-rate": "24"})
    for name, x in (("portrait", 0), ("diagonal", 518)):
        view = ET.parse(out / (name + ".nothing")).getroot()
        view.attrib.update(width="510", height="380")
        view.find("group").attrib.update({"translate-x": "-489", "translate-y": "-450",
                                          "scale-x": "1.5", "scale-y": "1.5"})
        path = write(out, "window-" + name, view)
        Sub(shot, "sequence", href=path.name, begin="0f", dur="96f",
            **{"source-start": "0s", "translate-x": str(x)})
    write(out, "compare", shot)


def generate(out):
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise SystemExit("Choose a new or empty output folder")
    shutil.copytree(RIG / "art", out / "art")
    shutil.copyfile(NCF / "conformance/painted-meshes/half.png", out / "half.png")
    write(out, "quiet", portrait("quiet", False))
    cases = []
    for residual in (False, True):
        prefix = "offset-" if residual else ""
        for edit in ("portrait", "diagonal", "neutral", "closed"):
            write(out, prefix + edit, portrait(edit, residual))
        for dimensions, edited in product((2, 3), (False, True)):
            scene, checks = marker(dimensions, edited, residual)
            name = f"{prefix}grid-{dimensions}d" + ("-edited" if edited else "")
            path = write(out, name, scene)
            path.with_suffix(".expect").write_text(checks)
            cases.append(path)
    comparison(out)
    return cases


def check_grids(cases, preview, native):
    sys.path.insert(0, str(NCF / "conformance"))
    if native:
        check = runpy.run_path(str(NCF.parent / "runtime/tools/check-rigs.py"))["check"]
        with subprocess.Popen([native], text=True, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as reader:
            for case in cases:
                count, errors = check(reader, case, set(), True)
                if errors:
                    raise SystemExit("\n".join(errors[:5]))
                print("N4 CPU", case.name, count, "checks passed")
        if reader.returncode:
            raise SystemExit(reader.returncode)
    if preview:
        from check_shape_keys import check
        for case in cases:
            count, errors = check(preview, case)
            if errors:
                raise SystemExit("\n".join(errors[:5]))
            print("Preview", case.name, count, "checks passed")


def changes(name, frame):
    if name == "diagonal":
        return 8 < frame < 24 or 68 < frame < 96
    if name == "neutral":
        return frame < 8 or 80 < frame < 96
    if name == "closed":
        return 68 < frame < 75
    if name == "plain":
        return 56 < frame < 76
    return False


def native_portrait(out, binary):
    # 2 x 2 samples over the face, with extra mouth detail and hair controls.
    points = [(x, y) for x in range(320, 641, 16) for y in range(296, 537, 16)]
    points += [(x, y) for x in range(400, 561, 8) for y in range(434, 523, 8)]
    points += [(x, y) for x in (180, 770) for y in (160, 300, 440)]
    frames = [*range(96), 72]

    def sample(name, control=None, times=frames):
        request = dict(path=str(out / (name + ".nothing")), sets=[control] if control else [],
                       headless=True, probes=[dict(frame=f, shapes=[], pixels=points,
                                                   render=True) for f in times])
        data = subprocess.check_output([binary], text=True, input=json.dumps(request) + "\n")
        reply = json.loads(data)
        results = reply.get("results", [])
        if len(results) != len(times):
            raise SystemExit(f"No native frames for {name} — {reply.get('error', 'refused')}")
        for frame, result in zip(times, results):
            if result.get("painter") != "headless-cpu" or len(result["pixels"]) != len(points):
                raise SystemExit(f"Missing native samples for {name} at {frame}")
            yield result["pixels"]

    original = list(sample("portrait"))
    if original[-1] != original[72]:
        raise SystemExit("N4 backward seek changed the portrait")
    for name in ("diagonal", "neutral", "closed", "offset-portrait", "host", "plain"):
        control = {"host": HOST_GRIN, "plain": "grin=0"}.get(name)
        scene = "portrait" if control else name
        for frame, before, after in zip(frames, original, sample(scene, control)):
            if (before != after) != changes(name, frame):
                raise SystemExit(f"Unexpected native {name} comparison at {frame}")
        print(f"N4 CPU {name} passed 96 frames and a backward seek")
    for frame, value in [(68, "0.85"), (72, "0.6715")]:
        quiet, = sample("quiet", times=[frame])
        soft, = sample("portrait", "jaw=" + value, [frame])
        if quiet != soft or quiet == original[frame]:
            raise SystemExit(f"Unexpected native jaw comparison at {frame}")


def review(out, preview):
    """Keep reference images and compare each edited frame to the unedited shot."""
    def render(name, frame, control=None, tag=None):
        path = out / (name + ".nothing")
        options = ["--set", control] if control else []
        dest = out / f"{tag or name}-{frame}.png"
        subprocess.run([preview, path, "--frame", str(frame), "--png", *options, "-o", dest],
                       check=True)
        return dest.read_bytes()

    def compare(frame, original, name, changed, control=None, tag=None):
        if (render(name, frame, control, tag) != original) != changed:
            raise SystemExit(f"Unexpected {name} comparison at {frame}, input={control}")

    frames = sorted({f for f, _, _ in POSES[:9]} | {12, 20, 68, 70, 72, 74, 76, 88})
    for frame in frames:
        original = render("portrait", frame)
        for name in ("diagonal", "neutral", "closed", "offset-portrait"):
            compare(frame, original, name, changes(name, frame))
        if 56 <= frame <= 76:
            compare(frame, original, "portrait", False, HOST_GRIN, "host")
            compare(frame, original, "portrait", changes("plain", frame), "grin=0", "plain")
        if frame in (68, 72):
            quiet = render("quiet", frame)
            jaw = "0.85" if frame == 68 else "0.6715"
            compare(frame, quiet, "portrait", False, "jaw=" + jaw, "soft")
            if original == quiet:
                raise SystemExit("Expected smaller jaw opening in quiet")
        print("Portrait checks passed at frame", frame, flush=True)
    for frame in (16, 72, 88):
        render("compare", frame)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="empty folder for scenes, art and checks")
    parser.add_argument("--preview", type=Path, help="run grids and render portrait comparisons")
    parser.add_argument("--native", type=Path, help="run grids and portrait through N4 rig_cases on CPU")
    args = parser.parse_args()
    out = args.output.resolve()
    cases = generate(out)
    check_grids(cases, args.preview, args.native)
    if args.native:
        native_portrait(out, args.native)
    if args.preview:
        review(out, args.preview)


if __name__ == "__main__":
    main()
