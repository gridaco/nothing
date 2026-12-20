"""Compare three edits of the same Wren performance. Use Python 3.9 or later."""
import argparse
import difflib
from fractions import Fraction
from pathlib import Path
import re
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
NCF = HERE.parents[2]
WREN = HERE.parent / "wren.nothing"
STEP = NCF / "conformance/physics/01-step.nothing"
# These are labels in the author's source. No IDs are added to unnamed groups.
MARKS = {name: f'id="{name}"' for name in ("near-R", "upper-R", "fore-R", "wag-R", "hand-R")}
MARKS.update(wrist="<!-- the hand lags the wag", curl="<!-- hand R: curl -->",
             fist="<!-- hand R: fist -->", relaxed="<!-- hand R: relaxed_R -->",
             wave="<!-- hand R: wave -->")


def track(text, name):
    mark = MARKS[name]
    assert text.count(mark) == 1
    start = text.index("<animate ", text.index(mark))
    return start, text.index("</animate>", start) + len("</animate>")


def replace_tracks(source, edit):
    edits = []
    for name in MARKS:
        a, b = track(source, name)
        edits.append((a, b, edit(name, source[a:b])))
    for a, b, new in sorted(edits, reverse=True):
        source = source[:a] + new + source[b:]
    return source


def reference(source):
    sheet = {}
    for line in (HERE / "reference.txt").read_text().splitlines():
        if line.startswith("#") or not line:
            continue
        name, *pairs = line.split()
        sheet[name] = dict(pair.split("=") for pair in pairs)
    assert sheet.keys() == MARKS.keys()

    def patch(name, text):
        addresses = sheet[name]
        # A single pass prevents cascades where a new time is another key's old time.
        def update(match):
            old = match[1]
            return f'frame="{addresses.pop(old, old)}"'
        out = re.sub(r'frame="(\d+)"', update, text)
        assert not addresses, (name, addresses)
        return out

    return replace_tracks(source, patch)


def insert(scene, child):
    return scene.replace("\n", f"\n  {child}\n", 1)


def segments(source):
    """A. Mark keys in their original tracks and apply one common offset."""
    def mark(name, text):
        def tag(match):
            n = int(match[1])
            return match[0] + (' segment="wave"' if 184 <= n <= 256 else '')
        return re.sub(r'frame="(\d+)"', tag, text)
    return insert(replace_tracks(source, mark), '<segment id="wave" offset="0f"/>')


def shift(scene):
    delay = int(ET.fromstring(scene).find("segment").get("offset")[:-1])
    scene = re.sub(r'  <segment .*/>\n', '', scene)
    return re.sub(r'frame="(\d+)" segment="wave"',
                  lambda m: f'frame="{int(m[1]) + delay}"', scene)


def xml(node):
    return ET.tostring(node, encoding="unicode", short_empty_elements=True)


def action_scene(source):
    """B. Leave curves with their owners. Keep a fallback under the action."""
    def split(name, text):
        a = ET.fromstring(text)
        early, middle, late = [], [], []
        for key in a:
            frame = int(key.get("frame", -1))  # Wren's fractional keys are all earlier.
            if frame < 184:
                early.append(key)
            elif frame > 256:
                late.append(key)
            else:
                key.set("frame", str(frame - 184))
                middle.append(key)
        if a.get("repeatCount"):
            assert not early and not late and a.get("repeatCount") == "3"
        else:
            # Hold between the last unshifted key and the first moved key.
            # Include the initial pose so the next play restores it as well.
            assert len(late) == 1 and middle[-1].get("value") == late[0].get("value")
            early[-1].attrib.pop("keySplines", None)
            early[-1].set("ease", "hold")
            if middle[0].get("frame") != "0":
                middle.insert(0, ET.Element("key", frame="0", value=early[-1].get("value"), ease="hold"))
            middle[-1].attrib.pop("keySplines", None)
            middle[-1].attrib.pop("ease")
        active = ET.Element("animate", action="wave", **a.attrib)
        active.extend(middle)
        a[:] = early + late
        level = len(text.splitlines()[-1].split("<")[0]) // 2
        for element in (a, active):
            ET.indent(element, level=level)
        return (xml(a) + "\n" + "  " * level if len(a) else "") + xml(active)

    return insert(replace_tracks(source, split),
                  '<action id="wave" dur="72f"><play begin="184f" fill="freeze"/></action>')


