"""Compare strict Metal frames with both cuts and probe live editor reloads.

From runtime/ with Pillow, host-audio and skia-gpu, use a new output directory:
PYTHONPATH=../sdk/python python -B -m experiments.swing_pair.pictures CASES OUTPUT
"""

import json
import os
import sys
from pathlib import Path
from shutil import copytree
from subprocess import run

from PIL import Image

from ..producer_handoff.cold_seek import CLI, editor

SOURCE = "swing.nothing"
INDEX = "composition.timeline"
# The editor exposes at most 64 pixels. Cross both edges near the bob's tip.
POINTS = [(x, 70) for x in range(92, 156)]


def render(film, out, frames):
    order = ",".join(map(str, frames))
    run([CLI, "render", "--strict", film, "--frames", order, "--out", out], check=True)
    receipt = json.loads((out / "receipt.json").read_bytes())
    assert "Metal" in receipt["adapter"] and not receipt["diagnostics"]
    for f, row in zip(frames, receipt["frames"], strict=True):
        assert not row["diagnostics"] and row["render"]["painter"] == "gpu"
        assert row["trace"]["request"]["timeline_frame"] == f
        with Image.open(out / row["file"]) as image:
            assert image.size == (200, 100)
            yield image.convert("RGBA")


def playback(case, out):
    out.mkdir()
    seeks = [4, 1, 24, 24]
    source = list(render(case / SOURCE, out / "source", [*range(49), *seeks]))
    assert source[49:] == [source[f] for f in seeks]
    # V2's white background hides V1. Keep each original track when isolating.
    lines = (case / INDEX).read_text().splitlines(keepends=True)
    order = [*range(25), 24, 20, 1, 0, 0]
    probes = {}
    for name, offset in (("V1", 24), ("V2", 4), ("pair", 4)):
        film = copytree(case, out / name)
        if name != "pair":
            kept = [s for s in lines if not s.startswith("[") or name in s]
            (film / INDEX).write_text("".join(kept))
        actual = render(film, out / f"{name}-frames", order)
        for f, image in zip(order, actual, strict=True):
            assert image == source[f + offset], (case, name, f)
        probes[name] = [
            [list(frame.getpixel(p)) for p in POINTS] for frame in source[offset : offset + 25]
        ]
    return probes


def live(film, expected, rest):
    path = film / SOURCE
    original = path.read_bytes()
    index = (film / INDEX).read_bytes()
    log = []
    with editor(film) as (request, _):
        revision = request("getState")["result"]["revision"]

        def picture(case, frame):
            state = request("seek", frame=frame)["result"]
            assert state["revision"] == revision and state["frame"] == frame
            reply = request("render", revision=revision, frame=frame, points=POINTS)
            result = reply["result"]
            trace = result["trace"]
            assert trace["revision"] == revision and result["frame"] == frame
            assert result["pixels"] == expected[case][frame], (film, case, frame)
            hit = trace["reused_composite"]
            log.append(
                dict(
                    case=case,
                    revision=revision,
                    frame=frame,
                    reused_composite=hit,
                    changed_from_rest=sum(
                        a != b for a, b in zip(result["pixels"], expected["rest"][frame])
                    ),
                )
            )
            return hit

        for case, data in (("step", None), ("rest", rest), ("step", original)):
            if data is not None:
                path.write_bytes(data)
                reply = request("reload", revision=revision)
                if "error" in reply:  # The watcher can win the race with reload.
                    assert reply["error"]["code"] == "staleRevision", reply
                state = request("getState")["result"]
                assert state["frame"] == 0 and state["revision"] > revision
                revision = state["revision"]
            # Reload can install a freshly composed parked picture at 0.
            picture(case, 0)
            assert picture(case, 0)
            assert not picture(case, 24)
            assert not picture(case, 1)
            assert picture(case, 0)
            if data is None:
                path.write_bytes(b"<scene")
                rejected = request("reload", revision=revision)["error"]
                assert rejected["code"] == "operationFailed" and SOURCE in rejected["message"]
                assert picture(case, 0)
                assert not picture(case, 20)
                assert picture(case, 0)
    assert path.read_bytes() == original and (film / INDEX).read_bytes() == index
    return dict(rejected=rejected, pictures=log)


def verify(cases, out):
    out.mkdir(parents=True)
    step, rest = cases / "step", cases / "rest"
    assert (step / INDEX).read_bytes() == (rest / INDEX).read_bytes()
    before = playback(step, out / "step")
    after = playback(rest, out / "rest")
    assert before["V1"][0] != before["V2"][0]
    report = {}
    for name in before:
        assert all(a != b for a, b in zip(before[name], after[name], strict=True))
        assert all(row == after["V1"][0] for row in after[name])
        film = copytree(out / "step" / name, out / f"live-{name}")
        expected = {"step": before[name], "rest": after[name]}
        report[name] = live(film, expected, (rest / SOURCE).read_bytes())
    (out / "editor.json").write_text(json.dumps(report, indent=2) + "\n")
    print(out / "editor.json")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    os.environ.setdefault("SDL_AUDIODRIVER", "dummy")
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
