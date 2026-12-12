"""Paint the small head that the rig-primitive examples share.

Writes one PNG per part into art/, cut to its bounds, and art/parts.txt with each part's
x, y, width and height on the 400 x 400 canvas. Run from anywhere: python3 make_art.py
"""

from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ART = HERE / "art"
S = 4  # supersampling
W = H = 400

SKIN = (255, 226, 210)
SKIN_SHADE = (236, 178, 168)
HAIR = (92, 64, 140)
HAIR_DARK = (58, 38, 98)
HAIR_LIGHT = (156, 128, 206)
LINE = (52, 30, 70)


def canvas():
    return Image.new("RGBA", (W * S, H * S), (0, 0, 0, 0))


def mask():
    return Image.new("L", (W * S, H * S), 0)


def pts(points):
    return [(x * S, y * S) for x, y in points]


def fill(mask_image, color):
    layer = Image.new("RGBA", mask_image.size, color + (255,))
    layer.putalpha(mask_image)
    return layer


def shade(base, region, color, blur, offset=(0, 0), strength=1.0):
    """Paint a soft band of `color` where `region` is offset, kept inside base's alpha."""
    band = ImageChops.subtract(region, ImageChops.offset(region, offset[0] * S, offset[1] * S))
    band = band.filter(ImageFilter.GaussianBlur(blur * S))
    band = ImageChops.multiply(band, base.getchannel("A"))
    if strength != 1.0:
        band = band.point(lambda v: int(v * strength))
    layer = fill(band, color)
    return Image.alpha_composite(base, layer)


def outline(base, width, color):
    alpha = base.getchannel("A")
    grown = alpha.filter(ImageFilter.MaxFilter(width * S * 2 + 1))
    ring = ImageChops.subtract(alpha, alpha.filter(ImageFilter.MinFilter(width * S * 2 + 1)))
    ring = ring.filter(ImageFilter.GaussianBlur(0.6 * S))
    del grown
    return Image.alpha_composite(base, fill(ring, color))


def lock_shape(draw, top, length, width, sway):
    x, y = top
    left = [(x - width / 2, y)]
    right = [(x + width / 2, y)]
    steps = 12
    for i in range(1, steps + 1):
        t = i / steps
        cx = x + sway * t * t
        w = width * (1 - t) ** 0.8 / 2
        left.append((cx - w, y + length * t))
        right.append((cx + w, y + length * t))
    draw.polygon(pts(left + right[::-1]), fill=255)


def save(name, image, parts):
    image = image.resize((W, H), Image.LANCZOS)
    box = image.getchannel("A").point(lambda v: 255 if v > 2 else 0).getbbox()
    x0, y0, x1, y1 = box
    x0, y0 = max(x0 - 2, 0), max(y0 - 2, 0)
    x1, y1 = min(x1 + 2, W), min(y1 + 2, H)
    image.crop((x0, y0, x1, y1)).save(ART / f"{name}.png", optimize=True)
    parts.append(f"{name} {x0} {y0} {x1 - x0} {y1 - y0}")


