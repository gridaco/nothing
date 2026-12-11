#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/bamboo.nothing to stdout.

    python3 -I streak_brush.py > ../../../../examples/brush-strokes/assets/streak-brush.svg

One straight drag of a loaded ink brush along +x, in a box W long and H
high. It is a plain band. It fills the box from top to bottom along almost
all of its length and has no taper and no swell of its own, so a stroke's
width profile gives it whatever shape it takes. The brush lands wet, and
the band starts solid on a round, blunt head. Further along, the hairs
part into streaks: long slits of paper open and close between them as the
brush dries. Before the end the brush stops and presses, the slits close
again, and the band ends on a blunt, slightly ragged edge.

The band is K strands of hair laid side by side. Two neighbours share a
line, and along it a signed gap opens or closes. Where the gap is negative
the strands overlap and the ink is solid. Where it is positive a slit of
paper shows between them, and it closes to a point at each end, where the
two edges cross. Each edge varies slowly along x, so it is written as
cubics through samples STEP apart, with slopes taken from the same
function. Every strand begins on the head and ends on the stop, two curves
across the whole band, so the union of the strands has their outline.

The slits are few and bold. None is wider than two thirds of the thinner
strand beside it, so the strands between them keep some body. They close
well before the end, so a width profile that takes the band to a point
ends on solid ink, not on slits squeezed finer than a pixel.

