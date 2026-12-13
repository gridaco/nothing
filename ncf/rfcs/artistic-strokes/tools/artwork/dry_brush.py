#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/write-on.nothing to stdout.

    python3 -I dry_brush.py > ../../../../examples/brush-strokes/assets/dry-brush.svg

One drag of a broad, half-dry brush along +x in a box W long and H high: a
rounded wet head at the left where the brush lands, a dense body, bristle
streaks that open as the brush dries, and a feathered tail at the right.

The brush is K bristle filaments side by side. Each carries a wetness that
falls along the stroke, and leaves a band of ink that reaches toward each
neighbour in proportion to it. At a wetness of 1 or more the bands of two
neighbours meet and the ink is solid. Below 1 a gap opens between them and
widens as the brush dries. Where a filament runs dry its band thins to a
point. The outline of the ink is traced on a grid whose rows are the
filaments and the gaps themselves, so each edge sits where the model puts
it, and is then fitted with cubic curves.

Everything varies slowly along x. A trim that writes this strip on squeezes
the whole of it into a short piece, and long features still read as bristle
streaks there. Short ones would turn to speckle.

The ink touches the box at its two ends and, where it is widest, comes
within half a pixel of the top or the bottom. It is one path: the outline,
then its holes.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * / and square roots, so the
output is the same bytes on every run. Original work for this example,
dedicated to the public domain under CC0-1.0.
"""

import math
import sys

W, H = 1000.0, 180.0
MID = H / 2
SEED = 11
K = 36                  # filaments
DX = 2.0                # px between the sampled columns
NX = int(W / DX)
U = H / 150.0           # lengths across the strip below are for a height of 150
HW0 = 69.0 * U          # half the width of the brush's footprint
CAP = 1.25              # wetness beyond this adds no reach

# The footprint: it narrows by this share toward the tail, is this much wider
# where the brush lands, and its edge and middle wander by these amounts.
NARROW, BULGE, WOBBLE, DRIFT = 0.08, 1.5, 2.0, 2.0
# The head rounds off over this length on its top and bottom side, and its
# outline wanders by this much. The lengths are well over half the height, so
# the head keeps round corners when a trim squeezes the strip.
HEAD_TOP, HEAD_BOTTOM, HEAD_WOBBLE = 138.0, 122.0, 1.6
# Wetness of the whole brush against the share of the length.
WETNESS = [(0.0, 2.3), (0.25, 1.45), (0.42, 1.05), (0.6, 0.64), (0.8, 0.38), (1.0, 0.28)]
# What each filament holds beside that: neighbours share a clump's load, each
# has its own, the edges of the brush hold less, and one side holds more.
CLUMP, OWN, EDGE, TILT = 0.26, 0.16, 0.25, 0.05
# The wetness varies in broad patches. Once the brush is drying it also
# varies with the tooth and the grain of the paper and along each filament,
# and where the skip noise passes SKIP_AT the filament skips off the paper.
PATCH, TOOTH, GRAIN, ALONG, SKIP, SKIP_AT = 0.12, 0.45, 0.30, 0.28, 1.2, 0.46
# How readily the gap between two neighbours opens. A weight above 1 holds
# them together until they are drier: a few gaps are loose, some filaments
# stick, and some are fused into one bold strand.
GAP_JITTER, GAP_LOOSE, GAP_STUCK, GAP_FUSED = 0.12, 0.72, 1.6, 2.6
# Each filament's path strays by these shares of the half width, with its
# neighbours and by itself.
WANDER, WANDER_OWN = 0.022, 0.004
# Where a filament ends, as a share of the length short of the right end:
# all of them, more toward the edges, at random, by clump, and for fine ones.
# TAIL_PEAK is the place across the brush that reaches furthest.
TAIL, TAIL_EDGE, TAIL_OWN, TAIL_CLUMP, TAIL_FINE, TAIL_PEAK = 0.03, 0.06, 0.13, 0.03, 0.07, -0.25
# A filament thins over this length before its end.
TAPER, TAPER_OWN = 55.0, 80.0
# A drying band loses this much thickness, which removes the faintest hairs.
# No band grows or shrinks faster than SLEW px per px, so a streak ends in a
# slender point and never in a blunt cut.
THIN, SLEW = 0.15, 0.12
# Curves stay within TOL px of the traced outline. Loops of less than
# MIN_AREA square px are dropped.
TOL, MIN_AREA = 0.10, 0.8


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


def noise2(px, py, seed):
    """The same over a plane."""
    i, j = math.floor(px), math.floor(py)
    tx, ty = fade(px - i), fade(py - j)
    a, b = hash01(i, j, seed) - 0.5, hash01(i + 1, j, seed) - 0.5
    c, d = hash01(i, j + 1, seed) - 0.5, hash01(i + 1, j + 1, seed) - 0.5
    top = a + (b - a) * tx
    bottom = c + (d - c) * tx
    return 2 * (top + (bottom - top) * ty)


# ---- the brush ------------------------------------------------------------
# Places across the brush are in q: 0 on its middle line, -1 and 1 at the
# edges of its footprint.

def half_width(x):
    t = x / W
    lift = smooth(0.5, 1.0, t)
    land = 1.0 - smooth(0.0, 0.16, t)
    return HW0 * (1.0 - NARROW * lift) + U * (BULGE * land + WOBBLE * noise1(x / 330.0 + 3.3, 40))


def center(x):
    return MID + U * DRIFT * noise1(x / 420.0 + 7.1, 41)


def wetness(t):
    """A smooth curve through the WETNESS knots."""
    pts = WETNESS
    for i in range(len(pts) - 1):
        if t <= pts[i + 1][0] or i == len(pts) - 2:
            (x0, y0), (x1, y1) = pts[i], pts[i + 1]
            xa, ya = pts[i - 1] if i > 0 else (2 * x0 - x1, 2 * y0 - y1)
            xb, yb = pts[i + 2] if i + 2 < len(pts) else (2 * x1 - x0, 2 * y1 - y0)
            h = x1 - x0
            m0 = (y1 - ya) / (x1 - xa) * h
            m1 = (yb - y0) / (xb - x0) * h
            u = (t - x0) / h
            u2, u3 = u * u, u * u * u
            return (2 * u3 - 3 * u2 + 1) * y0 + (u3 - 2 * u2 + u) * m0 + (-2 * u3 + 3 * u2) * y1 + (u3 - u2) * m1
    return pts[-1][1]


def rest_places():
    """Where the filaments sit across the brush: unevenly, and finer at its
    two edges."""
    gaps = []
    for k in range(K - 1):
        u = hash01(k, 100)
        s = 0.5 + 0.8 * u + 2.2 * u * u * u
        s *= 1.0 + 0.35 * noise1(k / 5.0, 103)
        edge = min(k, K - 2 - k)
        if edge < 3:
            s *= (0.45, 0.6, 0.8)[edge]
        gaps.append(s)
    span = 1.91
    total = sum(gaps)
    places = [-span / 2]
    for s in gaps:
        places.append(places[-1] + s * span / total)
    return places


def filaments():
    """Each filament's place, its share of extra ink, where it ends, and the
    length over which it thins before that. The longest ends at the box."""
    rest = rest_places()
    mean = (rest[-1] - rest[0]) / (K - 1)
    out = []
    for k, q in enumerate(rest):
        load = (CLUMP * noise1(q * 4.2 + 1.7, 110) + OWN * (2 * hash01(k, 111) - 1)
                - EDGE * abs(q) * q * q - TILT * q)
        j = hash01(k, 112)
        d = q - TAIL_PEAK
        d = d / (0.96 - TAIL_PEAK) if d > 0 else -d / (0.96 + TAIL_PEAK)
        room = (rest[min(k + 1, K - 1)] - rest[max(k - 1, 0)]) / (2 * mean)
        fine = 1.0 - room if room < 1 else 0.0
        short = (TAIL + TAIL_EDGE * d * d + TAIL_OWN * j * j
                 + TAIL_CLUMP * noise1(q * 3.5, 113) + TAIL_FINE * fine)
        out.append([q, load, W * (1.0 - short), TAPER + TAPER_OWN * hash01(k, 114)])
    longest = max(f[2] for f in out)
    for f in out:
        f[2] += W - 1.5 - longest
    return out


def gap_weights():
    out = []
    for j in range(K - 1):
        g = 1.0 + GAP_JITTER * (2 * hash01(j, 140) - 1)
        u = hash01(j, 141)
        if min(j, K - 2 - j) >= 2:
            if u < 0.12:
                g *= GAP_LOOSE
            elif u < 0.37:
                g *= GAP_STUCK
            elif u < 0.47:
                g *= GAP_FUSED
        out.append(g)
    return out


FILAMENTS = filaments()
GAPS = gap_weights()


def strands(x):
    """Every filament at one column: its centre and its reach to either side,
    in q. A reach of None marks a filament that leaves no ink here."""
    hw = half_width(x)
    cy = center(x)
    wet = wetness(x / W)
    cs, ms = [], []
    for k, (q, load, end, taper) in enumerate(FILAMENTS):
        c = q + WANDER * noise2(x / 340.0, q * 1.6 + 5.0, 130) + WANDER_OWN * noise1(x / 170.0 + k * 7.3, 131)
        m = wet * (1.0 + load) + PATCH * noise2(x / 300.0, q * 2.2 + 9.0, 132)
        dry = (1.2 - m) * 1.6
        dry = 0.0 if dry < 0 else (1.0 if dry > 1 else dry)
        y = (cy + c * hw) / U
        m *= 1.0 + dry * (TOOTH * noise2(x / 110.0, y / 11.0, 134)
                          + GRAIN * noise2(x / 55.0, y / 5.0, 136)
                          + ALONG * noise1(x / 95.0 + k * 3.7, 133))
        skip = noise2(x / 140.0, y / 7.0, 135) - SKIP_AT
        if skip > 0:
            m -= dry * dry * SKIP * skip * smooth(120.0, 320.0, end - x)
        m *= min(1.0, max(-1.0, (end - x) / taper))
        cs.append(c)
        ms.append(m)
    out = []
    for k in range(K):
        up = cs[k] - cs[k - 1] if k > 0 else cs[1] - cs[0]
        down = cs[k + 1] - cs[k] if k < K - 1 else cs[k] - cs[k - 1]
        mu = ms[k] * (GAPS[k - 1] if k > 0 else 1.0)
        md = ms[k] * (GAPS[k] if k < K - 1 else 1.0)
        thin = U * THIN / hw * smooth(0.0, 0.35, 1.1 - ms[k])
        ru = max(0.5 * up * min(max(mu, 0.0), CAP) - thin, 0.0)
        rd = max(0.5 * down * min(max(md, 0.0), CAP) - thin, 0.0)
        if ms[k] > 0 and ru + rd > 0:
            out.append((cs[k], ru, rd))
        else:
            out.append((cs[k], None, None))
    return out, hw, cy


def columns():
    """The grid for the contour pass, one column every DX. Rows alternate
    gap, filament, gap, ... with the outside as the first and the last gap.
    A node has a place (q) and two values in px, positive in the ink: half
    the thickness of a band or minus half the width of a gap, and the depth
    inside the rounded head."""
    xs = [i * DX for i in range(NX + 1)]
    raw = [strands(x) for x in xs]
    step = U * SLEW * DX
    thick = [[0.0] * K for _ in xs]
    for k in range(K):
        t = []
        for st, hw, cy in raw:
            c, ru, rd = st[k]
            t.append(-step / 2 if ru is None else (ru + rd) * hw)
        for i in range(1, len(t)):
            t[i] = min(t[i], t[i - 1] + step)
        for i in range(len(t) - 2, -1, -1):
            t[i] = min(t[i], t[i + 1] + step)
        for i in range(len(t)):
            thick[i][k] = t[i]
    cols = []
    outside = 2.0 * U
    for i, x in enumerate(xs):
        st, hw, cy = raw[i]
        lo, hi, val = [], [], []
        for k in range(K):
            c, ru, rd = st[k]
            t = thick[i][k]
            if ru is None or t <= 0:
                lo.append(c)
                hi.append(c)
                val.append(min(t, -step / 2) / 2)
            else:
                f = t / ((ru + rd) * hw)
                lo.append(c - ru * f)
                hi.append(c + rd * f)
                val.append(t / 2)
        place, band = [lo[0] - outside / hw], [-outside]
        for k in range(K):
            place.append((lo[k] + hi[k]) / 2)
            band.append(val[k])
            if k < K - 1:
                place.append((hi[k] + lo[k + 1]) / 2)
                band.append(-(lo[k + 1] - hi[k]) / 2 * hw)
        place.append(hi[K - 1] + outside / hw)
        band.append(-outside)
        head = [1e9] * len(band)
        if x < max(HEAD_TOP, HEAD_BOTTOM) + 6:
            for r, q in enumerate(place):
                rx, edge = (HEAD_TOP, -lo[0]) if q < 0 else (HEAD_BOTTOM, hi[K - 1])
                dx = (rx - x + HEAD_WOBBLE * (noise1(q * 1.7 + 2.0, 150) + 1.0)) / rx
                if dx < 0:
                    dx = 0.0
                dq = abs(q) / edge
                head[r] = (1.0 - math.sqrt(dx * dx + dq * dq)) * hw
        if i == 0 or i == NX:
            band = [min(v, -0.5) for v in band]
        cols.append((place, band, head, hw, cy))
    return cols


# ---- contours -------------------------------------------------------------

def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1]


def dist2(a, b):
    return (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])


def unit(v):
    d = math.sqrt(v[0] * v[0] + v[1] * v[1])
    return (v[0] / d, v[1] / d) if d > 0 else (0.0, 0.0)


def trace(cols):
    """Closed outlines of the ink by marching squares, with the ink on the
    right of the direction of travel."""
    rows = len(cols[0][1]) - 1
    value = [[min(b, h) for b, h in zip(c[1], c[2])] for c in cols]
    nxt = {}
    for i in range(NX):
        va, vb = value[i], value[i + 1]
        for j in range(rows):
            v0, v1, v2, v3 = va[j], vb[j], vb[j + 1], va[j + 1]
            m = (v0 > 0) | ((v1 > 0) << 1) | ((v2 > 0) << 2) | ((v3 > 0) << 3)
            if m == 0 or m == 15:
                continue
            e = (("h", i, j), ("v", i + 1, j), ("h", i, j + 1), ("v", i, j))
            if m == 5 or m == 10:
                joined = (v0 + v1 + v2 + v3) > 0
                if m == 5:
                    pairs = ((0, 1), (2, 3)) if joined else ((0, 3), (2, 1))
                else:
                    pairs = ((1, 2), (3, 0)) if joined else ((1, 0), (3, 2))
                for a, b in pairs:
                    nxt[e[a]] = e[b]
                continue
            inside = [(m >> k) & 1 for k in range(4)]
            for k in range(4):
                if inside[k] and not inside[(k - 1) % 4]:
                    last = k
                    while inside[(last + 1) % 4]:
                        last = (last + 1) % 4
                    nxt[e[last]] = e[(k - 1) % 4]

    def cross(ba, ha, bb, hb):
        """The share of the way from node a to node b where the ink ends.
        One of the two is in the ink: both of its values are positive."""
        if ba > 0 and ha > 0:
            t = 1.0
            if bb <= 0:
                t = min(t, ba / (ba - bb))
            if hb <= 0:
                t = min(t, ha / (ha - hb))
            return t
        return 1.0 - cross(bb, hb, ba, ha)

    def where(key):
        kind, i, j = key
        if kind == "h":         # between columns i and i + 1 on row j
            a, b = cols[i], cols[i + 1]
            t = cross(a[1][j], a[2][j], b[1][j], b[2][j])
            x = (i + t) * DX
            q = a[0][j] + (b[0][j] - a[0][j]) * t
            hw = a[3] + (b[3] - a[3]) * t
            cy = a[4] + (b[4] - a[4]) * t
        else:                   # between rows j and j + 1 in column i
            a = cols[i]
            t = cross(a[1][j], a[2][j], a[1][j + 1], a[2][j + 1])
            x = i * DX
            q = a[0][j] + (a[0][j + 1] - a[0][j]) * t
            hw, cy = a[3], a[4]
        return (x, cy + q * hw)

    loops = []
    while nxt:
        start, cur = nxt.popitem()
        loop = [start]
        while cur != start:
            loop.append(cur)
            cur = nxt.pop(cur)
        loops.append([where(k) for k in loop])
    return loops


def area(loop):
    s = 0.0
    for (x0, y0), (x1, y1) in zip(loop, loop[1:] + loop[:1]):
        s += x0 * y1 - x1 * y0
    return s / 2


def outlines():
    """The traced loops, cleaned, and fitted to the box: the ink starts at
    x = 0, ends at x = W, and at its widest comes within half a pixel of the
    top or the bottom."""
    loops = []
    for loop in trace(columns()):
        clean = [loop[0]]
        for p in loop[1:]:
            if dist2(p, clean[-1]) > 1e-10:
                clean.append(p)
        if len(clean) >= 4 and abs(area(clean)) >= MIN_AREA:
            loops.append(clean)
    xs = [p[0] for loop in loops for p in loop]
    ys = [p[1] for loop in loops for p in loop]
    x0 = min(xs)
    sx = W / (max(xs) - x0)
    sy = (MID - 0.5) / max(MID - min(ys), max(ys) - MID)
    return [[((x - x0) * sx, MID + (y - MID) * sy) for x, y in loop] for loop in loops]


# ---- curve fitting, after Schneider ---------------------------------------

def bezier(c, t):
    u = 1 - t
    b0, b1, b2, b3 = u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t
    return (b0 * c[0][0] + b1 * c[1][0] + b2 * c[2][0] + b3 * c[3][0],
            b0 * c[0][1] + b1 * c[1][1] + b2 * c[2][1] + b3 * c[3][1])


def chord_lengths(pts):
    u = [0.0]
    for a, b in zip(pts, pts[1:]):
        u.append(u[-1] + math.sqrt(dist2(a, b)))
    total = u[-1] or 1.0
    return [v / total for v in u]


def least_squares(pts, u, t1, t2):
    """The cubic from the first point to the last that leaves along t1,
    arrives against t2, and lies closest to the points at parameters u."""
    p0, p3 = pts[0], pts[-1]
    c00 = c01 = c11 = x0 = x1 = 0.0
    for p, t in zip(pts, u):
        s = 1 - t
        b0, b1, b2, b3 = s * s * s, 3 * s * s * t, 3 * s * t * t, t * t * t
        a1 = (t1[0] * b1, t1[1] * b1)
        a2 = (t2[0] * b2, t2[1] * b2)
        c00 += dot(a1, a1)
        c01 += dot(a1, a2)
        c11 += dot(a2, a2)
        rest = (p[0] - (p0[0] * (b0 + b1) + p3[0] * (b2 + b3)),
                p[1] - (p0[1] * (b0 + b1) + p3[1] * (b2 + b3)))
        x0 += dot(a1, rest)
        x1 += dot(a2, rest)
    det = c00 * c11 - c01 * c01
    chord = math.sqrt(dist2(p0, p3))
    if abs(det) > 1e-12:
        al = (x0 * c11 - x1 * c01) / det
        ar = (c00 * x1 - c01 * x0) / det
    else:
        al = ar = 0.0
    if al < 1e-6 * chord or ar < 1e-6 * chord:
        al = ar = chord / 3
    return (p0, (p0[0] + t1[0] * al, p0[1] + t1[1] * al), (p3[0] + t2[0] * ar, p3[1] + t2[1] * ar), p3)


def worst(pts, c, u):
    """The largest squared miss, and the point where it happens."""
    most, split = 0.0, len(pts) // 2
    for k in range(1, len(pts) - 1):
        d = dist2(bezier(c, u[k]), pts[k])
        if d > most:
            most, split = d, k
    return most, split


def nearer(pts, c, u):
    """One Newton step of each parameter toward its point."""
    d1 = [((c[k + 1][0] - c[k][0]) * 3, (c[k + 1][1] - c[k][1]) * 3) for k in range(3)]
    d2 = [((d1[k + 1][0] - d1[k][0]) * 2, (d1[k + 1][1] - d1[k][1]) * 2) for k in range(2)]
    out = []
    for p, t in zip(pts, u):
        q = bezier(c, t)
        s = 1 - t
        q1 = (s * s * d1[0][0] + 2 * s * t * d1[1][0] + t * t * d1[2][0],
              s * s * d1[0][1] + 2 * s * t * d1[1][1] + t * t * d1[2][1])
        q2 = (s * d2[0][0] + t * d2[1][0], s * d2[0][1] + t * d2[1][1])
        top = (q[0] - p[0]) * q1[0] + (q[1] - p[1]) * q1[1]
        under = q1[0] * q1[0] + q1[1] * q1[1] + (q[0] - p[0]) * q2[0] + (q[1] - p[1]) * q2[1]
        out.append(min(1.0, max(0.0, t - top / under if under != 0 else t)))
    return out


def fit(pts, t1, t2, tol2, out):
    """Append cubics (control, control, end) that follow pts within the
    tolerance, splitting at the worst point until they do."""
    if len(pts) == 2:
        d = math.sqrt(dist2(pts[0], pts[1])) / 3
        out.append(((pts[0][0] + t1[0] * d, pts[0][1] + t1[1] * d),
                    (pts[1][0] + t2[0] * d, pts[1][1] + t2[1] * d), pts[1]))
        return
    u = chord_lengths(pts)
    c = least_squares(pts, u, t1, t2)
    miss, split = worst(pts, c, u)
    if tol2 <= miss < tol2 * 16:
        for _ in range(4):
            u = nearer(pts, c, u)
            c = least_squares(pts, u, t1, t2)
            miss, split = worst(pts, c, u)
            if miss < tol2:
                break
    if miss < tol2:
        out.append((c[1], c[2], c[3]))
        return
    tc = unit(sub(pts[split - 1], pts[split + 1]))
    fit(pts[:split + 1], t1, tc, tol2, out)
    fit(pts[split:], (-tc[0], -tc[1]), t2, tol2, out)


def end_tangent(pts, forward):
    if forward:
        base, rest = pts[0], pts[1:]
    else:
        base, rest = pts[-1], pts[-2::-1]
    pick = rest[0]
    for p in rest:
        pick = p
        if dist2(p, base) >= 4.0:
            break
    return unit(sub(pick, base))


def corners(loop, reach=0.7, limit=0.26):
    """Indices where the outline turns sharply: the tips of streaks."""
    n = len(loop)
    turn = []
    for k in range(n):
        p = loop[k]
        a = b = None
        for step in range(1, n):
            cand = loop[(k - step) % n]
            if dist2(cand, p) >= reach * reach:
                a = cand
                break
        for step in range(1, n):
            cand = loop[(k + step) % n]
            if dist2(cand, p) >= reach * reach:
                b = cand
                break
        if a is None or b is None:
            turn.append(1.0)
            continue
        turn.append(dot(unit(sub(p, a)), unit(sub(b, p))))
    out = []
    for k in range(n):
        if turn[k] < limit and turn[k] <= turn[k - 1] and turn[k] < turn[(k + 1) % n]:
            out.append(k)
    return out


def fit_loop(loop, pins):
    """A start point and the cubics around one closed outline. Curves break
    at corners. A pin is an index the curve must pass through exactly, with
    the direction of travel there."""
    n = len(loop)
    marks = dict.fromkeys(corners(loop))
    marks.update(pins)
    segs = []
    if not marks:
        k0 = min(range(n), key=lambda k: loop[k])
        pts = loop[k0:] + loop[:k0] + [loop[k0]]
        tc = unit(sub(pts[1], pts[-2]))
        fit(pts, tc, (-tc[0], -tc[1]), TOL * TOL, segs)
        return pts[0], segs
    order = sorted(marks)
    for a, b in zip(order, order[1:] + [order[0] + n]):
        pts = [loop[k % n] for k in range(a, b + 1)]
        if len(pts) < 2:
            continue
        t1 = marks[a] or end_tangent(pts, True)
        d = marks[b % n]
        t2 = (-d[0], -d[1]) if d else end_tangent(pts, False)
        fit(pts, t1, t2, TOL * TOL, segs)
    return loop[order[0]], segs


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
    place before it, so rounding never adds up."""
    d = []
    for start, segs in shapes:
        px, py = round(start[0], 1), round(start[1], 1)
        d.append("M" + join([number(px), number(py)]))
        run = []
        for c1, c2, p in segs:
            vals = []
            ex, ey = round(p[0], 1), round(p[1], 1)
            for q in (c1, c2):
                vals += [round(q[0], 1) - px, round(q[1], 1) - py]
            vals += [ex - px, ey - py]
            run.append("c" + join([number(v) for v in vals]))
            px, py = ex, ey
        d.append("".join(run) + "z")
    return "".join(d)


def main():
    shapes = []
    for loop in outlines():
        # The leftmost point of the ink is the nose of the head. The curve
        # passes through it going straight up or down, so the ink meets the
        # box end there and does not cross it.
        pins = {}
        k = min(range(len(loop)), key=lambda i: loop[i])
        if loop[k][0] == 0.0:
            pins[k] = (0.0, 1.0 if loop[(k + 1) % len(loop)][1] > loop[k - 1][1] else -1.0)
        shapes.append(fit_loop(loop, pins))
    shapes.sort(key=lambda s: (-len(s[1]), s[0]))
    sys.stdout.write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{int(W)}" height="{int(H)}">\n'
        "  <!-- One drag of a broad, half-dry brush, drawn along +x: a wet head, bristle streaks, a feathered tail.\n"
        '       Original work for the NCF brush-stroke example "write-on". CC0-1.0.\n'
        "       Written by ncf/rfcs/artistic-strokes/tools/artwork/dry_brush.py. -->\n"
        f'  <path d="{path_data(shapes)}"/>\n'
        "</svg>\n"
    )


if __name__ == "__main__":
    main()
