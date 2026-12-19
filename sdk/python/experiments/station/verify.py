"""Reopen the Station delivery in Nothing without importing the SDK or its author.

From runtime/ with Pillow installed and Arial available, use
python3 -B ../sdk/python/experiments/station/verify.py --nothing target/release/nothing \
    --project target/station --out target/station-checks

Use --control only for the historical reference.py project. Its two title
words have fixed positions and it has no WATERFRONT variant.
"""

import argparse
import json
import os
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from shutil import which
from xml.etree import ElementTree

from PIL import Image

STUDY = Path(__file__).resolve().parents[4] / "runtime/wg/sdk-harness/direction"
sys.path.insert(0, str(STUDY))
import compare  # The original, independent station measurements.

REPEATS = [143, 144, 145, 191, 192, 80, 224, 60, 204, 143, 144]
TRIMS = [104, 12, 104, 72, 88, 70, 96, 119, 0, 104]
# One source image for each word on each page, plus the gap and an empty page.
BEATS = [(0, None), (48, "a"), (56, "b"), (66, "c"), (78, None), (84, "d"), (108, None)]


def render(cli, project, out, frames):
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            cli,
            "render",
            "--strict",
            project,
            "--out",
            out,
            "--frames",
            ",".join(map(str, frames)),
        ],
        check=True,
    )
    return list(compare.receipt(out, frames))


def check_cut(cli, project, rows):
    # The 288 expected pictures can still look right if an extra frame
    # was accidentally appended, or if a recut points to two baked copies.
    doc = json.loads(subprocess.check_output([cli, "inspect", project]))
    assert doc["fps"] == [24, 1] and doc["duration"] == rows[-1][1], project
    actual = [
        (*p["project"], p.get("in", 0), p["definition"])
        for p in doc["placements"]
        if p["enabled"] and p["track"] == "V1"
    ]
    assert actual == rows, (project, rows, actual)


def check_copy(source, destination, pages):
    """Check editable text elements. No dependence on generated names or grouping."""
    scene = ElementTree.parse(source)
    lines = ["".join(node.itertext()) for node in scene.iter("text")]
    title = f"EAST {destination}"
    assert title in lines or ("EAST" in lines and destination in lines), (source, lines)
    for copy in ("07", *pages):
        assert copy in lines, (source, copy, lines)


def caption(path):
    # Match both the active glyphs and the rest of the page pixel for pixel.
    with Image.open(path) as image:
        region = image.crop((0, 510, 1280, 720)).convert("RGB")
    return sha256(region.tobytes()).hexdigest(), compare.amber(region)


def check_captions(images, cli, out):
    # Repaint the independent NCF control at the transitions on the same
    # machine. Each reference frame stands for an entire constant interval.
    control = out / "reference"
    subprocess.run([sys.executable, "-B", STUDY / "reference.py", control], check=True)
    starts = [offset + start for offset in (0, 144) for start, _ in BEATS]
    samples = render(cli, control, out / "caption-oracle", starts)
    for start, end, sample in zip(starts, starts[1:] + [288], samples, strict=True):
        word = dict(BEATS)[start % 144]
        expected = caption(sample)
        assert (expected[1] is not None) == (word is not None), (sample, word, expected)
        for frame in range(start, end):
            actual = caption(images[frame])
            assert actual == expected, (
                f"caption at project frame {frame}, expected word {word!r}",
                expected,
                actual,
            )


def check_movie(project, images, cli, out):
    report = json.loads(
        subprocess.check_output(
            [
                cli,
                "export",
                project,
                "--strict",
                "--out",
                out / "station.mp4",
            ]
        )
    )
    assert report["frames"] == len(images) and not report["diagnostics"], report
    digest = sha256()
    for path in images:
        with Image.open(path) as image:
            digest.update(image.convert("RGBA").tobytes())
    assert digest.hexdigest() == report["rgba_sha256"], report
    return report["rgba_sha256"]


