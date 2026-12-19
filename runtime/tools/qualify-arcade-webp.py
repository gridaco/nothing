"""Qualify mesh texture formats against the same Arcade source and timeline.

Run from runtime/ with cwebp, Pillow and NumPy. See docs/arcade-webp.md.
All variants, renders and measurements go in a fresh local directory.
"""
import argparse
import hashlib
import json
from math import log10
from pathlib import Path
import shutil
import subprocess
import xml.etree.ElementTree as ET

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
STUDY = ROOT.parent / "ncf/rfcs/rig-primitives"
GALLERY = ROOT / "examples/arcade"
FRAMES = range(96)
ENCODINGS = {
    "lossless": ["-z", "6"],
    "lossy": ["-q", "90", "-m", "6", "-sharp_yuv", "-alpha_q", "100"],
}
VARIANTS = ("png", *ENCODINGS)


def rgba(path):
    with Image.open(path) as image:
        if getattr(image, "is_animated", False):
            raise ValueError(f"Unexpected animation in {path}")
        return np.asarray(image.convert("RGBA"))


def prepare(source, work):
    # The original 30-layer study and the V3 gallery film share a timeline.
    # Keep the published measurement reproducible as the gallery evolves.
    timeline = (GALLERY if source == STUDY else source) / "composition.timeline"
    xml = (source / "arcade.nothing").read_text()
    layers = sorted({m.attrib["href"] for m in ET.fromstring(xml).iter("mesh")})
    if len(layers) not in (30, 51) or any(
        Path(p).parent != Path("art") or Path(p).suffix != ".png" for p in layers
    ):
        raise ValueError("Expected the original 30 or the V3 51 Arcade PNG layers under art/")
    work.mkdir(parents=True, exist_ok=False)
    manifest = {}
    for variant in VARIANTS:
        target = work / variant
        (target / "art").mkdir(parents=True)
        shutil.copyfile(timeline, target / "composition.timeline")
        scene = xml
        sizes = {}
        for name in layers:
            if variant == "png":
                dst = target / name
                shutil.copyfile(source / name, dst)
            else:
                original = work / "png" / name
                dst = (target / name).with_suffix(".webp")
                subprocess.run([
                    "cwebp", "-quiet", *ENCODINGS[variant], "-exact", "-metadata",
                    "icc", original, "-o", dst,
                ], check=True)
                scene = scene.replace(f'href="{name}"', f'href="art/{dst.name}"')
                a, b = rgba(original), rgba(dst)
                if a.shape != b.shape or not np.array_equal(a[:, :, 3], b[:, :, 3]):
                    raise ValueError(f"Changed dimensions or alpha in {dst}")
                if variant == "lossless" and not np.array_equal(a, b):
                    raise ValueError(f"Lossless channel mismatch in {dst}")
            sizes[name] = dst.stat().st_size
        (target / "arcade.nothing").write_text(scene)
        manifest[variant] = {"bytes": sum(sizes.values()), "layers": sizes}
        print(variant, sum(sizes.values()), "bytes")
    manifest["original_sha256"] = {
        p: hashlib.sha256((work / "png" / p).read_bytes()).hexdigest()
        for p in ["arcade.nothing", "composition.timeline", *layers]
    }
    (work / "inputs.json").write_text(json.dumps(manifest, indent=2) + "\n")


def render(work, renderer, binary):
    for variant in VARIANTS:
        project = work / variant
        dest = work / f"{renderer}-{variant}"
        if renderer in ("nothing", "n4"):
            subprocess.run([
                binary, "render", project, "--strict", "--frames",
                ",".join(map(str, FRAMES)), "--out", dest,
            ], check=True)
        else:
            dest.mkdir()
            subprocess.run([
                binary, project / "arcade.nothing", "--png", "--frames", "0..95",
                "-o", dest / "{frame:03}.png",
            ], check=True)


def frames(folder, renderer):
    if renderer in ("nothing", "n4"):
        data = json.loads((folder / "receipt.json").read_text())
        actual = [f["trace"]["request"]["timeline_frame"] for f in data["frames"]]
        if actual != list(FRAMES):
            raise ValueError(f"Unexpected sample list in {folder}")
        return [folder / f["file"] for f in data["frames"]]
    return [folder / f"{f:03}.png" for f in FRAMES]


def compare(work, renderer, baseline):
    original = frames(work / f"{renderer}-png", renderer)
    comparison = {v: frames(work / f"{renderer}-{v}", renderer) for v in ENCODINGS}
    if baseline:
        comparison["previous-png"] = frames(baseline, renderer)
    results = {}
    for name, test in comparison.items():
        hist = np.zeros(256, dtype=np.int64)
        measurements = []
        for f, (reference, sample) in enumerate(zip(original, test, strict=True)):
            a, b = rgba(reference), rgba(sample)
            if a.shape != (920, 960, 4) or b.shape != a.shape:
                raise ValueError(f"Unexpected dimensions at {sample}")
            if not np.array_equal(a[:, :, 3], b[:, :, 3]):
                raise ValueError(f"Rendered alpha changed at {sample}")
            delta = np.abs(a[:, :, :3].astype(np.int16) - b[:, :, :3])
            counts = np.bincount(delta.ravel(), minlength=256)
            hist += counts
            measurements.append({
                "frame": f, "max": int(delta.max()),
                "mse": float(counts @ np.arange(256)**2 / counts.sum()),
            })
        levels = np.arange(256)
        mse = hist @ levels**2 / hist.sum()
        results[name] = {
            "exact_frames": sum(m["max"] == 0 for m in measurements),
            "max": max(m["max"] for m in measurements),
            "mean_absolute_error": float(hist @ levels / hist.sum()),
            "p99_absolute_error": int(np.searchsorted(hist.cumsum(), hist.sum() * 0.99)),
            "rgb_psnr_db": 10 * log10(255**2 / mse) if mse else None,
            "worst_frame": max(measurements, key=lambda m: m["mse"]) if mse else None,
        }
        print(renderer, name, results[name], flush=True)
        results[name]["frames"] = measurements
    (work / f"{renderer}.json").write_text(json.dumps(results, indent=2) + "\n")
    if any(v["max"] for k, v in results.items() if k != "lossy"):
        raise ValueError("Expected exact PNG and lossless WebP parity")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=["prepare", "nothing", "n4", "preview"])
    parser.add_argument("work", type=Path)
    parser.add_argument("--source", type=Path, default=STUDY,
                        help="Arcade study (default) or a complete Arcade project such as examples/arcade")
    parser.add_argument("--baseline", type=Path, help="Pre-change PNG render directory")
    parser.add_argument("--compare-only", action="store_true")
    args = parser.parse_args()
    if args.step == "prepare":
        prepare(args.source.resolve(), args.work)
    else:
        binary = (ROOT / "target/release/nothing" if args.step in ("nothing", "n4") else
                  ROOT.parent / "ncf/target/release/ncf-preview")
        if not args.compare_only:
            render(args.work, args.step, binary)
        compare(args.work, args.step, args.baseline)
