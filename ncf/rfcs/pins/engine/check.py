#!/usr/bin/env python3
"""Run the layout cases: `python3 engine/check.py [--render | --plain] [--out=DIR] [case ...]`.

`--render` writes a WebP picture of every sample to `out/` with boxes and pins
drawn over it. `--plain` writes the picture alone. `--out=DIR` writes the
pictures to another folder. `--dir=authors` runs another folder.

A case is `cases/<name>.nothing` beside `cases/<name>.expect`. The expectation
file is line based so another implementation can read it:

    viewport 1920x1080          optional, for a scene without dimensions
    at base | at frame 12 | at time 1/2s
      b.left == a.right + 24    any measurer
      mono: a.width == 192      arithmetic measurer only
      diag: closes a cycle      a diagnostic containing this text is required

A term is `path.line`. A path is sibling ids from the scene (`card/title`),
`scene`, or `owner/mask`. Ids may contain hyphens, so write a subtraction with spaces around it. Lines are in scene layout space, before transforms:
left right top bottom center-x center-y width height baseline last-baseline,
plus `painted-*` for the bounds after transforms, `inline-size`, and `lines`.
A block that lists no `diag:` requires that there are none.
"""

from __future__ import annotations

import glob
import os
import re
import sys
import xml.etree.ElementTree as ET
from typing import List, Optional, Tuple

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import ncf_layout as L          # noqa: E402
from measure import Faces, Mono  # noqa: E402

CASES = os.path.normpath(os.path.join(HERE, "../cases"))
OUT = os.path.normpath(os.path.join(HERE, "../out"))

BOX_LINES = ("left", "right", "top", "bottom", "center-x", "center-y", "width", "height")
LINES = sorted(BOX_LINES + tuple("painted-" + l for l in BOX_LINES)
               + ("baseline", "last-baseline", "inline-size", "lines"), key=len, reverse=True)
TERM = re.compile(r"(?<![A-Za-z0-9_.-])([A-Za-z_][A-Za-z0-9_-]*(?:/[A-Za-z_][A-Za-z0-9_-]*)*)\.(" + "|".join(LINES) + r")(?![A-Za-z0-9_-])")
COMPARE = re.compile(r"(==|!=|<=|>=|<|>)")


def _of(interval, line: str) -> float:
    lo, hi = interval
    return {"left": lo, "top": lo, "right": hi, "bottom": hi, "center-x": (lo + hi) / 2,
            "center-y": (lo + hi) / 2, "width": hi - lo, "height": hi - lo}[line]


def term(scene: L.Node, path: str, line: str) -> float:
    node = scene if path == "scene" else L.find(scene, path)
    if line == "lines":
        return float(len(node.lines))
    if line == "inline-size":
        return node.derived["inline-size"] if "inline-size" in node.derived else float(node.g["inline-size"])
    if line in ("baseline", "last-baseline"):
        return node.baselines[line == "last-baseline"] + node.origin[L.Y]
    boxes = L.painted(node) if line.startswith("painted-") else node.box()
    line = line.replace("painted-", "")
    return _of(boxes[L.Y if line in ("top", "bottom", "center-y", "height") else L.X], line)


def holds(scene: L.Node, expression: str, tolerance: float) -> Tuple[bool, str]:
    parts = COMPARE.split(expression)
    if len(parts) != 3:
        raise ValueError(f"expected one comparison in {expression!r}")
    scope = {"abs": abs, "min": min, "max": max}
    lhs, rhs = (eval(TERM.sub(lambda m: repr(term(scene, m.group(1), m.group(2))), side),
                     {"__builtins__": {}}, scope) for side in (parts[0], parts[2]))
    near = abs(lhs - rhs) <= tolerance
    ok = {"==": near, "!=": not near, "<=": lhs <= rhs + tolerance, ">=": lhs >= rhs - tolerance,
          "<": lhs < rhs - tolerance, ">": lhs > rhs + tolerance}[parts[1]]
    return ok, f"{lhs:g} {parts[1]} {rhs:g}"


