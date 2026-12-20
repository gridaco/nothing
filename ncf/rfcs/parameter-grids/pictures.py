"""Render the RFC 198 study at frame zero. Compare encodings within each painter.

Run after generating the scenes. Requires Pillow and NumPy. --native adds
the N4 rig_frame example built with skia-gpu on a host with a Metal device.
The table files are ordinary exports. No reader parses trial grid syntax here.
"""

import argparse
from io import BytesIO
import json
from pathlib import Path
import subprocess

import numpy as np
from PIL import Image

from table import snapshot


ROOT = Path(__file__).resolve().parents[3]
PREVIEW = ROOT / "ncf/target/release/ncf-preview"
NATIVE = ROOT / "runtime/target/release/examples/rig_frame"
POSES = {
    "nw": (-1, 1), "n": (0, 1), "ne": (1, 1),
    "w": (-1, 0), "c": (0, 0), "e": (1, 0),
    "sw": (-1, -1), "s": (0, -1), "se": (1, -1),
}
SAMPLES = {
    **POSES, "blink": (1, 1), "mid": (.5, .5), "midblink": (.5, .5),
    "interior": (.125, .5), "quarter": (.25, 1), "third": (1/3, 1),
}
STAGES = {
    "base": (*POSES, "blink", "mid", "midblink", "interior", "quarter"),
    "corner": (*POSES, "blink", "mid", "midblink"),
    "neutral": ("c", "ne"),
    "inserted": ("interior", "quarter"),
    "ear": ("quarter",),
    "hand": ("quarter", "third"),
    "moved": ("quarter", "third"),
}


def inputs(subject, tag):
    x, y = SAMPLES[tag]
    extra = tag in ("blink", "midblink")
    if subject == "arcade":
        return {"turn": x, "pitch": y, "blink": int(extra), "mouth": int(extra), "jaw": int(extra)}
    return {"fold-x": x, "fold-y": y, "beacon": int(extra)}


def render(path, renderer, controls):
    command = ([PREVIEW, path, "--frame", "0", "--png", "-o", "-"] if renderer == "preview"
               else [NATIVE, path, "--frames", "0", "--png"])
    for axis, value in controls.items():
        command.extend(("--set", f"{axis}={value}"))
    process = subprocess.run(command, capture_output=True)
    if process.returncode:
        raise RuntimeError(f"{path} {controls}: {process.stderr.decode()}")
    return process.stdout


def pixels(png):
    with Image.open(BytesIO(png)) as image:
        return np.asarray(image.convert("RGBA"), dtype=np.int16)


def difference(left, right):
    if left == right:
        return {"changed_pixels": 0, "max_delta": 0, "bbox": None}
    a, b = pixels(left), pixels(right)
    if a.shape != b.shape:
        raise ValueError(f"Output sizes differ: {a.shape}, {b.shape}")
    delta = np.abs(a-b).max(axis=2)
    y, x = np.nonzero(delta)
    box = [int(x.min()), int(y.min()), int(x.max())+1, int(y.max())+1] if len(x) else None
    return {"changed_pixels": len(x), "max_delta": int(delta.max()), "bbox": box}


def study(out, subject, renderer):
    images = out / "images"
    images.mkdir(exist_ok=True)
    results = {"samples": 0, "renders": 0, "comparisons": 0, "mismatches": 0,
               "changed_pixels": 0, "max_delta": 0, "encodings": {}, "edits": {}}

    def picture(sample):
        return images / f"{subject}-{sample}-{renderer}.png"

    for stage, tags in STAGES.items():
        paths = {kind: out / subject / f"{kind}-{stage}.nothing"
                 for kind in ("sdk", "ordinary", "table")}
        texts = {name: path.read_bytes() for name, path in paths.items()}
        assert texts["table"] == texts["ordinary"]
        xml = (out / subject / f"table-{stage}.xml").read_text()
        paths["direct"] = out / subject / "sample.nothing"
        for tag in tags:
            sample = f"{stage}-{tag}"
            results["samples"] += 1
            controls = inputs(subject, tag)
            # Evaluate four corners independently of the product expansion.
            texts["direct"] = snapshot(xml, controls)
            paths["direct"].write_bytes(texts["direct"])
            record = {"inputs": controls}
            cache = {}
            for kind, path in paths.items():
                # All files use the same media directory. Only deduplicate
                # byte-identical XML at this exact sample and on this painter.
                key = texts[kind]
                if key not in cache:
                    cache[key] = (kind, render(path, renderer, controls))
                    results["renders"] += 1
                source, png = cache[key]
                if kind == "sdk":
                    picture(sample).write_bytes(png)
                    continue
                diff = difference(cache[texts["sdk"]][1], png)
                record[kind] = {"rendered_as": source, **diff}
                results["comparisons"] += 1
                results["changed_pixels"] += diff["changed_pixels"]
                results["max_delta"] = max(results["max_delta"], diff["max_delta"])
                if diff["changed_pixels"]:
                    results["mismatches"] += 1
                    picture(f"{sample}-{kind}").write_bytes(png)
            results["encodings"][sample] = record

    def compare(left, right):
        results["edits"][left+"/"+right] = difference(picture(left).read_bytes(),
                                                       picture(right).read_bytes())

    for stage, tags in STAGES.items():
        if stage in ("corner", "neutral", "inserted"):
            for tag in tags:
                compare("base-"+tag, stage+"-"+tag)
    for stage in ("base", "corner"):
        compare(stage+"-ne", stage+"-blink")
    compare("inserted-quarter", "ear-quarter")
    compare("ear-quarter", "hand-quarter")
    compare("hand-quarter", "moved-quarter")
    compare("hand-third", "moved-third")
    # Turn also controls springs and earring transforms on Arcade. This pair
    # follows a drawing between stops and may differ outside the grid.
    compare("hand-quarter", "moved-third")
    assert results["edits"]["base-ne/neutral-ne"]["changed_pixels"] == 0
    if subject == "map":
        assert results["edits"]["hand-quarter/moved-third"]["changed_pixels"] == 0
    assert not results["mismatches"], (subject, renderer, results["max_delta"])
    # An independent corrective, reordered helpers, and an opaque editor note
    # must survive reopening without changing the picture.
    for before, after in (("hand", "reordered"), ("moved", "reordered-moved")):
        replay = render(out/subject/(after+".nothing"), renderer, inputs(subject, "third"))
        delta = difference(picture(before+"-third").read_bytes(), replay)
        results[after] = delta
        assert delta["changed_pixels"] == 0, delta
    for tag in POSES:
        changed = results["edits"][f"base-{tag}/corner-{tag}"]["changed_pixels"]
        assert (changed > 0) == (tag == "ne")
    for tag in ("quarter", "interior"):
        assert results["edits"][f"base-{tag}/inserted-{tag}"]["changed_pixels"] == 0
    for key in ("inserted-quarter/ear-quarter", "ear-quarter/hand-quarter",
                "hand-quarter/moved-quarter", "base-c/neutral-c"):
        assert results["edits"][key]["changed_pixels"] > 0
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--native", action="store_true", help="also compare the Metal renderer")
    args = parser.parse_args()
    report = {}
    for subject in ("arcade", "map"):
        report[subject] = {}
        for renderer in (("preview", "n4") if args.native else ("preview",)):
            row = study(args.out, subject, renderer)
            report[subject][renderer] = row
            print(subject, renderer, {k: v for k, v in row.items() if isinstance(v, int)}, flush=True)
    (args.out / "pictures.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
