#!/usr/bin/env python3
"""Write the route of ncf/examples/brush-strokes/curl.nothing to stdout.

    python3 -I curl_route.py             the `d` of the scene's path
    python3 -I curl_route.py --measure   its length, bounds and tightest bend

The route is one spiral about a pole, travelled inward. At radius r it has
turned through

    theta(r) = (r / C) ** (1 / N) - A / (r - R)

The first term is the spiral r = C * theta ** N. Its turns open as they
leave the pole, so the outer turns keep paper between them. The second term
is a hyperbolic spiral onto a circle of radius R. It matters only near the
pole, where it winds the route ever closer to that small circle, far
tighter than half the stroke width. The last turns hardly move inward, so
their normals all pass close by the pole and the folded artwork fills the
center.

The spiral is cut into pieces that turn through equal angles. Each piece is
one cubic that leaves and arrives along the spiral's own direction and
passes through its middle point. Standard library only.
"""
import math
import sys

POLE = (694.0, 410.0)               # where the spiral winds to, in scene units
ROTATE = 150.0                      # degrees, turns the whole spiral about the pole
C, N, A, R = 7.2, 1.5, 15.0, 1.5    # the spiral law
R_START, R_END = 320.0, 2.2         # the radius the route starts and ends on
PIECE = 90.0                        # degrees of turn per cubic
WIDTH = 84.0                        # the stroke width the scene uses, for --measure


def theta(r):
    return (r / C) ** (1 / N) - A / (r - R)


def radius(angle):
    """The radius at which the spiral has turned through `angle`."""
    low, high = R, R_START * 2
    for _ in range(100):
        middle = (low + high) / 2
        if theta(middle) < angle:
            low = middle
        else:
            high = middle
    return (low + high) / 2


def point(r):
    """The route at radius r. Screen angles grow clockwise, and the route
    turns clockwise as it winds in."""
    angle = math.radians(ROTATE) - theta(r)
    return POLE[0] + r * math.cos(angle), POLE[1] + r * math.sin(angle)


def heading(r):
    """Unit direction of travel at radius r, toward the pole."""
    angle = math.radians(ROTATE) - theta(r)
    slope = (r / C) ** (1 / N) / (N * r) + A / (r - R) ** 2   # d theta / d r
    dx = -(math.cos(angle) + r * slope * math.sin(angle))
    dy = -(math.sin(angle) - r * slope * math.cos(angle))
    size = math.hypot(dx, dy)
    return dx / size, dy / size


def cubics():
    """The route as cubic segments (start, control, control, end)."""
    first, last = theta(R_START), theta(R_END)
    count = math.ceil((first - last) / math.radians(PIECE))
    knots = [R_START] + [radius(first + (last - first) * k / count) for k in range(1, count)] + [R_END]
    out = []
    for a, b in zip(knots, knots[1:]):
        p0, p3, t0, t1 = point(a), point(b), heading(a), heading(b)
        mx, my = point(radius((theta(a) + theta(b)) / 2))
        # Handle lengths that put the cubic's middle on the spiral's middle.
        ex = 8 / 3 * (mx - (p0[0] + p3[0]) / 2)
        ey = 8 / 3 * (my - (p0[1] + p3[1]) / 2)
        det = t1[0] * t0[1] - t0[0] * t1[1]
        leave = (t1[0] * ey - t1[1] * ex) / det
        arrive = (t0[0] * ey - t0[1] * ex) / det
        out.append((p0,
                    (p0[0] + leave * t0[0], p0[1] + leave * t0[1]),
                    (p3[0] - arrive * t1[0], p3[1] - arrive * t1[1]),
                    p3))
    return out


def num(value):
    text = f"{value:.2f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def path_data(segments):
    start = segments[0][0]
    parts = [f"M{num(start[0])} {num(start[1])}"]
    for _, c1, c2, end in segments:
        parts.append("C" + " ".join(num(v) for v in (*c1, *c2, *end)))
    return " ".join(parts)


def measure(segments):
    """Describe the path as the scene holds it, rounded to two decimals."""
    held = [tuple((round(x, 2), round(y, 2)) for x, y in s) for s in segments]
    half = WIDTH / 2
    length, tight_from, tightest, stray = 0.0, None, float("inf"), 0.0
    xs, ys = [], []
    for p0, c1, c2, p3 in held:
        before = p0
        for k in range(1, 2001):
            t = k / 2000
            m = 1 - t
            x = m ** 3 * p0[0] + 3 * m * m * t * c1[0] + 3 * m * t * t * c2[0] + t ** 3 * p3[0]
            y = m ** 3 * p0[1] + 3 * m * m * t * c1[1] + 3 * m * t * t * c2[1] + t ** 3 * p3[1]
            dx = 3 * (m * m * (c1[0] - p0[0]) + 2 * m * t * (c2[0] - c1[0]) + t * t * (p3[0] - c2[0]))
            dy = 3 * (m * m * (c1[1] - p0[1]) + 2 * m * t * (c2[1] - c1[1]) + t * t * (p3[1] - c2[1]))
            ddx = 6 * (m * (c2[0] - 2 * c1[0] + p0[0]) + t * (p3[0] - 2 * c2[0] + c1[0]))
            ddy = 6 * (m * (c2[1] - 2 * c1[1] + p0[1]) + t * (p3[1] - 2 * c2[1] + c1[1]))
            turning = abs(dx * ddy - dy * ddx)
            bend = (dx * dx + dy * dy) ** 1.5 / turning if turning > 1e-12 else float("inf")
            length += math.hypot(x - before[0], y - before[1])
            before = (x, y)
            if bend < half and tight_from is None:
                tight_from = length
            tightest = min(tightest, bend)
            xs.append(x)
            ys.append(y)
            if k % 25 == 0:
                # How far the path is from the spiral, along the ray from the pole.
                r = math.hypot(x - POLE[0], y - POLE[1])
                ray = (math.radians(ROTATE) - math.atan2(y - POLE[1], x - POLE[0])) % (2 * math.pi)
                turn = round((theta(min(max(r, R_END), R_START)) - ray) / (2 * math.pi))
                stray = max(stray, abs(radius(ray + 2 * math.pi * turn) - r))
    print(f"{len(segments)} cubics, {(theta(R_START) - theta(R_END)) / (2 * math.pi):.2f} turns, {length:.1f} long")
    print(f"the artwork box covers x {min(xs) - half:.0f} to {max(xs) + half:.0f}, "
          f"y {min(ys) - half:.0f} to {max(ys) + half:.0f}")
    print(f"tightest bend: radius {tightest:.2f}, which is {tightest / half:.3f} of the half width {half:g}")
    print(f"the bend is tighter than the half width over the last {length - tight_from:.1f} of the route")
    print(f"farthest from the spiral: {stray:.3f}")


if __name__ == "__main__":
    if "--measure" in sys.argv:
        measure(cubics())
    else:
        print(path_data(cubics()))
