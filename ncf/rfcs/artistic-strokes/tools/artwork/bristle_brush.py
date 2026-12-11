#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/curl.nothing to stdout.

    python3 -I bristle_brush.py > ../../../../examples/brush-strokes/assets/bristle-brush.svg

One stroke of a broad, flat bristle brush, drawn along +x in a box W long
and H high. It is set down full and wet on a blunt, slanted start, runs in
streaks with fine gaps that open and close between the bristles, grows
drier along its length and stops blunt and solid at the end of the box.

The ink is one path: an outline, and one hole for each gap. The holes run
the other way round, so the nonzero rule cuts them out and no two parts of
the file overlap.

Standard library only. The seed is fixed, so the output is the same bytes on
every run. Original work for this example, dedicated to the public domain
(CC0-1.0).
"""
import math

W, H = 2000.0, 100.0    # the artwork box: length along +x, height across
SEED = 7
EDGE_PITCH = 9.0        # distance between samples along the two edges
GAP_PITCH = 24.0        # distance between samples along a gap
LANES = 16              # lines between bristles where a gap may open; the outer two hug the edges


# ---------------------------------------------------------------- noise

def lattice(i, salt):
    """A fixed pseudo-random number in [-1, 1) for a lattice point."""
    x = (i * 0x9E3779B1 + salt * 0x85EBCA77 + SEED * 0xC2B2AE35) & 0xFFFFFFFF
    x ^= x >> 16
    x = (x * 0x7FEB352D) & 0xFFFFFFFF
    x ^= x >> 15
    x = (x * 0x846CA68B) & 0xFFFFFFFF
    x ^= x >> 16
    return x / 2147483648.0 - 1.0


def noise(x, wavelength, salt):
    """Smooth gradient noise within [-1, 1], zero on average."""
    u = x / wavelength + 64 * lattice(salt, 977)
    i = math.floor(u)
    f = u - i
    s = f * f * f * (f * (f * 6 - 15) + 10)
    a = lattice(i, salt) * f
    b = lattice(i + 1, salt) * (f - 1)
    return 2 * (a + (b - a) * s)


def smoothstep(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


# ------------------------------------------------------------ the edges

def dry(x):
    """How dry the brush runs: 0 at the wet start, 1 near the end."""
    return smoothstep(0.4 * W, 0.95 * W, x)


def middle(x):
    return H / 2 + 1.6 * noise(x, 760, 1)


def reach(x):
    """Half the height of the mark. It is a little fuller at the wet start."""
    return 39.6 + 2.0 * noise(x, 900, 2) + 3.0 * (1 - smoothstep(90, 620, x))


def steps(x, salt):
    """Small sudden shifts of an edge, where a bristle joins it or leaves it."""
    v = 2.4 * noise(x, 460, salt)
    whole = math.floor(v)
    return (whole + smoothstep(0.4, 0.6, v - whole)) / 2.4


def rough(x, salt):
    """The unevenness of one edge. It grows as the brush dries."""
    wave = 2.8 * noise(x, 330, salt) + 1.4 * noise(x, 118, salt + 1) + 0.6 * noise(x, 43, salt + 2)
    return (wave + 3.2 * steps(x, salt + 3)) * (0.75 + 0.6 * dry(x))


def top(x):
    return middle(x) - reach(x) + rough(x, 10)


def bottom(x):
    return middle(x) + reach(x) + rough(x, 20)


# ------------------------------------------------------------- the ends

START_MARGIN, START_DEPTH, START_SLANT = 4.0, 30.0, 26.0   # the bottom corner lands later than the top
STOP_MARGIN, STOP_DEPTH = 0.8, 26.0


def blunt(count, power):
    """Round a blunt end from its top corner to its bottom corner, corners
    left out. Each entry is (across, depth): `across` runs 0 to 1 over the
    height, `depth` is 1 at the corners and 0 on the flat of the end."""
    out = []
    for k in range(1, 2 * count):
        phi = math.pi / 2 * k / count
        u = abs(math.cos(phi)) ** (2 / power)
        out.append(((1 - u) / 2 if k <= count else (1 + u) / 2, 1 - math.sin(phi) ** (2 / power)))
    return out


def lumps(across, size, salt):
    """The uneven line the bristle tips leave across an end."""
    return size * (noise(across * H, 31, salt) + 0.9 * noise(across * H, 10.5, salt + 1))


# ------------------------------------------------------------- the gaps

def lane_share(i, x):
    """Where lane i runs, as a share of the way from the top edge to the bottom."""
    if i == 0:
        still = 0.026
    elif i == LANES - 1:
        still = 0.974
    else:
        still = 0.06 + 0.88 * (i - 0.5 + 0.3 * lattice(i, 30)) / (LANES - 2)
    return still + 0.006 * noise(x, 640, 40 + i)


def lane_y(i, x):
    return top(x) + lane_share(i, x) * (bottom(x) - top(x))


def room(i, x):
    """The widest a gap on lane i may open and still leave bristles beside it."""
    here = lane_share(i, x)
    above = lane_share(i - 1, x) if i > 0 else 0.0
    below = lane_share(i + 1, x) if i < LANES - 1 else 1.0
    return 0.46 * min(here - above, below - here) * (bottom(x) - top(x))


def openness(i, x):
    """Positive where the gap on lane i is open. Its size sets the gap's width."""
    t = x / W
    lane = noise(x, 540, 60 + i) + 0.5 * noise(x, 180, 80 + i) + 0.4 * dry(x) * noise(x, 64, 100 + i)
    patch = 0.35 * noise(x + 400 * lane_share(i, 0), 1100, 99)
    need = 0.50 - 0.22 * smoothstep(0.1, 0.5, t) - 0.2 * smoothstep(0.5, 0.92, t)
    need += 0.12 * lattice(i, 31)                      # some lanes open more readily
    need += 3.0 * (1 - smoothstep(0.03, 0.09, t))      # the wet start has no gaps
    need += 3.0 * smoothstep(0.962, 0.978, t)          # the stop closes them again
    return lane + patch - need


