#!/usr/bin/env python3
"""Time one step of a drag in the picture, on a short film and on a long one.

Run from the repository root after an optimized build:

    cargo build --release --features host-audio,native-decode --bin n4
    python3 spikes/engine/tests/measure_transform_drag.py [path/to/n4]

Each step of a drag rewrites one value in an artwork file, and the engine then
reads the whole film again before it draws. This measures that step through the
headless editor, which is what the Electron host waits for between two pictures
of a drag. The long film is generated: an hour at 24 frames a second, with a
shot every two and a half seconds and an overlay over every other shot.
"""
import json
import pathlib
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[3]
ENGINE = ROOT / "spikes/engine/target/release/n4"

CARD = """<sequence background="#{ground}">
  <rect name="Plate" position="{x} 120" width="320" height="160" fill="#ffba64"/>
  <g name="Marks" position="80 360">
    <rect name="Rule" width="640" height="6" fill="#ef713d"/>
    <rect name="Tick" position="{x} 20" width="12" height="40" fill="#264c52"/>
  </g>
</sequence>
"""

STRAP = """<sequence>
  <rect name="Strap" position="60 440" width="{width}" height="48" corner-radius="8" fill="#172e37"/>
</sequence>
"""


def long_film(folder: pathlib.Path, minutes: int = 60) -> tuple[int, int]:
    """An hour of shots and overlays over forty artwork files. Returns rows and files."""
    shots, straps = 30, 10
    for index in range(shots):
        ground = f"{16 + index * 5:02x}{32 + index * 3:02x}{48 + index * 2:02x}"
        (folder / f"card{index}.xml").write_text(CARD.format(ground=ground, x=40 + index * 7))
    for index in range(straps):
        (folder / f"strap{index}.xml").write_text(STRAP.format(width=200 + index * 30))
    rows = ["composition fps 24/1 size 960x540"]
    length, count = 60, minutes * 60 * 24 // 60
    for shot in range(count):
        start = shot * length
        rows.append(f"[{start},{start + length}) V1 card{shot % shots}")
        if shot % 2 == 0:
            rows.append(f"[{start + 6},{start + 54}) V2 strap{shot % straps}")
    (folder / "composition.n4").write_text("\n".join(rows) + "\n")
    return len(rows) - 1, shots + straps


class Editor:
    def __init__(self, engine: pathlib.Path, film: pathlib.Path):
        self.process = subprocess.Popen(
            [str(engine), "editor", str(film)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        )
        self.serial = 0
        self.revision = 0

    def ask(self, op: str, **fields):
        self.serial += 1
        request = {"id": self.serial, "op": op, **fields}
        if op != "getState":
            request["revision"] = self.revision
        self.process.stdin.write(json.dumps(request) + "\n")
        self.process.stdin.flush()
        reply = json.loads(self.process.stdout.readline())
        if "error" in reply:
            raise RuntimeError(f"{op}: {reply['error']}")
        result = reply["result"]
        state = result.get("state", result)
        self.revision = state.get("revision", self.revision)
        return result

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=30)


def measure(engine: pathlib.Path, film: pathlib.Path, occurrence: str, point: list[float], steps: int = 40):
    opened = time.perf_counter()
    editor = Editor(engine, film)
    editor.ask("getState")
    opening = time.perf_counter() - opened
    held = editor.ask("beginTransform", frame=0, point=point, pixel=1)
    assert held["transform"] and held["transform"]["kind"] == "move", held["transform"]
    assert held["selection"]["occurrence"] == occurrence, held["selection"]
    times = []
    for step in range(1, steps + 1):
        began = time.perf_counter()
        editor.ask("updateTransform", point=[point[0] + step * 1.5, point[1] + step])
        times.append((time.perf_counter() - began) * 1000)
    editor.ask("finishTransform")
    editor.close()
    times.sort()
    return opening, statistics.median(times), times[int(len(times) * 0.95) - 1], times[-1]


def main():
    engine = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ENGINE
    if not engine.exists():
        sys.exit(f"build the engine first: {engine} is missing")
    print(f"{'film':<28}{'rows':>6}{'files':>7}{'open ms':>9}{'step ms: median':>17}{'95th':>7}{'worst':>7}")
    atlas = ROOT / "spikes/examples/signal-atlas"
    with tempfile.TemporaryDirectory() as scratch:
        # The example is copied, so a step that writes never touches it.
        copy = pathlib.Path(scratch) / "atlas"
        subprocess.run(["cp", "-R", str(atlas), str(copy)], check=True)
        opening, median, high, worst = measure(engine, copy, "V1:survey@0", [120.0, 410.0])
        print(f"{'Signal Atlas, 8 seconds':<28}{10:>6}{6:>7}{opening * 1000:>9.0f}{median:>17.1f}{high:>7.1f}{worst:>7.1f}")
        long = pathlib.Path(scratch) / "hour"
        long.mkdir()
        rows, files = long_film(long)
        opening, median, high, worst = measure(engine, long, "V1:card0@0", [200.0, 200.0])
        print(f"{'Generated, one hour':<28}{rows:>6}{files:>7}{opening * 1000:>9.0f}{median:>17.1f}{high:>7.1f}{worst:>7.1f}")


if __name__ == "__main__":
    main()
