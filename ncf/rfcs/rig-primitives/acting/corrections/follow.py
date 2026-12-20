"""Compare duplicated translation, one local weight and a horizontal follow on Wren."""

import argparse
from pathlib import Path
import json
import subprocess

HERE = Path(__file__).resolve().parent
NCF = HERE.parents[3]
WREN = HERE.parents[1] / "wren.nothing"
ORIGINAL = 'frame="26" value="42"'
EDIT = 'frame="26" value="72"'


def variants():
    source = WREN.read_text()
    assert source.count(ORIGINAL) == 2
    shadow_start = source.index('<shape opacity="1" translate-x="0" blend-mode="multiply">')
    shadow_end = source.index("</shape>", shadow_start) + len("</shape>")
    shadow = source[shadow_start:shadow_end]
    start = shadow.index('<animate attributeName="translate-x"')
    track = shadow[start : shadow.index("</animate>", start) + len("</animate>")]
    assert track.count("<key ") == 26 and source.count(track) == 2
    # The first copy belongs to the shadow. Leave it behind as a negative control.
    foot = source.index('<group id="foot-L"')
    stale = source[:foot] + source[foot:].replace(ORIGINAL, EDIT)

    # One unit of the shared weight shifts the foot and shadow by one local unit.
    declaration = (
        '<morph id="step-L">'
        + track.replace('attributeName="translate-x"', 'attributeName="weight"')
        + "</morph>"
    )
    shared = source.replace(track, '<morph-target morph="step-L" translate-x="1"/>')
    mark = "<!-- concept pixels to scene units -->"
    shared = shared.replace(mark, mark + "\n    " + declaration, 1)
    # The receiver pivot aligns to the drawn foot pivot. The existing 72-unit
    # offset between foot and shadow centers remains on the ellipse.
    wrapper = (
        '<group pivot-x="300"><follow target="foot-L" axis="x"/>\n    '
        + shadow.replace(track, "")
        + "\n    </group>"
    )
    follow = source.replace(shadow, wrapper)
    assert shared.count(ORIGINAL) == follow.count(ORIGINAL) == 1
    return {
        "before": source,
        "stale": stale,
        "copied": source.replace(ORIGINAL, EDIT),
        "shared": shared.replace(ORIGINAL, EDIT),
        "follow": follow.replace(ORIGINAL, EDIT),
    }


def picture(preview, scene, frame):
    output = scene.with_name(f"{scene.stem}-{frame}.png")
    subprocess.run([preview, scene, "--frame", str(frame), "--png", "-o", output], check=True)
    return output.read_bytes()


def native(binary, scene):
    # The shadow lies at y=1004 and shifts about 19.4 screen pixels. Probe
    # both feathered edges and the flat floor on either side.
    points = [[x, y] for y in (1000, 1004, 1008) for x in range(216, 411, 2)]
    request = dict(
        path=str(scene),
        headless=True,
        sets=[],
        probes=[dict(frame=26, pixels=points, shapes=[], render=True)],
    )
    result = json.loads(
        subprocess.check_output([binary], input=json.dumps(request) + "\n", text=True)
    )
    assert "results" in result and "pixels" in result["results"][0], result
    return result["results"][0]["pixels"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preview", type=Path, default=NCF / "target/release/ncf-preview")
    parser.add_argument("--nothing", dest="n4", metavar="EXECUTABLE", type=Path, help="Also compare Nothing headless rig_cases probes")
    parser.add_argument("--out", type=Path, default=NCF / "target/performers/foot")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    scenes = {}
    for name, variant in variants().items():
        scenes[name] = args.out / f"{name}.nothing"
        scenes[name].write_text(variant)
    for f in (26, 21, 24, 34, 42):
        frames = {name: picture(args.preview, scene, f) for name, scene in scenes.items()}
        assert frames["shared"] == frames["copied"], ("shared", f)
        assert frames["follow"] == frames["copied"], ("follow", f)
        assert (frames["stale"] == frames["copied"]) == (f in (21, 42)), ("stale", f)
        assert (frames["before"] == frames["copied"]) == (f in (21, 42)), ("before", f)
        print(f"Frame {f} matched the two-key reference.", flush=True)
    if args.n4:
        samples = {name: native(args.n4, scene) for name, scene in scenes.items()}
        assert samples["shared"] == samples["copied"] == samples["follow"]
        changed = sum(a != b for a, b in zip(samples["stale"], samples["copied"]))
        assert changed > 0
        print(
            f"N4 matched all {len(samples['copied'])} probe blocks. {changed} detected the stale shadow."
        )
