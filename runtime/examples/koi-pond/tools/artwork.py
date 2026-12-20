#!/usr/bin/env python3
"""Write one artwork file of the Koi Pond example to stdout.

    python3 -I tools/artwork.py koi.png > assets/koi.png

Run it from the example folder with the name of a file under assets/. Every
file but the paper is brush artwork: a box and its ink, laid along a stroke
by a brush in pond.nothing. The SVG files are opaque ink in the brush
profile, one path of filled outlines. The PNG files are tonal ink, read by
their alpha, in one color throughout so that they show their tone when
viewed as pictures.

koi.png          One koi seen from above, its tail fin at the start of the box
                 and its head at the end. Made for slice="144 272".
koi-back.png     The darker stroke along the koi's back, in the same box.
koi-spots-a.svg  The ink patches and eyes of the larger koi, in the same box.
koi-spots-b.svg  The ink patches and eyes of the smaller koi.
wash.png         A broad stroke of diluted ink that lands, spreads and runs dry.
lily-pad.png     A lily pad unrolled for one lap of a circle: round the pad
                 across the box, the rim at the top and the center at the bottom.
reed.svg         The strands of a reed blade with no taper of their own. The
                 stroke's width profile shapes the blade.
ripple.svg       A brush-pen line for a ring on the water.
paper.png        The tone of the paper, painted under everything as an image.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * /, square roots, floor and
exact scaling by powers of two. Sines, logarithms and powers are summed from
their series here rather than taken from the platform's math library. PNG
rows are compressed by the deflate below rather than by zlib, whose output
may change between versions. So the output is the same bytes on every run
and every machine. Original work for this example, dedicated to the public
domain under CC0-1.0.
"""

import math
import struct
import sys
import zlib

SEED = 1729


# ---- arithmetic -----------------------------------------------------------

PI = 3.141592653589793
TAU = 2 * PI
LN2 = 0.6931471805599453


def floor(v):
    i = int(v)
    return i - 1 if i > v else i


def clamp01(v):
    return 0.0 if v < 0 else (1.0 if v > 1 else v)


def smooth(a, b, x):
    """0 up to a, 1 from b, an S-curve between."""
    if x <= a:
        return 0.0
    if x >= b:
        return 1.0
    t = (x - a) / (b - a)
    return t * t * (3 - 2 * t)


def dsin(x):
    k = floor(x / TAU + 0.5)
    x -= k * TAU
    if x > PI / 2:
        x = PI - x
    elif x < -PI / 2:
        x = -PI - x
    x2 = x * x
    term = s = x
    for n in range(1, 10):
        term *= -x2 / ((2 * n) * (2 * n + 1))
        s += term
    return s


def dcos(x):
    return dsin(x + PI / 2)


def dexp(x):
    k = floor(x / LN2 + 0.5)
    r = x - k * LN2
    term = s = 1.0
    for n in range(1, 18):
        term *= r / n
        s += term
    return math.ldexp(s, k)


def dlog(x):
    m, e = math.frexp(x)
    z = (m - 1) / (m + 1)
    z2 = z * z
    term = s = z
    for n in range(1, 40):
        term *= z2
        s += term / (2 * n + 1)
    return 2 * s + e * LN2


def dpow(x, p):
    if x <= 0:
        return 0.0
    return dexp(p * dlog(x))


def datan(z):
    sign = 1.0
    if z < 0:
        z, sign = -z, -1.0
    inv = z > 1
    if inv:
        z = 1 / z
    z = z / (1 + math.sqrt(1 + z * z))
    z = z / (1 + math.sqrt(1 + z * z))
    z2 = z * z
    term = s = z
    for n in range(1, 24):
        term *= -z2
        s += term / (2 * n + 1)
    a = 4 * s
    if inv:
        a = PI / 2 - a
    return sign * a


def datan2(y, x):
    if x > 0:
        return datan(y / x)
    if x < 0:
        return datan(y / x) + (PI if y >= 0 else -PI)
    return PI / 2 if y > 0 else (-PI / 2 if y < 0 else 0.0)


# ---- noise ----------------------------------------------------------------

def ihash(a, b, c):
    h = (a * 0x27D4EB2D + b * 0x165667B1 + c * 0x61C88647 + SEED * 0x9E3779B9) & 0xFFFFFFFF
    h ^= h >> 16
    h = (h * 0x7FEB352D) & 0xFFFFFFFF
    h ^= h >> 15
    h = (h * 0x846CA68B) & 0xFFFFFFFF
    h ^= h >> 16
    return h


def h01(a, b=0, c=0):
    """A fixed value in [0, 1) for three integers."""
    return ihash(a, b, c) / 4294967296.0


def fade(t):
    return t * t * t * (t * (t * 6 - 15) + 10)


def vnoise(x, s):
    """Smooth value noise in [-1, 1) along a line, one lattice value per unit."""
    i = floor(x)
    t = fade(x - i)
    a = 2 * h01(i, s, 7) - 1
    b = 2 * h01(i + 1, s, 7) - 1
    return a + (b - a) * t


GRAD = ((1.0, 0.0), (0.7071, 0.7071), (0.0, 1.0), (-0.7071, 0.7071),
        (-1.0, 0.0), (-0.7071, -0.7071), (0.0, -1.0), (0.7071, -0.7071))


