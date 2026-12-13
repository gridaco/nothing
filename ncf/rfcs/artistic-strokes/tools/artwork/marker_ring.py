#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/circled.nothing to stdout.

    python3 -I marker_ring.py > ../../../../examples/brush-strokes/assets/marker-ring.svg

One drag of a round brush pen along +x, in a box W long and H high, made
for a ring whose trim runs on past its own start, so that the end of this
strip lies over its beginning.

The brush lands with a light touch on a small round tip, just beyond the
left edge of the band. It stays thin for a moment, then swells to the right
until it fills the band, while its left side comes in to the band's edge,
so neither edge doubles back. The body is solid ink whose width and middle
line waver over long distances, as a hand's pressure and aim do. Toward the
end the brush runs dry. Slits of paper open between its clumps of bristles
from fine points, the band narrows as the hand lifts, each clump narrows to
a streak, and the streaks skip over the tooth of the paper and stop, each
at its own length, the longest at the end of the box.

As it lifts, the hand also lets the brush leave the line to the left. On a
ring drawn clockwise on a y-down canvas the left of travel is the outside,
so the thin start runs along the outside of the ring. Where the tail lies
over it, the tail's streaks sweep out across the thin start and run on over
the edge of the ring.

The ink is one path. The first outline is the solid head and body, round
the tip. Then come the outlines of the clumps, one for each run of ink. The
first run of each clump begins inside the body, so that their union meets
it without a seam. All run clockwise on a y-down canvas, and the nonzero
rule fills their union. Each edge is written as cubics whose ends and
slopes lie on the model, split until they stay within TOL of it.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * / and square roots, so the
output is the same bytes on every run. Original work for this example,
dedicated to the public domain under CC0-1.0.
"""

import math
import sys

W, H = 1120.0, 40.0
MID = H / 2
SEED = 5
K = 7                   # clumps of bristles across the brush

# The band is HALF to either side of its middle line. Pressure varies its
# width by PRESSURE over PRESSURE_WAVE, and the hand's aim moves its middle
# by WOBBLE over WOBBLE_WAVE. Both settle in after the landing.
HALF, PRESSURE, PRESSURE_WAVE, WOBBLE, WOBBLE_WAVE = 12.5, 0.09, 220.0, 1.2, 340.0
# The landing. The tip touches down TIP to either side of its middle and
# TIP_LEN long, with its left side LAND beyond the left edge of the band,
# and comes in to that edge by ARRIVE. It stays that thin up to THIN and
# swells to fill the band by FULL. KAPPA sets how round the tip is.
TIP, TIP_LEN, LAND, ARRIVE, THIN, FULL, KAPPA = 3.2, 3.5, 6.0, 110.0, 40.0, 150.0, 0.55
# As the hand lifts, the brush leaves the line to the left by OUT, between
# OUT_FROM and OUT_TO.
OUT, OUT_FROM, OUT_TO = 11.0, 900.0, 1060.0
# The edges are rough by ROUGH over ROUGH_WAVE once the band is full, and by
# ROUGH_DRY more where the brush runs dry.
ROUGH, ROUGH_WAVE, ROUGH_DRY = 0.3, 26.0, 0.4
# The clumps start at START, inside the body, which ends at CORE. Up to
# DRY_FROM every slit is closed by OVER. Each opens from a point somewhere
# within OPEN_OWN after that, over OPEN_LEN, to at most ROOM of the thinner
# clump beside it, and the lines between the clumps wander by WANDER over
# WANDER_WAVE as they open.
START, CORE, DRY_FROM = 750.0, 784.0, 784.0
OVER, OPEN_OWN, OPEN_LEN, WANDER, WANDER_WAVE, ROOM = 0.6, 70.0, 50.0, 0.4, 90.0, 0.8
# The lift. From LIFT the band narrows by NARROW toward the end, and over
# DRY_LEN each clump narrows to a streak between DRY and DRY + DRY_OWN of its
# lane, which swells and thins by STREAK over STREAK_WAVE. The streaks skip
# over the tooth of the paper, whose grains are SKIP_X long and SKIP_Y
# across, wherever the tooth stands above a level that falls by SKIP between
# SKIP_FROM and SKIP_TO. A skip closes over SOFT of the tooth's height, so
# the pieces of a broken streak end in short points.
LIFT, NARROW, DRY_LEN, DRY, DRY_OWN, STREAK, STREAK_WAVE = 900.0, 0.5, 70.0, 0.4, 0.4, 0.45, 34.0
SKIP, SKIP_FROM, SKIP_TO, SKIP_X, SKIP_Y, SOFT = 0.5, 900.0, 1060.0, 22.0, 5.0, 0.08
# Each clump ends between END_SPREAD + END_OWN and 0 short of the box,
# reaching furthest at END_PEAK across the brush. It stops over STOP, and
# the few that reach within FLICK_ZONE of the box thin out over up to
# FLICK_TAPER and skip less, by SPARED.
END_SPREAD, END_OWN, END_PEAK = 55.0, 45.0, 0.25
STOP, FLICK_ZONE, FLICK_TAPER, SPARED = 16.0, 30.0, 60.0, 0.7
# Curves stay within TOL of the model, and no piece of curve is longer
# than LONGEST or split below SHORTEST. Pieces of a clump shorter than
# SPECK or thinner than HAIR are left out.
TOL, LONGEST, SHORTEST, SPECK, HAIR = 0.03, 40.0, 0.5, 6.0, 0.25


# ---- noise ----------------------------------------------------------------

def hash01(a, b, c=0):
    """A fixed value in [0, 1) for three integers."""
    h = (a * 0x9E3779B1 + b * 0x85EBCA77 + (c + SEED) * 0xC2B2AE3D) & 0xFFFFFFFF
    h ^= h >> 15
    h = (h * 0x2C1B3C6D) & 0xFFFFFFFF
    h ^= h >> 12
    h = (h * 0x297A2D39) & 0xFFFFFFFF
    h ^= h >> 15
    return h / 4294967296.0


def fade(t):
    return t * t * t * (t * (t * 6 - 15) + 10)


def smooth(a, b, x):
    """0 up to a, 1 from b, an S-curve between."""
    if x <= a:
        return 0.0
    if x >= b:
        return 1.0
    t = (x - a) / (b - a)
    return t * t * (3 - 2 * t)


def floor(v):
    i = int(v)
    return i - 1 if i > v else i


def noise1(p, seed):
    """Smooth value noise in [-1, 1) with one lattice value per unit of p."""
    i = floor(p)
    t = fade(p - i)
    a, b = hash01(i, seed, 1) - 0.5, hash01(i + 1, seed, 1) - 0.5
    return 2 * (a + (b - a) * t)


def noise2(px, py, seed):
    """The same over a plane."""
    i, j = floor(px), floor(py)
    tx, ty = fade(px - i), fade(py - j)
    a, b = hash01(i, j, seed) - 0.5, hash01(i + 1, j, seed) - 0.5
    c, d = hash01(i, j + 1, seed) - 0.5, hash01(i + 1, j + 1, seed) - 0.5
    top = a + (b - a) * tx
    bottom = c + (d - c) * tx
    return 2 * (top + (bottom - top) * ty)


def taper(u):
    """0 at u = 0, rising straight and levelling off to 1 at u = 1."""
    if u <= 0:
        return 0.0
    if u >= 1:
        return 1.0
    return u * (2 - u)


# ---- the band -------------------------------------------------------------

def settle(x):
    """0 in the landing and the lift, 1 in the body, with zero slope."""
    return smooth(FULL + 50.0, FULL + 300.0, x) * (1.0 - smooth(DRY_FROM, LIFT, x))


def middle(x):
    """The middle line of the band: where the hand aims the brush. In the
    landing it keeps the band's left edge moving one way only, from LAND
    beyond it in to it, while the band swells to the right."""
    y = MID - (HALF - TIP) * (1.0 - smooth(THIN, FULL, x)) - LAND * (1.0 - smooth(0.0, ARRIVE, x))
    y -= OUT * smooth(OUT_FROM, OUT_TO, x)
    return y + WOBBLE * settle(x) * noise1(x / WOBBLE_WAVE + 0.3, 11)


def half(x):
    """Half the width of the band."""
    if x < TIP_LEN:
        u = 1.0 - x / TIP_LEN
        return TIP * math.sqrt(max(0.0, 1.0 - u * u))
    e = TIP + (HALF - TIP) * smooth(THIN, FULL, x)
    e *= 1.0 + PRESSURE * settle(x) * noise1(x / PRESSURE_WAVE + 0.7, 12)
    return e * (1.0 - NARROW * smooth(LIFT, W, x))


def edge(side, x):
    """The left (side -1) or right (side 1) edge of the band."""
    y = middle(x) + side * half(x)
    p = x / ROUGH_WAVE + (0.3 if side < 0 else 5.1)
    amount = ROUGH * smooth(THIN, FULL, x) + ROUGH_DRY * smooth(DRY_FROM, W, x)
    return y + amount * (noise1(p, 50 + side) + 0.5 * noise1(3.1 * p, 52 + side))


# ---- the clumps -----------------------------------------------------------
# Lines run between the clumps: line 0 is the left edge of the band and line
# K its right edge. A slit on line j has a signed width: paper where it is
# positive, an overlap of the two clumps where it is negative.

def rest_lines():
    """Each line's place across the band, from 0 to 1."""
    sizes = []
    for k in range(K):
        u = hash01(k, 10)
        s = 0.45 + 1.2 * u * u
        if min(k, K - 1 - k) == 0:
            s *= 0.7
        sizes.append(s)
    total = 0.0
    for s in sizes:
        total += s
    out, run = [0.0], 0.0
    for s in sizes[:-1]:
        run += s
        out.append(run / total)
    out.append(1.0)
    return out


