#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/bars.nothing to stdout.

    python3 -I flat_brush.py > ../../../../examples/brush-strokes/assets/flat-brush.svg

One drag of a broad, flat brush along +x, in a box W long and H high, made
for a brush that protects its two ends with slice="HEAD TAIL".

The brush is K clumps of bristles side by side, each a strand of ink with a
centre line and a half thickness. Neighbours overlap where the brush is wet,
and a slit of paper opens between them where it is not. The union of the
strands is the ink.

The head, the first HEAD units, is where the brush lands, wet. Each clump
lands on its own blunt, squared end, a little ahead of or behind its
neighbours, along a chisel edge that slants back toward the bottom. The
clumps at the two corners land later and round them, and the band is a
little wider where the wet brush spreads. The slits open from fine points
before the head ends.

The tail, the last TAIL units, is where the brush lifts, dry. Every clump
narrows to a streak, and the streaks skip over the tooth of the paper more
and more toward the end, so they break into pieces with short points. Each
stops at its own length, and the few that reach the end of the box thin out
into long hairs that rise a little as the brush leaves: the flick.

The middle stretches to whatever length a stroke has, so it holds only
streaks that run along x: slits that widen and narrow, lines that wander and
edges that sway over long distances. All of that variation fades out, with
zero slope, at both ends of the middle, so the head and the tail meet the
same cross-section of the brush. A stroke that keeps no middle at all then
joins the head to the tail without a seam, and a squeezed middle turns to
short streaks, never to speckle.