def gnoise(x, y, s):
    """Gradient noise over a plane, roughly in [-1, 1]."""
    i, j = floor(x), floor(y)
    fx, fy = x - i, y - j
    g = GRAD[ihash(i, j, s) & 7]
    n00 = g[0] * fx + g[1] * fy
    g = GRAD[ihash(i + 1, j, s) & 7]
    n10 = g[0] * (fx - 1) + g[1] * fy
    g = GRAD[ihash(i, j + 1, s) & 7]
    n01 = g[0] * fx + g[1] * (fy - 1)
    g = GRAD[ihash(i + 1, j + 1, s) & 7]
    n11 = g[0] * (fx - 1) + g[1] * (fy - 1)
    u, v = fade(fx), fade(fy)
    a = n00 + (n10 - n00) * u
    b = n01 + (n11 - n01) * u
    return 1.5 * (a + (b - a) * v)


def fbm1(x, s, octaves=3):
    total, amp, norm = 0.0, 1.0, 0.0
    for o in range(octaves):
        total += amp * vnoise(x, s + 31 * o)
        norm += amp
        x *= 2.13
        amp *= 0.5
    return total / norm


# ---- writing SVG ----------------------------------------------------------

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


def closed_curve(points):
    """Path data for a smooth closed curve through the points: cubics whose
    slopes follow the neighboring points (Catmull-Rom), written relative to
    the rounded place before them, so rounding never adds up."""
    n = len(points)
    d = []
    px, py = round(points[0][0], 1), round(points[0][1], 1)
    d.append("M" + join([number(px), number(py)]))
    for i in range(n):
        p0, p1 = points[i - 1], points[i]
        p2, p3 = points[(i + 1) % n], points[(i + 2) % n]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        ex, ey = round(p2[0], 1), round(p2[1], 1)
        vals = [round(c1[0], 1) - px, round(c1[1], 1) - py,
                round(c2[0], 1) - px, round(c2[1], 1) - py, ex - px, ey - py]
        d.append("c" + join([number(v) for v in vals]))
        px, py = ex, ey
    d.append("z")
    return "".join(d)


def svg(width, height, comment, d):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">\n'
            f"  <!-- {comment}\n"
            "       Original work for the Nothing example Koi Pond. CC0-1.0.\n"
            "       Written by runtime/examples/koi-pond/tools/artwork.py. -->\n"
            f'  <path fill="#1E1A17" d="{d}"/>\n'
            "</svg>\n").encode()


# ---- writing PNG ----------------------------------------------------------
# One block of dynamic Huffman codes, with code lengths by package-merge and
# matches found by a fixed search. This deflate follows the one written for
# ncf/rfcs/artistic-strokes/tools/artwork/wash.py.

LEN_BASE = (3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59,
            67, 83, 99, 115, 131, 163, 195, 227, 258)
LEN_EXTRA = (0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0)
DIST_BASE = (1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769,
             1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577)
DIST_EXTRA = (0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10,
              11, 11, 12, 12, 13, 13)
ORDER = (16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15)
WINDOW = 32768
CHAIN = 256


def code_of(value, bases):
    k = len(bases) - 1
    while bases[k] > value:
        k -= 1
    return k


LEN_CODE = [0] * 259
for _n in range(3, 259):
    LEN_CODE[_n] = 28 if _n == 258 else min(code_of(_n, LEN_BASE), 27)


def lengths_limited(freqs, limit):
    """Optimal code lengths no longer than limit, by package-merge."""
    leaves = sorted((f, s) for s, f in enumerate(freqs) if f > 0)
    out = [0] * len(freqs)
    if not leaves:
        return out
    if len(leaves) == 1:
        out[leaves[0][1]] = 1
        return out
    items = [(f, (s,)) for f, s in leaves]
    cur = items
    for _ in range(limit - 1):
        packs = [(cur[k][0] + cur[k + 1][0], cur[k][1] + cur[k + 1][1])
                 for k in range(0, len(cur) - 1, 2)]
        merged = []
        a = b = 0
        while a < len(items) or b < len(packs):
            if b >= len(packs) or (a < len(items) and items[a][0] <= packs[b][0]):
                merged.append(items[a])
                a += 1
            else:
                merged.append(packs[b])
                b += 1
        cur = merged
    for _, syms in cur[:2 * len(leaves) - 2]:
        for s in syms:
            out[s] += 1
    return out


def canonical(lengths):
    top = max(lengths)
    count = [0] * (top + 1)
    for n in lengths:
        if n:
            count[n] += 1
    nxt = [0] * (top + 1)
    code = 0
    for bits in range(1, top + 1):
        code = (code + count[bits - 1]) << 1
        nxt[bits] = code
    out = [0] * len(lengths)
    for s, n in enumerate(lengths):
        if n:
            c = nxt[n]
            nxt[n] += 1
            r = 0
            for _ in range(n):
                r = (r << 1) | (c & 1)
                c >>= 1
            out[s] = r
    return out


class Bits:
    def __init__(self):
        self.out = bytearray()
        self.acc = 0
        self.n = 0

    def put(self, value, n):
        self.acc |= value << self.n
        self.n += n
        while self.n >= 8:
            self.out.append(self.acc & 255)
            self.acc >>= 8
            self.n -= 8

    def flush(self):
        if self.n:
            self.out.append(self.acc & 255)
        self.acc = 0
        self.n = 0


def matches(data):
    """Literals and (length, distance) pairs, with one place of lazy matching."""
    n = len(data)
    head = {}
    before = [-1] * n

    def key(i):
        return (data[i] << 16) | (data[i + 1] << 8) | data[i + 2]

    def insert(i):
        if i + 2 < n:
            k = key(i)
            before[i] = head.get(k, -1)
            head[k] = i

    def best(i):
        if i + 2 >= n:
            return None
        top = min(258, n - i)
        length, dist = 2, 0
        j = head.get(key(i), -1)
        tries = CHAIN
        while j >= 0 and i - j <= WINDOW and tries:
            tries -= 1
            if length < top and data[j + length] == data[i + length]:
                k = 3
                while k < top and data[j + k] == data[i + k]:
                    k += 1
                if k > length:
                    length, dist = k, i - j
                    if k == top:
                        break
            j = before[j]
        return (length, dist) if dist else None

    out = []
    i = 0
    waiting = None
    while i < n:
        found = best(i)
        insert(i)
        if waiting is None:
            if found is None:
                out.append(data[i])
            waiting = found
            i += 1
        elif found is not None and found[0] > waiting[0]:
            out.append(data[i - 1])
            waiting = found
            i += 1
        else:
            out.append(waiting)
            end = i - 1 + waiting[0]
            for k in range(i + 1, end):
                insert(k)
            waiting = None
            i = end
    if waiting is not None:
        out.append(waiting)
    return out


