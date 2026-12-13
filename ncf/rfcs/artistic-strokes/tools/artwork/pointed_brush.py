#!/usr/bin/env python3
"""Write the artwork of ncf/examples/brush-strokes/check.nothing to stdout.

    python3 -I pointed_brush.py > ../../../../examples/brush-strokes/assets/pointed-brush.svg

One stroke of a pointed ink brush, drawn along +x in a box W long and H high:
a rounded wet head at the left, a full body that swells a little, and a long
taper to a fine tail at the right. Where the brush lifts, a few hairs leave
the body and carry straight on beside the tail.

The ink is the union of the paths: the body with its dry gaps, then one path
for each hair. It is centered on y = H / 2 and touches the box only at its
two ends.

Standard library only. The seed is fixed, so the output is the same bytes on
every run. Original work for this example, dedicated to the public domain
under CC0-1.0.
"""

import math

W, H = 960.0, 128.0
MID = H / 2
SEED = 7

# Half the body's width as a share of half the box, against the share of the
# length. The brush lands, presses through the first third and lifts. The
# widest place leaves room in the box for the grain of the edge.
PRESSURE = [
    (0.00, 0.86), (0.10, 0.88), (0.22, 0.93), (0.33, 0.965), (0.42, 0.952),
    (0.50, 0.925), (0.56, 0.892), (0.62, 0.835), (0.68, 0.735), (0.74, 0.60),
    (0.80, 0.44), (0.85, 0.30), (0.90, 0.175), (0.95, 0.08), (0.975, 0.047),
    (0.992, 0.028), (1.00, 0.0),
]
# The head rounds out over about twice this length on the top and the bottom
# side. A larger shoulder squares it off sooner.
HEAD = (40.0, 32.0)
SHOULDER = 0.6
# The edge wanders by these (wavelength, amplitude) pairs.
GRAIN = [(260, 1.0), (90, 0.25)]
# How far under the body's edge a hair lies before it leaves.
INSET = 0.3
# Hairs: side (0 top, 1 bottom), the share of the length where the hair
# leaves the body, its length, its thickness, and how far its tip swings
# off the edge's own direction (outward is positive).
HAIRS = [
    (0, 0.630, 220, 6.6, 4.0),
    (1, 0.650, 200, 6.6, 4.5),
    (1, 0.740, 150, 5.0, 3.5),
]
# Dry gaps inside the body: side, the shares of the length where the gap
# opens and closes, its place across the half width at those two ends (0 the
# middle line, 1 the edge), and its greatest thickness.
GAPS = [
    (0, 0.690, 0.830, 0.48, 0.66, 2.4),
    (1, 0.630, 0.800, 0.40, 0.58, 2.6),
]


def lattice(i, seed):
    """A fixed value in [-1, 1) for each integer."""
    n = (i * 374761393 + seed * 668265263) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    n ^= n >> 16
    return n / 0x80000000 - 1.0


def noise(x, seed):
    """Smooth value noise with one lattice value per unit of x."""
    i = math.floor(x)
    t = x - i
    t = t * t * t * (t * (t * 6 - 15) + 10)
    return lattice(i, seed) * (1 - t) + lattice(i + 1, seed) * t


def curve(knots):
    """A monotone cubic through (x, y) knots, as a function of x."""
    xs = [k[0] for k in knots]
    ys = [k[1] for k in knots]
    n = len(xs)
    d = [(ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]) for i in range(n - 1)]
    m = [d[0]] + [0.0] * (n - 2) + [d[-1]]
    for i in range(1, n - 1):
        if d[i - 1] * d[i] > 0:
            a, b = xs[i] - xs[i - 1], xs[i + 1] - xs[i]
            m[i] = 3 * (a + b) / ((2 * b + a) / d[i - 1] + (b + 2 * a) / d[i])

    def at(x):
        i = max(0, min(n - 2, sum(1 for v in xs[1:-1] if v <= x)))
        h = xs[i + 1] - xs[i]
        t = (x - xs[i]) / h
        return (
            ys[i] * (1 + 2 * t) * (1 - t) ** 2
            + m[i] * h * t * (1 - t) ** 2
            + ys[i + 1] * t * t * (3 - 2 * t)
            + m[i + 1] * h * t * t * (t - 1)
        )

    return at


pressure = curve(PRESSURE)


def half_width(x, side):
    """Distance from the middle line to one edge of the body."""
    press = pressure(x / W)
    t = x / HEAD[side]
    head = math.sqrt(1 - math.exp(-t * (1 + SHOULDER * t)))
    grain = sum(
        a * noise(x / w + 31.7 * k, SEED + 10 * side + k) for k, (w, a) in enumerate(GRAIN)
    )
    # The grain dies away round the head and along the fine end of the tail.
    calm = head * min(1.0, press / 0.3)
    return MID * press * head + calm * grain


