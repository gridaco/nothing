"""Check what a reader without shaders owes a scene that links them.

The `.expect` files take the form of the shape keys. A `diag` without a frame
needs the document alone, so every reader refuses it. A line with a frame needs
a reader that runs shaders. For those the preview has to say what it can't
paint, at a `shader` or at a camera's `filter`. With --best-effort it paints
the scene as if each shader were a blur of nothing and the camera had no
filter, and says so once for each.
"""

import argparse
from pathlib import Path
import re
import shutil
from tempfile import TemporaryDirectory

from check_shape_keys import check_refusal, preview, read_png, variants

CASES = Path(__file__).resolve().parent / "shaders"
REPORT = re.compile(r":\d+:\d+: <(shader>: .*an SVG cannot hold a shader|filter>: .*a camera's filter)")
SHADER = re.compile(r"<shader\b[^>]*?(?:/>|>.*?</shader>)", re.S)
CAMERA = re.compile(r"(<camera\b[^>]*?)(?:/>|>.*?</camera>)", re.S)


def without_shaders(source):
    """The same scene for a reader that has none. A blur of zero keeps the picture
    of its owner apart, as the shader does."""
    return SHADER.sub("<blur/>", CAMERA.sub(r"\1/>", source))


def check_sample(binary, fixture, source, frame):
    where = f"{fixture.name}: frame {frame}"
    at = ["--frame", str(frame)]
    refused = preview(binary, fixture, *at)
    reports = refused.stderr.decode().splitlines()
    if not refused.returncode or refused.stdout or len(reports) != 1 or not REPORT.search(reports[0]):
        return [f"{where}: expected one refusal at a shader or a camera's filter, got {reports}"]
    partial = preview(binary, fixture, *at, "--best-effort", "--png")
    reports = partial.stderr.decode().splitlines()
    if partial.returncode or not reports or not all(REPORT.search(line) for line in reports):
        return [f"{where}: --best-effort has to paint and to name what it left out, got {reports}"]
    if len(set(reports)) != len(reports):
        return [f"{where}: --best-effort named something twice: {reports}"]
    # Placed scenes keep their own shaders here, so this sample may still report those.
    fixture.write_text(without_shaders(source))
    plain = preview(binary, fixture, *at, "--best-effort", "--png")
    fixture.write_text(source)
    if plain.returncode or read_png(partial.stdout) != read_png(plain.stdout):
        return [f"{where}: --best-effort changed more than the shaders {plain.stderr.decode()}"]
    return []


def check(binary, fixture):
    original, cases = variants(fixture)
    count, failures = 0, []
    for (source, extra), expectations in cases.items():
        fixture.write_text(source)  # Only the private copy is edited.
        diags, frames = expectations["diags"], expectations["frames"]
        if extra or (diags and frames):
            raise ValueError(f"{fixture.name}: a refused variant has no samples")
        if diags:
            failures += check_refusal(binary, fixture, diags, ["--frame", "0"])
            count += 1
        for frame in sorted(frames):
            failures += check_sample(binary, fixture, source, frame)
            count += 1
    fixture.write_text(original)
    return count, failures


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("binary", type=Path, help="path to the built ncf-preview")
    parser.add_argument("cases", nargs="*", help="case stems to run, such as 01-points")
    args = parser.parse_args()
    binary = args.binary.resolve()
    total = 0
    with TemporaryDirectory() as dest:
        work = Path(dest) / CASES.name
        shutil.copytree(CASES, work)
        fixtures = sorted(work.glob("*.nothing"))
        if not fixtures or {p.stem for p in fixtures} != {p.stem for p in work.glob("*.expect")}:
            raise ValueError(f"expected a .nothing and .expect pair for every case in {CASES}")
        for fixture in fixtures:
            if args.cases and fixture.stem not in args.cases:
                continue
            count, failures = check(binary, fixture)
            total += len(failures)
            print(f"{fixture.stem}: {count} checks, {'ok' if not failures else f'FAILED {len(failures)}'}")
            for failure in failures:
                print(f"  {failure}")
    if total:
        raise SystemExit(f"shaders: {total} checks failed")
    print("shaders: all checks passed")


if __name__ == "__main__":
    main()