def rle(seq):
    out = []
    k = 0
    while k < len(seq):
        v = seq[k]
        run = 1
        while k + run < len(seq) and seq[k + run] == v:
            run += 1
        if v == 0 and run >= 3:
            left = run
            while left >= 11:
                m = min(left, 138)
                out.append((18, m - 11, 7))
                left -= m
            if left >= 3:
                out.append((17, left - 3, 3))
                left = 0
            out.extend([(0, 0, 0)] * left)
        elif v != 0 and run >= 4:
            out.append((v, 0, 0))
            left = run - 1
            while left >= 3:
                m = min(left, 6)
                out.append((16, m - 3, 2))
                left -= m
            out.extend([(v, 0, 0)] * left)
        else:
            out.extend([(v, 0, 0)] * run)
        k += run
    return out


def block(bits, tokens, final):
    lit = [0] * 286
    dist = [0] * 30
    for t in tokens:
        if isinstance(t, int):
            lit[t] += 1
        else:
            lit[257 + LEN_CODE[t[0]]] += 1
            dist[code_of(t[1], DIST_BASE)] += 1
    lit[256] += 1
    ll = lengths_limited(lit, 15)
    dl = lengths_limited(dist, 15)
    if not any(dl):
        dl[0] = dl[1] = 1
    hlit = max(257, max(k for k in range(286) if ll[k]) + 1)
    hdist = max(1, max(k for k in range(30) if dl[k]) + 1)
    seq = rle(ll[:hlit] + dl[:hdist])
    clf = [0] * 19
    for s, _, _ in seq:
        clf[s] += 1
    cl = lengths_limited(clf, 7)
    hclen = 4
    for k in range(19):
        if cl[ORDER[k]]:
            hclen = max(hclen, k + 1)
    bits.put(1 if final else 0, 1)
    bits.put(2, 2)
    bits.put(hlit - 257, 5)
    bits.put(hdist - 1, 5)
    bits.put(hclen - 4, 4)
    for k in range(hclen):
        bits.put(cl[ORDER[k]], 3)
    cc = canonical(cl)
    for s, extra, nb in seq:
        bits.put(cc[s], cl[s])
        if nb:
            bits.put(extra, nb)
    lc, dc = canonical(ll), canonical(dl)
    for t in tokens:
        if isinstance(t, int):
            bits.put(lc[t], ll[t])
        else:
            n, d = t
            c = LEN_CODE[n]
            bits.put(lc[257 + c], ll[257 + c])
            if LEN_EXTRA[c]:
                bits.put(n - LEN_BASE[c], LEN_EXTRA[c])
            c = code_of(d, DIST_BASE)
            bits.put(dc[c], dl[c])
            if DIST_EXTRA[c]:
                bits.put(d - DIST_BASE[c], DIST_EXTRA[c])
    bits.put(lc[256], ll[256])


def deflate(data):
    bits = Bits()
    block(bits, matches(data), True)
    bits.flush()
    return b"\x78\xda" + bytes(bits.out) + struct.pack(">I", zlib.adler32(data))


def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def png(width, height, color, tone):
    """An 8-bit RGBA image in one color whose alpha is tone(i, j) in [0, 1]
    at pixel (i, j). Every row uses the Sub filter."""
    r, g, b = color
    raw = bytearray()
    for j in range(height):
        raw.append(1)
        prev = (0, 0, 0, 0)
        for i in range(width):
            a = int(clamp01(tone(i, j)) * 255.0 + 0.5)
            raw += bytes(((r - prev[0]) & 255, (g - prev[1]) & 255, (b - prev[2]) & 255, (a - prev[3]) & 255))
            prev = (r, g, b, a)
    raw = bytes(raw)
    stream = deflate(raw)
    assert zlib.decompress(stream) == raw
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", stream) + chunk(b"IEND", b"")


def covered(inside, x, y, d, n=4):
    """Coverage of the pixel centered at (x, y): exact away from an edge,
    where the signed distance d says it is, and sampled n by n near one."""
    if d > 1.5:
        return 1.0
    if d < -1.5:
        return 0.0
    hits = 0
    for a in range(n):
        for b in range(n):
            if inside(x - 0.5 + (a + 0.5) / n, y - 0.5 + (b + 0.5) / n):
                hits += 1
    return hits / (n * n)


# ---- the koi --------------------------------------------------------------
# One koi seen from above, swimming toward +x, in a box KW long and KH high.
# The tail fin is at the start of the box and the head at its end, so a
# trim window that travels along a route draws a fish that swims along it.
# The first TAIL_SLICE pixels hold the tail fin and end at the narrowest
# point of the tail stalk. The last HEAD_SLICE pixels hold the head and the
# two pectoral fins and begin at the widest point of the body. The outline
# is flat at both of those places, so where slice="144 272" lets the body
# between them stretch, the outline meets each end without a kink.
#
# The body is laid as one loaded stroke from the head back: nearly opaque at
# the head, with bristle streaks that open toward the tail where the brush
# runs drier, and a little pigment pooled at its edge. The fins are thin
# membrane between rays, so the water shows through them.

