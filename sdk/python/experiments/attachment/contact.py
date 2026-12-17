"""Independent contact checks for the two fixtures. No SDK or binding metadata."""

import json
from itertools import product
from pathlib import Path
import sys
from xml.etree import ElementTree as ET


# Vertex weights worked out by hand in the original texture triangles.
# Map host at (320,160) lies on triangle 1,5,4. Ticket at (24,32) is on
# triangle 0,2,3. Both are halfway up from the horizontal bottom edge.
_PINS = {
    "triangle": (("fabric", (1/4, 1/4, 1/2)), ("charm", (1/3, 1/3, 1/3))),
    "map": (("coast", (0, 1/2, 0, 0, 1/4, 1/4)), ("ticket", (1/2, 0, 3/20, 7/20))),
}
_TOL = 1e-9


def _keyed(track, frame):
    """The examples use linear tracks with a key at zero and a frozen tail."""
    keys = [(int(k.get("frame")), float(k.get("value"))) for k in track]
    for (a, av), (b, bv) in zip(keys, keys[1:]):
        if frame <= b:
            return av + (bv - av) * (frame - a) / (b - a)
    return keys[-1][1]


def _point(owner, weights):
    pts = [tuple(map(float, pair.split(","))) for pair in owner.get("points").split()]
    assert len(pts) == len(weights)
    return sum(w * complex(x, y) for w, (x, y) in zip(weights, pts))


def _sample(mesh, weights, parents, controls, frame):
    basis = _point(mesh, weights)
    pin = basis + complex(float(mesh.get("x", 0)), float(mesh.get("y", 0)))
    for target in mesh.findall("morph-target"):
        pin += controls[target.get("morph")] * (_point(target, weights) - basis)

    # Common translations travel with both paintings. Keeping them in the
    # calculation catches accidentally counting the pan twice on either side.
    placed = pin
    node = parents[mesh]
    while node.tag == "group":
        for attr, unit in (("translate-x", 1), ("translate-y", 1j)):
            base = float(node.get(attr, 0))
            track = node.find(f"animate[@attributeName='{attr}']")
            placed += unit * (_keyed(track, frame) if track is not None else base)
            for target in node.findall("morph-target"):
                if attr in target.attrib:
                    placed += unit * controls[target.get("morph")] * (float(target.get(attr)) - base)
        node = parents[node]
    return pin, placed


def _check(path, subject, stage):
    scene = ET.parse(path).getroot()
    parents = {child: owner for owner in scene.iter() for child in owner}
    pins = [(scene.find(f".//mesh[@id='{name}']"), weights) for name, weights in _PINS[subject]]
    tracks = {m.get("id"): m.find("animate") for m in scene.iter("morph")}
    host_rest, _ = _sample(*pins[0], parents, dict.fromkeys(tracks, 0), 0)
    frames = 11 if subject == "triangle" else 21
    samples = []

    def check(frame, controls):
        # Independent control samples hold the shared pan at frame zero.
        (host, a), (follower, b) = [_sample(*p, parents, controls, frame or 0) for p in pins]
        if subject == "triangle":
            expected = controls["lean"] * (1-1j if stage == "second" else -1.5-2j)
        else:
            expected = controls["fold"] * (-24+8j if stage == "second" else -40+16j)
            expected -= controls["lift"] * (8-12j)
        residual = a - b
        if not (abs(host - follower - expected) <= _TOL and
                abs(residual - (expected if stage == "stale" else 0)) <= _TOL):
            raise AssertionError(f"{path} {controls}: expected offset {expected}, "
                                 f"measured {host - follower}, residual {residual}")
        # A simpler operation would translate by the host's displacement alone.
        host_only = (host - follower) - (host - host_rest)
        samples.append({"frame": frame, "controls": controls, "host_only_error": abs(host_only),
                        "offset": [expected.real, expected.imag], "error": abs(residual)})

    for frame in range(frames):
        check(frame, {name: _keyed(track, frame) for name, track in tracks.items()})
    for values in product((0, .25, .5, .75, 1), repeat=len(tracks)):
        check(None, dict(zip(tracks, values)))
    return {"frames": frames, "combinations": len(samples) - frames,
            "max_host_only_error": max(sample["host_only_error"] for sample in samples),
            "max_error": max(sample["error"] for sample in samples), "samples": samples}


def measure(root: Path) -> dict:
    results = {subject: {stage: _check(root / subject / f"{stage}.nothing", subject, stage)
                         for stage in ("stale", "rebound", "reference", "second")}
               for subject in _PINS}
    (root / "contact.json").write_text(json.dumps(results, indent=2, allow_nan=False) + "\n")
    return results


if __name__ == "__main__":
    measure(Path(sys.argv[1]))
