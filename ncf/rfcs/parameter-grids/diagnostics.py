"""Exercise RFC 198 controls against the unchanged Level 1 readers."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
NCF = HERE.parents[1]
PREVIEW = NCF / "target/release/ncf-preview"
NATIVE = NCF.parent / "runtime/target/release/examples/rig_cases"
sys.path.insert(0, str(NCF / "conformance"))
from check_shape_keys import read_png


def controls():
    """Expected ink position at turn = pitch = 1, or a reason for refusal."""
    dot = (HERE / "dot.nothing").read_text()
    target = next(line for line in dot.splitlines() if 'morph="right-up"' in line)
    yield "ordinary", dot, (56, 24)
    yield "missing", dot.replace(target, ""), (40, 40)
    yield "missing-y", dot.replace(target, target.replace(' translate-y="24"', "")), (56, 40)
    yield "duplicate", dot.replace(target, target + "\n" + target), "second target"
    # The same product under a distinct ID adds the same offset a second time.
    product = next(line for line in dot.splitlines() if 'id="right-up"' in line)
    twice = dot.replace(product, product + "\n" + product.replace("right-up", "again"))
    second = target.replace("right-up", "again")
    yield "same-inputs", twice.replace(target, target + "\n" + second), (72, 8)
    yield "unknown", dot.replace('morph="right-up"', 'morph="lost"'), 'id "lost"'
    shape = '<shape translate-x="0">\n        <morph-target morph="right-up" translate-x="8"/>'
    yield "illegal", dot.replace("<shape>", shape), "cannot set translate-x"
    points = ('<polygon points="0,0 6,0 6,6 0,6">\n'
              '          <morph-target morph="right-up" points="0,0 6,0 6,6"/>\n'
              '        </polygon>')
    yield "point-count", dot.replace('<circle r="3"/>', points), "point count differs"
    sequence = '<sequence begin="0f" dur="24f" source-start="0s">'
    split = dot.replace('<group translate-x', sequence + '\n    <group translate-x')
    split = split.replace("    </group>", "    </group>\n    </sequence>")
    yield "timeline", split, "outside the sequence"
    drive = '<morph id="right"><drive morph="turn"'
    yield "cycle", dot.replace(drive, drive.replace("turn", "right-up")), "cycle"

    labels = ('grid="A" column="B" row="C" x-morph="D" y-morph="E" '
              'x-at="F" y-at="G" x-keys="H" y-keys="I"')
    yield "rig-labels", dot.replace("<shape>", f"<shape {labels}>"), (56, 24)
    plain = re.sub(r"^ +<morph.*\n", "", dot, flags=re.M)
    yield "legacy-labels", plain.replace("<shape>", f"<shape {labels}>"), (40, 40)
    blocks = re.findall(r"```xml\n(.*?)\n```", (HERE / "README.md").read_text(), re.S)
    candidate, = (s for s in blocks if "<morph-grid " in s)
    yield "candidate", candidate + "\n", "<morph-grid>: unexpected element"


PROBES = [(56, 24), (40, 40), (56, 40), (72, 8)]


def ink(blocks):
    """Only one of the four probe blocks should be inside the radius-3 dot."""
    hit, = (point for point, block in zip(PROBES, blocks, strict=True)
            if all(pixel[3] == 255 for pixel in block))
    return hit


def preview(path, inputs):
    args = [item for value in inputs for item in ("--set", value)]
    process = subprocess.run([PREVIEW, path, "--frame", "0", "--png", *args], capture_output=True)
    if process.returncode:
        return process.stderr.decode().strip()
    pixels = read_png(process.stdout)
    return ink([[pixels[j][i] for j in (y - 1, y) for i in (x - 1, x)] for x, y in PROBES])


def native(path, inputs):
    probe = dict(frame=0, shapes=[], pixels=PROBES, render=True)
    query = dict(path=str(path), sets=inputs, probes=[probe], headless=True)
    reply = json.loads(subprocess.check_output([NATIVE], text=True, input=json.dumps(query) + "\n"))
    if "results" in reply:
        reply, = reply["results"]
    if "pixels" in reply:
        return ink(reply["pixels"])
    return reply.get("refusal") or reply["error"]


def main(output):
    output.mkdir(parents=True)
    report = {}
    failures = []
    for name, source, expected in controls():
        path = output / f"{name}.nothing"
        path.write_text(source)
        inputs = [] if name == "legacy-labels" else ["turn=1", "pitch=1"]
        row = report[name] = {}
        for reader in (preview, native):
            value = reader(path, inputs)
            if isinstance(value, str):
                value = value.replace(str(output) + "/", "")
                located = re.search(re.escape(path.name) + r":\d+:\d+:", value)
                ok = isinstance(expected, str) and expected in value and located
                row[reader.__name__] = {"refusal": value}
            else:
                ok = value == expected
                row[reader.__name__] = {"ink": value}
            if not ok:
                failures.append(f"{name} {reader.__name__}: {value!r}, expected {expected!r}")
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit("\n".join(failures))
    print(f"{len(report)} diagnostic controls passed in preview and headless N4.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for input scenes and report.json")
    main(parser.parse_args().output.resolve())