KW, KH = 720, 320
KCY = KH / 2.0
TAIL_SLICE, HEAD_SLICE = 144, 272
X_TIP = 12.0                      # the tips of the tail lobes
X_PED = float(TAIL_SLICE)         # the narrowest point of the tail stalk
X_WIDE = float(KW - HEAD_SLICE)   # the widest point of the body
X_NOSE = 704.0
B_PED, B_WIDE = 14.0, 66.0        # half widths of the body at those places
NOSE = 2.2                        # how blunt the head is
TAIL_SPAN, FORK = 100.0, 34.0     # half span of the tail lobes, depth of the fork
PEC_X, PEC_Y = 556.0, 34.0        # the root of each pectoral fin, off the center line
PEC_LEAD, PEC_TRAIL = 100.0, 160.0  # directions of its leading and trailing edges at the root, degrees
PEC_LONG, PEC_SHORT = 110.0, 70.0  # its length along those edges
PEC_BEND = 22.0                   # how far back the fan sweeps toward its tip, degrees


def flat_near_slices(x):
    """0 at the two slices and 1 away from them."""
    return smooth(6.0, 30.0, abs(x - X_PED)) * smooth(6.0, 30.0, abs(x - X_WIDE))


def body_half(x):
    """Half the width of the body at x, before its edge is roughened."""
    if x <= X_PED:
        return B_PED
    if x <= X_WIDE:
        t = dpow((x - X_PED) / (X_WIDE - X_PED), 0.8)
        return B_PED + (B_WIDE - B_PED) * t * t * (3 - 2 * t)
    if x >= X_NOSE:
        return 0.0
    t = (x - X_WIDE) / (X_NOSE - X_WIDE)
    return B_WIDE * dpow(1 - dpow(t, NOSE), 1 / NOSE)


def dryness(x):
    """How dry the brush runs at x: 1 at the tail stalk, 0 from the shoulders."""
    return 1 - smooth(X_PED, X_PED + 250.0, x)


def body_edge(x, side):
    """Where the edge of the body lies at x on the side below (1) or above (-1)."""
    rag = 1.1 + 1.6 * dryness(x)
    rough = rag * (0.7 * fbm1(x / 24.0, 11 + side, 2) + 0.3 * vnoise(x / 5.0, 13 + side))
    return body_half(x) + rough * flat_near_slices(x) * smooth(X_NOSE - 6.0, X_NOSE - 40.0, x)


def tail_half(x):
    """Half the span of the tail fin at x, from the stalk to the lobe tips."""
    t = clamp01((X_PED + 10.0 - x) / (X_PED + 10.0 - X_TIP))
    return B_PED * (1 - t) + TAIL_SPAN * dpow(t, 1.1) + 14.0 * t * (1 - t)


def tail_back(dy):
    """The trailing edge of the tail fin: forked in the middle and rounded
    at the tips of the two lobes."""
    q = clamp01(abs(dy) / TAIL_SPAN)
    back = X_TIP + FORK * (1 - q * q) * (1 - 0.3 * q)
    if q > 0.7:
        r = (q - 0.7) / 0.3
        back += 30.0 * r * r
    return back


def in_body(x, y):
    if x < X_PED or x > X_NOSE:
        return False
    dy = y - KCY
    return abs(dy) <= body_edge(x, 1 if dy > 0 else -1)


def in_tail(x, y):
    dy = y - KCY
    return X_TIP - 2 <= x <= X_PED + 12.0 and abs(dy) <= tail_half(x) and x >= tail_back(dy)


def pec_polar(x, y):
    """Where (x, y) lies in the pectoral fin on its side: the fraction across
    the fan from its leading edge, and the fraction of its length there.
    The fan sweeps back by PEC_BEND degrees toward its tip, as water bends
    a fin, and its outer edge is round."""
    dy = y - KCY
    side = 1.0 if dy > 0 else -1.0
    px, py = x - PEC_X, (dy - side * PEC_Y) * side
    r = math.sqrt(px * px + py * py)
    a = datan2(py, px) * 180.0 / PI
    q0 = r / PEC_LONG
    a -= PEC_BEND * q0 * q0
    f = (a - PEC_LEAD) / (PEC_TRAIL - PEC_LEAD)
    c = clamp01(f)
    reach = PEC_LONG + (PEC_SHORT - PEC_LONG) * c * c
    e = 2 * c - 1
    e2 = e * e
    reach *= math.sqrt(clamp01(1 - 0.55 * e2 * e2 * e2)) * (1 + 0.06 * (1 - e2))
    return f, r / reach, r, side


def in_pec(x, y):
    f, q, r, side = pec_polar(x, y)
    edge = 1.0 + 0.03 * vnoise(f * 11.0, 21 if side > 0 else 22)
    return -0.02 <= f <= 1.0 and q <= edge


