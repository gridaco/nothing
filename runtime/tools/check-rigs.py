r"""Check Nothing against the NCF character and rig motion cases.

From runtime/ with the native build dependencies, run the CPU painter without a
graphics adapter (including on Linux CI)

    cargo build --locked -p nothing-engine --example rig_cases --no-default-features
    python3 tools/check-rigs.py --headless

On a Mac with Metal, test the full compositor

    export LIBRARY_PATH="$(sdl2-config --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
    cargo build --locked -p nothing-engine --example rig_cases --no-default-features \
        --features skia-gpu,host-audio,native-decode
    python3 tools/check-rigs.py
    NOTHING_SKIA_GPU=0 python3 tools/check-rigs.py painted-meshes draw-order/01-sandwich

Use --binary PATH for another build. Cases are suite names or suite/stem.
The helper checks document refusals before sampling. For frame refusals and
pixel probes it runs the native renderer, including host bindings. By default
this requires the strict compositor. With --headless it checks the standalone
scene's premultiplied sRGB artwork before composition. There is no fallback.
Point and angle probes read Nothing's sampled contours and transforms. The NCF
reader supplies only the expectation parser and comparison math.
"""

import argparse
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

RUNTIME = Path(__file__).resolve().parents[1]
CASES = RUNTIME.parent / "ncf/conformance"
sys.dont_write_bytecode = True
sys.path.insert(0, str(CASES))
from check_shape_keys import IDENTITY, compose, path_points, variants, wrap

SUITES = ("shape-keys", "skinning", "correctives", "ik", "springs", "painted-meshes", "still-images",
          "draw-order", "poses", "clips", "parameters", "physics", "performances")


def request(frame, checks):
    shapes, pixels = set(), []
    for _, (kind, *data) in checks:
        if kind in ("angle", "point"):
            shapes.add(data[0])
        elif kind in ("ink", "clear"):
            x, y = data[:2]
            if x != int(x) or y != int(y):
                raise ValueError("pixel probes must sit on pixel corners")
            pixels.append([int(x), int(y)])
        elif kind != "diag" or len(checks) != 1:
            raise ValueError(f"unexpected probe combination: {checks}")
    return dict(frame=frame, shapes=sorted(shapes), pixels=pixels,
                render=bool(pixels) or checks[0][1][0] == "diag")


def refusal(where, spot, message, response):
    # The native diagnostic has "line:column <tag>". The motion evaluator
    # includes a colon after the column. Both must locate the expected node.
    pattern = rf"(?:^|:){spot}:? <[\w-]+>: .*" + ".*".join(map(re.escape, message.split("…")))
    got = response.get("refusal", "")
    if not re.search(pattern, got):
        return [f"{where}: expected {spot} {message!r}, got {got or 'accepted'}"]
    return []


def compare(frame, checks, result):
    if checks[0][1][0] == "diag":
        return refusal(checks[0][0], *checks[0][1][1:], result)
    if "refusal" in result:
        return [f"{checks[0][0]}: frame {frame}: {result['refusal']}"]
    errors = []
    pixels = iter(result["pixels"])
    for where, (kind, *data) in checks:
        if kind in ("ink", "clear"):
            x, y, rgb = data
            want, got = [*rgb, 255], next(pixels)
            good = len(got) == 4 and all(len(p) == 4 and all(
                abs(a - b) <= 2 for a, b in zip(p, want)) for p in got)
            label = f"{kind} ({x:g}, {y:g})"
        else:
            address = data[0]
            shape = result["shapes"][address]
            matrix = IDENTITY
            for local in shape["maps"]:
                matrix = compose(matrix, local)
            a, b, c, d, e, f = matrix
            if kind == "angle":
                _, want, tolerance = data
                got = math.degrees(math.atan2(b, a))
                good = abs(wrap(got - want)) <= tolerance
                label = f"angle {address} (±{tolerance:g})"
            else:
                _, index, *want = data
                points = path_points(shape["path"]) if "path" in shape else shape["points"]
                got = []
                if 1 <= index <= len(points):
                    x, y = points[index - 1]
                    got = [a*x + c*y + e, b*x + d*y + f]
                good = bool(got) and all(abs(x - y) <= 0.01 for x, y in zip(got, want))
                label = f"point {address} {index}"
        if not good:
            errors.append(f"{where}: frame {frame}: {label} expected {want}, got {got}")
    return errors


