"""Freeze or replay the linked image corpus. See engine/paint/svg/README.md.

Run from runtime/ with the release examples built in their own workspaces.
No upstream code runs. The PNG header supplies the size, never the answer.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
from zipfile import ZIP_DEFLATED, ZipFile


PIN = "d8e064337faf01bc5a9579187a56dbdbe3eacc72"
BASELINE = "eba0eb0e4b3a71d6823802a7d7c99880385f76b0"
# Manifest of the independent 0.51 CPU run before the painter switch.
MANIFEST = "eae169b50c07f3f4554993b3e58849454ebd745c15cd127122b3f16bc9dd07c1"
TOTAL, RENDERS = 1679, 1231
EXE = ".exe" if sys.platform == "win32" else ""
CPU = Path("../ncf/target/release/examples/svg_reference" + EXE)
GPU = Path("target/release/examples/svg_replay" + EXE)


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(folder, *args):
    return subprocess.check_output(["git", "-C", folder, *args], text=True).strip()


def inventory(suite):
    require(git(suite, "rev-parse", "HEAD") == PIN, f"expected suite {PIN}")
    require(not git(suite, "status", "--porcelain"), "use a clean suite checkout")
    base = suite / "tests"
    cases = {p.relative_to(base).as_posix(): p for p in base.rglob("*.svg")}
    require(len(cases) == TOTAL, f"expected {TOTAL} paired cases")
    return dict(sorted(cases.items()))


def dimensions(path):
    with path.with_suffix(".png").open("rb") as png:
        header = png.read(24)
    require(header[:8] == b"\x89PNG\r\n\x1a\n" and header[12:16] == b"IHDR", path)
    return list(struct.unpack(">II", header[16:24]))


def pixel_path(case):
    return "pixels/" + case[:-4] + ".rgba"


def reference(item):
    case, path = item
    size = dimensions(path)
    result = subprocess.run(
        [CPU, path, *map(str, size), "--intrinsic"], capture_output=True, timeout=150
    )
    row = dict(case=case, source_sha256=digest(path.read_bytes()))
    message = result.stderr.decode().rstrip("\r\n")
    if result.returncode == 2:
        return dict(row, refusal=message), None
    require(result.returncode == 0, f"{case} {message}")
    require(len(result.stdout) == size[0] * size[1] * 4, f"short CPU image {case}")
    row.update(
        intrinsic=json.loads(message),
        viewport=size,
        premultiplied_rgba8_sha256=digest(result.stdout),
    )
    return row, result.stdout


def freeze(suite, cases, output):
    require(CPU.is_file(), f"build {CPU} first")
    with ZipFile(output, "x", ZIP_DEFLATED, compresslevel=4) as archive:
        archive.write(suite / "LICENSE", "LICENSE")
        archive.writestr("profile.json", json.dumps(dict(
            suite=f"https://github.com/linebender/resvg-test-suite/tree/{PIN}",
            baseline=BASELINE, reader="ncf-image", renderer="resvg 0.51.0",
            options="static linked SVG, closed resources, full source at paired PNG size",
            format="premultiplied sRGB RGBA8, top down", profile="release",
        ), indent=2))
        rows = []
        count = 0
        with ThreadPoolExecutor(max_workers=4) as pool:
            for row, data in pool.map(reference, cases.items()):
                rows.append(json.dumps(row, sort_keys=True))
                if data is not None:
                    count += 1
                    archive.writestr(pixel_path(row["case"]), data)
        manifest = ("\n".join(rows) + "\n").encode()
        archive.writestr("manifest.jsonl", manifest)
    print(f"{output}  {count} images, {len(rows)-count} refusals, manifest {digest(manifest)}")
    require(count == RENDERS, "the CPU acceptance set changed")
    require(digest(manifest) == MANIFEST, "the frozen CPU results differ, inspect before comparing")


# Only these nearly straight cubics turn sharply inside a stroke width.
# Keep the extra allowance local to each cap or turn in the 200-unit viewBox.
# See a_nearly_straight_cubic_keeps_its_end_tangents_and_a_tight_turn.
CAPS = [(20, 160, 10), (160, 20, 10)]
TURNS = {
    "painting/stroke/line-as-curve-1.svg": CAPS,
    "painting/stroke/line-as-curve-2.svg": CAPS,
    "painting/stroke/control-points-clamping-1.svg": [
        (175, 175, 10), (140, 140, 5), (120, 115, 2.5),
        (100, 95, 1.25), (85, 80, 0.5), (70, 65, 0.25),
    ],
}


def delta(case, size, source, result):
    import numpy as np

    width, height = size

    def pixels(data):
        return np.frombuffer(data, np.uint8).reshape(height, width, 4).astype(np.int16)

    expected, got = pixels(source), pixels(result)
    diff = np.abs(expected - got)
    error = diff.max(axis=2)
    y, x = np.unravel_index(error.argmax(), error.shape)
    # Local extrema expose missing or new features even when the average
    # error of the whole frame is tiny. Also keep the exact, unshifted error.
    yy, xx = np.nonzero(error > 2)

    def outside(a, b):
        low = high = b[yy, xx]
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                near = b[(yy + dy).clip(0, height - 1), (xx + dx).clip(0, width - 1)]
                low = np.minimum(low, near)
                high = np.maximum(high, near)
        values = a[yy, xx]
        distance = np.maximum(low - values, values - high).max(axis=1)
        uniform = (high - low).max(axis=1) <= 2
        absent = (high[:, 3] == 0) & (values[:, 3] > 2)
        stats = dict(
            peak=int(distance.max(initial=0)),
            above_5=int((distance > 5).sum()),
            isolated_alpha=int(absent.sum()),
        )
        return stats, uniform, absent

    added, flat_before, isolated = outside(got, expected)
    removed, flat_after, _ = outside(expected, got)
    outside_turns = np.ones(len(xx), dtype=bool)
    if case in TURNS:
        require(size == [500, 500], "changed cubic stroke fixture")
        for cx, cy, radius in TURNS[case]:
            distance = np.maximum(abs(xx + 0.5 - 2.5 * cx), abs(yy + 0.5 - 2.5 * cy))
            outside_turns &= distance > 2.5 * radius + 2
    stable = error[yy, xx][flat_before & flat_after & outside_turns]
    # A frame diagnostic is separate from all full-image measurements.
    inner = error[5:-5, 5:-5] if min(size) > 10 else error

    return dict(
        peak=int(error[y, x]), xy=[int(x), int(y)],
        expected=expected[y, x].tolist(), got=got[y, x].tolist(),
        changed=int(np.count_nonzero(error)), above_2=len(xx),
        above_32=int((error > 32).sum()), total=int(error.sum()),
        alpha_total=int(diff[:, :, 3].sum()),
        new=added, lost=removed, flat_peak=int(stable.max(initial=0)),
        inner_peak=int(inner.max(initial=0)),
        outside_turns_peak=int(error[yy, xx][outside_turns].max(initial=0)),
        isolated_outside_turns=int((isolated & outside_turns).sum()),
    )


def replay(process, archive, row, path):
    case = row["case"]
    require(digest(path.read_bytes()) == row["source_sha256"], f"changed source {case}")
    size = dimensions(path)
    process.stdin.write((json.dumps([str(path), size]) + "\n").encode())
    process.stdin.flush()
    response = process.stdout.readline()
    require(response, f"renderer exited at {case}")
    header = json.loads(response)
    if "refusal" in row:
        require(header == {"refusal": row["refusal"]}, f"changed refusal {case} {header}")
        return dict(row, outcome="refused")
    require("viewport" in header, f"could not render {case} {header}")
    require(header["viewport"] == size == row["viewport"], f"changed grid {case}")
    require(header["intrinsic"] == row["intrinsic"], f"changed intrinsic size {case}")
    result = process.stdout.read(size[0] * size[1] * 4)
    reference = archive.read(pixel_path(case))
    require(digest(reference) == row["premultiplied_rgba8_sha256"], f"bad reference {case}")
    require(len(result) == len(reference), f"short image {case}")
    stats = delta(case, size, reference, result)
    return dict(row, candidate_sha256=digest(result), **stats)


def compare(cases, frozen, output, draft, exact):
    require(GPU.is_file(), f"build {GPU} first")
    command = [GPU, "--repeat"]
    if draft:
        command.append("--draft")
    counts = Counter()
    run = dict(
        revision=git(".", "rev-parse", "HEAD"),
        binary=digest(GPU.read_bytes()),
        quality="draft" if draft else "finished",
    )
    total_error, pixels = 0, 0
    with ZipFile(frozen) as archive:
        manifest = archive.read("manifest.jsonl")
        require(digest(manifest) == MANIFEST, "wrong reference manifest")
        rows = list(map(json.loads, manifest.splitlines()))
        require([r["case"] for r in rows] == list(cases), "different suite inventory")
        with output.open("x", encoding="utf8") as report, subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as process:
            for row in rows:
                result = replay(process, archive, row, cases[row["case"]])
                if "refusal" not in result:
                    result["outcome"] = classify(result)
                    total_error += result["total"]
                    w, h = result["viewport"]
                    pixels += w * h
                result["run"] = run
                counts[result["outcome"]] += 1
                print(json.dumps(result, sort_keys=True), file=report)
            process.stdin.close()
            require(process.wait() == 0, "renderer failed")
    print(f"{output}  {dict(counts)}")
    require(counts["refused"] == TOTAL - RENDERS, "changed acceptance set")
    print(f"Mean maximum channel difference over {pixels} pixels: {total_error/pixels:.6f} / 255")
    require(not counts["review"], f"inspect the flagged cases in {output}")
    if exact:
        require(counts["exact"] == RENDERS, "raw pixel differences")


# Maximum unshifted error, distance beyond the other image's 3x3
# envelope in either direction, number of pixels off by >32 and mean
# error per image. These are review triggers on the pinned collection.
# No whole-suite score can excuse a single failure.
LIMITS = {
    "filters":       (64, 36,  850, 0.45),
    "masking":       (64,  3,  500, 0.65),
    "paint-servers": (64, 16,   64, 0.70),
    "painting":     (148, 64, 2400, 0.52),
    "shapes":       (124, 76, 1600, 0.50),
    "structure":     (96, 76,  900, 0.55),
    "text":          (36, 36,  850, 0.25),
}

# These binary decisions can disagree by a full channel. Require a
# matching neighbor on both sides, including alpha, and bound the count.
BINARY_EDGES = {
    "painting/shape-rendering/crispEdges-on-circle.svg": 180,
    "painting/shape-rendering/optimizeSpeed-on-circle.svg": 180,
    "painting/shape-rendering/path-with-marker.svg": 20,
    "filters/feSpotLight/specularExponent=-10.svg": 20,
}


def classify(row):
    if row["peak"] == 0:
        return "exact"
    case = row["case"]
    width, height = row["viewport"]
    mean = row["total"] / (width * height)
    reach = max(row["new"]["peak"], row["lost"]["peak"])
    large = row["above_32"]
    # A thin line is a failure even if it barely affects the average.
    if row["lost"]["isolated_alpha"] or row["isolated_outside_turns"]:
        return "review"
    if row["flat_peak"] > 3:
        return "review"
    if case in TURNS:
        if row["outside_turns_peak"] <= 36 and large <= 600 and mean <= 0.62:
            return "cubic_turn"
        return "review"
    if case in BINARY_EDGES:
        if reach == 0 and large <= BINARY_EDGES[case] and mean <= 0.20:
            return "binary_edge"
        return "review"
    peak, distance, count, average = LIMITS[case.split("/")[0]]
    if row["peak"] > peak or reach > distance or large > count or mean > average:
        return "review"
    if row["peak"] <= 2:
        return "rounding"
    if row["inner_peak"] == 0 and row["peak"] <= 10:
        return "outer_band"
    return "bounded"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path)
    parser.add_argument("archive", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--freeze", action="store_true")
    mode.add_argument("--compare", type=Path, metavar="REPORT.jsonl")
    parser.add_argument("--draft", action="store_true")
    parser.add_argument("--exact", action="store_true", help="fail on any byte difference")
    args = parser.parse_args()
    cases = inventory(args.suite)
    if args.freeze:
        require(not (args.draft or args.exact), "--draft and --exact require --compare")
        freeze(args.suite, cases, args.archive)
    else:
        compare(cases, args.archive, args.compare, args.draft, args.exact)


if __name__ == "__main__":
    main()