def koi_tone(i, j):
    x, y = i + 0.5, j + 0.5
    dy = y - KCY
    side = 1 if dy > 0 else -1
    tone = 0.0
    if X_PED - 1 <= x <= X_NOSE + 1:
        e = body_edge(max(x, X_PED), side)
        d = e - abs(dy)
        cov = covered(in_body, x, y, d * (0.5 if x > X_NOSE - 50 else 1.0))
        if cov > 0:
            dry = dryness(x)
            streak = 0.5 + 0.5 * gnoise(x / 150.0, dy / 2.3, 31) + 0.25 * gnoise(x / 40.0, dy / 1.3, 32)
            light = smooth(0.5 - 0.2 * dry, 0.9 - 0.2 * dry, streak)
            t = 0.96 + 0.04 * smooth(560.0, 660.0, x)
            t -= (0.13 + 0.24 * dry) * light * (1 - 0.6 * smooth(600.0, 680.0, x))
            t += 0.10 * (1 - smooth(1.5, 4.5, d))
            t -= 0.05 * smooth(3.0, 6.0, d) * (1 - smooth(8.0, 14.0, d))
            t += 0.05 * (1 - smooth(2.0, 14.0, abs(dy)))
            gap = smooth(0.82, 0.95, streak) * dry * dry * smooth(X_PED + 4.0, X_PED + 40.0, x)
            t *= 1 - 0.85 * gap
            tone = max(tone, clamp01(t) * cov)
    if x <= X_PED + 14.0:
        d = min(tail_half(x) - abs(dy), x - tail_back(dy))
        cov = covered(in_tail, x, y, d)
        if cov > 0:
            ax, ay = X_PED + 30.0 - x, dy
            a = datan2(ay, ax)
            ray = 0.5 + 0.5 * dcos(a * 30.0 + 0.7 * vnoise(ax / 34.0, 41))
            ray = ray * ray * ray
            back = clamp01((X_PED - x) / (X_PED - X_TIP))
            dry = smooth(0.5, 1.0, back + 0.25 * gnoise(ax / 9.0, a * 28.0, 42))
            t = 0.26 + 0.40 * ray * (1 - 0.7 * dry) + 0.62 * (1 - smooth(0.0, 0.28, back))
            t *= 1 - 0.5 * dry * (0.5 + 0.5 * gnoise(ax / 4.0, a * 60.0, 43))
            t += 0.12 * (1 - smooth(1.0, 4.0, d)) * (1 - dry)
            tone = max(tone, clamp01(t) * cov)
    if X_WIDE <= x <= PEC_X + 30.0 and abs(dy) > PEC_Y - 30.0:
        f, q, r, s = pec_polar(x, y)
        if -0.1 <= f <= 1.1 and q < 1.1:
            reach = r / q if q > 0 else 1.0
            span = (PEC_TRAIL - PEC_LEAD) * PI / 180.0
            d = min((1.0 - q) * reach, f * r * span + 0.5, (1.0 - f) * r * span)
            cov = covered(in_pec, x, y, d)
            if cov > 0:
                ray = 0.5 + 0.5 * dcos(f * TAU * 6.5 + 0.8 * vnoise(q * 3.0, 52))
                ray = ray * ray
                lead = 1 - smooth(0.0, 0.14, f)
                t = 0.24 + 0.30 * ray + 0.60 * lead
                t *= 1 - 0.4 * smooth(0.5, 1.0, q) * (0.6 + 0.4 * gnoise(f * 18.0, q * 5.0, 51))
                t += 0.55 * (1 - smooth(0.05, 0.3, q))
                t += 0.10 * (1 - smooth(0.0, 0.05, 1.0 - q))
                tone = max(tone, clamp01(t) * cov)
    return tone


def back_tone(i, j):
    """The back: a second, darker stroke laid along the spine over the body,
    so the fish rounds off toward its flanks. It fades out behind the head
    and on the tail stalk, and the bristles part along its length."""
    x, y = i + 0.5, j + 0.5
    if x < X_PED + 6.0 or x > X_NOSE - 40.0:
        return 0.0
    dy = y - KCY
    bh = body_half(x)
    q = abs(dy) / bh
    along = smooth(X_PED + 6.0, X_PED + 150.0, x) * (1 - smooth(X_NOSE - 190.0, X_NOSE - 60.0, x))
    band = 1 - smooth(0.10, 0.60 + 0.08 * fbm1(x / 90.0, 61, 2), q)
    streak = 0.5 + 0.5 * gnoise(x / 130.0, dy / 1.8, 62) + 0.2 * gnoise(x / 30.0, dy / 1.1, 63)
    t = 0.70 * band * along
    t *= 1 - 0.6 * smooth(0.5, 0.85, streak)
    return clamp01(t)


def dab(cx, cy, length, height, turn, seed, slits=2):
    """A patch of ink pressed with a loaded brush along the body: strands
    side by side across its height, each running along its length with its
    own ragged ends, and a few slits of paper that open toward its back end.
    Closed outlines in the koi's box, each a list of points."""
    k_n = max(4, int(height / 4.5))
    lines = [-height / 2]
    for k in range(1, k_n):
        lines.append(-height / 2 + height * (k + 0.35 * (h01(k, seed, 1) - 0.5)) / k_n)
    lines.append(height / 2)
    slit = set()
    for m in range(slits):
        slit.add(1 + int(h01(m, seed, 2) * (k_n - 1)))
    c, s = dcos(turn), dsin(turn)

    def lens(t):
        q = clamp01(abs(2 * t / height))
        return 0.5 * length * dpow(1 - dpow(q, 2.6), 1 / 2.6)

    shapes = []
    for k in range(k_n):
        top, bot = lines[k], lines[k + 1]
        mid = (top + bot) / 2
        reach = lens(mid)
        if reach < 3:
            continue
        s1 = reach * (1 - 0.10 * h01(k, seed, 3)) + 2.0 * (h01(k, seed, 4) - 0.5)
        s0 = -reach * (1 - 0.06 * h01(k, seed, 5))
        n = 14
        upper, lower = [], []
        for i in range(n + 1):
            u = s0 + (s1 - s0) * i / n
            open_top = (k in slit) * 1.6 * smooth(s0 + 0.3 * (s1 - s0), s1, u)
            open_bot = ((k + 1) in slit) * 1.6 * smooth(s0 + 0.3 * (s1 - s0), s1, u)
            wob = 0.6 * vnoise(u / 9.0 + k * 3.1, seed + 9)
            # The strand closes to a point at its two ends.
            v = (u - s0) / (s1 - s0)
            pinch = math.sqrt(clamp01(1 - (2 * v - 1) * (2 * v - 1) * (2 * v - 1) * (2 * v - 1)))
            half = (bot - top) / 2 + 0.7
            t_up = mid - (half - open_top) * pinch + wob
            t_lo = mid + (half - open_bot) * pinch + wob
            upper.append((u, t_up))
            lower.append((u, t_lo))
        outline = upper + lower[::-1]
        shapes.append([(cx + u * c - t * s, cy + u * s + t * c) for u, t in outline])
    return shapes


