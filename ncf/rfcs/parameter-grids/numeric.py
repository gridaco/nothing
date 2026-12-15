"""RFC 198. Compare positions in the two readers with exact rational weights."""

import argparse
from dataclasses import replace
from fractions import Fraction
from itertools import product
import json
from pathlib import Path
import subprocess

import arcade
from examples import versions
import table
from diagnostics import HERE, NATIVE, PREVIEW
from check_shape_keys import contours, root_points


def native(path, sets, probes):
    request = dict(path=str(path), sets=sets, probes=probes, headless=True)
    reply = json.loads(subprocess.check_output([NATIVE], input=json.dumps(request) + "\n", text=True))
    if "results" not in reply:
        raise ValueError(reply)
    return reply["results"]


def preview(path, sets, *args):
    bindings = [item for value in sets for item in ("--set", value)]
    command = [PREVIEW, path, "--inspect-attachments", *args, *bindings, "-o", "-"]
    return [contours(svg) for svg in subprocess.check_output(command).splitlines()]


def dot(output):
    # N4 exposes no vector contour for circles. Measure the bounding box of
    # all painted pixels around the dot. These eight centers are integral.
    blocks = list(product(range(37, 68, 2), range(13, 44, 2)))
    probe = dict(frame=0, shapes=[], pixels=blocks, render=True)
    before = (HERE / "dot.nothing").read_text()
    after = before.replace('translate-x="56" translate-y="24"', 'translate-x="64" translate-y="16"')
    results = {}
    for stage, source, expected in [
        ("before", before, [(56, 24), (56, 40), (48, 32), (48, 36)]),
        ("after", after, [(64, 16), (56, 40), (50, 30), (50, 34)]),
    ]:
        path = output / f"dot-{stage}.nothing"
        path.write_text(source)
        results[stage] = []
        for (x, y, b), want in zip([(1, 1, 0), (1, 0, 0), (.5, .5, 0), (.5, .5, 1)], expected):
            sets = [f"turn={x}", f"pitch={y}", f"blink={b}"]
            svg = preview(path, sets, "--frame", "0")[0]["0/0/0"][1][4:]
            pixels = native(path, sets, [probe])[0]["pixels"]
            ink = [(i-1+k%2, j-1+k//2) for (i, j), block in zip(blocks, pixels, strict=True)
                   for k, rgba in enumerate(block) if rgba[3]]
            center = tuple((min(axis)+max(axis)+1)/2 for axis in zip(*ink))
            assert svg == center == want, (sets, svg, center, want)
            results[stage].append(center)
    return results


def samples():
    # Include both neighboring intervals, clamped values and both blink states.
    turns = {-2, -1, -.5, 0, .5, 1, 2}
    for s in (.25, 1/3):
        turns.update((s/2, s-1e-6, s, s+1e-6, (s+1)/2))
    return list(product(sorted(turns), (-2, -1, -.5, 0, .5, 1, 2), (0, 1)))


def stages():
    # Proxy points retain authored local coordinates, before spatial warps.
    for head, paper in zip(versions("arcade"), versions("map"), strict=True):
        name, _, art, axes = head
        assert name == paper[0]
        selected = [(art["face"], arcade.CHEEK), (art["ear"], arcade.EAR_RIM), (paper[2]["route"], 5)]
        data = {xy: {"points": [n for owner, i in selected for n in owner[xy]["points"][2*i:2*i+2]]}
                for xy in art["face"]}
        yield name, axes, data
        if name == "ear":
            moved = replace(axes[0], stops=(-1, 0, 1/3, 1)), axes[1]
            yield "moved", moved, {(1/3 if x == .25 else x, y): v for (x, y), v in data.items()}


def oracle(axes, data, x, y, blink):
    # Sum every tensor product with exact decimal inputs. No cell search
    # or control generation shared with the direct sampler or XML encoders.
    def q(n):
        return Fraction(str(n))

    def hats(axis, t):
        knots = list(map(q, axis.stops))
        t = max(knots[0], min(knots[-1], q(t)))
        for i, s in enumerate(knots):
            if t == s:
                yield axis.stops[i], 1
            elif knots[0] <= t < s and i and t > knots[i-1]:
                yield axis.stops[i], (t-knots[i-1])/(s-knots[i-1])
            elif s < t and i+1 < len(knots) and t < knots[i+1]:
                yield axis.stops[i], (knots[i+1]-t)/(knots[i+1]-s)

    row = [0, 4*blink, 0, 0, 0, 0]
    for (u, a), (v, b) in product(hats(axes[0], x), hats(axes[1], y)):
        for i, n in enumerate(data[u, v]["points"]):
            row[i] += a*b*q(n)
    return list(map(float, row))


def proxy(basis):
    closed = basis.copy()
    closed[1] += 4
    return f"""<scene width="640" height="512" frame-rate="24">
  <group>
    <morph id="turn" min="-1" max="1" weight="-1"/>
    <morph id="pitch" min="-1" max="1" weight="1"/>
    <morph id="blink" min="0" max="1"/>
    <!--grid-->
    <shape>
      <polygon points="{table.points(basis)}">
        <!--grid:probe-->
        <morph-target morph="blink" points="{table.points(closed)}"/>
      </polygon>
      <fill><paint><solid color="#241A36FF"/></paint></fill>
    </shape>
  </group>
</scene>
"""


def read_positions(path, poses):
    sets = [name + "=" + ",".join(f"{v}@{i}f" for i, v in enumerate(track))
            for name, track in zip(("turn", "pitch", "blink"), zip(*poses))]
    last = len(poses)-1
    sequence = preview(path, sets, "--frames", f"0..{last}")
    revisit = [last, last//2, 0, last]
    for i in revisit:
        assert preview(path, sets, "--frame", str(i))[0] == sequence[i]
    requests = [dict(frame=i, shapes=["0/0"], pixels=[], render=False)
                for i in [*range(len(poses)), *revisit]]
    replies = native(path, sets, requests)
    assert replies[len(poses):] == [replies[i] for i in revisit]
    for svg, reply in zip(sequence, replies[:len(poses)], strict=True):
        yield ([n for xy in root_points(*svg["0/0"]) for n in xy],
               [n for xy in reply["shapes"]["0/0"]["points"] for n in xy])


def main(output):
    output.mkdir(parents=True)
    poses = samples()
    report = {"dot": dot(output), "addresses": poses, "max_absolute_error": {}}
    for stage, axes, data in stages():
        if stage == "base":
            scene = proxy(data[0, 0]["points"])
        curves = {"table": []}
        for x, y, blink in poses:
            row = table.blend(axes, data, x, y)
            row[1] += 4*blink
            curves["table"].append(row)
        for kind in ("ordinary", "sdk"):
            path = output / f"{stage}-{kind}.nothing"
            path.write_text(table.encode(scene, {"probe": data}, axes, kind))
            curves[f"{kind}-preview"], curves[f"{kind}-n4"] = zip(*read_positions(path, poses))
        reference = [oracle(axes, data, *pose) for pose in poses]
        errors = report["max_absolute_error"][stage] = {}
        for name, rows in curves.items():
            errors[name] = max(abs(u-v) for a, b in zip(rows, reference, strict=True)
                               for u, v in zip(a, b, strict=True))
            assert errors[name] < 1e-9, (stage, name, errors[name])
        if stage == "base":
            base = curves
        if stage in ("corner", "neutral", "inserted"):
            for name, rows in curves.items():
                for (x, y, _), old, new in zip(poses, base[name], rows, strict=True):
                    weight = {"corner": min(1, max(0, x))*min(1, max(0, y)),
                              "neutral": max(0, 1-abs(x))*max(0, 1-abs(y)), "inserted": 0}[stage]
                    expected = [8*weight, -8*weight, 0, 0, 0, 0]
                    assert max(abs(b-a-d) for a, b, d in zip(old, new, expected)) < 1e-9
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    count = len(report["max_absolute_error"])
    print(f"{len(poses)} poses per stage across {count} stages, four RFC dot rows before and after.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    main(parser.parse_args().output.resolve())