def base_gaps():
    """The width each slit opens to before the lift: most stay closed."""
    out = [0.0]
    for j in range(1, K):
        u, v = hash01(j, 20), hash01(j, 21)
        out.append(0.3 + 0.9 * v if u < 0.45 else -0.3 - 0.5 * v)
    out.append(0.0)
    return out


REST = rest_lines()
BASE = base_gaps()


def line(j, x):
    if j == 0:
        return edge(-1, x)
    if j == K:
        return edge(1, x)
    t, b = edge(-1, x), edge(1, x)
    y = t + (b - t) * REST[j]
    return y + WANDER * smooth(DRY_FROM, LIFT, x) * noise1(x / WANDER_WAVE + 1.7 * j, 60 + j)


def gap(j, x):
    if j == 0 or j == K:
        return 0.0
    opens = DRY_FROM + OPEN_OWN * hash01(j, 30)
    g = -OVER + (BASE[j] + OVER) * smooth(opens, opens + OPEN_LEN, x)
    if g > 0:
        # A slit never takes more than ROOM of the thinner clump beside it.
        width = edge(1, x) - edge(-1, x)
        room = ROOM * width * min(REST[j] - REST[j - 1], REST[j + 1] - REST[j])
        g = g / math.sqrt(1.0 + g * g / (room * room))
    return g