def run_case(scene_path: str, measure, render: bool) -> List[str]:
    """Return the failures of one case under one measurer."""
    root = ET.parse(scene_path).getroot()
    name = os.path.splitext(os.path.basename(scene_path))[0]
    failures: List[str] = []
    viewport: Optional[Tuple[float, float]] = None
    scene: Optional[L.Node] = None
    expected_diags: List[str] = []
    label = ""

    def close() -> None:
        if scene is None:
            return
        found = list(dict.fromkeys(scene.diagnostics))
        for wanted in expected_diags:
            if not any(wanted in d for d in found):
                failures.append(f"{name} [{label}]: missing diagnostic {wanted!r}; got {found}")
        if len(found) != len(expected_diags):
            failures.append(f"{name} [{label}]: expected {len(expected_diags)} diagnostics, got {found}")

    with open(os.path.splitext(scene_path)[0] + ".expect") as handle:
        for raw in handle:
            line = raw.split("#")[0].strip()
            if not line:
                continue
            if line.startswith("viewport "):
                viewport = tuple(float(v) for v in line.split()[1].split("x"))
            elif line.startswith("at "):
                close()
                words = line.split()
                label = line + (f" @{int(viewport[0])}x{int(viewport[1])}" if viewport else "")
                scene = L.at(root, frame=int(words[2]) if words[1] == "frame" else None,
                             time=words[2] if words[1] == "time" else None, base=os.path.dirname(scene_path))
                L.resolve(scene, measure, viewport)
                expected_diags = []
                if render:
                    from render import render as draw
                    os.makedirs(OUT, exist_ok=True)
                    tag = re.sub(r"[^A-Za-z0-9]+", "-", label[3:]).strip("-")
                    draw(scene, os.path.join(OUT, f"{name}@{tag}.webp"), measure, overlay=render != "plain")
            elif line.startswith("diag:"):
                expected_diags.append(line[5:].strip())
            else:
                only_mono = line.startswith("mono:")
                if only_mono and measure.name != "mono":
                    continue
                expression = line[5:].strip() if only_mono else line
                try:
                    ok, shown = holds(scene, expression, 1e-6 if measure.name == "mono" else 1e-4)
                except Exception as error:      # a broken expectation is a failure, not a crash
                    ok, shown = False, f"{type(error).__name__}: {error}"
                if not ok:
                    failures.append(f"{name} [{label}] ({measure.name}): {expression}   →   {shown}")
    close()
    return failures


def self_test() -> None:
    """The transform example from the Level 1 spatial chapter still holds with ℓ = 0."""
    node = L.Node("shape", None, {"pivot-x": "2", "pivot-y": "3", "scale-x": "2", "scale-y": "3",
                                  "skew-x": "45", "rotate": "90", "translate-x": "10", "translate-y": "20"}, {})
    node.local = [(0.0, 0.0), (0.0, 0.0)]
    x, y = L.apply(L.local_matrix(node), 3, 4)
    assert abs(x - 9) < 1e-9 and abs(y - 28) < 1e-9, (x, y)


def main(argv: List[str]) -> int:
    global OUT
    OUT = next((os.path.abspath(a[6:]) for a in argv if a.startswith("--out=")), OUT)
    render = "plain" if "--plain" in argv else "--render" in argv
    wanted = [a for a in argv if not a.startswith("--")]
    folders = [a[6:] for a in argv if a.startswith("--dir=")] or [CASES]
    self_test()
    measurers = [Mono()]
    try:
        faces = Faces()
        faces.advance("x", L.Font("PT Serif", 400, 10))
        measurers.append(faces)
    except Exception as error:
        print(f"note: real-font run skipped ({error})")
    paths = sorted(p for folder in folders for p in glob.glob(os.path.join(folder, "*.nothing")))
    if wanted:
        paths = [p for p in paths if any(w in os.path.basename(p) for w in wanted)]
    failed = 0
    for path in paths:
        failures: List[str] = []
        for measure in measurers:
            # Pictures come from the real face when there is one.
            failures += run_case(path, measure, render if measure is measurers[-1] else False)
        print(("ok   " if not failures else "FAIL ") + os.path.basename(path))
        for failure in failures:
            print("     " + failure)
        failed += bool(failures)
    print(f"{len(paths) - failed}/{len(paths)} cases pass under {', '.join(m.name for m in measurers)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
