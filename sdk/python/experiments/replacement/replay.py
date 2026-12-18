"""Test take replacement, late completion and cancellation in a fresh output folder."""

import json
import shutil
import subprocess
import sys
from contextlib import contextmanager
from fractions import Fraction
from hashlib import sha256
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageChops
from plates import open_take, two_cuts
from producer import SIZE, texture
from project import (
    ORDER,
    TIMELINE,
    correct_label,
    create_film,
    deliver,
    editor,
    identify,
    pictures,
    sample_editor,
    shot,
)


class ObsoleteRequest(RuntimeError):
    """The operator cannot replace this slot from the earlier request."""


def reserve(work, film, name):
    folder = work / name
    folder.mkdir()
    for file in ("shot.nothing", "composition.timeline"):
        shutil.copyfile(film / file, folder / file)
    (work / "current").write_text(name)
    return folder


@contextmanager
def launch(work, film, name, pattern):
    """Capture a request before launching a real child. The live path is reused."""
    live = work / "wall.png"
    texture(pattern).save(live)
    folder = reserve(work, film, name)
    shutil.copyfile(live, folder / "texture.png")
    script = folder / "producer.py"
    shutil.copyfile(Path(__file__).with_name("producer.py"), script)
    with subprocess.Popen(
        [sys.executable, "-B", script, folder],
        text=True,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
    ) as worker:
        if worker.stdout.readline().strip() != "halfway":
            raise RuntimeError(f"Producer {name} stopped before picture 1005")

        def finish(*, cancel=False):
            print("cancel" if cancel else "continue", file=worker.stdin, flush=True)
            if worker.wait(timeout=15):
                raise RuntimeError(f"Producer {name} failed")
            return folder

        yield finish


def validate(folder, pattern):
    # The SDK's two-cut example captures the complete input before any encoding.
    take = open_take(folder)
    for i, png in enumerate(take.request(frames=range(10)), 1001):
        with Image.open(BytesIO(png)) as image:
            if image.size != SIZE or identify(image) != (pattern, i):
                raise ValueError(f"Unexpected source content at {i}")
    film = two_cuts(take)
    for expected, png in zip(ORDER, film.request(frames=range(12)), strict=True):
        with Image.open(BytesIO(png)) as image:
            assert identify(image) == (pattern, expected)


def encode(folder, movie):
    # Synthetic RGB values were chosen in the target Rec.709 profile.
    filters = (
        "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,"
        "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709"
    )
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-n",
            "-xerror",
            "-framerate",
            "30",
            "-start_number",
            "1001",
            "-i",
            folder / "%04d.png",
            "-frames:v",
            "10",
            "-an",
            "-c:v",
            "libx264",
            "-vf",
            filters,
            "-x264-params",
            "colorprim=bt709:transfer=bt709:colormatrix=bt709",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-color_range",
            "tv",
            movie,
        ],
        check=True,
    )
    probe = json.loads(
        subprocess.check_output(
            [
                "ffprobe",
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_streams",
                "-show_frames",
                "-of",
                "json",
                movie,
            ]
        )
    )
    (stream,) = probe["streams"]
    clock = Fraction(stream["time_base"])
    assert stream["pix_fmt"] == "yuv420p" and stream["color_range"] == "tv"
    assert (
        stream["color_space"]
        == stream["color_transfer"]
        == stream["color_primaries"]
        == "bt709"
    )
    for i, frame in zip(range(10), probe["frames"], strict=True):
        assert (frame["width"], frame["height"]) == SIZE
        assert frame["pts"] * clock == Fraction(i, 30)


def stage(folder, film, pattern):
    """Produce a ready file only after all 12 test samples pass native review."""
    validate(folder, pattern)
    stage_film = folder / "stage"
    shutil.copytree(film, stage_film)
    movie = stage_film / f"{folder.name}.mp4"
    encode(folder, movie)
    (stage_film / "shot.nothing").write_text(shot(movie.name))
    pictures(stage_film, folder / "review", pattern, range(48, 60))
    (folder / "ready.sha256").write_text(sha256(movie.read_bytes()).hexdigest())


def required(folder):
    movie = folder / "stage" / f"{folder.name}.mp4"
    ready = folder / "ready.sha256"
    if not movie.is_file() or not ready.is_file():
        raise FileNotFoundError(f"Unavailable delivery {folder.name}")
    data = movie.read_bytes()
    if ready.read_text() != sha256(data).hexdigest():
        raise ValueError(f"Changed delivery {folder.name}")
    return data


def approve(film, folder):
    """One operator owns the final checks and the switch. Keep old media intact."""
    data = required(folder)
    current = (folder.parent / "current").read_text()
    if current != folder.name:
        raise ObsoleteRequest(f"Late {folder.name}, current request is {current}")
    for file in ("shot.nothing", "composition.timeline"):
        if (film / file).read_bytes() != (folder / file).read_bytes():
            raise ObsoleteRequest(f"Changed {file} since request {folder.name}")
    movie = film / f"{folder.name}.mp4"
    with movie.open("xb") as target:
        target.write(data)
    pending = film / "next.tmp"
    pending.write_text(shot(movie.name))
    pending.replace(film / "shot.nothing")
    with (folder.parent / "producer.jsonl").open("a", encoding="utf-8") as out:
        print(
            json.dumps(
                {
                    "event": "approved",
                    "request": folder.name,
                    "movie_sha256": sha256(data).hexdigest(),
                }
            ),
            file=out,
        )