def clump_plan():
    """Where each clump sits across the brush, where it ends and how it dries."""
    plan = []
    for k in range(K):
        v = (REST[k] + REST[k + 1]) / 2
        d = v - END_PEAK
        d = d / (1.0 - END_PEAK) if d > 0 else -d / END_PEAK
        j = hash01(k, 42)
        plan.append({"v": v, "end": -END_SPREAD * d - END_OWN * j * j,
                     "dry": DRY + DRY_OWN * hash01(k, 44)})
    last = max(p["end"] for p in plan)
    for k, p in enumerate(plan):
        p["end"] += W - 0.4 - last
        p["flick"] = smooth(W - FLICK_ZONE, W - 0.4, p["end"])
        p["taper"] = STOP + (FLICK_TAPER - STOP) * p["flick"] * (0.6 + 0.4 * hash01(k, 43))
    return plan


PLAN = clump_plan()


def centre_and_reach(k, x):
    """The centre line of clump k and its half thickness, before the lift."""
    top = line(k, x) + gap(k, x) / 2
    bottom = line(k + 1, x) - gap(k + 1, x) / 2
    return (top + bottom) / 2, (bottom - top) / 2


def reach(k, x):
    """The half thickness of clump k where it leaves ink, else 0."""
    p = PLAN[k]
    c, r = centre_and_reach(k, x)
    if x > LIFT:
        lane = (edge(1, x) - edge(-1, x)) * (REST[k + 1] - REST[k])
        dry = p["dry"] * (1.0 + STREAK * noise1(x / STREAK_WAVE + 3.1 * k, 80 + k))
        r += (dry * lane / 2 - r) * smooth(LIFT, LIFT + DRY_LEN, x)
        s = SKIP * smooth(SKIP_FROM, SKIP_TO, x) * (1.0 - SPARED * p["flick"])
        if s > 0:
            tooth = 0.5 + 0.35 * noise2(x / SKIP_X, p["v"] * H / SKIP_Y, 121)
            tooth += 0.15 * noise2(x / (0.4 * SKIP_X), p["v"] * H / (0.5 * SKIP_Y), 122)
            r *= 1.0 - min(1.0, max(0.0, (tooth - 1.0 + s) / SOFT))
    r *= taper((p["end"] - x) / p["taper"])
    return r if r > 0 else 0.0


