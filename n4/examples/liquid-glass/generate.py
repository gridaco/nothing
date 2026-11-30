"""Paint the marbled silk under the glass (NumPy and Pillow).

Run from this folder: python3 generate.py
The plate is a sum of smooth random fields. Wide folds carry the colour, and
fine threads follow the same folds, so a lens laid over it has lines to bend.
"""
from pathlib import Path

import numpy as np
from PIL import Image

WIDTH, HEIGHT = 1408, 792
rng = np.random.default_rng(1811)


def field(cells_x, cells_y):
    """A smooth random field in -1..1, with about cells_x lumps across."""
    grid = rng.uniform(-1, 1, (cells_y + 3, cells_x + 3)).astype(np.float32)
    image = Image.fromarray(grid).resize(
        (WIDTH + 2 * WIDTH // cells_x, HEIGHT + 2 * HEIGHT // cells_y), Image.BICUBIC)
    return np.asarray(image)[HEIGHT // cells_y:HEIGHT // cells_y + HEIGHT,
                             WIDTH // cells_x:WIDTH // cells_x + WIDTH]


def cloud(cells, octaves, falloff=0.5):
    total, weight, gain = 0, 0, 1
    for octave in range(octaves):
        n = cells * 2 ** octave
        total = total + gain * field(n, max(2, round(n * HEIGHT / WIDTH)))
        weight += gain
        gain *= falloff
    return total / weight


def ramp(t, stops):
    """Colour for t in 0..1 along (position, r, g, b) stops in sRGB bytes."""
    positions = [s[0] for s in stops]
    return np.stack([np.interp(t, positions, [s[i] for s in stops]) for i in (1, 2, 3)], -1)


y, x = np.mgrid[0:HEIGHT, 0:WIDTH].astype(np.float32)
u = (x * 0.82 - y * 0.57) / WIDTH            # the grain of the cloth, lower left to upper right
drift = cloud(3, 4)                          # the large folds
ripple = cloud(9, 3)                         # creases inside a fold
phase = 21.0 * u + 9.5 * drift + 1.1 * ripple

fold = 0.5 + 0.5 * np.sin(phase)
fold = fold * fold * (3 - 2 * fold)
depth = 0.5 + 0.5 * cloud(2, 3)              # light falling across the whole sheet

fold = fold ** 1.9                           # mostly deep water, with narrow pale crests
# The title sits at the lower left and the house name at the upper left.
shade = np.clip(1.25 - 0.9 * np.hypot((x - 150) / 900, (y - 640) / 520), 0, 1) * 0.55
shade += np.clip(1 - np.hypot((x - 120) / 420, (y - 40) / 160), 0, 1) * 0.4
silk = ramp(np.clip((0.86 * fold + 0.22 * depth - 0.04) * (1 - np.clip(shade, 0, 0.8)), 0, 1), [
    (0.00, 9, 16, 38),
    (0.28, 18, 44, 84),
    (0.52, 22, 96, 122),
    (0.72, 86, 160, 160),
    (0.88, 232, 186, 150),
    (1.00, 252, 232, 208),
])

# Threads: narrow bright lines where a finer wave of the same fold crosses zero.
thread = np.abs(np.sin(3.0 * phase + 1.3 * ripple))
thread = np.clip(1 - thread / 0.16, 0, 1) ** 2
silk += thread[..., None] * (0.16 + 0.50 * fold[..., None]) * np.array([255, 214, 176]) * 0.55

# A copper seam where two folds turn against each other.
seam = np.clip(1 - np.abs(np.sin(0.25 * phase + 0.6)) / 0.02, 0, 1) ** 2
silk = silk * (1 - 0.55 * seam[..., None]) + 0.55 * seam[..., None] * np.array([226, 132, 84])

tooth = rng.normal(0, 1.6, (HEIGHT, WIDTH, 1))
plate = np.clip(silk + tooth, 0, 255).astype(np.uint8)
dest = Path(__file__).resolve().parent / "assets" / "silk.jpg"
Image.fromarray(plate).save(dest, quality=90, subsampling=0, optimize=True)
print(dest, dest.stat().st_size)