def check_label(frames, original):
    for f in range(72):
        if not 54 <= f < 60:
            assert frames[f].read_bytes() == original[f].read_bytes()
            continue
        with Image.open(frames[f]) as after, Image.open(original[f]) as before:
            changed = ImageChops.difference(after.convert("RGB"), before.convert("RGB"))
            x, y, right, bottom = changed.getbbox()
            assert 64 <= x < right <= 244 and 116 <= y < bottom <= 188


def run(root):
    root.mkdir(parents=True)
    work, film, archive = root / "producer", root / "active", root / "pinned-A"
    work.mkdir()
    create_film(film)
    log = work / "producer.jsonl"
    with launch(work, film, "A", "stripes") as finish_a:
        a = finish_a()
    stage(a, film, "stripes")
    approve(film, a)
    shutil.copytree(film, archive)
    original, a_hash = deliver(film, root, "A-east", "stripes")
    before_label = log.read_bytes()

    with editor(film) as request:
        revision = correct_label(request)
        assert (film / "label.nothing").read_bytes() == (
            archive / "label.nothing"
        ).read_bytes().replace(b"EAST", b"WEST")
        west, west_hash = deliver(film, root, "A-west", "stripes")
        check_label(west, original)
        after_label = log.read_bytes()
        assert before_label == after_label
        label_renders = after_label.count(b'"paint"') - before_label.count(b'"paint"')

        with launch(work, film, "B", "dots") as finish_b:
            with launch(work, film, "C", "checks") as finish_c:
                c = finish_c()
            stage(c, film, "checks")
            sample_editor(request, revision, "stripes")
            approve(film, c)
            # The session can already have seen the external write.
            current = request("getState")["revision"]
            if current == revision:
                current = request("reload", revision=current)["state"]["revision"]
            assert current > revision
            sample_editor(request, current, "checks")
            b = finish_b()
            stage(b, film, "dots")
            try:
                approve(film, b)
            except ObsoleteRequest as error:
                late = str(error)
                assert late == "Late B, current request is C"
                assert not (film / "B.mp4").exists()
            else:
                raise AssertionError("Late B displaced C")
            sample_editor(request, current, "checks")

        with launch(work, film, "D", "stripes") as finish_d:
            d = finish_d(cancel=True)
        try:
            required(d)
        except FileNotFoundError as error:
            refusal = str(error)
        else:
            raise AssertionError("Cancelled D was deliverable")
        sample_editor(request, current, "checks")

    events = [json.loads(line) for line in log.read_text().splitlines()]
    runs = [e["request"] for e in events if e["event"] == "launch"]
    finished = [e["request"] for e in events if e["event"] == "complete"]
    approvals = [e["request"] for e in events if e["event"] == "approved"]
    assert [(e["event"], e["request"]) for e in events if e["event"] != "paint"] == [
        ("launch", "A"),
        ("complete", "A"),
        ("approved", "A"),
        ("launch", "B"),
        ("launch", "C"),
        ("complete", "C"),
        ("approved", "C"),
        ("complete", "B"),
        ("launch", "D"),
        ("cancelled", "D"),
    ]
    counts = {
        name: sum(e["request"] == name and e["event"] == "paint" for e in events)
        for name in runs
    }
    assert counts == {"A": 10, "B": 10, "C": 10, "D": 5}
    assert (work / "B" / "texture.png").read_bytes() != (
        work / "C" / "texture.png"
    ).read_bytes()
    # All children have exited. Move away the live PNG, numbered plates and candidates.
    work.rename(root / "offline-producer")
    active, c_hash = deliver(film, root, "C-west", "checks")
    for f in range(72):
        if f < 48 or f >= 60:
            assert active[f].read_bytes() == original[f].read_bytes()
        elif f >= 54:
            with Image.open(active[f]) as approved, Image.open(west[f]) as control:
                box = (72, 122, 236, 182)
                assert approved.crop(box).tobytes() == control.crop(box).tobytes()
    _, repeat = deliver(archive, root, "repeat-A", "stripes")
    assert repeat == a_hash and len({a_hash, west_hash, c_hash}) == 3
    probes = [47, 48, 53, 54, 59, 60, 50, 48, 54, 53]
    offline = pictures(film, root / "offline", "checks", probes)
    for f, path in offline.items():
        assert active[f].read_bytes() == path.read_bytes()
    assert (film / "shot.nothing").read_text() == shot("C.mp4")
    assert (film / "composition.timeline").read_bytes() == TIMELINE.encode()
    assert (film / "title.nothing").read_bytes() == (
        archive / "title.nothing"
    ).read_bytes()
    summary = {
        "launched": runs,
        "completed": finished,
        "accepted": approvals,
        "painted": counts,
        "label_edit_new_renders": label_renders,
        "late": late,
        "cancelled": refusal,
        "editor_after_label": revision,
        "editor_after_approval": current,
        "film_frames": probes,
        "source_48_through_59": ORDER,
        "rgba_sha256": {
            "A-east": a_hash,
            "A-west": west_hash,
            "C-west": c_hash,
            "repeat-A": repeat,
        },
    }
    (root / "result.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions for the replacement checks")
    run(Path(sys.argv[1]))
