"""Engrave the plan of Saltmere, a town that does not exist (NumPy and Pillow).

Run from this folder: python3 generate.py
It writes assets/plan.jpg, the plate the film reads at full size,
assets/plan-small.jpg for the wide view of the mounted print, and
assets/desk.jpg, the drafting paper under it.

The two named streets are the polylines ROPE_WALK and TANNERS_ROW. The
highlighter strokes in plan.xml follow the same points, so move both together.
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ASSETS = Path(__file__).resolve().parent / "assets"
WIDTH, HEIGHT, OVER = 3000, 2000, 2
INK = (58, 42, 30)
PAPER = (232, 215, 181)
rng = np.random.default_rng(1811)

ROPE_WALK = [(1380, 1236), (1640, 1204), (1900, 1186), (2160, 1150), (2440, 1096)]
TANNERS_ROW = [(1330, 1560), (1600, 1536), (1870, 1524), (2130, 1492), (2400, 1436)]
POST_ROAD = [(1640, 1204), (1560, 1040), (1420, 880), (1330, 700), (1180, 520), (1090, 330), (1010, 60)]


def field(width, height, cells):
    grid = rng.uniform(-1, 1, (max(2, round(cells * height / width)) + 3, cells + 3)).astype(np.float32)
    big = Image.fromarray(grid).resize((width + 2 * width // cells, height + 2 * height // cells), Image.BICUBIC)
    return np.asarray(big)[height // cells:height // cells + height, width // cells:width // cells + width]


def cloud(width, height, cells, octaves):
    total, weight = 0, 0
    for octave in range(octaves):
        total = total + field(width, height, cells * 2 ** octave) / 2 ** octave
        weight += 1 / 2 ** octave
    return total / weight


def stock(width, height, base, tooth=2.2):
    """Aged paper: broad stains, a darker edge and fine tooth."""
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    stain = cloud(width, height, 4, 4)
    edge = np.minimum(np.minimum(x, width - x) / width, np.minimum(y, height - y) / height)
    edge = np.clip(edge / 0.07, 0, 1) ** 0.5
    sheet = np.array(base, np.float32) + stain[..., None] * np.array([9, 10, 13])
    sheet -= (1 - edge)[..., None] * np.array([20, 24, 30])
    sheet += rng.normal(0, tooth, (height, width, 1))
    return sheet


def coast(x):
    """Where the land ends, for a plate x. The harbour opens to the south-east."""
    rise = np.clip((x - 1950) / 950, 0, 1)
    rise = rise * rise * (3 - 2 * rise)
    return 1735 + 34 * np.sin(x / 210) + 16 * np.sin(x / 71 + 1) - 470 * rise


def wobble(points, amount, step=40):
    """A hand-drawn line through the points."""
    out = []
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        n = max(1, int(math.hypot(x1 - x0, y1 - y0) / step))
        for i in range(n):
            t = i / n
            out.append((x0 + (x1 - x0) * t + rng.normal(0, amount), y0 + (y1 - y0) * t + rng.normal(0, amount)))
    out.append(points[-1])
    return out


def along(points, distance):
    """The point and heading a distance along a polyline."""
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        length = math.hypot(x1 - x0, y1 - y0)
        if distance <= length:
            t = distance / length
            return x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, math.atan2(y1 - y0, x1 - x0)
        distance -= length
    (x0, y0), (x1, y1) = points[-2:]
    return x1, y1, math.atan2(y1 - y0, x1 - x0)


def length_of(points):
    return sum(math.hypot(x1 - x0, y1 - y0) for (x0, y0), (x1, y1) in zip(points, points[1:]))


class Plate:
    """The copper: how much ink each point holds, from 0 to 255. Paper comes later."""

    def __init__(self):
        self.image = Image.new("L", (WIDTH * OVER, HEIGHT * OVER), 0)
        self.draw = ImageDraw.Draw(self.image)

    def s(self, points):
        return [(x * OVER, y * OVER) for x, y in points]

    def line(self, points, width, ink=235):
        self.draw.line(self.s(points), fill=ink, width=max(1, round(width * OVER)), joint="curve")

    def polygon(self, points, ink=235):
        self.draw.polygon(self.s(points), fill=ink)

    def dot(self, x, y, radius, ink=235):
        self.draw.ellipse([(x - radius) * OVER, (y - radius) * OVER, (x + radius) * OVER, (y + radius) * OVER], fill=ink)

    def text(self, copy, x, y, size, angle=0, spacing=0, font="Seshat.otf", ink=235):
        """Letters centred on x, y and turned with the street they name."""
        face = ImageFont.truetype(str(ASSETS / font), round(size * OVER))
        widths = [face.getlength(c) + spacing * OVER for c in copy]
        total = sum(widths) - spacing * OVER
        ascent, descent = face.getmetrics()
        tile = Image.new("L", (int(total) + 8 * OVER, ascent + descent + 8 * OVER), 0)
        pen, cursor = ImageDraw.Draw(tile), 4 * OVER
        for c, w in zip(copy, widths):
            pen.text((cursor, 4 * OVER), c, font=face, fill=ink)
            cursor += w
        turned = tile.rotate(-math.degrees(angle), expand=True, resample=Image.BICUBIC)
        box = (round(x * OVER - turned.width / 2), round(y * OVER - turned.height / 2))
        under = self.image.crop((*box, box[0] + turned.width, box[1] + turned.height))
        self.image.paste(ImageChops.lighter(under, turned), box)
        self.draw = ImageDraw.Draw(self.image)


def smooth(points, rounds=2):
    """Round the corners of a polyline (Chaikin)."""
    for _ in range(rounds):
        out = [points[0]]
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            out += [(0.75 * x0 + 0.25 * x1, 0.75 * y0 + 0.25 * y1), (0.25 * x0 + 0.75 * x1, 0.25 * y0 + 0.75 * y1)]
        points = out + [points[-1]]
    return points


def road(plate, points, width, pass_):
    """A road is two ink lines with paper between. Draw every casing, then every bed."""
    if pass_ == "casing":
        plate.line(points, width + 5)
    else:
        plate.line(points, width, 0)


def houses(plate, points, road_width, depth, side, gaps=()):
    """A terrace of hatched footprints along one side of a street."""
    total, at = length_of(points), 14.0
    while at < total - 30:
        frontage = rng.uniform(34, 92)
        if at + frontage > total - 10:
            break
        if not any(a < at + frontage / 2 < b for a, b in gaps):
            x0, y0, heading = along(points, at)
            x1, y1, _ = along(points, at + frontage)
            nx, ny = -math.sin(heading) * side, math.cos(heading) * side
            near, far = road_width / 2 + 7, road_width / 2 + 7 + rng.uniform(0.7, 1.15) * depth
            lot = [(x0 + nx * near, y0 + ny * near), (x1 + nx * near, y1 + ny * near),
                   (x1 + nx * far, y1 + ny * far), (x0 + nx * far, y0 + ny * far)]
            plate.polygon(lot, 118)
            plate.line(lot + lot[:1], 1.8)
        at += frontage + rng.choice([4, 4, 6, 26])


def engrave():
    plate = Plate()
    xs = np.arange(-20, WIDTH + 40, 20)
    shore = [(float(x), float(coast(x))) for x in xs]

    # The sea: lines that follow the shore and thin out with distance from it.
    for band in range(1, 15):
        offset = 9 * band + 1.4 * band * band
        line = [(x, y + offset) for x, y in shore]
        plate.line(wobble(line, 0.6, 60), max(0.8, 2.6 - 0.14 * band), max(60, 225 - 13 * band))
    for _ in range(900):
        x = rng.uniform(0, WIDTH)
        y = rng.uniform(min(coast(x) + 150, HEIGHT - 4), HEIGHT)
        plate.line([(x, y), (x + rng.uniform(20, 70), y)], 1.1, 110)
    plate.line(shore, 4.2)

    # The quay and its mole.
    quay = [(1500, float(coast(1500)) - 4), (1760, 1716), (2040, float(coast(2040)) - 2)]
    plate.line(quay, 9)
    plate.polygon([(1780, 1716), (1806, 1716), (1880, 1890), (1852, 1898)])
    plate.polygon([(1852, 1898), (1880, 1890), (2010, 1930), (2004, 1954)])

    # Fields north and west of the town: hedges, a creek, an orchard and a hill.
    hedges = [[(40, 300), (700, 250), (1250, 330), (1700, 280), (2200, 380), (2960, 320)],
              [(40, 720), (520, 760), (1000, 700), (1500, 780), (2050, 720)],
              [(40, 1130), (460, 1090), (900, 1160), (1300, 1120)],
              [(560, 40), (600, 500), (520, 760), (470, 1090), (540, 1500), (500, float(coast(500)))],
              [(1900, 40), (1960, 400), (2050, 720), (2110, 1000)],
              [(2500, 560), (2560, 800), (2700, 1000), (2960, 1060)]]
    for hedge in hedges:
        path = wobble(hedge, 5, 36)
        for i in range(0, len(path) - 1, 2):
            plate.line(path[i:i + 2], 1.5, 150)
    creek = smooth(wobble([(300, 40), (340, 320), (250, 620), (330, 900), (260, 1200), (350, 1480), (300, float(coast(300)))], 16, 110), 3)
    plate.line(creek, 5.5)
    plate.line(creek, 2.2, 0)
    for cx, cy, cols, rows in [(760, 880, 9, 5), (2200, 700, 7, 5), (1050, 1300, 6, 4)]:
        for i in range(cols):
            for j in range(rows):
                x, y = cx + 34 * i + rng.normal(0, 3), cy + 34 * j + rng.normal(0, 3)
                plate.dot(x, y, 6.2, 215)
                plate.dot(x - 1.6, y - 1.6, 3.4, 40)
    for ring, reach in enumerate([1.0, 0.72, 0.46]):
        for k in range(int(86 * reach)):
            a = 2 * math.pi * k / int(86 * reach) + rng.normal(0, 0.03)
            rx, ry = 215 * reach, 135 * reach
            x, y = 2700 + rx * math.cos(a), 1130 + ry * math.sin(a)
            plate.line([(x, y), (x + 34 * math.cos(a), y + 34 * math.sin(a))], 1.8, 200)
    for _ in range(150):
        x, y = rng.uniform(120, 480), rng.uniform(1560, 1690)
        if y < coast(x) - 14:
            for dx in (-5, 0, 5):
                plate.line([(x, y), (x + dx, y - 11)], 1.2, 190)
            plate.line([(x - 9, y + 2), (x + 9, y + 2)], 1.2, 190)

    # Streets of the old town. Lanes join the two named streets and run down to the quay.
    lanes = []
    for i, x in enumerate([1470, 1610, 1760, 1900, 2030, 2170, 2310]):
        top_x, top_y, _ = along(ROPE_WALK, x - 1380 + rng.uniform(-18, 18))
        low_x, low_y, _ = along(TANNERS_ROW, x - 1330 - 50 + rng.uniform(-26, 26))
        lanes.append(wobble([(top_x, top_y), ((top_x + low_x) / 2 + rng.uniform(-22, 22), (top_y + low_y) / 2), (low_x, low_y)], 1.5, 70))
        if i % 2 == 0:
            lanes.append([(low_x, low_y), (low_x + rng.uniform(-10, 30), float(coast(low_x)) - 6)])
        if i in (1, 3, 5):
            lanes.append(wobble([(top_x, top_y), (top_x + rng.uniform(-40, 40), top_y - rng.uniform(150, 230))], 2, 60))
    lanes.append([ROPE_WALK[0], (1352, 1400), TANNERS_ROW[0], (1322, float(coast(1322)) - 6)])
    lanes.append([ROPE_WALK[-1], (2424, 1270), TANNERS_ROW[-1], (2396, float(coast(2396)) - 6)])
    back_lane = [(1352, 1400), (1760, 1368), (2040, 1344), (2424, 1270)]
    lanes.append(back_lane)
    post_road = smooth(wobble(POST_ROAD, 6, 120))
    majors = [(ROPE_WALK, 56), (TANNERS_ROW, 56)]
    for points, width in majors:
        houses(plate, points, width, 46, -1)
        houses(plate, points, width, 46, 1)
    houses(plate, back_lane, 16, 30, -1)
    houses(plate, back_lane, 16, 30, 1)
    for pass_ in ("casing", "bed"):
        road(plate, post_road, 20, pass_)
        for lane in lanes:
            road(plate, lane, 16, pass_)
        for points, width in majors:
            road(plate, points, width, pass_)

    # The church stands in a small square north of Rope Walk.
    plate.polygon([(1986, 1030), (2076, 1018), (2084, 1076), (1994, 1088)], 0)
    plate.line([(1986, 1030), (2076, 1018), (2084, 1076), (1994, 1088), (1986, 1030)], 2.2)
    plate.polygon([(2016, 1040), (2056, 1035), (2060, 1064), (2020, 1069)], 225)
    plate.line([(2038, 1012), (2038, 990)], 2.6)
    plate.line([(2029, 999), (2047, 999)], 2.6)

    # Names. The two that the film marks lie inside their streets.
    for copy, points in (("ROPE  WALK", ROPE_WALK), ("TANNERS  ROW", TANNERS_ROW)):
        x, y, heading = along(points, 0.42 * length_of(points))
        plate.text(copy, x, y - 1, 33, heading, spacing=10)
    plate.text("The Post Road", 1300, 610, 30, math.radians(63), spacing=3, ink=215)
    plate.text("SALTMERE  HARBOUR", 2330, 1790, 44, math.radians(-17), spacing=16, ink=205)
    plate.text("Glebe Fields", 1050, 560, 34, math.radians(-4), spacing=5, ink=190)
    plate.text("Warren Hill", 2700, 1130, 30, 0, spacing=4, ink=215)
    plate.text("Mill Creek", 372, 760, 26, math.radians(84), spacing=3, ink=205)
    plate.text("The Quay", 1700, 1672, 26, math.radians(-3), spacing=3, ink=225)
    plate.text("St Brannoc", 2036, 962, 24, math.radians(-7), spacing=2, ink=215)

    # Title, compass and scale.
    for i, (copy, size, gap) in enumerate([("A  PLAN", 58, 18), ("of the Town and Harbour of", 36, 3),
                                           ("SALTMERE", 96, 26), ("with the Glebe Fields as they lay", 32, 2),
                                           ("before the New Town", 32, 2), ("MDCCCXI", 40, 14)]):
        plate.text(copy, 2500, [150, 214, 300, 392, 434, 500][i], size, 0, spacing=gap)
    plate.line([(2250, 544), (2750, 544)], 2)
    plate.line([(2330, 554), (2670, 554)], 1.2)
    cx, cy = 2760, 1760
    for k in range(16):
        a, reach = math.pi * k / 8, (96 if k % 4 == 0 else 62 if k % 2 == 0 else 34)
        tip = (cx + reach * math.sin(a), cy - reach * math.cos(a))
        left = (cx + 12 * math.sin(a - 1.57), cy - 12 * math.cos(a - 1.57))
        right = (cx + 12 * math.sin(a + 1.57), cy - 12 * math.cos(a + 1.57))
        plate.polygon([left, tip, (cx, cy)], 230)
        plate.line([right, tip, (cx, cy)], 1.4)
    plate.text("N", cx, cy - 128, 40)
    plate.polygon([(100, 1868), (520, 1868), (520, 1966), (100, 1966)], 0)
    for i in range(5):
        x = 130 + 90 * i
        if i < 4:
            plate.polygon([(x, 1900), (x + 90, 1900), (x + 90, 1912), (x, 1912)], 235 if i % 2 == 0 else 0)
        plate.line([(x, 1890), (x, 1914)], 1.6)
    plate.line([(130, 1900), (490, 1900), (490, 1912), (130, 1912), (130, 1900)], 1.6)
    plate.text("Scale of four furlongs", 310, 1944, 24, 0, spacing=2)

    # The neat line.
    for inset, weight in ((36, 5), (50, 1.6)):
        plate.line([(inset, inset), (WIDTH - inset, inset), (WIDTH - inset, HEIGHT - inset),
                    (inset, HEIGHT - inset), (inset, inset)], weight)

    # Soften the ink a little, lay it on aged paper, and let the paper show through thin lines.
    ink = np.asarray(plate.image.filter(ImageFilter.GaussianBlur(0.6 * OVER)).resize((WIDTH, HEIGHT), Image.LANCZOS),
                     np.float32)[..., None] / 255
    ink *= 0.90 + 0.10 * cloud(WIDTH, HEIGHT, 60, 2)[..., None]
    sheet = stock(WIDTH, HEIGHT, PAPER)
    sheet = sheet * (1 - ink) + np.array(INK, np.float32) * ink
    for _ in range(46):                      # foxing
        x, y, r = rng.uniform(0, WIDTH), rng.uniform(0, HEIGHT), rng.uniform(5, 22)
        yy, xx = np.mgrid[max(0, int(y - 3 * r)):min(HEIGHT, int(y + 3 * r)), max(0, int(x - 3 * r)):min(WIDTH, int(x + 3 * r))]
        spot = np.exp(-((xx - x) ** 2 + (yy - y) ** 2) / (r * r))[..., None]
        sheet[yy.min():yy.max() + 1, xx.min():xx.max() + 1] -= spot * np.array([14, 22, 30]) * rng.uniform(0.4, 1)
    for x in (WIDTH // 2,):                  # the fold down the middle
        sheet[:, x - 1:x + 1] -= 16
        sheet[:, x + 1:x + 4] += 7
    result = Image.fromarray(np.clip(sheet, 0, 255).astype(np.uint8))
    result.save(ASSETS / "plan.jpg", quality=84, subsampling=1, optimize=True)
    result.resize((WIDTH // 3, HEIGHT // 3), Image.LANCZOS).save(
        ASSETS / "plan-small.jpg", quality=88, subsampling=1, optimize=True)


def desk():
    width, height = 1280, 720
    sheet = stock(width, height, (214, 196, 160), 1.6)
    image = Image.fromarray(np.clip(sheet, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(image, "RGBA")
    for x in range(0, width, 16):
        draw.line([(x, 0), (x, height)], fill=(120, 110, 96, 54 if x % 80 == 0 else 22), width=1)
    for y in range(0, height, 16):
        draw.line([(0, y), (width, y)], fill=(120, 110, 96, 54 if y % 80 == 0 else 22), width=1)
    image.save(ASSETS / "desk.jpg", quality=88, subsampling=1, optimize=True)


if __name__ == "__main__":
    engrave()
    desk()
    for name in ("plan.jpg", "plan-small.jpg", "desk.jpg"):
        print(name, (ASSETS / name).stat().st_size)
