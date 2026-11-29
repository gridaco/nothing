#!/usr/bin/env python3
"""Numeric check of the transform rules proposed in RFC 0012.

Run: python3 spikes/rfcs/0012-transform-check.py

A layer's transform is five authored values. The matrix is derived:

    M = T(position) . T(pivot) . R(rotation) . K(skew) . S(scale) . T(-pivot)

Points are column vectors, y points down, a positive rotation is clockwise on
screen, and K is CSS and SVG `skewX`. `decompose` reads the values back from a
matrix, using the values before the edit as a hint. Standard library only.
"""
import math
import random

TOLERANCE = 1e-9


def compose(c):
    """The 2x3 matrix [[a, c, e], [b, d, f]] as (a, b, c, d, e, f)."""
    theta, phi = math.radians(c["rotation"]), math.radians(c["skew"])
    sx, sy = c["scale"]
    cos, sin, tan = math.cos(theta), math.sin(theta), math.tan(phi)
    a, b = sx * cos, sx * sin
    cc, d = sy * (tan * cos - sin), sy * (tan * sin + cos)
    ax, ay = c["pivot"]
    px, py = c["position"]
    return (a, b, cc, d, px + ax - (a * ax + cc * ay), py + ay - (b * ax + d * ay))


def multiply(m, n):
    a, b, c, d, e, f = m
    g, h, i, j, k, l = n
    return (a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j,
            a * k + c * l + e, b * k + d * l + f)


def invert(m):
    a, b, c, d, e, f = m
    det = a * d - b * c
    ia, ib, ic, id_ = d / det, -b / det, -c / det, a / det
    return (ia, ib, ic, id_, -(ia * e + ic * f), -(ib * e + id_ * f))


def nearest_turn(angle, hint):
    return angle + 360 * round((hint - angle) / 360)


def decompose(m, hint):
    """The authored values of `m`, as close to `hint` as the matrix allows.

    The pivot is kept. One linear map can be written two ways: (rotation,
    scale) and (rotation + 180, -scale). While the picture is not mirrored
    against the hint, both scales keep their signs, so a turn of any size is a
    change of rotation. When it is mirrored, one axis has flipped, and the way
    whose rotation is nearer the hint says which. The rotation is on the turn
    nearest the hint. A value the matrix does not determine, at a scale of
    zero, is kept from the hint.
    """
    a, b, c, d, e, f = m
    length = math.hypot(a, b)
    if length > TOLERANCE:
        hx, hy = hint["scale"]
        mirrored = (a * d - b * c) * hx * hy < 0
        best = None
        for sign in (1, -1):
            if hx * hy != 0 and not mirrored and sign * hx < 0:
                continue
            rotation = nearest_turn(math.degrees(math.atan2(sign * b, sign * a)), hint["rotation"])
            distance = abs(rotation - hint["rotation"])
            if best is None or distance < best[0] - TOLERANCE:
                best = (distance, rotation, sign * length)
        _, rotation, sx = best
    else:
        rotation, sx = hint["rotation"], 0.0
    theta = math.radians(rotation)
    cos, sin = math.cos(theta), math.sin(theta)
    sy = -c * sin + d * cos
    # Skew stays within a quarter turn either way. The sign of sy is a flip.
    skew = math.degrees(math.atan((c * cos + d * sin) / sy)) if abs(sy) > TOLERANCE else hint["skew"]
    ax, ay = hint["pivot"]
    return {
        "position": (e - ax + a * ax + c * ay, f - ay + b * ax + d * ay),
        "pivot": (ax, ay),
        "rotation": rotation,
        "skew": skew,
        "scale": (sx, sy),
    }


def gesture(world_edit, parent, values):
    """Apply an edit made in picture space to a layer under `parent`."""
    local = multiply(multiply(invert(parent), world_edit), multiply(parent, compose(values)))
    return decompose(local, values)


def flat(c):
    return [*c["position"], *c["pivot"], c["rotation"], c["skew"], *c["scale"]]