def main():
    ART.mkdir(exist_ok=True)
    parts = []

    # Back hair: a soft dark mass behind the head.
    m = mask()
    d = ImageDraw.Draw(m)
    d.ellipse(pts([(92, 70), (308, 300)]), fill=255)
    d.polygon(pts([(96, 200), (304, 200), (300, 330), (276, 314), (250, 336), (222, 318),
                   (200, 340), (178, 318), (150, 336), (124, 314), (100, 330)]), fill=255)
    back = fill(m, HAIR_DARK)
    back = shade(back, m, HAIR, 10, offset=(0, 18), strength=0.6)
    save("back-hair", outline(back, 1, LINE), parts)

    # Face: skin with a soft shade at the jaw and two blushes.
    m = mask()
    d = ImageDraw.Draw(m)
    d.ellipse(pts([(122, 110), (278, 300)]), fill=255)
    d.polygon(pts([(126, 220), (274, 220), (230, 312), (200, 326), (170, 312)]), fill=255)
    m = m.filter(ImageFilter.GaussianBlur(1.2 * S)).point(lambda v: 255 if v > 128 else 0)
    face = fill(m, SKIN)
    face = shade(face, m, SKIN_SHADE, 9, offset=(0, -14), strength=0.8)
    blush = mask()
    bd = ImageDraw.Draw(blush)
    bd.ellipse(pts([(146, 238), (178, 254)]), fill=150)
    bd.ellipse(pts([(222, 238), (254, 254)]), fill=150)
    face = Image.alpha_composite(face, fill(blush.filter(ImageFilter.GaussianBlur(5 * S)), (246, 140, 150)))
    save("face", outline(face, 1, LINE), parts)

    # Eyes in three parts: the whites, the irises that look about inside them, and the lash
    # lines over both.
    whites = mask()
    wd = ImageDraw.Draw(whites)
    for cx in (166, 234):
        wd.ellipse(pts([(cx - 15, 196), (cx + 15, 236)]), fill=255)
    eye = fill(whites, (255, 255, 255))
    eye = shade(eye, whites, (214, 208, 230), 4, offset=(0, 7), strength=0.9)
    save("eye-whites", eye, parts)
    iris = canvas()
    fd = ImageDraw.Draw(iris)
    for cx in (166, 234):
        fd.ellipse(pts([(cx - 11, 200), (cx + 11, 234)]), fill=(98, 70, 160, 255))
        fd.ellipse(pts([(cx - 8, 214), (cx + 8, 233)]), fill=(140, 110, 200, 255))
        fd.ellipse(pts([(cx - 6, 208), (cx + 6, 230)]), fill=(46, 26, 80, 255))
    save("irises", outline(iris, 1, (40, 24, 70)), parts)
    # The shine is its own part: it moves two thirds as far as the irises when they look about, so
    # the eye's rim never cuts it.
    shine = canvas()
    fd = ImageDraw.Draw(shine)
    for cx in (166, 234):
        fd.ellipse(pts([(cx - 4.5, 206), (cx + 1.5, 214)]), fill=(255, 255, 255, 255))
        fd.ellipse(pts([(cx + 1, 222), (cx + 4, 226)]), fill=(255, 255, 255, 220))
    save("eye-shine", shine, parts)
    lashes = canvas()
    fd = ImageDraw.Draw(lashes)
    for cx in (166, 234):
        fd.line(pts([(cx - 18, 199), (cx - 4, 192), (cx + 12, 193), (cx + 19, 200)]),
                fill=LINE + (255,), width=4 * S, joint="curve")
    save("lashes", lashes, parts)

    # Mouths: three parts a pose switches between.
    mouth = canvas()
    ImageDraw.Draw(mouth).arc(pts([(188, 258), (212, 278)]), 20, 160,
                              fill=(170, 70, 80, 255), width=round(2.5 * S))
    save("mouth-smile", mouth, parts)
    m = mask()
    ImageDraw.Draw(m).chord(pts([(184, 256), (216, 290)]), 0, 180, fill=255)
    mouth = fill(m, (120, 36, 56))
    tongue = mask()
    ImageDraw.Draw(tongue).ellipse(pts([(192, 274), (208, 292)]), fill=255)
    mouth = Image.alpha_composite(mouth, fill(ImageChops.multiply(tongue, m), (232, 120, 130)))
    save("mouth-open", outline(mouth, 1, LINE), parts)
    m = mask()
    ImageDraw.Draw(m).ellipse(pts([(193, 262), (207, 280)]), fill=255)
    mouth = fill(m, (120, 36, 56))
    save("mouth-o", outline(mouth, 1, LINE), parts)

    # Brows: two strokes that sit under the bangs' tips.
    brows = canvas()
    bd = ImageDraw.Draw(brows)
    for x0, x1, lift in ((146, 186, -1), (214, 254, 1)):
        y = 176
        bd.line(pts([(x0, y + 3 + lift), ((x0 + x1) / 2, y - 1), (x1, y + 3 - lift)]),
                fill=HAIR_DARK + (255,), width=5 * S, joint="curve")
    save("brows", brows, parts)

    # Bangs: a fringe of locks over the forehead; its tips cross the brows.
    m = mask()
    d = ImageDraw.Draw(m)
    for x, length, sway in ((128, 62, 6), (150, 70, 4), (174, 66, -2), (198, 74, 2),
                            (222, 64, -4), (246, 70, -6), (270, 60, -8)):
        lock_shape(d, (x, 118), length, 34, sway)
    d.rectangle(pts([(0, 0), (W, 96)]), fill=0)
    d.ellipse(pts([(108, 84), (292, 150)]), fill=255)
    bangs = fill(m, HAIR)
    bangs = shade(bangs, m, HAIR_LIGHT, 4, offset=(0, 10), strength=0.7)
    bangs = shade(bangs, m, HAIR_DARK, 6, offset=(0, -10), strength=0.8)
    save("bangs", outline(bangs, 1, LINE), parts)

    # Bang shadow: the fringe's silhouette, moved down and softened, to multiply on the skin.
    sh = m.filter(ImageFilter.GaussianBlur(4 * S))
    sh = ImageChops.offset(sh, 0, 9 * S)
    save("bang-shadow", fill(sh.point(lambda v: int(v * 0.8)), (190, 128, 168)), parts)

    # Side locks, one at each cheek.
    for name, x, sway in (("lock-left", 124, -10), ("lock-right", 276, 10)):
        m = mask()
        d = ImageDraw.Draw(m)
        lock_shape(d, (x, 126), 222, 44, sway)
        lock = fill(m, HAIR)
        lock = shade(lock, m, HAIR_LIGHT, 4, offset=(6 if sway < 0 else -6, 0), strength=0.6)
        lock = shade(lock, m, HAIR_DARK, 5, offset=(-6 if sway < 0 else 6, 0), strength=0.7)
        save(name, outline(lock, 1, LINE), parts)

    (ART / "parts.txt").write_text("\n".join(parts) + "\n")


if __name__ == "__main__":
    main()