The ink is one path: an outline for each piece of each strand, all
clockwise on a y-down canvas, so the nonzero rule fills their union. Each
edge is written as cubics whose ends and slopes lie on the model, split
until they stay within TOL of it.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * / and square roots, so the
output is the same bytes on every run. Original work for this example,
dedicated to the public domain under CC0-1.0.
"""

import math
import sys

W, H = 600.0, 100.0
MID = H / 2
SEED = 3
K = 32                  # clumps of bristles across the brush
HEAD, TAIL = 70.0, 150.0
X_T = W - TAIL          # where the tail begins

# The band's edges in the middle, and how far the wet head spreads it.
TOP, BOTTOM, SPREAD = 4.0, 96.0, 0.065
# The landing edge runs BOW ahead in the middle of the brush and SLANT
# behind at its bottom. It wavers by WAVER over a few clumps, and each clump
# lands within STAGGER of that. A clump's blunt end rounds off over a depth
# between CAP and CAP + CAP_OWN; KAPPA sets how square it is.
BOW, SLANT, WAVER, STAGGER = 3.0, 9.0, 1.6, 0.6
CAP, CAP_OWN, KAPPA = 1.2, 1.2, 0.9
# The clumps at the top and bottom edges land later by these amounts, which
# round the head's two corners.
CORNER_TOP, CORNER_BOTTOM = (3.0, 1.2, 0.4), (10.0, 5.0, 2.4, 0.9)
# In the head every slit is closed by OVER. Each opens from a point
# somewhere between OPEN and OPEN + OPEN_OWN, over OPEN_LEN.
OVER, OPEN, OPEN_OWN, OPEN_LEN = 1.4, 16.0, 30.0, 20.0
# The middle's variation rises over RAMP from each of its ends. Slits widen
# and narrow by GAP_SWING over wavelengths from GAP_WAVE to twice that, and
# lines wander by WANDER.
RAMP, GAP_SWING, GAP_WAVE, WANDER, ROOM = 50.0, 1.6, 110.0, 0.9, 0.85
# The hand sways the whole band by SWAY over SWAY_WAVE, and its two edges
# are rough by ROUGH, over ROUGH_WAVE and a third of that. Both fade out
# where the middle meets the head and the tail.
SWAY, SWAY_WAVE, ROUGH, ROUGH_WAVE = 1.0, 160.0, 0.55, 30.0
# The tail: over DRY_LEN the brush runs dry, and each clump narrows to a
# streak between DRY and DRY + DRY_OWN of its lane, so that every slit
# opens. From SKIP_FROM into the tail it skips over the tooth of the paper,
# whose grains are SKIP_X long and SKIP_Y across, wherever the tooth stands
# above a level that falls by SKIP toward the end. A skip closes over SOFT
# of the tooth's height, so the pieces of a broken clump end in short
# points. Each clump ends between END_SPREAD + END_OWN and 0 short of the
# box, reaching furthest at END_PEAK across the brush. It stops over STOP,
# and the few that reach within FLICK_ZONE of the box are the flick: they
# thin out over up to FLICK_TAPER, skip less by SPARED and rise by LIFT.
DRY, DRY_OWN, DRY_LEN = 0.3, 0.45, 70.0
SKIP, SKIP_X, SKIP_Y, SKIP_FROM, SOFT = 0.72, 9.0, 3.0, 12.0, 0.14
END_SPREAD, END_OWN, END_PEAK = 45.0, 45.0, 0.2
STOP, FLICK_ZONE, FLICK_TAPER, SPARED, LIFT = 8.0, 28.0, 48.0, 0.75, 2.5
# Curves stay within TOL of the model, and no piece of curve is longer
# than LONGEST or split below SHORTEST. Pieces of a clump shorter than
# SPECK or thinner than HAIR are left out.
TOL, LONGEST, SHORTEST, SPECK, HAIR = 0.05, 40.0, 0.5, 7.0, 0.3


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


# ---- the cross-section ----------------------------------------------------
# Lines run between the clumps: line 0 is the top edge of the band and line
# K its bottom edge. A slit on line j has a signed width: paper where it is
# positive, an overlap of the two clumps where it is negative.

def rest_lines():
    sizes = []
    for k in range(K):
        u = hash01(k, 10)
        s = 0.55 + 0.9 * u * u
        edge = min(k, K - 1 - k)
        if edge == 0:
            s *= 0.5
        elif edge == 1:
            s *= 0.75
        sizes.append(s)
    total = 0.0
    for s in sizes:
        total += s
    out, run = [TOP], 0.0
    for s in sizes[:-1]:
        run += s
        out.append(TOP + (BOTTOM - TOP) * run / total)
    out.append(BOTTOM)
    return out


def base_gaps():
    """The width of each slit where the middle meets the head and the tail."""
    out = [0.0]
    for j in range(1, K):
        u, v = hash01(j, 20), hash01(j, 21)
        edge = min(j, K - j)
        if edge == 1:
            out.append(-0.8 + 1.0 * v)       # the hairs at the edges, mostly closed
        elif u < 0.78:
            out.append(-0.4 - 1.0 * v)       # closed
        else:
            out.append(0.8 + 2.4 * v * v)    # open, mostly fine
    out.append(0.0)
    return out


REST = rest_lines()
BASE = base_gaps()


def bump(x):
    """1 where the wet brush lands, 0 from well inside the head."""
    return 1.0 - smooth(10.0, 42.0, x)


def env(x):
    """0 at both ends of the middle, with zero slope, and 1 between."""
    return smooth(HEAD, HEAD + RAMP, x) * (1.0 - smooth(X_T - RAMP, X_T, x))


def rough(x):
    """How rough the edges are: fully in the head, the middle and the tail,
    and not at all where they meet."""
    return 1.0 - smooth(HEAD - 20.0, HEAD, x) + env(x) + smooth(X_T, X_T + 20.0, x)


def line(j, x):
    y = MID + (REST[j] - MID) * (1.0 + SPREAD * bump(x))
    e = env(x)
    if e > 0:
        y += e * SWAY * noise1(x / SWAY_WAVE + 0.6, 49)
        if 0 < j < K:
            y += e * WANDER * noise1(x / 230.0 + 1.7 * j, 60 + j)
    if j == 0 or j == K:
        p = x / ROUGH_WAVE + 0.3 * j
        y += ROUGH * rough(x) * (noise1(p, 50 + j) + 0.5 * noise1(3.1 * p, 52 + j))
    return y


def gap(j, x):
    if j == 0 or j == K:
        return 0.0
    base = BASE[j]
    opens = OPEN + OPEN_OWN * hash01(j, 30)
    g = -OVER + (base + OVER) * smooth(opens, opens + OPEN_LEN, x)
    e = env(x)
    if e > 0:
        wave = GAP_WAVE * (1.0 + hash01(j, 31))
        p = x / wave + 9.0 * hash01(j, 32)
        g += e * GAP_SWING * (noise1(p, 70 + j) + 0.45 * noise1(2.3 * p, 90 + j))
    if g > 0:
        # A slit never takes more than ROOM of the thinner clump beside it.
        room = ROOM * min(REST[j] - REST[j - 1], REST[j + 1] - REST[j])
        g = g / math.sqrt(1.0 + g * g / (room * room))
    return g


# ---- the clumps -----------------------------------------------------------

def clump_plan():
    """Each clump's landing, its blunt end, where it ends and how it dries."""
    plan = []
    for k in range(K):
        v = ((REST[k] + REST[k + 1]) / 2 - TOP) / (BOTTOM - TOP)
        start = SLANT * v - BOW * 4 * v * (1 - v)
        start += WAVER * noise1(k / 3.5 + 0.4, 38) + STAGGER * (2 * hash01(k, 40) - 1)
        cap = CAP + CAP_OWN * hash01(k, 41)
        if k < len(CORNER_TOP):
            start += CORNER_TOP[k]
            cap += CORNER_TOP[k]
        if K - 1 - k < len(CORNER_BOTTOM):
            start += CORNER_BOTTOM[K - 1 - k]
            cap += CORNER_BOTTOM[K - 1 - k]
        d = v - END_PEAK
        d = d / (1.0 - END_PEAK) if d > 0 else -d / END_PEAK
        j = hash01(k, 42)
        end = -END_SPREAD * d - END_OWN * j * j
        plan.append({"v": v, "y": (REST[k] + REST[k + 1]) / 2, "lane": REST[k + 1] - REST[k],
                     "start": start, "cap": cap, "end": end, "dry": DRY + DRY_OWN * hash01(k, 44)})
    first = min(p["start"] for p in plan)
    last = max(p["end"] for p in plan)
    for k, p in enumerate(plan):
        p["start"] -= first
        p["end"] += W - 0.4 - last
        p["flick"] = smooth(W - FLICK_ZONE, W - 0.4, p["end"])
        p["taper"] = STOP + (FLICK_TAPER - STOP) * p["flick"] * (0.6 + 0.4 * hash01(k, 43))
    return plan


