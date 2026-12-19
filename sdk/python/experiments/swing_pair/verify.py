"""Compare native local turns with placed times, uninterrupted playback and a known step."""

from fractions import Fraction
from hashlib import sha256
import json
import math
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory

from .cases import FIXTURE, cut


ORDER = [0, 7, 0, 24, 4, 1, 20, 0]


def recurrence(jump):
    """The support velocity changes at simulation steps 10 and 11 only."""
    h, w = 1 / 240, 4 * math.pi
    angle = velocity = 0.0
    turns = [0.0]
    for step in range(1, 481):
        dx = {10: jump, 11: -jump}.get(step, 0)
        acceleration = dx / (48 * h**2) - w**2 * angle - 0.4 * w * velocity
        velocity += h * acceleration
        angle += h * velocity
        if step % 10 == 0:
            turns.append(math.degrees(angle))
    return turns


def probe(binary, project, mode, frames=(), *, refuse=()):
    result = run([binary, project, mode, *map(str, frames)], capture_output=True, text=True)
    if refuse:
        assert result.returncode and not result.stdout, result
        for detail in refuse:
            assert detail in result.stderr, result.stderr
        return result.stderr.strip()
    assert result.returncode == 0, result.stderr
    data = json.loads(result.stdout)
    index = (project / "composition.timeline").read_bytes()
    source = (project / "swing.nothing").read_bytes()
    assert data["revision"] == sha256(index + b"\0" + source).hexdigest()
    assert data["quantity"] == "local rotate" and data["unit"] == "clockwise degrees"
    assert data["owner"] == "bob" and data["source"] == "swing.nothing"
    assert data["history_supplied_from_frame"] == 0
    return data


def compare(binary, path, heads, expected):
    index, uses = cut(heads)
    assert index == (path / "composition.timeline").read_bytes()
    full = probe(binary, path, "full")["readings"]
    for i, (row, angle) in enumerate(zip(full, expected, strict=True)):
        assert row["source_frame"] == i and row["occurrence"] is None
        assert row["authored"] == 0 and abs(row["after_spring"] - angle) < 1e-6

    def batch(frames):
        data = probe(binary, path, "shared", frames)
        for mode in ("split", "fresh"):
            assert probe(binary, path, mode, frames) == data
        cues = ((f, use) for f in frames for use in uses)
        for (f, use), row in zip(cues, data["readings"], strict=True):
            time = use.source_time(f)
            local = time.frame(fps=24)
            assert row["project_frame"] == f and row["source_frame"] == local
            assert Fraction(row["source_seconds"]) == time.value
            assert row["occurrence"] == f"{use.track}:{use.source}@0"
            assert row["authored"] == 0
            assert row["after_spring"] == full[local]["after_spring"]
        return data

    batch(range(24, -1, -1))
    seeks = batch(ORDER)
    playback = batch(range(25))
    return dict(playback=playback, seeks=seeks)


def verify(binary, cases):
    step = recurrence(24)
    for line in FIXTURE.with_suffix(".expect").read_text().splitlines():
        if line.startswith("frame ") and ": angle " in line:
            _, frame, _, _, angle, *_ = line.split()
            assert abs(step[int(frame.rstrip(":"))] - float(angle)) < 1e-6
    results = {
        key: compare(binary, cases / key, (24, 4), angles)
        for key, angles in (("step", step), ("rest", recurrence(0)))
    }

    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        source, index = path / "swing.nothing", path / "composition.timeline"
        source.write_bytes(FIXTURE.read_bytes())
        index.write_bytes(cut((4, 24))[0])
        swapped = compare(binary, path, (4, 24), step)
        assert swapped["seeks"]["revision"] != results["step"]["seeks"]["revision"]
        index.write_bytes(cut()[0])
        source.write_bytes(
            FIXTURE.read_bytes().replace(b'frame="0" value="0"', b'frame="0" value="48"')
        )
        compare(binary, path, (24, 4), recurrence(-24))

        # Separate local rotation, spring offset and world angle. The support
        # translates horizontally and the two static rotations sum to zero.
        source.write_text(
            FIXTURE.read_text()
            .replace('id="base"', 'id="base" rotate="30"')
            .replace('id="bob"', 'id="bob" rotate="-30"')
        )
        tilted = probe(binary, path, "shared", ORDER)["readings"]
        for row in tilted:
            assert row["authored"] == -30
            assert abs(row["after_spring"] - (step[row["source_frame"]] - 30)) < 1e-6

        failures = {}
        failures["end"] = probe(binary, path, "shared", [0, 25, 0], refuse=("frame 25",))
        source.write_bytes(FIXTURE.read_bytes().replace(b'bones="bob"', b'bones="missing"'))
        failures["bone"] = probe(binary, path, "shared", [0], refuse=("missing",))
        # A singular pose before both cuts makes both readings unavailable.
        bad = FIXTURE.with_name("14-sample-refusals.nothing").read_text()
        source.write_text(bad)
        failures["history"] = probe(
            binary,
            path,
            "shared",
            [0],
            refuse=("V1:", "source 24", "step 20", "sample at frame 24"),
        )
        source.write_text(bad.replace('reach="48"', 'reach="48" resets="3f"'))
        fixed = probe(binary, path, "shared", [0])["readings"]
        assert [r["after_spring"] for r in fixed] == [0, 0]
        # Only V2 reads the bad step. Never publish a plausible partial pair.
        index.write_bytes(cut((24, 2))[0])
        failures["one"] = probe(
            binary, path, "shared", [0], refuse=("V2:", "source 2", "step 20", "sample at frame 2")
        )
        results["refused"] = failures
    return results


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    print(json.dumps(verify(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
