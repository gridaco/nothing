#!/usr/bin/env python3
"""Replay ordinary moves and viewport drags against the headless editor."""

import argparse
from dataclasses import dataclass
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ENGINE = ROOT / "target/release/n4"
SIZE = (960, 540)
FRAME = 42
# Use a tight snap radius so the translation is the same as the exact nudge.
PIXEL = 0.000001
ROWS_PER_HOUR = 60 * 60 * 24 // 60

CARD = """<sequence background="#263448">
  <rect name="Plate" position="90 120" width="240" height="160" fill="#ffba64"/>
  <rect name="Rule" position="80 360" width="640" height="6" fill="#ef713d"/>
</sequence>
"""


@dataclass(frozen=True)
class Workload:
    name: str
    source: Path
    artwork: str
    layer: dict
    press: tuple[int, int]
    index_rows: int


def generated_film(folder, long):
    """Keep the active definition and its only occurrence identical."""
    folder.mkdir()
    (folder / "card.xml").write_text(CARD)
    rows = ["composition fps 24/1 size 960x540", "[0,60) V1 card"]
    if long:
        for index in range(40):
            (folder / f"inactive-{index}.xml").write_text(
                CARD.replace("#263448", f"#{40 + index:02x}3448")
            )
        for shot in range(1, ROWS_PER_HOUR):
            start = shot * 60
            rows.append(f"[{start},{start + 60}) V1 inactive-{shot % 40}")
    (folder / "composition.n4").write_text("\n".join(rows) + "\n")
    return Workload(
        folder.name, folder, "card.xml", {"occurrence": "V1:card@0", "layers": [0]},
        (200, 200), len(rows) - 1,
    )


class Editor:
    def __init__(self, engine, film):
        self.stderr = tempfile.TemporaryFile(mode="w+t")
        self.process = subprocess.Popen(
            [engine, "editor", film], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=self.stderr, text=True,
        )
        self.serial = 0
        self.revision = None

    def __enter__(self):
        return self

    def __exit__(self, exc_type, *_):
        try:
            self.process.stdin.close()
            self.process.wait(timeout=30)
            if exc_type is None and self.process.returncode:
                self.stderr.seek(0)
                raise RuntimeError(f"editor exited with {self.process.returncode}\n{self.stderr.read().strip()}")
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            if exc_type is None:
                raise
        finally:
            self.process.stdout.close()
            self.stderr.close()

    def ask(self, op, **fields):
        self.serial += 1
        request = {"id": self.serial, "op": op, **fields}
        if self.revision is not None:
            request["revision"] = self.revision
        self.process.stdin.write(json.dumps(request) + "\n")
        self.process.stdin.flush()
        for line in self.process.stdout:
            reply = json.loads(line)
            if reply.get("id") == self.serial:
                break
            if reply.get("id") is not None:
                raise RuntimeError(f"{op}: unexpected reply {reply}")
        else:
            self.stderr.seek(0)
            raise RuntimeError(f"{op}: editor closed the pipe\n{self.stderr.read().strip()}")
        if "error" in reply:
            raise RuntimeError(f"{op}: {reply['error']}")
        result = reply["result"]
        self.revision = state(result).get("revision", self.revision)
        return result

    def sample(self, points, transform=None):
        args = {"frame": FRAME, "points": points}
        if transform and "gesture" in transform and "sequence" in transform:
            return self.ask(
                "transformPreview", **args, gesture=transform["gesture"],
                sequence=transform["sequence"],
            )
        return self.ask("render", **args)

    def viewport(self, phase, press, delta=0, **fields):
        point = [press[0] + delta, press[1]]
        if phase != "down":
            fields["travel"] = delta / PIXEL
        return self.ask(
            "viewportInput", phase=phase, frame=FRAME, pointer=1, point=point, **fields,
        )


def state(result):
    return result.get("state", result)


def now():
    return time.perf_counter_ns()


def elapsed_ms(start):
    return (now() - start) / 1_000_000


def measure(operation, *args, **kwargs):
    began = now()
    return operation(*args, **kwargs), elapsed_ms(began)


def picture_digest(picture):
    assert picture["size"] == list(SIZE), picture["size"]
    rgba = bytes(channel for pixel in picture["pixels"] for channel in pixel)
    return hashlib.sha256(rgba).hexdigest()


