"""Independent picture and motion probes for the Wren study."""
import json
from math import atan2, degrees, pi
import re
import subprocess
from xml.etree import ElementTree as ET


def swing(preview, folder):
    # Probe the same scene on every simulation step by converting all addresses
    # from 24 to 240 fps, including both action and scene clocks.
    fast = ET.parse(folder / "step.nothing")
    fast.getroot().set("frame-rate", "240")
    fast.find("action").set("dur", "480f")
    fast.find("action/play").set("begin", "60f")
    for key in fast.iter("key"):
        key.set("frame", str(10 * int(key.get("frame"))))
    fast.write(folder / "steps.nothing")
    subprocess.run([preview, folder / "steps.nothing", "--inspect-attachments",
                    "--frames", "0..80", "-o", folder / "step-{frame}.svg"], check=True)

    def angle(data):
        node = ET.fromstring(data).find('.//*[@data-ncf-address="0/0"]')
        return float(re.search(r'rotate\(([^)]+)\)', node.get("transform"))[1])

    phi = omega = 0.
    h = 1 / 240
    for k in range(81):
        # The weight step moves the pivot by 24, then leaves it still.
        push = {70: 24, 71: -24}.get(k, 0) / (48 * h ** 2)
        omega += h * (push - (4 * pi) ** 2 * phi - .4 * 4 * pi * omega)
        phi += h * omega
        observed = angle((folder / f"step-{k}.svg").read_bytes())
        assert abs(observed - degrees(phi)) < 1e-6, (k, observed, degrees(phi))
    for frame, expected in [(8, 19.4687037), (6, 0), (7, 28.6478898)]:
        for scene in ("step-reference", "step-expanded", "step"):
            svg = subprocess.check_output([preview, folder / f"{scene}.nothing",
                                           "--frame", str(frame), "--inspect-attachments"])
            assert abs(angle(svg) - expected) < 1e-6, (scene, frame, angle(svg))
    print("Pendulum matched 81 steps at 240 Hz and fresh seeks to frames 8, 6 and 7.")


def pictures(preview, folder, full):
    swing(preview, folder)

    def frame(scene, n):
        path = folder / f"{scene}-{n}.png"
        if not path.exists():
            subprocess.run([preview, folder / f"{scene}.nothing", "--png",
                            "--frame", str(n), "-o", path], check=True)
        return path.read_bytes()

    if full:
        for scene in ("original", "action", "reference", "delayed", "expanded"):
            subprocess.run([preview, folder / f"{scene}.nothing", "--png",
                            "--frames", "183..263", "-o", folder / (scene + "-{frame}.png")],
                           check=True)
    changed = []
    for f in range(183, 264) if full else (189, 210, 215, 241):
        before = frame("original", f)
        after = frame("reference", f)
        assert before == frame("action", f), ("original", f)
        assert after == frame("delayed", f) == frame("expanded", f), ("delay", f)
        if before != after:
            changed.append(f)
    assert 210 in changed
    if full:
        assert changed == list(range(185, 255)), changed
    print(f"Wren pictures matched each control. {len(changed)} sampled frames changed.")
    for f in (94, 218):
        first, late, edited = (frame(scene, f) for scene in ("march", "march-late", "march-edited"))
        assert (first == late) == (f == 94) and late != edited, f
    print("Retiming changed only the second peak. Editing the wrist changed both.")
    for f in (212, 218):
        assert frame("duet", f) == frame("duet-control", f), ("shared source", f)
        assert frame("duet-edited", f) == frame("duet-edited-control", f), ("shared wrist", f)
        assert frame("duet", f) != frame("duet-edited", f)
    print("Both placements matched independently keyed controls at both wrist peaks.")


def native(binary, folder):
    # Addresses count drawable siblings only, as in the conformance case runner.
    hand = "0/13/2/0/10/0/3/0/1/0/4/0"
    sleeve = "0/13/2/0/11/6"
    ponytail = "0/5/1"
    foot = "0/7/0/1"
    frames = [26, 56, 189, 190, 194, 195, 210, 211, 212, 214, 215, 216, 220,
              222, 230, 240, 241, 244, 245, 262, 287, 215]
    probes = [dict(frame=f, shapes=[hand, sleeve, ponytail, foot], render=f == 210,
                   pixels=[[488, 480], [555, 498]] if f == 210 else []) for f in frames]

    def run(scene, requests):
        data = dict(path=str((folder / f"{scene}.nothing").resolve()), sets=[],
                    headless=True, probes=requests)
        reply = json.loads(subprocess.check_output([binary], input=json.dumps(data) + "\n", text=True))
        assert "results" in reply, reply
        result = reply["results"]
        assert len(result) == len(requests)
        indexed = {}
        for request, item in zip(requests, result):
            f = request["frame"]
            assert "refusal" not in item, item
            if f in indexed:
                assert item == indexed[f], (scene, f)
            indexed[f] = item
        return indexed

    ref, edit = run("reference", probes), run("delayed", probes)
    assert ref == edit
    # Offsets after the camera, stage, hips, lift, chest and shoulder.
    for f, index, expect in [(212, 6, -36.963), (214, 7, -97.17), (216, 8, 12),
                             (220, 8, -12), (216, 9, 6), (215, 10, -6)]:
        a, b, *_ = edit[f]["shapes"][hand]["maps"][index]
        assert abs(degrees(atan2(b, a)) - expect) < 1e-6, (f, index, a, b)
    assert edit[210]["painter"] == "headless-cpu"
    assert edit[210]["pixels"] == [[[254, 180, 141, 255]] * 4, [[254, 244, 234, 255]] * 4]
    print("N4 matched the hand, sleeve, ponytail and foot on 22 probes including a backward seek.")

    # At f210 Wren on the left has opened her hand while the right still curls it.
    pair = [dict(frame=210, shapes=[], pixels=[[555, 498], [720 + 555, 498]], render=True)]
    for side, f in enumerate((212, 218)):
        pair.append(dict(frame=f, shapes=[f"{side}/source/{hand}"], pixels=[], render=False))
    for scene, peak in (("duet", 6), ("duet-edited", 9)):
        shared = run(scene, pair)
        for side, f in enumerate((212, 218)):
            # The wrist is two groups above the palm path's shape.
            a, b, *_ = shared[f]["shapes"][f"{side}/source/{hand}"]["maps"][-3]
            assert abs(degrees(atan2(b, a)) - peak) < 1e-6
        if scene == "duet":
            assert shared[210]["pixels"] == edit[210]["pixels"]
    print("N4 sampled the two hands independently and both wrists followed one edit.")
