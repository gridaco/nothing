"""Run from runtime/. Output goes to a fresh directory. See README.md."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess

from markup import Markup
from revision import Revision
from wren import rename

RUNTIME = Path(__file__).resolve().parents[4] / "runtime"


def accept(plan, output):
    output.write_text(plan.diff())
    plan.check()
    assert plan.before.path.read_bytes() == plan.before.data
    changed = plan.save()
    assert changed == (plan.data != plan.before.data)
    assert plan.before.path.read_bytes() == plan.data


def wren(folder):
    project = shutil.copytree(RUNTIME / "examples/wren", folder / "renamed")
    before = Revision.read(project, "wren.nothing")
    old, new = "knee-L-depth", "knee-L-profile"
    edit = rename(before.data, old, new)
    assert [len(lines) for _, lines in edit.uses] == [7, 7, 7]
    assert edit.data == before.data.replace(old.encode(), new.encode())
    accept(before.propose(edit.data), folder / "rename.diff")
    assert rename(before.path.read_bytes(), new, old).data == before.data

    # A passing comparison needs an independently visible failure.
    control = shutil.copytree(RUNTIME / "examples/wren", folder / "disabled")
    xml = Markup(before.data)
    drive = xml.morphs[old].find("drive")
    xml.set(drive, "weight", " ".join("0" for _ in drive.get("weight").split()))
    (control / before.key).write_bytes(xml.result())
    Revision.read(control, before.key)
    return {"declaration": edit.declaration, "owner_and_target_lines": edit.uses}


def wren_pictures(folder, reader):
    from experiments.attachment.pictures import render, rgba, difference

    order = [*range(24), 94, 210, 218, 287, 18, 0]
    def frames(project, tag, numbers):
        source = project if reader == "n4" else project / "wren.nothing"
        return render(reader, source, numbers, folder / f"{reader}-{tag}")[0]

    base = frames(RUNTIME / "examples/wren", "base", order)
    after = frames(folder / "renamed", "after", order)
    changed = frames(folder / "disabled", "disabled", [18])
    for a, b in zip(base, after, strict=True):
        assert difference(rgba(a), rgba(b))["changed_pixels"] == 0, (a, b)
    negative = difference(rgba(base[18]), rgba(changed[0]))
    assert negative["changed_pixels"] > 0, negative
    return {"equal_frames": order, "disabled_at_18": negative}


def grid_pictures(folder, reader, subject, inputs):
    from experiments.attachment.pictures import rgba, difference

    panels = folder / reader
    panels.mkdir()
    def paint(stage, x, y, extra=0):
        path = folder / f"{stage}.nothing"
        dest = panels / f"{stage}-{x}-{y}-{extra}.png"
        controls = {inputs[0]: x, inputs[1]: y,
                    "blink" if subject == "arcade" else "beacon": extra}
        cmd = ([os.environ["NCF_PREVIEW_BIN"], path, "--frame", "0", "--png", "-o", "-"]
               if reader == "preview" else
               [RUNTIME / "target/release/examples/rig_frame", path, "--frames", "0", "--png"])
        for name, value in controls.items():
            cmd.extend(["--set", f"{name}={value}"])
        with dest.open("xb") as out, dest.with_suffix(".log").open("wb") as log:
            subprocess.run(cmd, stdout=out, stderr=log, check=True)
        if reader == "n4":
            result = json.loads(dest.with_suffix(".log").read_text().splitlines()[-1])
            assert not result["diagnostics"] and result["frame"] == 0
        return rgba(dest)

    checks = {}
    for x, y, extra in [(-1, -1, 0), (.125, .5, 0), (.25, 1, 0), (.5, .5, 1), (1, 1, 0)]:
        a, b = [paint(stage, x, y, extra) for stage in ("received", "inserted")]
        checks[f"{x},{y},{extra}"] = difference(a, b)
        assert checks[f"{x},{y},{extra}"]["changed_pixels"] == 0, (subject, reader, checks)
    corrected = paint("corrected", .25, 1)
    control = difference(rgba(panels / "inserted-0.25-1-0.png"), corrected)
    moved = difference(corrected, paint("moved", .25, 1))
    assert control["changed_pixels"] > 0 and moved["changed_pixels"] > 0, (control, moved)
    extra = difference(rgba(panels / "inserted-0.5-0.5-1.png"), paint("inserted", .5, .5))
    assert extra["changed_pixels"] > 0
    # Arcade also drives body parts directly from turn. Only the map should
    # reproduce the entire corrected picture when sampled at the new stop.
    if subject == "map":
        assert not difference(corrected, paint("moved", 1/3, 1))["changed_pixels"]
    return {"insertion": checks, "correction": control, "retime": moved, "independent": extra}


def run(folder, study, readers):
    folder.mkdir(parents=True)
    results = {}
    if study == "wren":
        results["source"] = wren(folder)
        for reader in readers:
            results[reader] = wren_pictures(folder, reader)
    elif study == "grid":
        import grid_case
        for subject, (inputs, _) in grid_case.SELECTION.items():
            case = folder / subject
            results[subject] = {"source": grid_case.handoff(case, subject)}
            for reader in readers:
                results[subject][reader] = grid_pictures(case, reader, subject, inputs)
    elif study == "mesh":
        import mesh_case
        results = mesh_case.run(folder)
        if readers:
            results["pictures"] = mesh_case.compare(folder, readers)
    else:
        raise ValueError(study)
    (folder / "report.json").write_text(json.dumps(results, indent=2) + "\n")
    print(study, results, flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable the evidence checks")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    studies = ("wren", "grid", "mesh")
    parser.add_argument("--study", choices=studies)
    parser.add_argument("--pictures", nargs="+", choices=("preview", "nothing", "n4"), default=[])
    args = parser.parse_args()
    # Keep existing report keys and evidence directory names.
    readers = ["n4" if reader == "nothing" else reader for reader in args.pictures]
    for study in ([args.study] if args.study else studies):
        run(args.out.resolve() / study, study, readers)
