"""Read the delivered projects independently of the author. Requires Nothing and FFmpeg."""

import argparse
from array import array
from fractions import Fraction
from hashlib import sha256
import json
from math import sqrt
import os
from pathlib import Path
from shutil import which
from subprocess import check_output, run
import sys
import wave

from PIL import Image
from nothing.delivery import inspect

import lookup

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or "n4"


def check_edit(project):
    old = project.name in {"original", "silent-original"}
    sound = not project.name.startswith("silent-")
    window, harbor, end = (270, 384, 504) if old else (258, 372, 492)
    report = inspect(project)
    assert report.fps == 24 and report.duration == (504 if sound else end)
    assert not report.missing_families
    rows = [
        ("crossing.nothing", "V1", 0, 120), ("express.nothing", "V1", 120, 210),
        ("sign.nothing", "V1", 210, window), ("window.nothing", "V1", window, harbor),
        ("caption.nothing", "V2", window + 12, window + 84),
        ("harbor.nothing", "V1", harbor, end),
    ]
    if sound:
        rows.extend([("bed.wav", "A1", 0, 504), ("air.wav", "A2", 300, 312)])
    assert all(row.enabled and row.source_start == 0 for row in report.placements)
    assert sorted((r.source, r.track, r.start, r.end) for r in report.placements) == sorted(rows)
    native = json.loads(check_output([CLI, "inspect", project]))
    assert report.definition_ids == native["definitions"].keys()
    cues = {m["id"]: (m["exactStart"], m["visible"], m["clip"])
            for m in native["markerOccurrences"]}
    sign = "V1:sign.nothing@210"
    assert cues == {
        "crossing": ("0", True, None), "review": ("300", True, None),
        "window": (str(window), True, None), "harbor": (str(harbor), True, None),
        "check": ("258", old, sign),
    }, cues

    for query in (lookup.find, lookup.enumerate_hits):
        def at(source, frame):
            return query(report, source, Fraction(frame, 24))
        assert at("sign.nothing", 47) == ((257, sign),)
        assert at("sign.nothing", 48) == (((258, sign),) if old else ())
        assert at("window.nothing", 0) == ((window, f"V1:window.nothing@{window}"),)
    return report.duration


def render(project, folder, length):
    frames = [*range(length), 257, 210, 258, 249, 248, 257, 503, 0]
    run([CLI, "render", project, "--strict", "--out", folder,
         "--frames", ",".join(map(str, frames))], check=True)
    receipt = json.loads((folder / "receipt.json").read_bytes())
    assert not receipt["diagnostics"]
    hashes, lettering, positions = [], [], {}
    rgba = sha256()
    for f, item in zip(frames, receipt["frames"], strict=True):
        assert item["trace"]["request"]["timeline_frame"] == f and not item["diagnostics"]
        with Image.open(folder / item["file"]) as img:
            assert img.size == (1280, 720) and img.mode == "RGBA"
            data = img.tobytes()
            digest = sha256(data).digest()
            if len(hashes) == length:
                assert digest == hashes[f], (project, f)
                continue
            hashes.append(digest)
            rgba.update(data)
            window = 270 if project.name == "original" else 258
            if window <= f < window + 114:
                # The lower sill is navy except for the caption.
                brightest = img.crop((0, 640, 1280, 720)).getextrema()[0][1]
                assert (brightest > 200) == (12 <= f - window < 84), (project, f)
            if 210 <= f < (270 if project.name == "original" else 258):
                lettering.append(sha256(img.crop((0, 0, 1280, 500)).tobytes()).digest())
                # Center of the amber disc on the rail, measured in pixel coordinates.
                xs = [x for x in range(1280) if amber(img.getpixel((x, 541)))]
                assert 35 <= len(xs) <= 39
                positions[f] = (xs[0] + xs[-1] + 1) / 2
    return hashes, lettering, positions, rgba.hexdigest()


def amber(pixel):
    r, g, b, _ = pixel
    return r > 240 and 160 < g < 210 and b < 105


def check_pictures(results):
    original, crop, revised, handles = results
    assert revised == handles
    a, b, c = original[0], crop[0], revised[0]
    assert a[:258] == b[:258] and a[:210] == c[:210]
    assert a[270:] == b[258:492] == c[258:492]
    black = sha256(bytes((0, 0, 0, 255)) * (1280 * 720)).digest()
    assert b[492:] == c[492:] == [black] * 12 and c[491] != black
    assert len(set(original[1])) > 1 and original[1][:48] == crop[1] == revised[1]
    for result, start in ((original, 261), (crop, None), (revised, 249)):
        landed = [f for f, center in result[2].items() if center == 1123]
        assert landed == ([] if start is None else list(range(start, start + 9))), landed
    miss = 1123 - crop[2][257]
    assert abs(miss - 34 * 4 / 11) <= .5
    print(f"Crop misses by {miss} px. Both revisions land on 249–257.")


def pcm(data):
    samples = array("h", data)
    if sys.byteorder != "little":
        samples.byteswap()
    return samples


def check_sound(project, movie):
    # Predict the stereo mix from the brief, independently of the written rows.
    decoded = pcm(check_output(["ffmpeg", "-v", "error", "-i", movie, "-map", "0:a:0",
                                "-f", "s16le", "-"]))
    assert 2016000 <= len(decoded) < 2016000 + 2048
    expected = array("i", [0]) * 2016000
    for name, start, length in (("bed", 0, 504), ("air", 300, 12)):
        with wave.open(str(project / f"{name}.wav"), "rb") as wav:
            assert wav.getparams()[:3] == (2, 2, 48000)
            assert wav.getnframes() == length * 2000
            for k, v in enumerate(pcm(wav.readframes(length * 2000)), start * 4000):
                expected[k] += v
    # AAC is lossy. Require the whole mix to correlate, and the correct
    # alignment to beat both a one-sample and a one-frame slip in each window.
    for name, start, end in (("mix", 0, 504), ("tail", 492, 504), ("doors", 300, 312)):
        scores = []
        for delta in (-4000, -2, 0, 2, 4000):
            lo, hi = max(4000*start, -delta), min(4000*end, len(expected) - delta)
            source = expected[lo:hi]
            actual = decoded[lo + delta:hi + delta]
            dot = sum(x*y for x, y in zip(source, actual, strict=True))
            scores.append(dot / sqrt(sum(x*x for x in source) * sum(x*x for x in actual)))
        print(name, "offset in samples -2000 / -1 / 0 / 1 / 2000", [round(s, 3) for s in scores])
        assert scores[2] > max(scores[:2] + scores[3:])
        assert max(abs(scores[0]), abs(scores[4])) < .15
        if name == "mix":
            assert scores[2] > .9


def verify(root, out):
    out.mkdir(parents=True)
    for name in ("silent-original", "silent-recut"):
        check_edit(root / name)
    results = [render(root / name, out / name, check_edit(root / name))
               for name in ("original", "crop", "list", "handles")]
    check_pictures(results)
    movie = out / "Coast-Line.mp4"
    receipt = json.loads(check_output([CLI, "export", root / "list", "--strict", "--out", movie]))
    assert receipt["frames"] == 504 and not receipt["diagnostics"]
    assert receipt["audio_sample_frames"] == 1008000 and receipt["audio_sample_rate"] == 48000
    assert receipt["rgba_sha256"] == results[2][3]
    check_sound(root / "list", movie)
    (out / "export.json").write_text(json.dumps(receipt, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    verify(args.root, args.out)