def gap_width(i, x):
    g = openness(i, x)
    if g <= 0:
        return 0.0
    limit = room(i, x)
    return limit * (1 - math.exp(-7.0 * g / limit))


# ------------------------------------------------------------- geometry

def crossing(f, a, b):
    """The x between a and b where f changes sign."""
    rising = f(b) > 0
    for _ in range(50):
        m = (a + b) / 2
        if (f(m) > 0) == rising:
            b = m
        else:
            a = m
    return (a + b) / 2


def open_spans(i):
    """Intervals of x where the gap on lane i is open."""
    out, start, step = [], None, 2.5
    f = lambda x: openness(i, x)
    for k in range(1, int(W / step) + 1):
        a, b = (k - 1) * step, k * step
        if f(b) > 0 and start is None:
            start = crossing(f, a, b)
        elif f(b) <= 0 and start is not None:
            out.append((start, crossing(f, a, b)))
            start = None
    return out


def grid(a, b, pitch):
    """Positions from a to b, about `pitch` apart."""
    n = max(2, round((b - a) / pitch))
    return [a + (b - a) * k / n for k in range(n + 1)]


def curve(points, closed):
    """Cubic Bezier segments through the points of a smooth run."""
    n = len(points)

    def direction(k):
        if closed:
            a, b = points[(k - 1) % n], points[(k + 1) % n]
        else:
            a, b = points[max(0, k - 1)], points[min(n - 1, k + 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy)
        return dx / d, dy / d

    out = []
    for k in range(n if closed else n - 1):
        p, q = points[k], points[(k + 1) % n]
        third = math.hypot(q[0] - p[0], q[1] - p[1]) / 3
        tp, tq = direction(k), direction((k + 1) % n)
        out.append((p[0] + tp[0] * third, p[1] + tp[1] * third,
                    q[0] - tq[0] * third, q[1] - tq[1] * third, q[0], q[1]))
    return out


def num(v):
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def path_data(runs, closed=False):
    """A closed outline. `runs` are smooth stretches that meet at sharp points,
    or one smooth loop when `closed` is set."""
    d = ["M" + num(runs[0][0][0]) + " " + num(runs[0][0][1])]
    for run in runs:
        for segment in curve(run, closed):
            d.append("C" + " ".join(num(v) for v in segment))
    return "".join(d) + "Z"


def build():
    # The outline, clockwise on a y-down canvas: along the top, round the
    # stop, back along the bottom and round the start.
    start_top = START_MARGIN + START_DEPTH
    start_bottom = start_top + START_SLANT
    stop = W - STOP_MARGIN - STOP_DEPTH
    outline = [(x, top(x)) for x in grid(start_top, stop, EDGE_PITCH)]
    y0, y1 = top(stop), bottom(stop)
    for across, depth in blunt(6, 3.4):
        x = W - STOP_MARGIN - STOP_DEPTH * depth + lumps(across, 0.45, 7) * (1 - depth) ** 2
        outline.append((x, y0 + across * (y1 - y0)))
    outline += [(x, bottom(x)) for x in grid(start_bottom, stop, EDGE_PITCH)][::-1]
    y0, y1 = top(start_top), bottom(start_bottom)
    for across, depth in blunt(16, 2.8)[::-1]:
        x = START_MARGIN + START_SLANT * across + START_DEPTH * depth + lumps(across, 2.2, 5) * (1 - depth) ** 2
        outline.append((x, y0 + across * (y1 - y0)))
    assert all(0 <= x <= W and 0 <= y <= H for x, y in outline), "the mark left its box"
    data = [path_data([outline], closed=True)]

    # Each gap is a hole. It runs the other way round, so it cuts the
    # outline under the nonzero rule.
    for i in range(LANES):
        for a, b in open_spans(i):
            if b - a < 24 or max(gap_width(i, x) for x in grid(a, b, 8)) < 0.35:
                continue
            xs = grid(a, b, GAP_PITCH)[1:-1]
            low = [(x, lane_y(i, x) + gap_width(i, x) / 2) for x in xs]
            high = [(x, lane_y(i, x) - gap_width(i, x) / 2) for x in xs]
            left, right = (a, lane_y(i, a)), (b, lane_y(i, b))
            data.append(path_data([[left] + low + [right], [right] + high[::-1] + [left]]))
    return data


def main():
    print(f'<svg xmlns="http://www.w3.org/2000/svg" width="{num(W)}" height="{num(H)}">')
    print("  <!-- A broad bristle-brush mark along +x: a wet start, streaks with fine gaps, a solid end.")
    print("       Original work for ncf/examples/brush-strokes/curl.nothing, written by")
    print("       ncf/rfcs/artistic-strokes/tools/artwork/bristle_brush.py. CC0-1.0. -->")
    print('  <path d="' + "\n    ".join(build()) + '"/>')
    print("</svg>")


if __name__ == "__main__":
    main()