def stations():
    """x of the body's outline points: close together at the two ends."""
    xs, x, step = [], 0.0, 0.35
    while x + step < W - 16:
        x += step
        xs.append(x)
        step = min(8.0, step * 1.45)
    return xs + [W - 11, W - 7, W - 4, W - 2, W - 0.8]


def fmt(value):
    text = ("%.2f" % value).rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def spline(points, first=None, last=None):
    """Cubic Bezier segments through points, as path data after the first
    point. `first` and `last` give the direction at the two ends."""
    n = len(points)
    gaps = [math.dist(points[i], points[i + 1]) for i in range(n - 1)]
    slopes = []
    for i in range(n):
        if i == 0 or i == n - 1:
            given = first if i == 0 else last
            j = 0 if i == 0 else n - 2
            if given is None:
                given = (points[j + 1][0] - points[j][0], points[j + 1][1] - points[j][1])
            size = math.hypot(*given)
            slopes.append((given[0] / size, given[1] / size))
            continue
        a, b = gaps[i - 1], gaps[i]
        slopes.append(tuple(
            ((points[i][k] - points[i - 1][k]) / a * b + (points[i + 1][k] - points[i][k]) / b * a) / (a + b)
            for k in (0, 1)
        ))
    out = []
    for i in range(n - 1):
        g = gaps[i] / 3
        p, q = points[i], points[i + 1]
        out.append("C%s %s %s %s %s %s" % tuple(fmt(v) for v in (
            p[0] + slopes[i][0] * g, p[1] + slopes[i][1] * g,
            q[0] - slopes[i + 1][0] * g, q[1] - slopes[i + 1][1] * g,
            q[0], q[1],
        )))
    return "".join(out)


def body():
    top = [(0.0, MID)] + [(x, MID - half_width(x, 0)) for x in stations()] + [(W, MID)]
    bottom = [(W, MID)] + [(x, MID + half_width(x, 1)) for x in reversed(stations())] + [(0.0, MID)]
    return "M0 %s%s%sZ" % (fmt(MID), spline(top, first=(0, -1)), spline(bottom, last=(0, -1)))


def gap(side, opens, closes, place0, place1, thick):
    """A dry gap along the grain of the body, pointed at both ends. It runs
    against the body's outline, so it cancels the ink it lies on."""
    sign = -1 if side == 0 else 1
    x0, x1 = opens * W, closes * W
    count = round((x1 - x0) / 9)
    near, far = [], []
    for k in range(count + 1):
        t = k / count
        x = x0 + (x1 - x0) * t
        middle = (place0 + (place1 - place0) * t) * half_width(x, side)
        half = thick / 2 * math.sin(math.pi * t ** 1.3) ** 0.8 if 0 < k < count else 0.0
        near.append((x, MID + sign * (middle - half)))
        far.append((x, MID + sign * (middle + half)))
    # The body runs clockwise on a y-down canvas. A gap runs the other way.
    first, back = (near, far) if side == 0 else (far, near)
    return "M%s %s%s%sZ" % (fmt(first[0][0]), fmt(first[0][1]), spline(first), spline(back[::-1]))


def hair(side, leaves, length, thick, swing):
    """A hair that follows the body's edge from just inside it, then leaves
    along the edge's own direction and thins to a point."""
    sign = -1 if side == 0 else 1
    start = leaves * W
    slope = (half_width(start + 4, side) - half_width(start - 4, side)) / 8
    lead = 18.0
    count = round((lead + length) / 9)
    outer, inner = [], []
    for k in range(count + 1):
        x = start - lead + (lead + length) * k / count
        t = min(1.0, (x - start) / length)
        if t <= 0:
            edge = half_width(x, side) - INSET
            width = thick * (1 + t * length / lead)
        else:
            edge = half_width(start, side) - INSET + slope * (x - start) + swing * t * t
            width = thick * (1 - t ** 2.4) ** 0.85
        outer.append((x, MID + sign * edge))
        inner.append((x, MID + sign * (edge - width)))
    return "M%s %s%s%sZ" % (fmt(outer[0][0]), fmt(outer[0][1]), spline(outer), spline(inner[::-1]))


def main():
    print('<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s">' % (fmt(W), fmt(H)))
    print("  <!-- One stroke of a pointed ink brush, drawn along +x: a wet head, a full body, a long taper.")
    print("       Original work for the NCF brush-stroke example \"check\". CC0-1.0.")
    print("       Written by ncf/rfcs/artistic-strokes/tools/artwork/pointed_brush.py. -->")
    for data in [body() + "".join(gap(*g) for g in GAPS)] + [hair(*h) for h in HAIRS]:
        print('  <path d="%s"/>' % data)
    print("</svg>")


if __name__ == "__main__":
    main()