def inside_body(shapes, inset=3.5):
    """The outlines pulled in where they would leave the body."""
    out = []
    for pts in shapes:
        q = []
        for x, y in pts:
            x = min(max(x, X_PED + 4.0), X_NOSE - 6.0)
            lim = body_half(x) - inset
            dy = y - KCY
            if abs(dy) > lim:
                dy = lim if dy > 0 else -lim
            q.append((x, KCY + dy))
        out.append(q)
    return out


def eye(cx, cy, r):
    return [(cx + r * 1.2 * dcos(TAU * k / 12), cy + r * dsin(TAU * k / 12)) for k in range(12)]


def koi_spots(patches, comment):
    d = "".join(closed_curve(p) for p in patches)
    return svg(KW, KH, comment, d)


def spots_a():
    patches = (inside_body(dab(356.0, KCY - 14.0, 128.0, 86.0, 0.10, 101, 3))
               + inside_body(dab(212.0, KCY + 9.0, 64.0, 30.0, -0.12, 102, 1))
               + inside_body(dab(522.0, KCY - 36.0, 66.0, 38.0, 0.22, 103, 2))
               + inside_body(dab(606.0, KCY + 29.0, 30.0, 16.0, -0.15, 104, 1))
               + [eye(654.0, KCY - 35.0, 5.2), eye(654.0, KCY + 35.0, 5.2)])
    return koi_spots(patches, "The ink of the larger koi: patches on its back and its eyes, in the box of koi.png.")


def spots_b():
    patches = (inside_body(dab(300.0, KCY + 20.0, 92.0, 50.0, -0.14, 201, 2))
               + inside_body(dab(486.0, KCY - 30.0, 40.0, 24.0, 0.25, 202, 1))
               + [eye(654.0, KCY - 35.0, 5.2), eye(654.0, KCY + 35.0, 5.2)])
    return koi_spots(patches, "The ink of the smaller koi: two patches and its eyes, in the box of koi.png.")


# ---- the pond -------------------------------------------------------------
# Water is laid in broad strokes of diluted ink, so a wash is a band along
# +x: the brush lands at the start, the wash spreads evenly through the
# middle with soft edges, and it runs dry toward the end.

WASH_W, WASH_H = 1024, 224
WASH_MID = WASH_H / 2.0


def wash_tone(i, j):
    x, y = i + 0.5, j + 0.5
    u = x / WASH_W
    # The band: its center wanders a little, and its half width swells where
    # the brush lands and narrows as it runs dry.
    cy = WASH_MID + 4.0 * fbm1(x / 300.0 + 2.0, 301, 2)
    half = (WASH_H / 2 - 16.0) * (1 + 0.05 * (1 - smooth(0.0, 0.12, u)) - 0.10 * smooth(0.6, 1.0, u))
    half += 5.0 * fbm1(x / 120.0, 302, 2)
    dy = y - cy
    side = 1 if dy > 0 else -1
    # Each edge blooms outward where the wet wash spread into wet paper.
    bloom = 7.0 + 5.0 * fbm1(x / 60.0 + 9.0 * side, 303 + side, 3)
    edge = half + 3.0 * fbm1(x / 25.0, 305 + side, 2)
    d = edge - abs(dy)
    # The head: a round, wet landing.
    head = x - (10.0 + 24.0 * (1 - math.sqrt(clamp01(1 - (dy / half) * (dy / half)))) + 3.0 * vnoise(y / 14.0, 306))
    d = min(d, head)
    if d < -bloom:
        return 0.0
    soft = smooth(-bloom, bloom * 0.6, d)
    # Even diluted tone, a little heavier where it lands, uneven in broad
    # patches and settled in the grain of the paper.
    t = 0.50 + 0.16 * (1 - smooth(0.0, 0.16, u))
    t *= 1 + 0.16 * gnoise(x / 150.0, y / 70.0, 311) + 0.08 * gnoise(x / 45.0, y / 30.0, 312)
    t *= 1 + 0.10 * gnoise(x / 3.0, y / 3.0, 313) + 0.06 * gnoise(x / 1.4, y / 1.6, 314)
    # Faint streaks where the bristles parted.
    t *= 1 - 0.10 * smooth(0.2, 0.9, gnoise(x / 110.0, y / 2.6, 315))
    # Pigment gathers just inside the lower edge, where the wash dried last.
    if side > 0:
        t += 0.16 * smooth(-2.0, 2.0, d) * (1 - smooth(2.0, 12.0, d)) * (0.6 + 0.4 * fbm1(x / 80.0, 316, 2))
    # The brush runs dry: strands of tone that skip over the tooth of the paper.
    dry = smooth(0.62, 1.0, u + 0.06 * gnoise(x / 90.0, y / 20.0, 317))
    if dry > 0:
        tooth = 0.5 + 0.5 * gnoise(x / 9.0, y / 2.2, 318) + 0.25 * gnoise(x / 3.5, y / 1.2, 319)
        streak = 0.5 + 0.5 * gnoise(x / 160.0, y / 3.0, 320)
        keep = smooth(dry * 0.9, dry * 0.9 + 0.25, 0.65 * tooth + 0.5 * streak)
        t *= (1 - dry) + dry * keep * 0.9
    t *= 1 - smooth(WASH_W - 60.0, WASH_W - 8.0, x)
    return clamp01(t) * soft