def check(reader, scene, painters, headless):
    original, edits = variants(scene)
    count, errors = 0, []
    for (source, args), case in edits.items():
        frames, diags = case["frames"], case["diags"]
        if not frames and not diags and source == original and not args:
            continue
        if (bool(frames) == bool(diags) or len(diags) > 1 or
                len(args) % 2 or any(flag != "--set" for flag in args[::2])):
            raise ValueError(f"{scene.name}: invalid expectations or arguments")
        count += len(diags) + sum(map(len, frames.values()))
        scene.write_text(source)  # Only the temporary copy is edited.
        probes = [request(f, checks) for f, checks in frames.items()]
        payload = dict(path=str(scene), sets=args[1::2], probes=probes, headless=headless)
        where = (diags or next(iter(frames.values())))[0][0]
        print(json.dumps(payload), file=reader.stdin, flush=True)
        line = reader.stdout.readline()
        if not line:
            raise SystemExit(f"{where}: native adapter stopped (exit {reader.wait()})")
        response = json.loads(line)
        if "error" in response:
            errors.append(f"{where}: native adapter failed: {response['error']}")
        elif diags:
            errors += refusal(*diags[0], response)
        elif "refusal" in response:
            errors.append(f"{where}: unexpected document refusal: {response['refusal']}")
        elif len(response["results"]) != len(frames):
            errors.append(f"{where}: missing or extra frame results")
        else:
            for (frame, checks), result in zip(frames.items(), response["results"]):
                if result.get("painter"):
                    painters.add(result["painter"])
                if result.get("pixels") and (result.get("painter") == "headless-cpu") != headless:
                    errors.append(f"{checks[0][0]}: frame {frame}: unexpected rendering mode")
                errors += compare(frame, checks, result)
    scene.write_text(original)
    return count, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--binary", type=Path, default=RUNTIME / "target/debug/examples/rig_cases")
    parser.add_argument("--headless", action="store_true",
                        help="paint the native NCF scene on CPU without the GPU compositor")
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args()
    if not args.binary.is_file():
        parser.error(f"build the rig_cases example first (missing {args.binary})")
    cases = []
    for suite in SUITES:
        scenes = sorted((CASES / suite).glob("*.nothing"))
        if not scenes or {p.with_suffix(".expect") for p in scenes} != set((CASES / suite).glob("*.expect")):
            parser.error(f"{suite}: expected matching .nothing and .expect files")
        cases.extend(f"{suite}/{p.stem}" for p in scenes)
    unknown = set(args.cases).difference(cases, SUITES)
    if unknown:
        parser.error(f"unknown cases: {sorted(unknown)}")
    painters = set()
    tested = total = failures = 0
    with TemporaryDirectory() as temp, subprocess.Popen(
            [args.binary.resolve()], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as reader:
        for case in cases:
            suite, name = case.split("/")
            if args.cases and suite not in args.cases and case not in args.cases:
                continue
            work = Path(temp) / suite
            if not work.exists():
                shutil.copytree(CASES / suite, work)
            count, errors = check(reader, work / f"{name}.nothing", painters, args.headless)
            tested += 1
            total += count
            failures += len(errors)
            print(f"{case}: {count} expectations, {'FAILED' if errors else 'ok'}", flush=True)
            for error in errors:
                print(f"  {error}")
    if reader.returncode:
        raise SystemExit(f"native adapter stopped (exit {reader.returncode})")
    print(f"Nothing: {tested} cases, {total} expectations, {failures} failures. "
          f"Artwork painters: {', '.join(sorted(painters)) or 'none'}")
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