PLAN = clump_plan()


def centre_and_reach(k, x):
    """The centre line of clump k and its half thickness, before the tail."""
    top = line(k, x) + gap(k, x) / 2
    bottom = line(k + 1, x) - gap(k + 1, x) / 2
    c = (top + bottom) / 2
    if x > X_T:
        lift = smooth(W - FLICK_TAPER - 20.0, W, x)
        c -= LIFT * PLAN[k]["flick"] * lift * lift
    return c, (bottom - top) / 2


def reach(k, x):
    """The half thickness of clump k where it leaves ink, else 0."""
    p = PLAN[k]
    c, r = centre_and_reach(k, x)
    if x > X_T:
        dry = smooth(X_T, X_T + DRY_LEN, x)
        r += (p["dry"] * p["lane"] / 2 - r) * dry
        s = smooth(X_T + SKIP_FROM, W, x)
        if s > 0:
            tooth = 0.5 + 0.35 * noise2(x / SKIP_X, p["y"] / SKIP_Y, 121)
            tooth += 0.15 * noise2(x / (0.4 * SKIP_X), p["y"] / (0.5 * SKIP_Y), 122)
            s *= 1.0 - SPARED * p["flick"]
            r *= 1.0 - min(1.0, max(0.0, (tooth - 1.0 + SKIP * s) / SOFT))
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
    """The runs of x over which clump k leaves ink. The first starts on the
    blunt end."""
    p = PLAN[k]
    runs, x0, step = [], p["start"] + p["cap"], 0.25
    x, wide = X_T, 0.0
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


def outlines(k):
    """Closed outlines of clump k, clockwise: along the top edge, back along
    the bottom edge and, on the first piece, round the blunt end."""
    p = PLAN[k]
    top, bottom = upper(k), lower(k)
    shapes = []
    for n, (a, b) in enumerate(pieces(k)):
        segs = []
        along(top, a, b, a, b, segs)
        along(bottom, b, a, a, b, segs)
        if n == 0:
            # The blunt end: two quarters of a squared ellipse from the
            # bottom edge round the landing point to the top edge.
            s, depth = p["start"], p["cap"]
            yt, yb = top(a), bottom(a)
            st, sb = slope(top, a, a, b), slope(bottom, a, a, b)
            ym = (yt + yb) / 2
            d = KAPPA * depth
            segs.append(((a - d, yb - sb * d), (s, ym + KAPPA * (yb - ym)), (s, ym)))
            segs.append(((s, ym - KAPPA * (ym - yt)), (a - d, yt - st * d), (a, yt)))
            shapes.append(((a, yt), segs))
        else:
            shapes.append(((a, top(a)), segs))
    return shapes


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
    place before it, so rounding never adds up, and the last one closes on
    the start point."""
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
    shapes = []
    for k in range(K):
        shapes += outlines(k)
    for start, segs in shapes:
        for c1, c2, q in segs:
            for x, y in (c1, c2, q):
                assert -0.05 <= x <= W + 0.05 and -0.05 <= y <= H + 0.05, "the ink left its box"
    sys.stdout.write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{int(W)}" height="{int(H)}">\n'
        "  <!-- One drag of a broad, flat brush along +x: a wet, blunt head, a streaked middle, a dry, flicked tail.\n"
        f'       Made for slice="{int(HEAD)} {int(TAIL)}". Original work for the NCF brush-stroke example "bars". CC0-1.0.\n'
        "       Written by ncf/rfcs/artistic-strokes/tools/artwork/flat_brush.py. -->\n"
        f'  <path fill="#14120F" d="{path_data(shapes)}"/>\n'
        "</svg>\n"
    )


if __name__ == "__main__":
    main()