def close(x, y, tolerance=1e-6):
    return all(abs(p - q) <= tolerance * max(1, abs(p), abs(q)) for p, q in zip(x, y))


def rotate_about(degrees, point):
    return compose({"position": (0, 0), "pivot": point, "rotation": degrees, "skew": 0, "scale": (1, 1)})


def scale_about(factors, point, degrees=0):
    return compose({"position": (0, 0), "pivot": point, "rotation": degrees, "skew": 0, "scale": factors})


def sample(rng, flips=True, skew=True, zero=False):
    def scale():
        value = rng.uniform(0.05, 4)
        return -value if flips and rng.random() < 0.3 else value
    values = {
        "position": (rng.uniform(-2000, 2000), rng.uniform(-2000, 2000)),
        "pivot": (rng.uniform(-500, 500), rng.uniform(-500, 500)),
        "rotation": rng.uniform(-1500, 1500),
        "skew": rng.uniform(-75, 75) if skew and rng.random() < 0.5 else 0.0,
        "scale": (scale(), scale()),
    }
    if zero:
        values["scale"] = rng.choice([(0.0, scale()), (scale(), 0.0), (0.0, 0.0)])
    return values


def main():
    rng = random.Random(12)
    checks = {}

    # 1. What is authored comes back from its own matrix: turns, flips, skew and all.
    for name, zero in (("values survive their own matrix", False), ("and at a scale of zero", True)):
        for _ in range(20000):
            values = sample(rng, zero=zero)
            assert close(flat(decompose(compose(values), values)), flat(values)), (name, values)
        checks[name] = 20000

    # 2. A matrix from anywhere has values that rebuild it exactly.
    plain = {"position": (0, 0), "pivot": (0, 0), "rotation": 0, "skew": 0, "scale": (1, 1)}
    for _ in range(20000):
        matrix = tuple(rng.uniform(-3, 3) for _ in range(4)) + (rng.uniform(-900, 900), rng.uniform(-900, 900))
        if abs(matrix[0] * matrix[3] - matrix[1] * matrix[2]) < 0.05:
            continue
        assert close(compose(decompose(matrix, plain)), matrix)
    checks["any matrix is rebuilt from its values"] = 20000

    # 3. Under a parent that keeps shapes, a turn changes rotation and position
    #    only, by exactly the angle asked, across any number of turns.
    for _ in range(5000):
        values = sample(rng)
        parent_scale = rng.uniform(0.2, 3)
        parent = compose({**sample(rng, flips=False, skew=False), "scale": (parent_scale, parent_scale)})
        angle = rng.uniform(-170, 170)
        after = gesture(rotate_about(angle, (rng.uniform(0, 960), rng.uniform(0, 540))), parent, values)
        assert abs(after["rotation"] - values["rotation"] - angle) < 1e-6
        assert close([after["skew"], *after["scale"]], [values["skew"], *values["scale"]])
    checks["a turn changes rotation and position only"] = 5000

    # 4. Many small turns add up. Twelve turns of 150 degrees are five full turns.
    values = sample(rng)
    turned = values
    for _ in range(12):
        turned = gesture(rotate_about(150, (480, 270)), (1, 0, 0, 1, 0, 0), turned)
    assert abs(turned["rotation"] - values["rotation"] - 1800) < 1e-6
    checks["turns add up past a full turn"] = 1

    # 5. A handle pulled along the layer's own axes changes scale and position only.
    for _ in range(5000):
        values = sample(rng, skew=False)
        factors = (rng.uniform(0.2, 3), rng.uniform(0.2, 3))
        local_edit = scale_about(factors, (rng.uniform(-200, 200), rng.uniform(-200, 200)))
        matrix = compose(values)
        world_edit = multiply(multiply(matrix, local_edit), invert(matrix))
        after = gesture(world_edit, (1, 0, 0, 1, 0, 0), values)
        assert close([after["rotation"], after["skew"]], [values["rotation"], values["skew"]])
        assert close(after["scale"], (values["scale"][0] * factors[0], values["scale"][1] * factors[1]))
    checks["a local handle changes scale and position only"] = 5000

    # 6. A handle dragged through zero flips the axis it pulls and keeps the rotation.
    values = {**plain, "rotation": 30.0, "scale": (2.0, 3.0)}
    matrix = compose(values)
    flipped = gesture(multiply(multiply(matrix, scale_about((-0.5, 1), (0, 0))), invert(matrix)),
                      (1, 0, 0, 1, 0, 0), values)
    assert close([flipped["rotation"], *flipped["scale"]], [30.0, -1.0, 3.0])
    checks["a flip keeps the rotation and negates one axis"] = 1

    # 7. Any edit in picture space lands exactly, under any parent, and a layer
    #    keeps its picture when it moves to another parent. Skew is what makes
    #    both exact: without it the residue below is far from zero.
    worst_without_skew = 0.0
    for _ in range(5000):
        values, parent, other = sample(rng), compose(sample(rng)), compose(sample(rng))
        edit = scale_about((rng.uniform(0.3, 3), rng.uniform(0.3, 3)), (480, 270), rng.uniform(0, 360))
        after = gesture(edit, parent, values)
        wanted = multiply(edit, multiply(parent, compose(values)))
        assert close(multiply(parent, compose(after)), wanted, 1e-5)
        world = multiply(parent, compose(values))
        moved = decompose(multiply(invert(other), world), values)
        assert close(multiply(other, compose(moved)), world, 1e-5)
        worst_without_skew = max(worst_without_skew, abs(after["skew"] - values["skew"]))
    checks["an edit in picture space and a new parent are exact"] = 5000

    # 8. A layer that is not turned, skewed or scaled stays where it is when
    #    its pivot moves.
    for _ in range(2000):
        still = {**sample(rng), "rotation": 0.0, "skew": 0.0, "scale": (1.0, 1.0)}
        moved = {**still, "pivot": (rng.uniform(-500, 500), rng.uniform(-500, 500))}
        assert close(compose(still), compose(moved))
    checks["a pivot alone does not move a plain layer"] = 2000

    # 9. Moving the pivot of a turned layer keeps the picture when position
    #    takes up the difference: reading the same matrix back with the new pivot.
    for _ in range(2000):
        values = sample(rng)
        pivot = (rng.uniform(-500, 500), rng.uniform(-500, 500))
        after = decompose(compose(values), {**values, "pivot": pivot})
        assert close(compose(after), compose(values), 1e-5)
        assert close([after["rotation"], after["skew"], *after["scale"]],
                     [values["rotation"], values["skew"], *values["scale"]])
    checks["a pivot moved with its correction keeps the picture"] = 2000

    # 10. The steps are in Lottie's order, with its skew axis at zero: anchor,
    #     scale, skew, rotation, position. Lottie's position is where its anchor
    #     lands, which is this position plus the pivot. Lottie's signs are its own.
    for _ in range(2000):
        values = sample(rng)
        theta, phi = math.radians(values["rotation"]), math.radians(values["skew"])
        steps = [
            (1, 0, 0, 1, -values["pivot"][0], -values["pivot"][1]),
            (values["scale"][0], 0, 0, values["scale"][1], 0, 0),
            (1, 0, math.tan(phi), 1, 0, 0),
            (math.cos(theta), math.sin(theta), -math.sin(theta), math.cos(theta), 0, 0),
            (1, 0, 0, 1, values["position"][0] + values["pivot"][0], values["position"][1] + values["pivot"][1]),
        ]
        matrix = steps[0]
        for step in steps[1:]:
            matrix = multiply(step, matrix)
        assert close(matrix, compose(values))
    checks["same order as a Lottie transform"] = 2000

    for name, count in checks.items():
        print(f"ok  {name}  ({count})")
    print(f"skew needed by an edit in picture space: up to {worst_without_skew:.1f} degrees")


if __name__ == "__main__":
    main()