# A lily pad is one lap of a stroke round a circle whose radius is half the
# stroke width, so the box is the pad in polar form: x goes round the pad
# from one side of its notch to the other, the top edge is the rim and the
# bottom edge is the center. Lines of constant x are radial veins.

PAD_W, PAD_H = 1024, 128


def pad_tone(i, j):
    x, y = i + 0.5, j + 0.5
    u, v = x / PAD_W, y / PAD_H
    # The rim wanders in and out a little.
    rim = 5.0 + 3.5 * fbm1(u * 14.0, 401, 3)
    d = y - rim
    if d < -1.5:
        return 0.0
    cov = clamp01(d + 0.5)
    # A thin, uneven tone, deeper in broad patches and settled in the grain.
    t = 0.60
    t *= 1 + 0.20 * gnoise(u * 7.0, v * 1.6, 402) + 0.08 * gnoise(u * 40.0, v * 6.0, 403)
    t *= 1 + 0.08 * gnoise(x / 2.5, y / 2.5, 404)
    # Pigment pooled at the rim, and a lighter band just within it.
    t += 0.36 * (1 - smooth(0.0, 7.0, d))
    t -= 0.10 * smooth(7.0, 11.0, d) * (1 - smooth(16.0, 28.0, d))
    # The pad dips toward its center, where the tone runs deeper.
    t += 0.12 * smooth(0.45, 1.0, v)
    # Veins: lighter lines that radiate from the center, bend a little on
    # their way to the rim and fade there. Each is as strong as its own.
    n = 19.0
    w = u * n + 0.22 * v * v + 0.10 * fbm1(v * 2.5 + u * 5.0, 405, 2)
    k = floor(w)
    f = w - k
    vein = (1 - smooth(0.0, 0.06, abs(f - 0.5))) * (0.45 + 0.55 * h01(k, 407))
    t -= 0.42 * vein * smooth(0.10, 0.35, v) * (1 - smooth(0.88, 0.97, v))
    # A darker eye where the stem meets the pad.
    t += 0.25 * smooth(0.9, 0.98, v)
    # Where the brush landed the notch's edge is wet; where it lifted, dry.
    t += 0.20 * (1 - smooth(0.0, 0.03, u))
    t *= 1 - 0.35 * smooth(0.95, 1.0, u) * (0.5 + 0.5 * gnoise(x / 3.0, y / 8.0, 406))
    return clamp01(t) * cov


# A reed blade is laid with a pointed brush whose width the stroke's profile
# sets, so this band has no taper of its own: K strands of ink side by side,
# closed up where the brush is wet, parting into fine slits along its
# length, and breaking up over the tooth of the paper toward its end, where
# the profile draws it to a point and the dry strands flick out.

REED_W, REED_H = 1000, 100
REED_K = 11


def reed_lines():
    out = [8.0]
    for k in range(1, REED_K):
        out.append(8.0 + (REED_H - 16.0) * (k + 0.4 * (h01(k, 501) - 0.5)) / REED_K)
    out.append(REED_H - 8.0)
    return out


REED_LINES = reed_lines()


def reed_gap(k, x):
    """The slit between strands k - 1 and k: negative where they overlap."""
    if k == 0 or k == REED_K:
        return 0.0
    open_ = h01(k, 502) < 0.45
    g = -1.2
    if open_:
        g += 2.6 * smooth(0.2, 0.6, 0.5 + 0.5 * vnoise(x / 140.0 + 7.0 * k, 503))
    g += 1.8 * smooth(REED_W * 0.7, REED_W, x) * h01(k, 504)
    return g


def reed_strand(k):
    """Pieces of strand k: runs of x and its top and bottom edges there.
    Toward the end of the band the strand skips over the tooth of the paper
    in long streaks, and it stops at its own length."""
    end = REED_W - 6.0 - 150.0 * h01(k, 505) * h01(k, 506)
    start = 6.0 + 6.0 * h01(k, 507)

    def top(x):
        return REED_LINES[k] + reed_gap(k, x) / 2 + 0.5 * vnoise(x / 60.0 + k, 508)

    def bottom(x):
        return REED_LINES[k + 1] - reed_gap(k + 1, x) / 2 + 0.5 * vnoise(x / 60.0 + k + 1, 508)

    def keep(x):
        dry = smooth(REED_W * 0.55, REED_W, x)
        if dry <= 0:
            return True
        tooth = 0.5 + 0.5 * vnoise(x / 34.0 + 5.3 * k, 509)
        return tooth < 1.06 - 0.55 * dry

    runs = []
    x0 = None
    x = start
    while x <= end:
        if keep(x):
            if x0 is None:
                x0 = x
        elif x0 is not None:
            if x - x0 > 24.0:
                runs.append((x0, x))
            x0 = None
        x += 2.0
    if x0 is not None and end - x0 > 24.0:
        runs.append((x0, end))
    return runs, top, bottom


def strand_outline(x0, x1, top, bottom, taper=6.0, n_min=6):
    """A closed outline of a strand from x0 to x1: its top edge forward and
    its bottom edge back. It is drawn to a point over `taper` units at each
    end, and longer where it runs dry toward the end of its box."""
    n = max(n_min, int((x1 - x0) / 14.0))
    up, lo = [], []
    for i in range(n + 1):
        x = x0 + (x1 - x0) * i / n
        a = clamp01((x - x0) / taper)
        b = clamp01((x1 - x) / (taper * 3.0))
        pinch = math.sqrt(a) * b * (2 - b)
        t, bt = top(x), bottom(x)
        m = (t + bt) / 2
        h = (bt - t) / 2 * pinch
        up.append((x, m - h))
        lo.append((x, m + h))
    return up + lo[::-1]


