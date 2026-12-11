#!/usr/bin/env python3
"""Draws the chalk strip for ncf/examples/brush-strokes/chalk.nothing.

    python3 ncf/rfcs/artistic-strokes/tools/artwork/chalk.py > ncf/examples/brush-strokes/assets/chalk.svg

The strip is one chalk mark drawn along +x: a blunt, heavy start, pressure
that eases along the length, and a dry, broken end.

Chalk stays where the stick presses harder than the board is rough. `press`
is the pressure: full on the middle line, falling away across the band and
round both ends, and lighter toward the end of the mark. `tooth` is the
roughness: a few thousand small bumps and pits, most of them longer along x
than across it, so that the grain reads as drag when a long stroke pulls
the strip out. The ink is the region where press + tooth > 0. It is traced
by marching squares and written as closed quadratic B-splines.

Standard library only. The seed is fixed and the arithmetic keeps to exactly
rounded steps (no powers, logarithms or trigonometry), so the output is the
committed file byte for byte.
"""
import math
import random
import sys

WIDTH, HEIGHT = 2400, 200       # the artwork box
STEP_X, STEP_Y = 5.0, 2.5       # pitch of the sampling grid
SEED = 7

# Bumps and pits: count, then the ranges of half length, half height and strength.
TOOTH = [
    (3600, 10, 24, 5, 9, 0.5, 1.3),     # grain
    (200, 40, 110, 4, 7, 0.4, 0.9),     # streaks of drag
    (30, 150, 400, 30, 60, 0.2, 0.5),   # slow patches
]
# Pressure along the mark as (position, pressure) knots, 1 heavy and 0 light.
PRESSURE = [(0, 1), (0.1, 1), (0.35, 0.74), (0.5, 0.58), (0.65, 0.79), (0.8, 0.47), (0.92, 0.21), (1, 0)]
HEAVY, LIGHT, BARE = 1.0, 0.3, -1.3     # press under heavy and light pressure, and off the mark
BAND = 0.76                     # half height of the mark under heavy pressure, in half box heights
EDGE = (-0.24, 0.30)            # the edge fades from here to here, in half heights inside the outline
START, END = 0.045, 0.035       # lengths of the rounded ends, as shares of the box
SPECK = 16                      # smallest outline kept, by area
TOLERANCE = 1.6                 # how far an outline may be straightened


def ease(t):
    t = 0.0 if t < 0 else 1.0 if t > 1 else t
    return t * t * (3 - 2 * t)


def deposit():
    """press + tooth at each point of the grid, as rows of columns."""
    rnd = random.Random(SEED)
    cols, rows = int(WIDTH / STEP_X) + 1, int(HEIGHT / STEP_Y) + 1
    grid = [[0.0] * cols for _ in range(rows)]

    # The tooth: each bump or pit is a dome over its own ellipse.
    for count, sx0, sx1, sy0, sy1, a0, a1 in TOOTH:
        for _ in range(count):
            x, y = rnd.random() * WIDTH, rnd.random() * HEIGHT
            r = rnd.random()
            sx, sy = sx0 + (sx1 - sx0) * r * r, sy0 + (sy1 - sy0) * rnd.random()
            a = a0 + (a1 - a0) * rnd.random()
            if rnd.random() < 0.5:
                a = -a
            for j in range(max(0, int((y - sy) / STEP_Y) + 1), min(rows - 1, int((y + sy) / STEP_Y)) + 1):
                dy = (j * STEP_Y - y) / sy
                for i in range(max(0, int((x - sx) / STEP_X) + 1), min(cols - 1, int((x + sx) / STEP_X)) + 1):
                    dx = (i * STEP_X - x) / sx
                    q = 1 - dx * dx - dy * dy
                    if q > 0:
                        grid[j][i] += a * q * q

    # Three slow wanderings along the mark: of pressure, width and middle line.
    drift = [[rnd.random() - 0.5 for _ in range(16)] for _ in range(3)]

    def slow(k, x, period):
        i, t = int(x / period), ease(x / period % 1)
        return drift[k][i] + (drift[k][i + 1] - drift[k][i]) * t

    def pressure(u):
        for (u0, p0), (u1, p1) in zip(PRESSURE, PRESSURE[1:]):
            if u <= u1:
                return p0 + (p1 - p0) * ease((u - u0) / (u1 - u0))

    for i in range(cols):
        x = i * STEP_X
        p = pressure(x / WIDTH) + 0.2 * slow(0, x, 240)
        half = BAND * HEIGHT / 2 * (0.77 + 0.23 * p) * (1 + 0.12 * slow(1, x, 300))
        middle = HEIGHT / 2 + 0.03 * HEIGHT * slow(2, x, 380)
        # How far into a rounded end this column is, scaled so that the
        # fade is complete at the box's own ends.
        end = (1 - EDGE[0]) * max(0.0, 1 - x / (START * WIDTH), 1 - (WIDTH - x) / (END * WIDTH))
        for j in range(rows):
            v = abs(j * STEP_Y - middle) / half
            # 1 on the outline of the mark. The ends are between round and square.
            out = (math.sqrt(v * v + end * end) + math.sqrt(math.sqrt(v * v * v * v + end * end * end * end))) / 2
            fade = ease((1 - out - EDGE[0]) / (EDGE[1] - EDGE[0]))
            grid[j][i] += BARE + (LIGHT + (HEAVY - LIGHT) * p - BARE) * fade
    return grid, cols, rows