def upper(k):
    return lambda x: centre_and_reach(k, x)[0] - reach(k, x)


def lower(k):
    return lambda x: centre_and_reach(k, x)[0] + reach(k, x)


# ---- curves ---------------------------------------------------------------

def slope(f, x, lo, hi):
    d = 0.01
    if x - d < lo:
        return (f(x + d) - f(x)) / d
    if x + d > hi:
        return (f(x) - f(x - d)) / d
    return (f(x + d) - f(x - d)) / (2 * d)


def along(f, a, b, lo, hi, out):
    """Cubics (control, control, end) through y = f(x) from x = a to x = b,
    in either direction. Each takes its slopes from f and is split until it
    stays within TOL of f."""
    n = floor(abs(b - a) / LONGEST) + 1
    xs = [a + (b - a) * i / n for i in range(n + 1)]

    def piece(x0, x1):
        y0, y1 = f(x0), f(x1)
        h = (x1 - x0) / 3
        c1 = y0 + slope(f, x0, lo, hi) * h
        c2 = y1 - slope(f, x1, lo, hi) * h
        miss = 0.0
        for i in range(1, 8):
            t = i / 8
            s = 1 - t
            y = s * s * s * y0 + 3 * s * s * t * c1 + 3 * s * t * t * c2 + t * t * t * y1
            d = y - f(x0 + (x1 - x0) * t)
            if d < 0:
                d = -d
            if d > miss:
                miss = d
        if miss > TOL and abs(x1 - x0) > SHORTEST:
            m = (x0 + x1) / 2
            piece(x0, m)
            piece(m, x1)
        else:
            out.append(((x0 + h, c1), (x1 - h, c2), (x1, y1)))

    for x0, x1 in zip(xs, xs[1:]):
        piece(x0, x1)


def crossing(k, a, b):
    """The x between a and b where clump k starts or stops leaving ink."""
    inside = reach(k, b) > 0
    for _ in range(40):
        m = (a + b) / 2
        if (reach(k, m) > 0) == inside:
            b = m
        else:
            a = m
    return (a + b) / 2


