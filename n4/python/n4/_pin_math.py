"""Image-space barycentric coordinates and additive translation. No file or XML I/O."""

from dataclasses import dataclass
from math import fsum, isfinite


class AttachmentError(ValueError):
    """The two points cannot be bound safely by this authoring operation."""


def difference(a, b):
    return a[0] - b[0], a[1] - b[1]


def plus(a, b):
    return a[0] + b[0], a[1] + b[1]


def _cross(a, b):
    return a[0] * b[1] - a[1] * b[0]


@dataclass(frozen=True)
class Pin:
    vertices: tuple
    weights: tuple

    def displacement(self, rest, drawing):
        if len(rest) != len(drawing):
            raise AttachmentError("Point count changed. Recheck the drawing's topology.")
        return tuple(fsum(w * (drawing[i][axis] - rest[i][axis])
                          for i, w in zip(self.vertices, self.weights)) for axis in (0, 1))


def locate(points, indices, uv):
    """Only a unique carrier is safe. Never let triangle order settle a tie."""
    if not indices or len(indices) % 3 or any(i < 0 or i >= len(points) for i in indices):
        raise AttachmentError("Invalid triangle indices. Check the texture mesh.")
    hits = []
    for k in range(0, len(indices), 3):
        tri = indices[k:k + 3]
        a, b, c = (points[i] for i in tri)
        ab, ac, ap = (difference(p, a) for p in (b, c, uv))
        area = _cross(ab, ac)
        scale = max(map(abs, ab + ac))
        if not isfinite(area) or abs(area) <= 1e-12 * scale * scale:
            raise AttachmentError(f"Degenerate texture triangle {tri}. Repair the mesh.")
        v, w = _cross(ap, ac) / area, _cross(ab, ap) / area
        weights = (1 - v - w, v, w)
        if min(weights) >= -1e-12:
            hits.append(Pin(tri, weights))
    if not hits:
        raise AttachmentError(f"Point {uv} is outside the texture triangles. Pick again.")
    if len(hits) != 1:
        raise AttachmentError(f"Ambiguous point {uv}. Pick inside a single triangle.")
    return hits[0]


@dataclass
class Motion:
    origin: tuple
    deltas: dict


def solve(host, follower, offset):
    """Group targets are absolute values at weight 1, even for a nonzero basis."""
    base = plus(difference(host.origin, follower.origin), offset)
    targets = {}
    for key in sorted(host.deltas.keys() | follower.deltas.keys()):
        delta = difference(host.deltas.get(key, (0, 0)), follower.deltas.get(key, (0, 0)))
        targets[key] = plus(base, delta)
    return base, targets