def witness_points(quad, delta, pose):
    """Sample a fixed grid and straddle the expected moving edge."""
    left, top = map(min, zip(*quad))
    right, bottom = map(max, zip(*quad))
    xs = range(max(0, math.floor(left)), min(SIZE[0], math.ceil(right + delta)))
    ys = range(max(0, math.floor(top)), min(SIZE[1], math.ceil(bottom)))
    assert len(xs) and len(ys), quad
    grid = [
        [xs[(i * len(xs)) // 8], ys[(j * len(ys)) // 7]]
        for j in range(7)
        for i in range(8)
    ]
    edge = math.floor(left) + pose
    middle = ys[len(ys) // 2]
    edge_probes = [[x, middle] for x in range(edge - 1, edge + 4) if 0 <= x < SIZE[0]]
    return grid + edge_probes + [[0, 0], [SIZE[0] - 1, SIZE[1] - 1]]


def check_pose(editor, workload, baseline, dx):
    geometry = editor.ask("layerGeometry", frame=FRAME, layer=workload.layer)
    actual = geometry["localToComposition"]
    expected = [baseline[0].copy(), baseline[1].copy()]
    expected[0][2] += dx
    for row, expected_row in zip(actual, expected, strict=True):
        assert all(
            math.isclose(value, target, rel_tol=0, abs_tol=0.000001)
            for value, target in zip(row, expected_row, strict=True)
        ), (actual, expected)


def revision_sample(editor, began, points, *, transform=None, edit=None):
    revision = editor.revision
    picture = editor.sample(points, transform)
    sample_ms = elapsed_ms(began)
    assert picture["revision"] == revision and picture["frame"] == FRAME, picture
    if transform and "sequence" in transform:
        assert picture["gesture"] == transform["gesture"], picture
        assert picture["sequence"] == transform["sequence"], picture
    sample = {
        "sample_ms": sample_ms,
        "revision": revision,
        "pixel_sha256": picture_digest(picture),
    }
    if "trace" in picture:
        sample["trace"] = picture["trace"]
    if edit and "picture_trace" in edit:
        sample["commit_trace"] = edit["picture_trace"]
    return sample


def nudge_trace(editor, distances, quad):
    samples = []
    previous = 0
    for dx in distances:
        points = witness_points(quad, distances[-1], dx)
        revision = editor.revision
        began = now()
        edit = editor.ask("nudgeSelection", frame=FRAME, delta=[dx - previous, 0])
        ack_ms = elapsed_ms(began)
        assert editor.revision == revision + 1, edit
        sample = revision_sample(editor, began, points, edit=edit)
        samples.append({"delta_x": dx, "ack_ms": ack_ms, **sample})
        previous = dx
    return samples


def drag_trace(editor, workload, distances, quad, source):
    revision = editor.revision
    original = source.read_bytes()
    down = state(editor.viewport("down", workload.press, pixel=PIXEL, time=0))
    assert down["selection"] == {"kind": "layer", **workload.layer}, down["selection"]
    samples = []
    last_sequence = 0
    for dx in distances[:-1]:
        points = witness_points(quad, distances[-1], dx)
        began = now()
        moved = state(editor.viewport("move", workload.press, dx))
        ack_ms = elapsed_ms(began)
        transform = moved["transform"]
        assert transform and transform["kind"] == "move", transform
        assert not moved["canUndo"], "a held gesture entered history"
        sequence = transform.get("sequence")
        if sequence is not None:
            assert editor.revision == revision, moved
            assert sequence > last_sequence, (last_sequence, sequence)
            last_sequence = sequence
        sample = revision_sample(editor, began, points, transform=transform)
        samples.append({"delta_x": dx, "ack_ms": ack_ms, "sequence": sequence, **sample})
    assert source.read_bytes() == original, "a held gesture wrote its artwork"
    before_release = editor.revision
    terminal = distances[-1]
    points = witness_points(quad, terminal, terminal)
    began = now()
    edit = editor.viewport("up", workload.press, terminal, time=1000)
    ack_ms = elapsed_ms(began)
    release = revision_sample(editor, began, points, edit=edit)
    ended = state(edit)
    assert ended["transform"] is None and ended["canUndo"], ended
    assert editor.revision == before_release + 1, ended
    return samples, {"delta_x": terminal, "ack_ms": ack_ms, **release}


def run_trace(engine, workload, directory, mode, distances):
    film = directory / mode
    shutil.copytree(workload.source, film)
    source = film / workload.artwork
    began = now()
    with Editor(engine, film) as editor:
        initial = editor.ask("getState")
        open_ms = elapsed_ms(began)
        editor.ask("seek", frame=FRAME)
        editor.ask("select", target={"kind": "layer", **workload.layer})
        geometry = editor.ask("layerGeometry", frame=FRAME, layer=workload.layer)
        quad = geometry["compositionQuad"]
        points = witness_points(quad, distances[-1], distances[-1])
        baseline = geometry["localToComposition"]
        original = source.read_bytes()
        editor.sample(points)
        warm_sample, warm_ms = measure(editor.sample, points)
        warm_picture = picture_digest(warm_sample)
        if mode == "nudge":
            samples = nudge_trace(editor, distances, quad)
            final = samples[-1]
            release = None
        else:
            samples, release = drag_trace(editor, workload, distances, quad, source)
            final = release
        assert warm_picture != final["pixel_sha256"], "no sampled pixel moved"
        check_pose(editor, workload, baseline, distances[-1])
        committed = source.read_bytes()
        assert committed != original, "the artwork did not change"
        if mode == "drag":
            undo = state(editor.ask("undo"))
            assert not undo["canUndo"], "the drag created more than one undo entry"
            assert source.read_bytes() == original, "undo did not restore the artwork"
            assert picture_digest(editor.sample(points)) == warm_picture
            editor.ask("redo")
            assert source.read_bytes() == committed, "redo did not restore the final artwork"

    with Editor(engine, film) as reopened:
        reopened.ask("getState")
        check_pose(reopened, workload, baseline, distances[-1])
        assert picture_digest(reopened.sample(points)) == final["pixel_sha256"], "fresh-render mismatch"

    return {
        "open_ms": open_ms,
        "warm_sample_ms": warm_ms,
        "warm_worker": warm_sample.get("trace", {}).get("worker"),
        "initial_revision": initial["revision"],
        "final_revision": final["revision"],
        "baseline_pixel_sha256": warm_picture,
        "authored_sha256": hashlib.sha256(committed).hexdigest(),
        "samples": samples,
        "release": release,
    }


def distribution(values):
    values = sorted(values)

    def percentile(fraction):
        return values[math.ceil(len(values) * fraction) - 1]

    return {
        "samples": len(values), "p50": statistics.median(values), "p95": percentile(0.95),
        "p99": percentile(0.99), "max": values[-1],
    }


def stage_summary(samples):
    times = {}
    for sample in samples:
        trace = sample.get("commit_trace", sample.get("trace", {}))
        microseconds = {"artwork_candidate": trace.get("artwork_candidate_us")}
        if not trace.get("reused_composite"):
            microseconds.update(
                setup=trace.get("setup_us"),
                compose=trace.get("compose_us"),
                submit_and_readback=trace.get("graphics", {}).get("submit_and_readback_us"),
            )
        for stage, value in microseconds.items():
            if value is not None:
                times.setdefault(stage, []).append(value / 1_000)
    return {stage: distribution(values) for stage, values in times.items()}


def summarize(pairs):
    result = {}
    for mode in ["nudge", "drag"]:
        runs = [pair[mode] for pair in pairs]
        samples = [sample for run in runs for sample in run["samples"]]
        result[mode] = {
            "warm_sample_ms": distribution([run["warm_sample_ms"] for run in runs]),
            "ack_ms": distribution([sample["ack_ms"] for sample in samples]),
            "sample_ms": distribution([sample["sample_ms"] for sample in samples]),
            "stage_ms": stage_summary(samples),
        }
    releases = [pair["drag"]["release"] for pair in pairs]
    for key in ["ack_ms", "sample_ms"]:
        result["drag"][f"release_{key}"] = distribution([release[key] for release in releases])
    result["drag"]["release_stage_ms"] = stage_summary(releases)
    return result


def run_pairs(engine, workload, directory, distances, repeat, require_warm_worker):
    directory.mkdir()
    pairs = []
    for number in range(repeat):
        run_dir = directory / str(number)
        # Alternate which path goes first to reduce systematic warm-up bias.
        modes = ["nudge", "drag"] if number % 2 == 0 else ["drag", "nudge"]
        pair = {mode: run_trace(engine, workload, run_dir, mode, distances) for mode in modes}
        drag = pair["drag"]
        drag_pictures = [sample["pixel_sha256"] for sample in [*drag["samples"], drag["release"]]]
        nudge_pictures = [sample["pixel_sha256"] for sample in pair["nudge"]["samples"]]
        for dx, drag_picture, nudge_picture in zip(distances, drag_pictures, nudge_pictures, strict=True):
            assert drag_picture == nudge_picture, f"drag and nudge pixels differ at {dx=}"
        assert drag["authored_sha256"] == pair["nudge"]["authored_sha256"], "authored results differ"
        if require_warm_worker:
            for mode, run in pair.items():
                releases = [run["release"]] if run["release"] else []
                commits = run["samples"] if mode == "nudge" else releases
                workers = {sample.get("trace", {}).get("worker") for sample in [*run["samples"], *releases]}
                workers.update(commit.get("commit_trace", {}).get("worker") for commit in commits)
                assert run["warm_worker"] is not None and workers == {run["warm_worker"]}, (
                    f"{workload.name}/{mode}: expected worker {run['warm_worker']}, got {workers}"
                )
        pairs.append(pair)
    return {"index_rows": workload.index_rows, "runs": pairs, "summary": summarize(pairs)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path, nargs="?", default=DEFAULT_ENGINE)
    parser.add_argument("--profile", default="release", help="Build profile to record in the report")
    parser.add_argument("--repeat", type=int, default=3, help="Fresh pairs of editor sessions per workload")
    parser.add_argument("--steps", type=int, default=40, help="Move samples per drag before the release")
    parser.add_argument("--report", type=Path, help="Write the timing and pixel trace as JSON")
    parser.add_argument(
        "--require-warm-worker", action="store_true",
        help="Require render traces with the same worker for warm-up, all poses, and release",
    )
    args = parser.parse_args()
    if not args.engine.is_file():
        parser.error(f"build n4 first: {args.engine} is missing")
    if not 2 <= args.steps <= 100 or args.repeat < 1:
        parser.error("choose 2 to 100 move steps and at least one repeat")
    engine = args.engine.resolve()
    with engine.open("rb") as executable:
        engine_hash = hashlib.file_digest(executable, "sha256").hexdigest()
    distances = [6 + step for step in range(args.steps)]
    # Release carries a distinct pose that was never sent as a move.
    distances.append(distances[-1] + 3)
    report = {
        "engine": str(engine),
        "engine_sha256": engine_hash,
        "profile": args.profile,
        "system": platform.platform(),
        "hardware": hardware(),
        "skia_gpu": os.environ.get("N4_SKIA_GPU", "default"),
        "frame": FRAME,
        "size": SIZE,
        "fps": 24,
        "repeats": args.repeat,
        "move_steps": args.steps,
        "viewport_pixel": PIXEL,
        "workloads": {},
    }
    with tempfile.TemporaryDirectory(prefix="n4-editor-latency-") as scratch:
        directory = Path(scratch)
        workloads = [
            generated_film(directory / "generated-short", long=False),
            generated_film(directory / "generated-hour", long=True),
            Workload(
                "signal-atlas", ROOT / "examples/signal-atlas", "survey.xml",
                {"occurrence": "V1:survey@0", "layers": [4]}, (120, 410), 10,
            ),
        ]
        print(f"{'workload':<19} {'rows':>5} {'nudge p50/p95':>17} {'move p50/p95':>17} {'release p50/p95':>17}", flush=True)
        for workload in workloads:
            outcome = run_pairs(
                engine, workload, directory / f"{workload.name}-runs",
                distances, args.repeat, args.require_warm_worker,
            )
            report["workloads"][workload.name] = outcome
            summary = outcome["summary"]
            values = [
                summary["nudge"]["sample_ms"], summary["drag"]["sample_ms"],
                summary["drag"]["release_sample_ms"],
            ]
            columns = [f"{value['p50']:.1f}/{value['p95']:.1f}" for value in values]
            print(f"{workload.name:<19} {workload.index_rows:>5} " + " ".join(f"{column:>17}" for column in columns), flush=True)
    if args.report:
        args.report.write_text(json.dumps(report, indent=2) + "\n")


def hardware():
    if platform.system() == "Darwin":
        probe = subprocess.run(
            ["sysctl", "-n", "machdep.cpu.brand_string"], capture_output=True, text=True,
        )
        if probe.returncode == 0:
            return probe.stdout.strip()
    return platform.processor() or platform.machine()


if __name__ == "__main__":
    main()