def pieces(k):
    """The runs of x over which clump k leaves ink. The first starts inside
    the body."""
    p = PLAN[k]
    runs, x0, step = [], START, 0.25
    x, wide = START, 0.0
    while x < p["end"]:
        nx = min(x + step, p["end"])
        r = reach(k, nx)
        if x0 is None and r > 0:
            x0, wide = crossing(k, x, nx), 0.0
        elif x0 is not None and (r <= 0 or nx == p["end"]):
            x1 = crossing(k, x, nx) if r <= 0 else nx
            if not runs or (x1 - x0 >= SPECK and wide >= HAIR):
                runs.append((x0, x1))
            x0 = None
        if r > wide:
            wide = r
        x = nx
    return runs


def clump_outlines(k):
    """Closed outlines of clump k, clockwise: along its left edge and back
    along its right edge. The first is cut square inside the body."""
    top, bottom = upper(k), lower(k)
    shapes = []
    for a, b in pieces(k):
        segs = []
        along(top, a, b, a, b, segs)
        along(bottom, b, a, a, b, segs)
        shapes.append(((a, top(a)), segs))
    return shapes


def body_outline():
    """The solid head and body, clockwise: back along the right edge, round
    the tip and along the left edge. It closes square at CORE, where the
    clumps cover it."""
    a, b = TIP_LEN, CORE
    top, bottom = (lambda x: edge(-1, x)), (lambda x: edge(1, x))
    segs = []
    along(bottom, b, a, a, b, segs)
    # The tip: two quarters of an ellipse from the right edge round the
    # landing point to the left edge.
    yt, yb = top(a), bottom(a)
    st, sb = slope(top, a, a, b), slope(bottom, a, a, b)
    ym = (yt + yb) / 2
    d = KAPPA * a
    segs.append(((a - d, yb - sb * d), (0.0, ym + KAPPA * (yb - ym)), (0.0, ym)))
    segs.append(((0.0, ym - KAPPA * (ym - yt)), (a - d, yt - st * d), (a, yt)))
    along(top, a, b, a, b, segs)
    return ((b, bottom(b)), segs)


# ---- writing --------------------------------------------------------------

def number(v):
    s = f"{v:.1f}"
    if s.endswith(".0"):
        s = s[:-2]
    if s in ("-0", ""):
        s = "0"
    if s.startswith("0.") and len(s) > 2:
        s = s[1:]
    elif s.startswith("-0.") and len(s) > 3:
        s = "-" + s[2:]
    return s


def join(parts):
    out = parts[0]
    for p in parts[1:]:
        out += p if p[0] == "-" else " " + p
    return out


def path_data(shapes):
    """Relative cubics to one decimal. Each step is taken from the rounded
    place before it, so rounding never adds up, and the close returns to the
    start point."""
    d = []
    for start, segs in shapes:
        px, py = round(start[0], 1), round(start[1], 1)
        d.append("M" + join([number(px), number(py)]))
        for c1, c2, q in segs:
            vals = []
            ex, ey = round(q[0], 1), round(q[1], 1)
            for c in (c1, c2):
                vals += [round(c[0], 1) - px, round(c[1], 1) - py]
            vals += [ex - px, ey - py]
            d.append("c" + join([number(v) for v in vals]))
            px, py = ex, ey
        d.append("z")
    return "".join(d)


def main():
    shapes = [body_outline()]
    for k in range(K):
        shapes += clump_outlines(k)
    for start, segs in shapes:
        for c1, c2, q in segs:
            for x, y in (c1, c2, q):
                assert -0.05 <= x <= W + 0.05 and -0.05 <= y <= H + 0.05, "the ink left its box"
    sys.stdout.write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{int(W)}" height="{int(H)}">\n'
        "  <!-- One drag of a round brush pen along +x: a light, round landing that swells, a solid body, a dry, streaked tail.\n"
        '       Made to close a ring. Original work for the NCF brush-stroke example "circled". CC0-1.0.\n'
        "       Written by ncf/rfcs/artistic-strokes/tools/artwork/marker_ring.py. -->\n"
        f'  <path fill="#14120F" d="{path_data(shapes)}"/>\n'
        "</svg>\n"
    )


if __name__ == "__main__":
    main()