def title_bounds(path):
    with Image.open(path) as image:
        green = image.crop((0, 0, 1280, 240)).getchannel("G")
    bounds = green.point(lambda v: 255 if v > 200 else 0).getbbox()
    assert bounds, path
    left, _, right, _ = bounds
    # Font metrics center the advance. Overhangs and side bearings can
    # shift the center of the visible ink by a few pixels in Arial Bold.
    assert 0 < left < right < 1280 and abs((left + right) / 2 - 640) <= 6, (
        path,
        bounds,
    )
    return left, right


def check_titles(project, images, cli, out, control):
    first = project / "base/station.nothing"
    check_copy(first, "HARBOR", ("Next stop, East", "Harbor."))
    check_copy(
        project / "revised/station.nothing", "QUAY", ("Next stop,", "East Harbor.")
    )
    ink = {"HARBOR": title_bounds(images[20]), "QUAY": title_bounds(images[164])}
    if not control:
        longer = project / "longer/station.nothing"
        check_copy(longer, "WATERFRONT", ("Next stop, East", "Harbor."))
        # Recreate an artist's edit after delivery without the generating
        # script. A hard-coded x coordinate cannot track a different word.
        payload = first.read_bytes()
        assert payload.count(b"HARBOR") == 1, first
        edited = out / "edited.nothing"
        edited.write_bytes(payload.replace(b"HARBOR", b"WATERFRONT"))
        frames = [10, 20, 43]
        authored = render(cli, longer, out / "longer", frames)
        changed = render(cli, edited, out / "edited", frames)
        for a, b in zip(authored, changed, strict=True):
            assert a.read_bytes() == b.read_bytes(), (a, b)
        ink["WATERFRONT"] = title_bounds(authored[1])
        widths = [
            ink[name][1] - ink[name][0] for name in ("QUAY", "HARBOR", "WATERFRONT")
        ]
        assert widths[0] < widths[1] < widths[2], ink
    return ink


def verify(project, cli, out, control):
    out.mkdir(parents=True)
    check_cut(
        cli,
        project,
        [
            (0, 144, 0, "base/station.nothing"),
            (144, 288, 0, "revised/station.nothing"),
        ],
    )
    render(cli, project, out / "frames", [*range(288), *REPEATS])
    for take in ("base", "revised"):
        recut = project / take / "recut"
        check_cut(
            cli, recut, [(0, 72, 0, "station.nothing"), (72, 120, 64, "station.nothing")]
        )
        render(cli, recut, out / take / "check", TRIMS)
    images = compare.check_n4(out)
    metrics = compare.measure(images)
    assert metrics["frames"] == 288
    assert max(metrics["marker_px"], metrics["badge_px"]) < 1, metrics
    assert metrics["title_channel_error"] < 0.02, metrics
    # A new native process must also be able to start on the second take.
    cold = [224, 10, 144, 143, 192, 191, 224]
    for frame, path in zip(cold, render(cli, project, out / "cold", cold), strict=True):
        assert path.read_bytes() == images[frame].read_bytes(), (frame, path)
    check_captions(images, cli, out)
    report = {
        "historical_control": control,
        **metrics,
        "caption_regions_checked": len(images),
        "repeat_frames": len(REPEATS),
        "trim_frames": 2 * len(TRIMS),
        "fresh_seeks": len(cold),
        "title_ink_x": check_titles(project, images, cli, out, control),
        "export_rgba_sha256": check_movie(project, images, cli, out),
    }
    result = json.dumps(report, indent=2)
    (out / "report.json").write_text(result + "\n", encoding="utf-8")
    print(result)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions for the comparison.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nothing", "--n4", default=os.getenv("NOTHING_BIN")
                        or os.getenv("N4_BIN") or which("nothing") or "n4")
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True, help="a new directory")
    parser.add_argument(
        "--control", action="store_true", help="historical project only"
    )
    args = parser.parse_args()
    verify(args.project, args.nothing, args.out, args.control)