def outlines(grid, cols, rows):
    """Closed loops round the region where the grid is positive, by marching
    squares. Ink keeps to one side of every loop, so holes run against their
    surroundings and a nonzero fill of the loops is that region. The outer
    ring of the grid counts as bare, which closes every loop inside the box."""
    def value(c, r):
        return grid[r][c] if 0 < c < cols - 1 and 0 < r < rows - 1 else -1.0

    def crossing(a, b, va, vb):
        t = va / (va - vb)
        return (round(a[0] + (b[0] - a[0]) * t, 6), round(a[1] + (b[1] - a[1]) * t, 6))

    edges = {}
    for r in range(rows - 1):
        for c in range(cols - 1):
            corners = [(c, r), (c + 1, r), (c + 1, r + 1), (c, r + 1)]
            values = [value(*p) for p in corners]
            inside = [v > 0 for v in values]
            if all(inside) or not any(inside):
                continue
            # One edge for each run of inked corners, from the side after
            # the run to the side before it.
            for k in range(4):
                if inside[k] and not inside[k - 1]:
                    j = k
                    while inside[(j + 1) % 4]:
                        j = (j + 1) % 4
                    leave = crossing(corners[j], corners[(j + 1) % 4], values[j], values[(j + 1) % 4])
                    enter = crossing(corners[k - 1], corners[k], values[k - 1], values[k])
                    edges[leave] = enter
    loops = []
    for start in sorted(edges):
        if start not in edges:
            continue
        loop, point = [start], edges.pop(start)
        while point != start:
            loop.append(point)
            point = edges.pop(point)
        loops.append([(x * STEP_X, y * STEP_Y) for x, y in loop])
    return loops


def area(loop):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(loop, loop[1:] + loop[:1])) / 2


def simplify(loop):
    """Douglas-Peucker on a closed loop, split at its two farthest points."""
    def reduce(points):
        keep, stack = [0, len(points) - 1], [(0, len(points) - 1)]
        while stack:
            lo, hi = stack.pop()
            a, b = points[lo], points[hi]
            span = math.sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])) or 1e-12
            worst, index = 0.0, None
            for k in range(lo + 1, hi):
                p = points[k]
                d = abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / span
                if d > worst:
                    worst, index = d, k
            if index is not None and worst > TOLERANCE:
                keep.append(index)
                stack += [(lo, index), (index, hi)]
        return [points[k] for k in sorted(keep)]

    if len(loop) < 6:
        return loop
    far = max(range(len(loop)), key=lambda k: abs(loop[k][0] - loop[0][0]) + abs(loop[k][1] - loop[0][1]))
    return reduce(loop[:far + 1])[:-1] + reduce(loop[far:] + loop[:1])[:-1]


def spline(loop):
    """Path data for the closed quadratic B-spline on the loop's vertices.
    The vertices move to even whole numbers, so the midpoints the curve
    passes through are whole and every `t` continues the curve exactly."""
    points = []
    for x, y in loop:
        p = (2 * math.floor(x / 2 + 0.5), 2 * math.floor(y / 2 + 0.5))
        if not points or p != points[-1]:
            points.append(p)
    if points[0] == points[-1]:
        points.pop()
    if len(points) < 3:
        return None
    mids = [((a[0] + b[0]) // 2, (a[1] + b[1]) // 2) for a, b in zip(points, points[1:] + points[:1])]

    def numbers(*values):
        return ''.join(('' if k == 0 or v < 0 else ' ') + str(v) for k, v in enumerate(values))

    x, y = mids[-1]
    d = 'M%d %d' % (x, y) + 'q' + numbers(points[0][0] - x, points[0][1] - y, mids[0][0] - x, mids[0][1] - y)
    for a, b in zip(mids, mids[1:]):
        d += 't' + numbers(b[0] - a[0], b[1] - a[1])
    return d + 'z'


def main():
    subpaths = []
    for loop in outlines(*deposit()):
        if abs(area(loop)) >= SPECK:
            d = spline(simplify(loop))
            if d:
                subpaths.append(d)
    sys.stdout.write(
        '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d">\n' % (WIDTH, HEIGHT)
        + '  <!-- A chalk mark drawn along +x, from a heavy start to a dry end. Original work for the\n'
        + '       chalk example, drawn by ncf/rfcs/artistic-strokes/tools/artwork/chalk.py. CC0-1.0. -->\n'
        + '  <path d="' + '\n'.join(subpaths) + '"/>\n</svg>\n')


if __name__ == '__main__':
    main()
