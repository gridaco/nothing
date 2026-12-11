#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/wash.nothing to stdout.

    python3 -I wash.py > ../../../../examples/brush-strokes/assets/wash.png

One stroke of a broad brush loaded with diluted ink, along +x in a box W
long and H high. The brush lands at the left in a wet, dense head, the wash
thins to an even middle tone, and toward the right the bristles run dry one
clump at a time, so the tail breaks into streaks of partial tone that skip
on the tooth of the paper.

The picture is a tone from 0 to 1 at each pixel: how much pigment lies
there. Where the wash is wet, pigment drifts to its edges as it dries and
pools in a dark rim that fades inward, with a pale band just within it.
The lower edge pools more than the upper. In the body the
pigment settles into the grain of the paper in small clusters of specks,
and faint streaks run along x where the bristles parted. Each bristle runs
dry at its own place along the stroke, set by the clump it belongs to, and
past that place it leaves ink only where the paper's tooth catches it. The
detail runs mostly along x, so it still reads as brushed where the stroke
bends.

The tone is stored as the alpha of an 8-bit RGBA image whose colour is one
sepia throughout, so the file shows the wash when it is viewed as a
picture. A brush reads only the alpha. The ink keeps a clear margin of at
least five pixels inside the box.

Standard library only. No clock and no `random`: a fixed seed feeds an
integer hash, and the arithmetic keeps to + - * /, square roots and floor.
Every row uses the Sub filter, and the rows are compressed by the deflate
below rather than by zlib, whose output may change between versions: one
block of dynamic Huffman codes, with code lengths by package-merge and
matches found by a fixed search. So the output is the same bytes on every
run. Original work for this example, dedicated to the public domain under
CC0-1.0.
"""

import math
import struct
import sys
import zlib

W, H = 832, 128
MID = H / 2.0
SEED = 23
COLOR = (122, 80, 48)


# ---- noise ----------------------------------------------------------------

def ihash(a, b, c):
    h = (a * 0x9E3779B1 + b * 0x85EBCA77 + (c + SEED) * 0xC2B2AE3D) & 0xFFFFFFFF
    h ^= h >> 15
    h = (h * 0x2C1B3C6D) & 0xFFFFFFFF
    h ^= h >> 12
    h = (h * 0x297A2D39) & 0xFFFFFFFF
    h ^= h >> 15
    return h


def hash01(a, b, c=0):
    return ihash(a, b, c) / 4294967296.0


def fade(t):
    return t * t * t * (t * (t * 6 - 15) + 10)


def smooth(a, b, x):
    if x <= a:
        return 0.0
    if x >= b:
        return 1.0
    t = (x - a) / (b - a)
    return t * t * (3 - 2 * t)


def clamp01(v):
    return 0.0 if v < 0 else (1.0 if v > 1 else v)


def noise1(p, seed):
    i = math.floor(p)
    t = fade(p - i)
    a, b = hash01(i, seed, 1) - 0.5, hash01(i + 1, seed, 1) - 0.5
    return 2 * (a + (b - a) * t)


GRAD = ((1.0, 0.0), (0.8, 0.6), (0.6, 0.8), (0.0, 1.0), (-0.6, 0.8), (-0.8, 0.6),
        (-1.0, 0.0), (-0.8, -0.6), (-0.6, -0.8), (0.0, -1.0), (0.6, -0.8), (0.8, -0.6))


def gnoise(x, y, seed):
    i, j = math.floor(x), math.floor(y)
    fx, fy = x - i, y - j
    g = GRAD[ihash(i, j, seed) % 12]
    n00 = g[0] * fx + g[1] * fy
    g = GRAD[ihash(i + 1, j, seed) % 12]
    n10 = g[0] * (fx - 1) + g[1] * fy
    g = GRAD[ihash(i, j + 1, seed) % 12]
    n01 = g[0] * fx + g[1] * (fy - 1)
    g = GRAD[ihash(i + 1, j + 1, seed) % 12]
    n11 = g[0] * (fx - 1) + g[1] * (fy - 1)
    u, v = fade(fx), fade(fy)
    a = n00 + (n10 - n00) * u
    b = n01 + (n11 - n01) * u
    return 1.4 * (a + (b - a) * v)


def rot(x, y):
    """The plane turned by the 3-4-5 angle, so lattice noise has no axis."""
    return 0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y


def curve(knots, t):
    """A smooth curve through (t, value) knots."""
    pts = knots
    for i in range(len(pts) - 1):
        if t <= pts[i + 1][0] or i == len(pts) - 2:
            (x0, y0), (x1, y1) = pts[i], pts[i + 1]
            xa, ya = pts[i - 1] if i > 0 else (2 * x0 - x1, 2 * y0 - y1)
            xb, yb = pts[i + 2] if i + 2 < len(pts) else (2 * x1 - x0, 2 * y1 - y0)
            h = x1 - x0
            m0 = (y1 - ya) / (x1 - xa) * h
            m1 = (yb - y0) / (xb - x0) * h
            u = clamp01((t - x0) / h)
            u2, u3 = u * u, u * u * u
            return (2 * u3 - 3 * u2 + 1) * y0 + (u3 - 2 * u2 + u) * m0 + (-2 * u3 + 3 * u2) * y1 + (u3 - u2) * m1
    return pts[-1][1]


def smin(a, b, k):
    h = clamp01(0.5 + 0.5 * (b - a) / k)
    return b + (a - b) * h - k * h * (1.0 - h)


# ---- the wash -------------------------------------------------------------

# Tone of the wash along the stroke, as a share of the length.
TONE = [(0.0, 0.93), (0.04, 0.91), (0.09, 0.76), (0.15, 0.55), (0.21, 0.47),
        (0.40, 0.45), (0.62, 0.45), (0.80, 0.50), (1.0, 0.48)]
X0 = 4.0            # where the head starts
CAP = 30.0          # length of the rounded head
SLANT = 7.0         # the head's lower side starts this much later
HW = 56.0           # half width of the wash
ROUND = 5.0         # corners of the footprint round off over this
RIM_W, POOL_W = 3.0, 12.0
A_RIM, A_POOL, A_HALO = 0.34, 0.09, 0.05
RAMP = 100.0        # a bristle runs dry over this length
# Where the bristles run dry, as shares of the length: the middle one, how
# much earlier the earliest and later the latest, and how much earlier the
# edges of the brush.
DRY_MID, DRY_EARLY, DRY_LATE, DRY_EDGE, DRY_FLICKER = 0.84, 0.14, 0.09, 0.05, 0.016
TOOTH = 0.9         # how far the paper's tooth moves the place a bristle skips


def clumps_raw(q):
    return (0.50 * noise1(q * 3.5 + 11.0, 60) + 0.30 * noise1(q * 9.0 + 3.0, 61)
            + 0.22 * noise1(q * 23.0 + 7.0, 62) + 0.12 * noise1(q * 55.0, 63))


def clump_range():
    vals = sorted(clumps_raw(-1.1 + k / 500.0) for k in range(1101))
    return vals[0], vals[len(vals) // 2], vals[-1]


C_LOW, C_MID, C_HIGH = clump_range()


def clumps(q):
    """How long the bristles at q across the brush hold ink, from -1 for the
    first to run dry to 1 for the last, 0 for the middle one."""
    c = clumps_raw(q)
    if c >= C_MID:
        return (c - C_MID) / (C_HIGH - C_MID)
    return (c - C_MID) / (C_MID - C_LOW)


def column(x):
    u = x / W
    cy = MID + 1.6 * noise1(x / 260.0 + 3.1, 40)
    hw = (HW + 2.0 * (1.0 - smooth(0.0, 0.14, u)) - 4.0 * smooth(0.5, 1.0, u)
          + 1.6 * noise1(x / 210.0 + 1.3, 41))
    et = 1.1 * noise1(x / 70.0, 42) + 0.5 * noise1(x / 23.0, 43) + 0.25 * noise1(x / 7.0, 44)
    eb = 1.1 * noise1(x / 70.0, 45) + 0.5 * noise1(x / 23.0, 46) + 0.25 * noise1(x / 7.0, 47)
    drift = 0.02 * noise1(x / 160.0 + 2.0, 48)
    return u, cy, hw, cy - hw + et, cy + hw + eb, drift


def cap_x(q):
    s = q if q > -1 else -1.0
    s = s if s < 1 else 1.0
    e = math.sqrt(1.0 - s * s)
    f = math.sqrt(math.sqrt(1.0 - s * s * s * s))
    return X0 + CAP - CAP * (0.45 * e + 0.55 * f) + SLANT * (s + 1.0) * 0.5 + 0.8 * noise1(q * 6.0, 49)


def tone(x, y, col):
    u, cy, hw, top, bot, drift = col
    q = (y - cy) / hw
    d_top, d_bot = y - top, bot - y
    d = smin(d_top, d_bot, ROUND)
    if x < X0 + CAP + SLANT + 12:
        xb = cap_x(q)
        slope = (cap_x(q + 0.25 / hw) - xb) * 4.0
        dc = (x - xb) / math.sqrt(1.0 + slope * slope)
        d = smin(d, dc, ROUND)
    cover = clamp01(d + 0.5)
    if cover <= 0:
        return 0.0
    if d < 0:
        d = 0.0
    qq = q + drift
    cl = clumps(qq)
    reach = DRY_LATE * cl if cl > 0 else DRY_EARLY * cl
    load = (W * (DRY_MID + reach - DRY_EDGE * q * q * q * q + DRY_FLICKER * gnoise(x / 70.0, qq * 14.0, 64))
            - x) / RAMP
    wet = clamp01((load - 0.3) / 1.5)
    base = curve(TONE, u)
    rim = 1.0 - d / RIM_W
    rim = rim * rim if rim > 0 else 0.0
    pool = 1.0 - d / POOL_W
    pool = pool * pool if pool > 0 else 0.0
    bottom = d_bot < d_top
    side = 1.25 if bottom else 0.85
    rimvar = 1.0 + 0.4 * noise1(x / 45.0 + (7.0 if bottom else 0.0), 50)
    halo = smooth(RIM_W, RIM_W + 3.0, d) * (1.0 - smooth(RIM_W + 4.0, RIM_W + 12.0, d))
    edge = wet * side * (A_RIM * rim * rimvar + A_POOL * pool - A_HALO * halo)
    rx, ry = rot(x / 30.0 + 9.0, y / 16.0)
    th = 0.42 - 0.3 * smooth(-0.3, 0.5, gnoise(rx, ry, 57))
    rx, ry = rot(x / 1.9, y / 2.4)
    gran = smooth(th, th + 0.45, gnoise(rx, ry, 51))
    rx, ry = rot(x / 6.0 + 5.0, y / 7.0)
    gran += 0.35 * gnoise(rx, ry, 52)
    rx, ry = rot(x / 34.0, y / 20.0)
    blot = 0.10 * gnoise(rx, ry, 53) + 0.07 * gnoise(x / 110.0, y / 50.0, 54)
    pulse = 0.07 * noise1(x / 85.0, 55) + 0.04 * noise1(x / 31.0, 56)
    settle = 0.08 * smooth(0.1, 1.0, q) - 0.06 * (1.0 - q * q)
    ag = 0.05 + 0.11 * smooth(0.05, 0.22, u)
    striae = ((0.08 * cl + 0.06 * gnoise(x / 120.0, y / 2.2, 58) + 0.02 * gnoise(x / 45.0, y / 1.3, 59))
              * (0.35 + 0.65 * smooth(0.04, 0.2, u)))
    t = base * (1.0 + ag * gran + blot + pulse + settle + striae) + edge
    if load < 2.0:
        tooth = (0.55 * gnoise(x / 5.0, y / 1.7, 65) + 0.30 * gnoise(x / 11.0, y / 2.9, 66)
                 + 0.15 * gnoise(x / 2.2, y / 1.1, 67))
        t *= (smooth(-0.15, 0.15, load + TOOTH * tooth) * (0.62 + 0.38 * clamp01(load))
              * (1.0 + 0.25 * cl * (1.0 - wet)))
    return clamp01(t) * cover


def alpha_rows():
    cols = [column(i + 0.5) for i in range(W)]
    return [bytearray(int(tone(i + 0.5, j + 0.5, cols[i]) * 255.0 + 0.5) for i in range(W))
            for j in range(H)]


# ---- deflate --------------------------------------------------------------

LEN_BASE = (3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59,
            67, 83, 99, 115, 131, 163, 195, 227, 258)
LEN_EXTRA = (0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0)
DIST_BASE = (1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769,
             1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577)
DIST_EXTRA = (0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10,
              11, 11, 12, 12, 13, 13)
ORDER = (16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15)
WINDOW = 32768      # farthest a match may reach back
CHAIN = 512         # most earlier places tried for each match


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
    """Codes for the lengths, bit-reversed for writing least bit first."""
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
    """Literals and (length, distance) pairs. Earlier places that begin with
    the same three bytes are kept in a chain, nearest first, and the first
    CHAIN of them within the window are tried. A longer match wins and the
    nearer keeps a tie. A match waits one place: if the next place has a
    longer one, a literal is written and the later match is taken instead."""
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
    """A zlib stream of one dynamic Huffman block."""
    bits = Bits()
    block(bits, matches(data), True)
    bits.flush()
    return b"\x78\xda" + bytes(bits.out) + struct.pack(">I", zlib.adler32(data))


# ---- png ------------------------------------------------------------------

def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def png(alpha):
    r, g, b = COLOR
    raw = bytearray()
    for row in alpha:
        raw.append(1)              # Sub
        prev = (0, 0, 0, 0)
        for a in row:
            raw += bytes(((r - prev[0]) & 255, (g - prev[1]) & 255, (b - prev[2]) & 255, (a - prev[3]) & 255))
            prev = (r, g, b, a)
    raw = bytes(raw)
    stream = deflate(raw)
    assert zlib.decompress(stream) == raw
    head = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", stream) + chunk(b"IEND", b"")


def main():
    sys.stdout.buffer.write(png(alpha_rows()))


if __name__ == "__main__":
    main()
