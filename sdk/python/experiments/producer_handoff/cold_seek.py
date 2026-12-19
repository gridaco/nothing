"""Probe a linked movie after rejected reloads in the native Nothing editor.

From runtime/ on macOS with Metal, FFmpeg, ffprobe, lsof and a release CLI built
with host-audio and native-decode, run with assertions and a new destination.
    python -IB ../sdk/python/experiments/producer_handoff/cold_seek.py .local/cold-seek

All generated footage is synthetic, silent and dedicated under CC0 1.0.
"""

import json
import os
import shutil
import subprocess
import sys
from contextlib import contextmanager
from pathlib import Path

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or "target/release/nothing"
PARK, FAR, CARD = 12, 371, 384
POINTS = [(56 + 64 * i, 72) for i in range(9)] + [(320, 180)]
TIMELINE = """#timeline 0.9
composition fps 24/1 size 640x360
[0,384) V1 shot.nothing
[384,385) V1 card.nothing
"""


def encode(movie, color):
    # Nine cells encode every source ordinal independently of the take color.
    cells = [
        f"drawbox=x={32 + 64 * i}:y=48:w=48:h=48:color=white:t=fill:enable='bitand(n,{1 << i})'"
        for i in range(9)
    ]
    source = ",".join([f"color=c={color}:s=640x360:r=24:d=16", *cells])
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-n",
            "-f",
            "lavfi",
            "-i",
            source,
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "24",
            "-vf",
            "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
            "-x264-params",
            "colorprim=bt709:transfer=bt709:colormatrix=bt709",
            movie,
        ],
        check=True,
    )


def point_to(film, movie):
    pending = film / "shot.tmp"
    pending.write_text(
        '<scene width="640" height="360" frame-rate="24">'
        f'<sequence href="{movie}" begin="0s" dur="16s" source-start="0s"/></scene>\n'
    )
    pending.replace(film / "shot.nothing")


@contextmanager
def editor(film):
    with subprocess.Popen(
        [CLI, "editor", film], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
    ) as child:
        serial = 0

        def request(op, **args):
            nonlocal serial
            serial += 1
            print(json.dumps(dict(id=serial, op=op, **args)), file=child.stdin, flush=True)
            for line in child.stdout:
                reply = json.loads(line)
                if reply.get("event") == "stateChanged":
                    continue
                assert reply["id"] == serial
                return reply
            raise RuntimeError("Nothing editor exited before answering")

        yield request, child.pid
    assert child.returncode == 0


def movie_open(pid, movie):
    # Check the native editor's own descriptors at each transition.
    names = subprocess.check_output(["lsof", "-nP", "-p", str(pid), "-Fn"], text=True)
    return f"n{movie.resolve()}" in names.splitlines()


def picture(request, frame, revision):
    state = request("seek", frame=frame)["result"]
    assert state["revision"] == revision and state["frame"] == frame
    return request("render", revision=revision, frame=frame, points=POINTS)


def sample(reply, frame):
    result = reply["result"]
    pixels = result["pixels"]
    assert result["frame"] == frame
    ordinal = sum((r > 210) << i for i, (r, *_) in enumerate(pixels[:-1]))
    assert ordinal == frame, (frame, pixels)
    return pixels


def fresh(film):
    with editor(film) as (request, _):
        revision = request("getState")["result"]["revision"]
        return [sample(picture(request, f, revision), f) for f in (PARK, FAR)]


def trial(root, protected):
    film = root / ("protected" if protected else "overwrite")
    film.mkdir()
    (film / "composition.timeline").write_text(TIMELINE)
    (film / "card.nothing").write_text(
        '<scene width="640" height="360" frame-rate="24" background="#3355FFFF"/>\n'
    )
    movie = film / "A.mp4"
    shutil.copyfile(root / "green.mp4", movie)
    point_to(film, movie.name)
    baseline = fresh(film)
    with editor(film) as (request, pid):
        revision = request("getState")["result"]["revision"]
        before = picture(request, PARK, revision)
        assert sample(before, PARK) == baseline[0]
        inspection = request("inspect")["result"]
        broken = film / "broken.mp4" if protected else movie
        broken.write_bytes(b"not an MP4")
        if protected:
            point_to(film, broken.name)
        rejected = request("reload", revision=revision)["error"]
        assert rejected["code"] == "operationFailed" and broken.name in rejected["message"]
        assert request("inspect")["result"] == inspection
        assert request("getState")["result"]["frame"] == PARK
        parked = picture(request, PARK, revision)
        assert sample(parked, PARK) == baseline[0]
        assert parked["result"]["trace"]["reused_composite"]

        # The intervening, uncached card removes the shot from the active
        # profiles. Prove the old descriptor was released before the seek.
        handles = {PARK: movie_open(pid, movie)}
        card = picture(request, CARD, revision)["result"]
        assert not card["trace"]["reused_composite"]
        handles[CARD] = movie_open(pid, movie)
        assert handles[PARK] and not handles[CARD], handles
        cold = picture(request, FAR, revision)
        handles[FAR] = movie_open(pid, movie)
        if protected:
            assert sample(cold, FAR) == baseline[1]
            assert not cold["result"]["trace"]["reused_composite"]
            assert handles[FAR]
        else:
            assert "movie changed after indexing" in cold["error"]["message"], cold
            assert not handles[FAR]

        invalid = subprocess.run([CLI, "editor", film], input="", capture_output=True, text=True)
        assert invalid.returncode and broken.name in invalid.stderr
        replacement = film / "C.mp4" if protected else movie
        shutil.copyfile(root / "red.mp4", replacement)
        if protected:
            point_to(film, replacement.name)
        reply = request("reload", revision=revision)
        if "error" in reply:
            # The watcher can accept the replacement before the explicit reload.
            assert reply["error"]["code"] == "staleRevision", reply
        recovered = request("getState")["result"]["revision"]
        assert recovered > revision
        after = [sample(picture(request, f, recovered), f) for f in (PARK, FAR)]
    assert after == fresh(film)
    for old, new in zip(baseline, after, strict=True):
        assert old[-1][1] > old[-1][0] and new[-1][0] > new[-1][1]
    if protected:
        assert movie.read_bytes() == (root / "green.mp4").read_bytes()
    return {
        "revisions": [revision, recovered],
        "baseline": dict(zip((PARK, FAR), baseline)),
        "rejected": rejected,
        "parked_reused": parked["result"]["trace"]["reused_composite"],
        "movie_open": handles,
        "cold": cold.get("error") or cold["result"]["pixels"],
        "broken_fresh_open": invalid.stderr.strip(),
        "recovered": dict(zip((PARK, FAR), after)),
    }


def run(root):
    root.mkdir(parents=True)
    encode(root / "green.mp4", "0x18884f")
    encode(root / "red.mp4", "0xac2233")
    result = {"overwrite": trial(root, False), "protected": trial(root, True)}
    (root / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(root / "result.json")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run this trial with Python assertions enabled.")
    os.environ.setdefault("SDL_AUDIODRIVER", "dummy")
    run(Path(sys.argv[1]))
