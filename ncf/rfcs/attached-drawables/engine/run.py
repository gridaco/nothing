"""Run the cases: check each expectation with arithmetic text metrics, then draw the pictures.

    python3 run.py              check
    python3 run.py --render     check, then write out/<case>.webp and a five-frame strip out/<case>-strip.webp
    python3 run.py --plain      the same pictures without the inspector overlay, in out/plain/
    python3 run.py --render --out=../pictures markers card   the pictures for these cases, into another folder
    python3 run.py card orbit   only the cases whose names contain one of these words
    python3 run.py --dir=../authors   the scenes in another folder

An expectation file holds lines such as

    frame 18: 0/0 origin 76 31      where the drawable's origin is, in scene units
    frame 18: 0/0 angle 90          the direction of its x axis, in degrees
    frame 0: 0/1 point 340 70       the point of the host it is attached to
    frame 6: 0/0 active 0           whether it contributes at that instant (1 or 0)
    frame 0: paint 0/0 0 0/1        the order in which shapes draw their own paint
    diag: no vertices               a diagnostic the scene must report at frame 0, where nothing else may be reported
    frame 10: diag 0/0: vertex      a diagnostic reported at that frame
    viewport 800 450                the viewport supplied from here on, for a scene with no dimensions
    edit: vertex="3" -> vertex="2"  from here on, check the source with this one change made
    edit: none                      back to the source as written

A drawable is addressed by position: 0/1 is the second drawable inside the first drawable of the scene.
A mask's source is addressed through its owner: 0/mask. Arithmetic metrics: a character advances 0.6 em,
the ascent is 0.8 em and the descent 0.2 em.
"""

import glob
import math
import os
import sys
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sketch as S          # noqa: E402
from measure import Mono    # noqa: E402

CASES = os.path.normpath(os.path.join(HERE, "../../../conformance/attached-drawables"))
OUT = os.path.normpath(os.path.join(HERE, "../out"))


def expectations(path):
    expect = os.path.splitext(path)[0] + ".expect"
    lines = open(expect).read().splitlines() if os.path.exists(expect) else []
    return [line.split("#")[0].strip() for line in lines if line.split("#")[0].strip()]


def first_viewport(path):
    for line in expectations(path):
        if line.startswith("viewport"):
            return tuple(float(v) for v in line.split()[1:3])
    return None


def check(path):
    source = open(path).read()
    root = original = ET.fromstring(source)
    rate = float(root.get("frame-rate", "24"))
    viewport = first_viewport(path)
    failures, count = [], 0
    for f in range(int(math.ceil(S.last_frame(root, rate))) + 1):
        for node in S.resolve(root, float(f), Mono(), viewport).top.walk():
            if not all(math.isfinite(v) for v in node.world):
                failures.append(f"frame {f}: {node.path} is not finite")
    wanted = {}   # diagnostics expected, per edit
    edit = "none"
    for line in expectations(path):
        if line.startswith("viewport"):
            viewport = tuple(float(v) for v in line.split()[1:3])
        elif line.startswith("edit:"):
            edit = line[5:].strip()
            if edit == "none":
                root = original
            else:
                old, new = (part.strip() for part in edit.split(" -> "))
                if source.count(old) != 1:
                    failures.append(f"{line}: the text to change occurs {source.count(old)} times")
                root = ET.fromstring(source.replace(old, new))
        elif line.startswith("diag:"):
            wanted.setdefault(edit, (root, viewport, []))[2].append(line[5:].strip())
        else:
            head, rest = line.split(":", 1)
            t = float(head.split()[1])
            scene = S.resolve(root, t, Mono(), viewport)
            count += 1
            words = rest.split()
            if words[0] == "diag":
                want = rest.split("diag", 1)[1].strip()
                if not any(want in d for d in scene.diagnostics):
                    failures.append(f"{line}: not reported")
                continue
            if words[0] == "paint":
                got = S.paint_order(scene)
                if got != words[1:]:
                    failures.append(f"{line}: got {' '.join(got)}")
                continue
            address, what, *numbers = words
            node = scene.find(address)
            got = {"origin": node.origin, "point": node.point, "angle": (node.angle,), "active": (1.0 if node.active else 0.0,)}[what]
            want = tuple(float(v) for v in numbers)
            if any(abs(g - w) > 0.05 for g, w in zip(got, want)):
                failures.append(f"{line}: got {' '.join('%.3f' % g for g in got)}  [{edit}]")
    wanted.setdefault("none", (original, first_viewport(path), []))
    for edit, (tree, view, expected) in wanted.items():
        diags = sorted(set(S.resolve(tree, 0.0, Mono(), view).diagnostics))
        for want in expected:
            count += 1
            if not any(want in d for d in diags):
                failures.append(f"missing diagnostic: {want}  [{edit}]")
        for d in diags:
            if not any(want in d for want in expected):
                failures.append(f"unexpected diagnostic: {d}  [{edit}]")
    return original, count, failures


def main(argv):
    render, plain = "--render" in argv, "--plain" in argv
    only = [a for a in argv if not a.startswith("--")]
    bad = total = 0
    folder = next((os.path.abspath(a[6:]) for a in argv if a.startswith("--dir=")), CASES)
    out = next((os.path.abspath(a[6:]) for a in argv if a.startswith("--out=")), None)
    paths = [p for p in sorted(glob.glob(os.path.join(folder, "*.nothing")))
             if not only or any(o in os.path.basename(p) for o in only)]
    for path in paths:
        name = os.path.splitext(os.path.basename(path))[0]
        root, count, failures = check(path)
        total += count
        print(f"{'ok  ' if not failures else 'FAIL'} {name}  ({count} checks)")
        for failure in failures:
            print("     " + failure)
        bad += bool(failures)
        if render or plain:
            import draw
            viewport = first_viewport(path)
            zoom = 640 / (float(root.get("width")) if root.get("width") else viewport[0])
            target = out or (OUT if folder == CASES else os.path.join(OUT, os.path.basename(folder)))
            draw.render(root, os.path.join(target, "plain") if plain else target, name, zoom, overlay=not plain, viewport=viewport)
    print(f"{len(paths) - bad} of {len(paths)} cases, {total} checks")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
