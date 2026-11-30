"""Draw the two pictures of the demo (NumPy and Pillow).

Run from this folder: python3 generate.py
assets/plant.jpg is the photograph the camera takes. assets/wallpaper.jpg is
the picture behind the lock screen. Both are drawn from the numbers below.
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ASSETS = Path(__file__).resolve().parent / "assets"
rng = np.random.default_rng(208)


def plant(width=540, height=720, over=3):
    w, h = width * over, height * over
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    # A warm wall, lit from a window at the upper left.
    wall = np.array([236, 226, 208], np.float32) - 30 * (y / h)[..., None] * np.array([1, 1.05, 1.2])
    beam = np.clip(1 - np.abs((x - 0.9 * y) / w - 0.02) / 0.34, 0, 1) ** 1.5
    wall += 16 * beam[..., None] * np.array([1, 0.95, 0.8])
    image = Image.fromarray(np.clip(wall, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(image, "RGBA")

    table = int(0.80 * h)
    draw.rectangle([0, table, w, h], fill=(201, 164, 122))
    draw.rectangle([0, table, w, table + 5 * over], fill=(170, 134, 96))

    cx, rim = w * 0.52, int(0.615 * h)
    shadow = Image.new("L", (w, h), 0)
    ImageDraw.Draw(shadow).ellipse([cx - 0.10 * w, table - 0.016 * h, cx + 0.46 * w, table + 0.05 * h], fill=150)
    image.paste(Image.new("RGB", (w, h), (120, 88, 62)), mask=shadow.filter(ImageFilter.GaussianBlur(14 * over)))
    draw = ImageDraw.Draw(image, "RGBA")

    def leaf(angle, length, breadth, bend, shade):
        """One blade from the pot. The stem bends as it leaves the soil."""
        steps = 40
        spine, a, px, py = [], math.radians(angle), cx, rim + 4 * over
        stem = 0.42 * length
        for i in range(steps + 1):
            t = i / steps
            spine.append((px, py, a))
            a += math.radians(bend) / steps
            px += math.sin(a) * (stem + length) / steps
            py -= math.cos(a) * (stem + length) / steps
        start = int(steps * stem / (stem + length))
        draw.line([(p[0], p[1]) for p in spine[:start + 2]], fill=(58, 96, 60, 255), width=3 * over)
        left, right = [], []
        for i in range(start, steps + 1):
            t = (i - start) / (steps - start)
            half = breadth * math.sin(math.pi * t ** 0.72) ** 0.9
            sx, sy, sa = spine[i]
            nx, ny = math.cos(sa), math.sin(sa)
            left.append((sx - nx * half, sy - ny * half))
            right.append((sx + nx * half, sy + ny * half))
        ridge = [(p[0], p[1]) for p in spine[start:]]
        light, dark = shade
        draw.polygon(left + ridge[::-1], fill=light)
        draw.polygon(right + ridge[::-1], fill=dark)
        draw.line(ridge, fill=(232, 240, 214, 150), width=max(1, over))

    greens = [((74, 148, 92, 255), (52, 120, 76, 255)),
              ((96, 168, 104, 255), (66, 136, 84, 255)),
              ((54, 122, 82, 255), (38, 98, 66, 255))]
    blades = [(-78, 0.26, 0.050, -34, 2), (70, 0.27, 0.052, 36, 2), (-52, 0.33, 0.060, -24, 0),
              (50, 0.34, 0.062, 22, 0), (-28, 0.40, 0.066, -18, 1), (30, 0.41, 0.064, 16, 1),
              (-10, 0.45, 0.068, -9, 0), (12, 0.46, 0.066, 10, 2), (1, 0.50, 0.070, 3, 1)]
    for angle, length, breadth, bend, tone in blades:
        leaf(angle, 0.86 * length * h, 0.9 * breadth * h, bend, greens[tone])

    top, bottom, foot = 0.168 * w, 0.126 * w, int(0.845 * h)
    draw.polygon([(cx - top, rim), (cx + top, rim), (cx + bottom, foot), (cx - bottom, foot)], fill=(196, 104, 68))
    draw.polygon([(cx + 0.3 * top, rim), (cx + top, rim), (cx + bottom, foot), (cx + 0.3 * bottom, foot)], fill=(170, 84, 54))
    draw.rounded_rectangle([cx - top - 7 * over, rim - 15 * over, cx + top + 7 * over, rim + 15 * over],
                           radius=6 * over, fill=(210, 118, 80))
    draw.rounded_rectangle([cx + 0.3 * top, rim - 15 * over, cx + top + 7 * over, rim + 15 * over],
                           radius=6 * over, fill=(184, 96, 62))

    small = np.asarray(image.resize((width, height), Image.LANCZOS), np.float32)
    small += rng.normal(0, 2.0, (height, width, 1))
    Image.fromarray(np.clip(small, 0, 255).astype(np.uint8)).save(
        ASSETS / "plant.jpg", quality=90, subsampling=0, optimize=True)


def wallpaper(width=592, height=1232):
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    night = np.array([10, 26, 24], np.float32) + (y / height)[..., None] * np.array([6, 30, 26])

    def glow(px, py, radius, colour, strength):
        d = np.hypot((x - px) / radius, (y - py) / radius)
        return strength * np.exp(-d * d)[..., None] * np.array(colour, np.float32)

    night += glow(120, 300, 300, (22, 84, 66), 0.9)
    night += glow(520, 760, 340, (150, 92, 36), 0.5)
    night += glow(300, 1180, 380, (16, 70, 86), 0.8)
    night += rng.normal(0, 1.2, (height, width, 1))
    Image.fromarray(np.clip(night, 0, 255).astype(np.uint8)).save(
        ASSETS / "wallpaper.jpg", quality=90, subsampling=0, optimize=True)


if __name__ == "__main__":
    plant()
    wallpaper()