def reed():
    shapes = []
    for k in range(REED_K):
        runs, top, bottom = reed_strand(k)
        for x0, x1 in runs:
            shapes.append(strand_outline(x0, x1, top, bottom, 6.0 + 22.0 * smooth(REED_W * 0.5, REED_W, x1)))
    for pts in shapes:
        for x, y in pts:
            assert 0 <= x <= REED_W and 0 <= y <= REED_H, "the ink left its box"
    d = "".join(closed_curve(p) for p in shapes)
    return svg(REED_W, REED_H, "A band of ink strands with no taper of its own, for a stroke whose profile shapes a reed blade.", d)


# A ripple ring is drawn with a fine brush pen: it lands as a small bead,
# runs on as a thin line that swells and thins a little, and toward its end
# it parts into a few hairs that run dry. A trim of a little over one lap
# lays that dry end over the bead.

RIP_W, RIP_H = 1200, 40
RIP_MID = RIP_H / 2.0


def ripple():
    """The line is one main strand with two finer ones tucked under it. It
    lands as a bead, swells and thins as the pen turns, lifts twice for a
    moment, and from halfway on the three part into hairs that skip and
    run dry."""
    shapes = []
    for k in range(3):
        main = k == 1
        off1 = (k - 1) * 7.0
        start = 3.0 if main else 30.0 + 40.0 * h01(k, 602)
        end = RIP_W - 3.0 - (60.0 if main else 200.0 * h01(k, 603))

        def center(x, k=k, off1=off1):
            v = smooth(RIP_W * 0.5, RIP_W, x)
            return RIP_MID + (k - 1) * 2.0 + (off1 - (k - 1) * 2.0) * v + 1.2 * vnoise(x / 130.0 + 3.0 * k, 604)

        def half(x, main=main, k=k):
            u = x / RIP_W
            if main:
                w = 4.4 + 1.5 * dsin(u * 7.0 + 0.4) + 0.9 * dsin(u * 19.0 + 1.3) + 0.6 * vnoise(x / 50.0, 605)
                w += 6.0 * (1 - smooth(0.0, 0.05, u))
            else:
                w = 1.9 + 0.5 * vnoise(x / 60.0 + 5.0 * k, 605)
            return max(0.0, w * (1 - 0.45 * smooth(0.45, 1.0, u)))

        def keep(x, k=k, main=main):
            u = x / RIP_W
            if main and (0.34 < u < 0.355 or 0.47 < u < 0.48):
                return False
            dry = smooth(0.5, 1.0, u)
            if dry <= 0:
                return True
            tooth = 0.5 + 0.5 * vnoise(x / 26.0 + 4.1 * k, 606)
            return tooth < 1.1 - 0.62 * dry

        x0 = None
        x = start
        runs = []
        while x <= end:
            if keep(x):
                if x0 is None:
                    x0 = x
            elif x0 is not None:
                if x - x0 > 16.0:
                    runs.append((x0, x))
                x0 = None
            x += 2.0
        if x0 is not None and end - x0 > 16.0:
            runs.append((x0, end))
        for a0, b0 in runs:
            shapes.append(strand_outline(a0, b0, lambda q: center(q) - half(q), lambda q: center(q) + half(q),
                                         5.0 + 16.0 * smooth(RIP_W * 0.4, RIP_W, b0)))
    for pts in shapes:
        for x, y in pts:
            assert 0 <= x <= RIP_W and 0 <= y <= RIP_H, "the ink left its box"
    d = "".join(closed_curve(p) for p in shapes)
    return svg(RIP_W, RIP_H, "A brush-pen line that lands as a bead, swells and thins, and parts into dry hairs, for a ripple ring.", d)


# The paper: a warm tone that settles unevenly into the sheet and gathers
# toward its edges. It is painted under everything as an image, scaled up,
# so only its broad mottling matters.

PAPER_W, PAPER_H = 384, 216


def paper_tone(i, j):
    x, y = (i + 0.5) / PAPER_W, (j + 0.5) / PAPER_H
    dx, dy = (x - 0.5) * 1.78, y - 0.5
    r = math.sqrt(dx * dx + dy * dy)
    t = 0.16 * smooth(0.35, 1.05, r)
    t += 0.05 * (0.5 + 0.5 * gnoise(x * 7.0, y * 4.0, 701)) + 0.03 * (0.5 + 0.5 * gnoise(x * 19.0, y * 11.0, 702))
    return t


# ---- main -----------------------------------------------------------------

FILES = {
    "koi.png": lambda: png(KW, KH, (214, 72, 44), koi_tone),
    "koi-back.png": lambda: png(KW, KH, (150, 40, 26), back_tone),
    "koi-spots-a.svg": spots_a,
    "koi-spots-b.svg": spots_b,
    "wash.png": lambda: png(WASH_W, WASH_H, (96, 140, 132), wash_tone),
    "lily-pad.png": lambda: png(PAD_W, PAD_H, (78, 122, 92), pad_tone),
    "reed.svg": reed,
    "ripple.svg": ripple,
    "paper.png": lambda: png(PAPER_W, PAPER_H, (120, 88, 52), paper_tone),
}


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in FILES:
        sys.stderr.write("usage: artwork.py NAME\nnames: " + " ".join(FILES) + "\n")
        sys.exit(2)
    sys.stdout.buffer.write(FILES[sys.argv[1]]())


if __name__ == "__main__":
    main()
