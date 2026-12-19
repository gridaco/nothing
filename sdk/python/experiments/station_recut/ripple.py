"""Check the native editor's tail edits on copies of the original Station film."""

import os
import argparse
import json
from pathlib import Path
from shutil import copytree
from subprocess import PIPE, Popen, check_output
from tempfile import TemporaryDirectory


RUNTIME = Path(__file__).resolve().parents[4] / "runtime"
CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or RUNTIME / "target/release/nothing"


def check(project, mode, blocked=False):
    index = project / "composition.timeline"
    if blocked:
        # Starts before the old cut, so a ripple leaves it on V2.
        window = "[270,384) V1 window.nothing"
        rows = index.read_text()
        assert rows.count(window) == 1
        index.write_text(rows.replace(window, "[264,282) V2 crossing.nothing\n" + window))
    before = index.read_bytes()
    with Popen([CLI, "editor", project], stdin=PIPE, stdout=PIPE, text=True) as editor:
        def request(seq, op, **fields):
            print(json.dumps(dict(id=seq, op=op, **fields)), file=editor.stdin, flush=True)
            for line in editor.stdout:
                reply = json.loads(line)
                if reply.get("id") == seq:
                    return reply
            raise RuntimeError("editor exited before replying")

        initial = request(0, "getState")["result"]
        sign = next(m for m in initial["markers"] if m["id"] == "check")
        assert sign["visible"] and sign["exactStart"] == "258"
        if blocked:
            reply = request(
                1, "movePlacement", revision=0, occurrence="V2:caption.nothing@282",
                start=270, track="V2",
            )
            assert reply["error"]["code"] == "operationFailed", reply
            assert "overlapping V2" in reply["error"]["message"]
            state = request(2, "getState")["result"]
            assert state["revision"] == 0 and not state["canUndo"]
            assert index.read_bytes() == before

        edit = request(
            3, "movePlacement", revision=0, occurrence="V1:sign.nothing@210",
            edge="end", end=258, mode=mode,
        )
        assert not edit["result"]["state"]["dirty"], edit
        # Reopen the saved edit independently before undoing the entire move.
        film = json.loads(check_output([CLI, "inspect", project]))
        undo = request(4, "undo", revision=1)
        assert not undo["result"]["state"]["canUndo"] and index.read_bytes() == before

    shift = 12 if mode == "ripple" else 0
    expected = {
        ("V1", "crossing.nothing"): [0, 120],
        ("V1", "express.nothing"): [120, 210],
        ("V1", "sign.nothing"): [210, 258],
        ("V1", "window.nothing"): [270 - shift, 384 - shift],
        ("V1", "harbor.nothing"): [384 - shift, 504 - shift],
        ("V3" if blocked else "V2", "caption.nothing"): [282 - shift, 354 - shift],
        ("A1", "bed.wav"): [0, 504],
        ("A2", "air.wav"): [300 - shift, 312 - shift],
    }
    if blocked:
        expected["V2", "crossing.nothing"] = [264, 282]
    actual = {(p["track"], p["definition"]): p["project"] for p in film["placements"]}
    assert film["fps"] == [24, 1] and film["duration"] == 504
    assert actual == expected and len(film["placements"]) == len(expected), actual
    markers = {m["id"]: (m["exactStart"], m["visible"]) for m in film["markerOccurrences"]}
    assert markers == {
        "crossing": ("0", True), "window": ("270", True), "harbor": ("384", True),
        "review": ("300", True), "check": ("258", False),
    }, markers
    print(mode, "with V2 collision" if blocked else "without collision", "passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    original = parser.parse_args().original
    if not (original / "composition.timeline").is_file():
        parser.error("expected the original Station project directory")
    with TemporaryDirectory() as root:
        for mode in ("trim", "ripple"):
            check(copytree(original, Path(root) / mode), mode)
        check(copytree(original, Path(root) / "collision"), "ripple", blocked=True)
