"""Measure observable timing on lossless 1280x720 frames. Requires Pillow."""

from pathlib import Path
import json
import sys

from PIL import Image, ImageChops


def amber(region):
    r, _, b = region.split()
    return ImageChops.multiply(r.point(lambda v: 255 if v > 220 else 0),
                               b.point(lambda v: 255 if v < 128 else 0)).getbbox()


def receipt(folder, expected):
    doc = json.loads((folder / "receipt.json").read_bytes())
    assert not doc["diagnostics"]
    for f, row in zip(expected, doc["frames"], strict=True):
        assert row["trace"]["request"]["timeline_frame"] == f and not row["diagnostics"]
        yield folder / row["file"]


def check_nothing(root):
    repeats = [143, 144, 145, 191, 192, 80, 224, 60, 204, 143, 144]
    images = list(receipt(root / "frames", [*range(288), *repeats]))
    for f, path in zip(repeats, images[288:], strict=True):
        assert path.read_bytes() == images[f].read_bytes()
    probes = [104, 12, 104, 72, 88, 70, 96, 119, 0, 104]
    for offset, take in ((0, "base"), (144, "revised")):
        for f, path in zip(probes, receipt(root / take / "check", probes), strict=True):
            # The second placement starts at 72 with an in-point of 64.
            local = f if f < 72 else f - 8
            assert path.read_bytes() == images[offset + local].read_bytes(), (take, f, local)
    return images[:288]


def measure(images):
    worst_x = worst_badge = worst_fade = 0
    for index, path in enumerate(images):
        revised, frame = divmod(index, 144)
        with Image.open(path) as png:
            assert png.size == (1280, 720)
            rgb = png.convert("RGB")
        u = max(0, min(1, (frame - 24) / 72))
        x = 640 + (-400 + u * (700 if revised else 800)) * (1 + .1 * u)
        # Use the horizontal extent of the amber paint in two disjoint bands.
        for band, badge in (((0, 385, 1280, 415), False), ((0, 290, 1280, 370), True)):
            bounds = amber(rgb.crop(band))
            assert bounds, (path, band)
            error = abs((bounds[0] + bounds[2]) / 2 - x)
            if badge:
                worst_badge = max(worst_badge, error)
            else:
                worst_x = max(worst_x, error)
        below = rgb.crop((0, 510, 1280, 720))
        active = 48 <= frame < 78 or 84 <= frame < 108
        visible = active or (revised == 1 and 78 <= frame < 84)
        assert (amber(below) is not None) == active, path
        assert (below.getchannel("R").getextrema()[1] > 180) == visible, path
        for start, left, right, peak in ((0, 0, 512, 244), (8+4*revised, 692, 1280, 231)):
            channel = rgb.crop((left, 0, right, 240)).getchannel("G").getextrema()[1]
            expected = max(0, min((frame - start)/8, 1, (46 - frame)/6))
            worst_fade = max(worst_fade, abs((channel - 35)/(peak - 35) - expected))
    return dict(frames=len(images), marker_px=worst_x, badge_px=worst_badge,
                title_channel_error=worst_fade)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions for the comparison.")
    inputs = {"NCF": check_nothing(Path(sys.argv[1]))}
    for root in map(Path, sys.argv[2:]):
        inputs[root.name] = [root / take / f"{f:03}.png"
                             for take in ("base", "revised") for f in range(144)]
    for name, paths in inputs.items():
        metrics = measure(paths)
        print(name, metrics, flush=True)
        assert metrics["frames"] == 288
        assert max(metrics["marker_px"], metrics["badge_px"]) < 1
        assert metrics["title_channel_error"] < .02
