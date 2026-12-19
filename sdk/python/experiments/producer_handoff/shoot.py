"""One trusted producer, one machine, ten opaque pictures. No SDK knowledge."""

from collections import defaultdict
from fractions import Fraction
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
from shutil import which
from subprocess import check_output, run, STDOUT
from tempfile import TemporaryDirectory

NUMBERS = range(1001, 1011)
BLENDER = Path(os.environ.get("BLENDER", "/Applications/Blender.app/Contents/MacOS/Blender"))


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def ordered(entries):
    """Collect all numbering errors before opening any file."""
    found = defaultdict(list)
    for number, path in entries:
        if type(number) is not int:
            raise TypeError(f"expected a picture number for {path}")
        found[number].append(path)
    missing = sorted(set(NUMBERS) - found.keys())
    extra = sorted(found.keys() - set(NUMBERS))
    duplicate = {n: paths for n, paths in found.items() if len(paths) > 1}
    if missing or extra or duplicate:
        raise ValueError(f"missing {missing}, unexpected {extra}, duplicate {duplicate}")
    return [found[n][0] for n in NUMBERS]


def inventory(folder):
    from PIL import Image

    """The expected last number comes from the order, never from the directory."""
    paths = ordered((int(p.stem), p) for p in folder.glob("*.png"))
    photos = []
    for number, path in zip(NUMBERS, paths, strict=True):
        if path.name != f"{number}.png":
            raise ValueError(f"unexpected name {path.name}")
        with Image.open(path) as photo:
            photo.load()
            if (
                photo.format != "PNG"
                or photo.size != (640, 360)
                or photo.mode not in ("RGB", "RGBA")
                or photo.convert("RGBA").getextrema()[3] != (255, 255)
            ):
                raise ValueError(f"expected an opaque 640x360 PNG at {path.name}")
        photos.append({"number": number, "sha256": digest(path)})
    return photos


def encode(folder):
    # CFR starting at zero, sRGB display values to tagged limited-range Rec.709.
    filters = (
        "scale=out_color_matrix=bt709:out_range=tv,format=yuv444p,"
        "colorspace=iall=bt709:itrc=srgb:irange=tv:all=bt709:range=tv:format=yuv420p"
    )
    run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-nostdin",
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
            "-crf",
            "12",
            "-vf",
            filters,
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-color_range",
            "tv",
            folder / "take.mp4",
        ],
        check=True,
    )


def check_movie(path):
    doc = json.loads(
        check_output(
            ["ffprobe", "-v", "error", "-show_streams", "-show_frames", "-of", "json", path]
        )
    )
    (stream,) = doc["streams"]
    clock = Fraction(stream["time_base"])
    if (
        stream["codec_name"] != "h264"
        or stream["pix_fmt"] != "yuv420p"
        or stream["color_range"] != "tv"
        or any(
            stream[key] != "bt709" for key in ("color_primaries", "color_transfer", "color_space")
        )
        or stream["duration_ts"] * clock != Fraction(1, 3)
    ):
        raise ValueError(f"wrong profile or duration for {path}")
    for i, frame in zip(range(10), doc["frames"], strict=True):
        if (frame["width"], frame["height"], frame["pts"] * clock) != (640, 360, Fraction(i, 30)):
            raise ValueError(f"wrong dimensions or timestamp at {1001 + i}")


def validate(folder, key):
    manifest = json.loads((folder / "manifest.json").read_bytes())
    if manifest["request"] != key or manifest["fps"] != 30:
        raise ValueError("wrong request or picture clock")
    for actual, booked in zip(inventory(folder), manifest["pictures"], strict=True):
        if actual != booked:
            raise ValueError(f"changed picture {actual['number']}")
    if digest(folder / "take.mp4") != manifest["movie"]:
        raise ValueError("changed movie")
    check_movie(folder / "take.mp4")


def prepare(work, sail, events, step):
    """Cache one whole take by the recipe and declared inputs in this run."""
    script = Path(__file__).with_name("island.py").read_bytes()
    colors = sail.read_bytes()
    encoder = which("ffmpeg")
    if not encoder:
        raise FileNotFoundError("expected FFmpeg with libx264 on PATH")
    recipe = {
        "script": sha256(script).hexdigest(),
        "colors": sha256(colors).hexdigest(),
        "blender": digest(BLENDER),
        "encoder": digest(Path(__file__)),
        "ffmpeg": digest(Path(encoder)),
    }
    key = sha256(json.dumps(recipe, sort_keys=True).encode()).hexdigest()
    folder = work / key
    event = {"step": step, "key": key, "launches": 0, "painted": []}
    events.append(event)
    if folder.exists():
        validate(folder, key)
        return folder
    with TemporaryDirectory(dir=work) as temp:
        stage = Path(temp)
        (stage / "island.py").write_bytes(script)
        (stage / "sail.json").write_bytes(colors)
        event["launches"] = 1
        log = check_output(
            [
                BLENDER,
                "-b",
                "--factory-startup",
                "--python-exit-code",
                "1",
                "--python",
                stage / "island.py",
                "--",
                stage / "sail.json",
                stage,
            ],
            stderr=STDOUT,
            text=True,
        )
        (stage / "blender.log").write_text(log)
        event["painted"] = [int(s[6:]) for s in log.splitlines() if s.startswith("PAINT ")]
        if event["painted"] != list(NUMBERS):
            raise ValueError("incomplete render log")
        photos = inventory(stage)
        encode(stage)
        manifest = {
            "request": key,
            "inputs": recipe,
            "fps": 30,
            "pictures": photos,
            "movie": digest(stage / "take.mp4"),
        }
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        validate(stage, key)
        stage.rename(folder)
    return folder