def plain(scene):
    """Lower the frozen occurrences used in this study to ordinary owner tracks."""
    root = ET.fromstring(scene)
    action = root.find("action")
    root.remove(action)
    for owner in root.iter():
        for a in owner.findall("animate[@action]"):
            assert a.get("action") == action.get("id") and a.get("fill") == "freeze"
            owner.remove(a)
            for play in action:
                assert play.get("fill") == "freeze" and not play.get("repeatCount")
                b = ET.fromstring(xml(a))
                del b.attrib["action"]
                for key in b:
                    f = int(play.get("begin")[:-1]) + Fraction(key.get("frame")) / Fraction(play.get("rate", "1"))
                    if f.denominator == 1:
                        key.set("frame", str(f))
                    else:
                        del key.attrib["frame"]
                        key.set("time", f"{f / 24}s")
                owner.append(b)
    return xml(root)


def march(scene):
    """Give the two feet alternating lifts on the scene clock. Keep a full body view."""
    root = ET.fromstring(scene)
    root.find("action").insert(0, ET.Element("play", begin="80f", rate="2", fill="freeze"))
    root.find("camera")[:] = []
    for side, heights in [("R", [0, -42, 0, 0, 0]), ("L", [0, 0, 0, -42, 0])]:
        owner = root.find(f'.//group[@id="foot-{side}"]')
        lift = ET.SubElement(owner, "animate", attributeName="translate-y", repeatCount="12")
        for f, y in zip(range(0, 25, 6), heights):
            key = ET.SubElement(lift, "key", frame=str(f), value=str(y))
            if f < 24:
                key.set("ease", "spline")
                key.set("keySplines", "0.333 0 0.667 1")
    return xml(root)


def owners(scene):
    root = ET.fromstring(scene)
    found = {n.get("id"): n for n in root.iter() if n.get("id") in MARKS}
    wrist = found["hand-R"].find("group")
    found["wrist"] = wrist
    found.update(zip(["curl", "fist", "hip", "relaxed", "wave"], wrist.findall("group")))
    return found


def at(key):
    if "frame" in key.attrib:
        return Fraction(key.get("frame"))
    return Fraction(key.get("time")[:-1]) * 24


def sample(node, t):
    """Identify a scalar or the exact interval, fraction and controls on plain tracks."""
    winner = None
    for a in node.findall("animate"):
        assert "action" not in a.attrib
        start, end = at(a[0]), at(a[-1])
        if t < start or (winner and start < winner[0]):
            continue
        if t >= start + (end - start) * int(a.get("repeatCount", "1")):
            if a.get("fill") == "freeze":
                winner = start, float(a[-1].get("value"))
            continue
        q = start + (t - start) % (end - start)
        left = a[0]
        for right in a[1:]:
            if q < at(right):
                x, y = float(left.get("value")), float(right.get("value"))
                value = x
                if x != y and q != at(left) and left.get("ease") != "hold":
                    u = (q - at(left)) / (at(right) - at(left))
                    value = x, y, u, left.get("ease"), left.get("keySplines")
                winner = start, value
                break
            left = right
    return winner[1] if winner else float(node.get(node.find("animate").get("attributeName"), "0"))


def compare(reference, candidate):
    a, b = owners(reference), owners(candidate)
    assert a.keys() == b.keys()
    hands = ("hip", "curl", "fist", "relaxed", "wave")
    for half in range(585):  # Every half frame through the last authored hand key.
        t = Fraction(half, 2)
        values = {name: sample(node, t) for name, node in b.items()}
        for name, value in values.items():
            assert value == sample(a[name], t), (name, t, value, sample(a[name], t))
        assert sum(values[name] for name in hands) == 1, t
    return b


def check_gesture(nodes):
    expected = {"near-R": (212, .2649), "upper-R": (212, -36.963), "fore-R": (214, 262.83),
                "hand-R": (216, 6), "wrist": (215, -6), "wag-R": (216, 12)}
    for name, (f, value) in expected.items():
        assert sample(nodes[name], f) == value, (name, f)
    for f in range(288):
        assert sample(nodes["wave"], f) == int(211 <= f < 241)
    for start in (214, 222, 230):
        assert [sample(nodes["wag-R"], start + i) for i in (0, 2, 6)] == [0, 12, -12]