The ink is one path: one closed outline for each strand, all clockwise on
a y-down canvas, so the nonzero rule fills their union.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * / and square roots, so the
output is the same bytes on every run. Original work for this example,
dedicated to the public domain under CC0-1.0.
"""

import math
import sys

W, H = 1000.0, 100.0
MID = H / 2
SEED = 5
K = 8                   # strands side by side across the band
STEP = 20.0             # x between the samples of an edge
SLOPE = 0.25            # half the span of the difference that gives a slope

# The top and bottom edges of the band lie at most EDGE inside the box. They
# wander over these (wavelength, share) pairs.
EDGE = 1.4
GRAIN = ((170.0, 0.7), (43.0, 0.3))
# The lines between strands stray by this share of the band's height.
WANDER = 0.007
# The head rounds off over these lengths on its top and bottom side, and the
# stop over these. The stop's edge wanders back by up to RAG over a height
# of about RAG_WAVE.
HEAD_TOP, HEAD_BOTTOM = 30.0, 38.0
STOP_TOP, STOP_BOTTOM = 20.0, 16.0
RAG, RAG_WAVE = 7.0, 13.0
# Dryness rises from 0 to 1 between these shares of the length. No slit
# opens before WET_TO, and from STOP_FROM to STOP_TO the slits close again
# as the brush stops and presses.
DRY_FROM, DRY_TO, WET_TO = 0.1, 0.6, 0.14
STOP_FROM, STOP_TO = 0.8, 0.92
# A slit opens where its line's noise plus DRY times the dryness passes the
# line's need. It reaches its full width once it is SAT past the need, and
# that width grows from THIN of the widest as the brush dries.
DRY, SAT, THIN = 1.0, 0.3, 0.6
# Each line's noise has a wavelength from WAVE to WAVE + WAVE_OWN, and its
# need runs from NEED to NEED + NEED_OWN. A share STUCK of the lines need
# STUCK_NEED more and seldom open. The widest slit on a line is SLIT to
# SLIT + SLIT_OWN of the thinner strand beside it.
WAVE, WAVE_OWN = 260.0, 220.0
NEED, NEED_OWN, STUCK, STUCK_NEED = 0.5, 0.35, 0.3, 0.45
SLIT, SLIT_OWN = 0.45, 0.2
# Where neighbours overlap, they overlap by up to this much.
OVERLAP = 0.8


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


def noise1(p, seed):
    """Smooth value noise in [-1, 1) with one lattice value per unit of p."""
    i = math.floor(p)
    t = fade(p - i)
    a, b = hash01(i, seed, 1) - 0.5, hash01(i + 1, seed, 1) - 0.5
    return 2 * (a + (b - a) * t)


# ---- the band -------------------------------------------------------------

def lines_at_rest():
    """Where the lines between strands sit, as shares of the band's height,
    with 0 the top edge and 1 the bottom. Strands differ in thickness."""
    sizes = [0.55 + 0.9 * hash01(k, 10) for k in range(K)]
    total = 0.0
    for s in sizes:
        total += s
    out, run = [0.0], 0.0
    for s in sizes[:-1]:
        run += s
        out.append(run / total)
    out.append(1.0)
    return out


def slits():
    """For each line between strands: its wavelength, its phase, how much it
    needs to open, and its widest slit, in box units."""
    out = [None]
    for j in range(1, K):
        thin = min(SHARES[j] - SHARES[j - 1], SHARES[j + 1] - SHARES[j]) * H
        need = NEED + NEED_OWN * hash01(j, 22) + (STUCK_NEED if hash01(j, 24) < STUCK else 0.0)
        out.append((WAVE + WAVE_OWN * hash01(j, 20), 9.0 * hash01(j, 21),
                    need, thin * (SLIT + SLIT_OWN * hash01(j, 23))))
    return out


SHARES = lines_at_rest()
SLITS = slits()


def grain(x, seed):
    v = 0.0
    for k, (wave, share) in enumerate(GRAIN):
        v += share * noise1(x / wave + 3.7 * k, seed + k)
    return v


def line(j, x):
    """The line between strands j - 1 and j. Line 0 is the top edge and
    line K the bottom edge."""
    top = EDGE * (1 + grain(x, 40)) / 2
    bottom = H - EDGE * (1 + grain(x, 50)) / 2
    if j == 0:
        return top
    if j == K:
        return bottom
    share = SHARES[j] + WANDER * noise1(x / 260.0 + 1.3 * j, 60 + j)
    return top + share * (bottom - top)


def gap(j, x):
    """The signed width of the slit on line j: positive where paper shows,
    negative where the two strands overlap."""
    if j == 0 or j == K:
        return 0.0
    wave, phase, need, widest = SLITS[j]
    p = x / wave + phase
    dry = smooth(DRY_FROM * W, DRY_TO * W, x)
    o = noise1(p, 70 + j) + 0.3 * noise1(2.3 * p, 90 + j) + DRY * dry - need
    o -= 3.0 * (1 - smooth(0.0, WET_TO * W, x))
    o -= 3.0 * smooth(STOP_FROM * W, STOP_TO * W, x)
    widest *= THIN + (1 - THIN) * dry
    if o >= 0:
        t = min(o / SAT, 1.0)
        return widest * t * (2 - t)
    s = -o * 2 * widest / (SAT * OVERLAP)
    return -OVERLAP * s / (1 + s)


def upper(k, x):
    return line(k, x) + gap(k, x) / 2


def lower(k, x):
    return line(k + 1, x) - gap(k + 1, x) / 2


def slope(f, x):
    return (f(x + SLOPE) - f(x - SLOPE)) / (2 * SLOPE)


# ---- the two ends ---------------------------------------------------------
# The head and the stop are each half an ellipse on either side of the
# middle, written with the rational form of the circle so that no sine is
# needed. As t runs from -1 to 1 the head passes (HEAD_TOP, 0), (0, MID) and
# (HEAD_BOTTOM, H). The stop is the same, mirrored to the right end, and its
# edge wanders.

def end(t, stop):
    reach = MID if t < 0 else H - MID
    if stop:
        depth = STOP_TOP if t < 0 else STOP_BOTTOM
    else:
        depth = HEAD_TOP if t < 0 else HEAD_BOTTOM
    d = 1 + t * t
    x, y = depth * 2 * t * t / d, MID + reach * 2 * t / d
    if stop:
        x = W - x - RAG * (1 + noise1(y / RAG_WAVE + 0.4, 15)) / 2
    return (x, y)


def end_slope(t, stop):
    e = 1e-4
    a, b = end(t - e, stop), end(t + e, stop)
    return ((b[0] - a[0]) / (2 * e), (b[1] - a[1]) / (2 * e))


def end_at(y):
    """The parameter where either end passes height y."""
    a = (y - MID) / (MID if y < MID else H - MID)
    a = max(-1.0, min(1.0, a))
    if a == 0:
        return 0.0
    return (1 - math.sqrt(1 - a * a)) / a


def corner(f, stop):
    """The x where an edge y = f(x) meets one end."""
    x = W if stop else 0.0
    for _ in range(12):
        x = end(end_at(f(x)), stop)[0]
    return x


def across(ta, tb, stop):
    """Cubics along one end from parameter ta to tb, one for each twentieth
    of the parameter or less."""
    n = max(1, math.floor(abs(tb - ta) / 0.05) + 1)
    out = []
    for i in range(n):
        t0 = ta + (tb - ta) * i / n
        t1 = ta + (tb - ta) * (i + 1) / n
        p0, p1 = end(t0, stop), end(t1, stop)
        d0, d1 = end_slope(t0, stop), end_slope(t1, stop)
        h = (t1 - t0) / 3
        out.append(((p0[0] + d0[0] * h, p0[1] + d0[1] * h), (p1[0] - d1[0] * h, p1[1] - d1[1] * h), p1))
    return out


# ---- outlines -------------------------------------------------------------

def along(f, xs):
    """Cubics (control, control, end) through y = f(x) at the xs."""
    out = []
    for a, b in zip(xs, xs[1:]):
        h = (b - a) / 3
        ya, yb = f(a), f(b)
        out.append(((a + h, ya + slope(f, a) * h), (b - h, yb - slope(f, b) * h), (b, yb)))
    return out


def stations(a, b):
    """x from a to b: a, the multiples of STEP well inside, and b."""
    xs = [a]
    x = (math.floor(a / STEP) + 1) * STEP
    while x < b - STEP / 3:
        if x > a + STEP / 3:
            xs.append(x)
        x += STEP
    xs.append(b)
    return xs


def strand(k):
    """The start point and the cubics round strand k, clockwise: along its
    top edge, down the stop, back along its bottom edge and up the head."""
    top = lambda x: upper(k, x)
    bottom = lambda x: lower(k, x)
    xa, xb = corner(top, False), corner(bottom, False)
    xc, xd = corner(top, True), corner(bottom, True)
    segs = along(top, stations(xa, xc))
    segs += across(end_at(top(xc)), end_at(bottom(xd)), True)
    segs += along(bottom, stations(xb, xd)[::-1])
    segs += across(end_at(bottom(xb)), end_at(top(xa)), False)
    return segs[-1][2], segs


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
        for c1, c2, p in segs:
            vals = []
            ex, ey = round(p[0], 1), round(p[1], 1)
            for q in (c1, c2):
                vals += [round(q[0], 1) - px, round(q[1], 1) - py]
            vals += [ex - px, ey - py]
            d.append("c" + join([number(v) for v in vals]))
            px, py = ex, ey
        d.append("z")
    return "".join(d)


def main():
    shapes = [strand(k) for k in range(K)]
    sys.stdout.write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{int(W)}" height="{int(H)}">\n'
        "  <!-- One straight drag of a loaded ink brush along +x: a wet, round head, streaks that open as it dries, a blunt stop.\n"
        '       Original work for the NCF brush-stroke example "bamboo". CC0-1.0.\n'
        "       Written by ncf/rfcs/artistic-strokes/tools/artwork/streak_brush.py. -->\n"
        f'  <path fill="#14120F" d="{path_data(shapes)}"/>\n'
        "</svg>\n"
    )


if __name__ == "__main__":
    main()
