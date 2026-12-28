"""Compare two painters against their own hand-authored controls.

Run pictures.py OUTPUT after the handoff. Requires Pillow >= 10.4, the Metal
CLI in NOTHING_BIN and ncf-preview in NCF_PREVIEW_BIN. Keep the unmodified PNGs
and Nothing receipts alongside the review sheets for independent inspection.
"""

from functools import reduce
import json
import os
from shutil import which
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFont


CLI = os.getenv("NOTHING_BIN") or which("nothing") or "nothing"
VARIANTS = ("stale", "rebound", "reference", "stripped", "shared", "second", "second-reference")


def render(reader, source, order, dest):
    if reader == "nothing":
        subprocess.run([CLI, "render", source,
                        "--strict", "--frames", ",".join(map(str, order)),
                        "--out", dest], check=True)
        receipt = json.loads((dest / "receipt.json").read_bytes())
        frames = receipt["frames"]
        actual = [f["trace"]["request"]["timeline_frame"] for f in frames]
        if actual != order or receipt["diagnostics"] or any(f["diagnostics"] for f in frames):
            raise ValueError(f"Unexpected frame order or diagnostics in {dest}/receipt.json")
        return [dest / f["file"] for f in frames], receipt["adapter"]

    # The preview's batch mode accepts only ascending ranges. Repeat each
    # request independently and keep all occurrences, including backwards seeks.
    dest.mkdir()
    files = []
    for i, frame in enumerate(order):
        path = dest / f"{i:03}-f{frame:04}.png"
        subprocess.run([os.environ.get("NCF_PREVIEW_BIN", "ncf-preview"), source,
                        "--frame", str(frame), "--png", "-o", path], check=True)
        files.append(path)
    return files, "ncf-preview"


def rgba(path):
    with Image.open(path) as im:
        return im.convert("RGBA")


def difference(a, b):
    if a.size != b.size:
        raise ValueError(f"Mismatched image sizes {a.size} and {b.size}")
    # Include RGB-only changes when alpha is equal, even for transparent pixels.
    peak = reduce(ImageChops.lighter, ImageChops.difference(a, b).split())
    return {"max_channel": peak.getextrema()[1],
            "changed_pixels": a.width * a.height - peak.histogram()[0]}


def check(files, order):
    rows = []
    for i, frame in enumerate(order):
        images = {key: rgba(paths[i]) for key, paths in files.items()}
        first = order.index(frame)
        for key, image in images.items():
            if first != i and difference(image, rgba(files[key][first]))["max_channel"]:
                raise ValueError(f"Repeat differs at {files[key][i]}")
        row = {"frame": frame,
               "stale_vs_reference": difference(images["stale"], images["reference"]),
               "shared_vs_stale": difference(images["shared"], images["stale"]),
               "rebound_vs_reference": difference(images["rebound"], images["reference"]),
               "second_vs_reference": difference(images["second"], images["second-reference"]),
               "stripped_vs_rebound": difference(images["stripped"], images["rebound"])}
        if any(row[key]["max_channel"] for key in ("rebound_vs_reference", "second_vs_reference",
                                                  "shared_vs_stale", "stripped_vs_rebound")):
            raise ValueError(f"Incorrect correction at {files['rebound'][i]}: {row}")
        rows.append(row)
    if not any(row["stale_vs_reference"]["changed_pixels"] for row in rows):
        raise ValueError(f"No visible failure in {files['stale']}")
    return rows


def sheet(path, painter, examples):
    """Select each case's largest pixel mismatch and use identical crops in each column."""
    ink, muted, paper = "#12363D", "#496269", "#F6F4EB"
    height = 220 + sum(626 if case == "map" else 350 for case in examples)
    out = Image.new("RGB", (1500, height), paper)
    draw = ImageDraw.Draw(out)

    def label(x, y, text, size, color=ink, bold=False):
        try:
            face = ImageFont.truetype("Avenir Next.ttc", size, index=0 if bold else 5)
        except OSError:
            face = ImageFont.load_default(size=size)
        draw.text((x, y), text, font=face, fill=color, anchor="lt")

    label(48, 32, "Rebinding after a drawing edit", 40, bold=True)
    label(1055, 48, painter, 20, muted)
    xs = (48, 522, 996)
    for x, title in zip(xs, ("Before rebinding", "After rebinding", "Hand-authored reference")):
        label(x, 110, title, 25, bold=True)
    y = 158
    for case in sorted(examples):
        images, row = examples[case]
        name = "Folded map and ticket" if case == "map" else "Triangle at 24× magnification"
        count = row["stale_vs_reference"]["changed_pixels"]
        label(48, y, f"{name}   /   Frame {row['frame']}", 20, muted)
        label(522, y, f"{count:,} pixels differ before rebinding. All pixels match afterward.",
              20, muted)
        y += 36
        for x, im in zip(xs, images):
            if case == "map":
                out.paste(im.resize((456, 300), Image.Resampling.LANCZOS), (x, y))
                detail = im.crop((276, 138, 504, 266))
                out.paste(detail.resize((456, 256), Image.Resampling.NEAREST), (x, y + 308))
            else:
                zoom = im.crop((0, 3, 19, 15)).resize((456, 288), Image.Resampling.NEAREST)
                draw.rectangle((x, y, x + 455, y + 287), fill="white")
                out.paste(zoom, (x, y), zoom)
        y += 590 if case == "map" else 314
    label(48, y, "Comparisons use the full RGBA frames before cropping or magnification.",
          19, muted)
    out.save(path)


def compare(root, frames):
    report = {}
    for reader in ("nothing", "preview"):
        examples = {}
        for case, order in frames.items():
            folder = root / "images" / reader / case
            folder.mkdir(parents=True, exist_ok=True)
            files = {}
            for variant in VARIANTS:
                source = root / case / f"{variant}.nothing"
                files[variant], device = render(reader, source, order, folder / variant)
            rows = check(files, order)
            report.setdefault(reader, {"painter": device})[case] = rows
            i = max(range(len(rows)),
                    key=lambda j: rows[j]["stale_vs_reference"]["changed_pixels"])
            examples[case] = ([rgba(files[k][i]) for k in VARIANTS[:3]], rows[i])
        painter = "Nothing strict   /   " + device if reader == "nothing" else "NCF standalone preview"
        sheet(root / ("contact.png" if reader == "nothing" else "preview.png"), painter, examples)
    (root / "pictures.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report


if __name__ == "__main__":
    import map_case
    import triangle

    compare(Path(sys.argv[1]), {"triangle": triangle.FRAMES, "map": map_case.FRAMES})