def delay(scene):
    assert scene.count('begin="184f"') == 1
    return scene.replace('begin="184f"', 'begin="190f"')


def pair_scene(left, right=None):
    """Two synchronous placements. A separate right source is the control."""
    ending = '/>' if right else '><performance inputs="wave.delay=6f"/></sequence>'
    return f'''<scene width="1440" height="1080" frame-rate="24">
  <sequence href="{left}.nothing" begin="0f" dur="288f" source-start="0s"/>
  <sequence href="{right or left}.nothing" begin="0f" dur="288f" source-start="0s"
            translate-x="720"{ending}
</scene>
'''


def wrist_peak(scene, frame):
    start, end = track(scene, "wrist")
    fragment = scene[start:end]
    old = f'frame="{frame}" value="6"'
    assert fragment.count(old) == 1
    return scene[:start] + fragment.replace(old, f'frame="{frame}" value="9"') + scene[end:]


def study(folder):
    src = WREN.read_text()
    ref = reference(src)
    a = segments(src)
    late = a.replace('offset="0f"', 'offset="6f"')
    assert shift(a) == src and shift(late) == ref
    b = action_scene(src)
    delayed = delay(b)
    base, lowered = plain(b), plain(delayed)
    compare(src, base)
    check_gesture(compare(ref, lowered))

    pair = march(b)
    pair_late = delay(pair)
    old = 'frame="28" value="6"'
    assert pair_late.count(old) == 1
    revised = pair_late.replace(old, 'frame="28" value="9"')
    for text, f, peak in [(pair, 212, 6), (pair_late, 218, 6), (revised, 218, 9)]:
        wrist = owners(plain(text))["wrist"]
        assert sample(wrist, 94) == sample(wrist, f) == peak

    step = STEP.read_text()
    pendulum = insert(step.replace('<animate ', '<animate action="step" '),
                      '<action id="step" dur="48f"><play begin="6f" fill="freeze"/></action>')
    assert step.count('frame="1"') == 1
    scenes = {"original": src, "reference": ref, "offset": shift(late),
              "action": b, "delayed": delayed, "expanded": lowered,
              "march": pair, "march-late": pair_late, "march-edited": revised,
              "duet": pair_scene("action"), "duet-control": pair_scene("original", "reference"),
              "action-edited": wrist_peak(b, 28), "duet-edited": pair_scene("action-edited"),
              "original-edited": wrist_peak(src, 212), "reference-edited": wrist_peak(ref, 218),
              "duet-edited-control": pair_scene("original-edited", "reference-edited"),
              "step": pendulum, "step-expanded": plain(pendulum),
              "step-reference": step.replace('frame="1"', 'frame="7"')}
    for name, text in scenes.items():
        (folder / f"{name}.nothing").write_text(text)
    (folder / "offset.xml").write_text(a)
    (folder / "offset-late.xml").write_text(late)
    (folder / "reference.diff").write_text("".join(difflib.unified_diff(
        src.splitlines(True), ref.splitlines(True), "wren.nothing", "reference.nothing")))
    changed = sum(a != b for a, b in zip(src.splitlines(), ref.splitlines()))
    assert changed == a.count('segment="wave"') == 63
    print(f"Hand edit matched {changed} keys on {len(MARKS)} tracks. "
          "Both action expansions matched 585 half-frame samples on all 11 channels.")
    print("Shared wrist peak 6° → 9° at frames 94 and 218. "
          "Delaying the second play moved its peak from 212 to 218.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="New or empty output directory")
    parser.add_argument("--preview", type=Path, help="Run preview and history checks")
    parser.add_argument("--full", action="store_true", help="Compare every frame from 183 to 263")
    parser.add_argument("--nothing", dest="n4", metavar="EXECUTABLE", type=Path, help="Nothing rig_cases binary for headless checks")
    args = parser.parse_args()
    if args.full and not args.preview:
        parser.error("--full requires --preview")
    if args.folder.exists() and (not args.folder.is_dir() or any(args.folder.iterdir())):
        parser.error("Use a new or empty output directory.")
    args.folder.mkdir(parents=True, exist_ok=True)
    study(args.folder)
    if args.preview:
        from render import pictures
        pictures(args.preview, args.folder, args.full)
    if args.n4:
        from render import native
        native(args.n4, args.folder)


if __name__ == "__main__":
    main()
