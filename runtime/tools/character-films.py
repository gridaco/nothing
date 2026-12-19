"""Check each character film, its cover and the documented single-value edit.

Use --render for a native before/after comparison or --previews to regenerate
the documentation media. Both use the strict Nothing renderer and FFmpeg. Encoding
also needs cwebp and ffprobe. The authored projects are always read-only.
"""

import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


@dataclass(frozen=True)
class Film:
    slug: str
    scene: str
    old: str
    new: str
    frame: int
    count: int
    size: tuple
    video: tuple
    # A rectangle in the native frame and a conservative minimum number of
    # visibly changed pixels inside it. The other arm, feet or backdrop stay put.
    region: tuple
    minimum: int


FILMS = (
    Film("wren", "wren.nothing", 'begin="184f"', 'begin="190f"', 210, 288,
         (720, 1080), (640, 960), (380, 250, 650, 560), 4000),
    Film("arcade", "arcade.nothing", 'frame="24" value="0.92"', 'frame="24" value="-0.92"',
         24, 96, (960, 920), (960, 920), (290, 180, 710, 550), 30000),
)


def render(binary, source, frames, dest):
    subprocess.run([binary, "render", source, "--strict", "--frames",
                    ",".join(map(str, frames)), "--out", dest], check=True)
    report = json.loads((dest / "receipt.json").read_text())
    pictures = {}
    for item in report["frames"]:
        index = item["trace"]["request"]["timeline_frame"]
        pictures[index] = dest / item["file"]
    if list(pictures) != list(frames):
        raise ValueError(f"{source}: renderer returned different frames")
    return pictures


def rgb(path, size):
    pixels = subprocess.check_output(["ffmpeg", "-v", "error", "-i", path,
                                      "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    if len(pixels) != 3 * size[0] * size[1]:
        raise ValueError(f"{path}: unexpected frame dimensions")
    return pixels


def matches(first, second):
    # Rendering through a nested cover can change antialiasing at a path
    # edge. Permit at most one channel in 10,000 to differ by over two.
    return sum(abs(x - y) > 2 for x, y in zip(first, second)) * 10000 <= len(first)


def compare(film, before, after, cover):
    # The control is before the edited key can affect the shot. Wren's
    # double-speed wave must survive the change to her second play.
    control = 94 if film.slug == "wren" else 0
    if not matches(rgb(before[control], film.size), rgb(after[control], film.size)):
        raise ValueError(f"{film.slug}: edit changed control frame {control}")
    a, b = (rgb(source[film.frame], film.size) for source in (before, after))
    thumb = rgb(cover[0], film.size)
    if not matches(a, thumb):
        raise ValueError(f"{film.slug}: cover does not open on frame {film.frame}")
    left, top, right, bottom = film.region
    changed = 0
    for pos in range(0, len(a), 3):
        if a[pos:pos + 3] == b[pos:pos + 3]:
            continue
        if max(abs(a[i] - b[i]) for i in range(pos, pos + 3)) <= 24:
            continue
        y, x = divmod(pos // 3, film.size[0])
        if left <= x < right and top <= y < bottom:
            changed += 1
        elif film.slug != "arcade":  # The portrait also moves hair and jewelry.
            raise ValueError(f"{film.slug}: edit changed unrelated pixel {x},{y}")
    if changed < film.minimum:
        raise ValueError(f"{film.slug}: only {changed} pixels changed in the expected area")
    print(f"{film.slug}: frame {film.frame}, {changed} changed pixels in the expected area")


def encode(film, before, after, temp):
    for name, pictures in (("poster", before), ("edit", after)):
        subprocess.run(["cwebp", "-quiet", "-z", "6", pictures[film.frame],
                        "-o", temp / f"{name}.webp"], check=True)
    movie = temp / "preview.mp4"
    width, height = film.video
    # The renderer prefixes PNGs with a zero-padded request index. Request the entire
    # timeline in order so an image sequence has exactly one PNG per frame.
    subprocess.run([
        "ffmpeg", "-v", "error", "-framerate", "24", "-pattern_type", "glob",
        "-i", str(temp / "before/*.png"), "-an", "-c:v", "libx264",
        "-vf", f"scale={width}:{height}:flags=lanczos:out_color_matrix=bt709,format=yuv420p",
        "-color_primaries", "bt709", "-colorspace", "bt709", "-color_trc", "bt709",
        "-preset", "slow", "-crf", "17", "-movflags", "+faststart", movie,
    ], check=True)
    streams = json.loads(subprocess.check_output(
        ["ffprobe", "-v", "error", "-show_streams", "-of", "json", movie]))["streams"]
    stream, = streams
    if (stream["codec_name"] != "h264" or stream["avg_frame_rate"] != "24/1"
            or int(stream["nb_frames"]) != film.count
            or (stream["width"], stream["height"]) != film.video):
        raise ValueError(f"{film.slug}: wrong preview format or duration")
    dest = ROOT / "docs/media" / film.slug
    dest.mkdir(parents=True, exist_ok=True)
    for name in ("poster.webp", "edit.webp", "preview.mp4"):
        shutil.copyfile(temp / name, dest / name)


def check(film, args, temp):
    project = ROOT / "examples" / film.slug
    cover = project / "thumbnail.nothing"
    edited = temp / film.slug
    # Dereference shared art to exercise the same copy readers take away.
    shutil.copytree(project, edited)
    scene = edited / film.scene
    source = scene.read_text()
    if source.count(film.old) != 1:
        raise ValueError(f"{scene}: expected one {film.old!r}")
    scene.write_text(source.replace(film.old, film.new))
    for path in (project, cover, edited):
        receipt = json.loads(subprocess.check_output([args.binary, "check", path]))
        if receipt["missingFamilies"]:
            raise ValueError(f"{path}: missing fonts")
    print(f"{film.slug}: project, cover and edited copy accepted", flush=True)
    if args.render or args.previews:
        frames = [94 if film.slug == "wren" else 0, film.frame]
        before = render(args.binary, project, range(film.count) if args.previews else frames,
                        temp / "before")
        after = render(args.binary, edited, frames, temp / "after")
        thumb = render(args.binary, cover, [0], temp / "cover")
        compare(film, before, after, thumb)
        if args.previews:
            encode(film, before, after, temp)
        else:
            for name, pictures in (("poster", before), ("edit", after)):
                still = ROOT / "docs/media" / film.slug / f"{name}.webp"
                if not matches(rgb(pictures[film.frame], film.size), rgb(still, film.size)):
                    raise ValueError(f"{still}: frame {film.frame} changed, review and run --previews")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/nothing")
    parser.add_argument("--render", action="store_true", help="verify the edits, cover and gallery stills")
    parser.add_argument("--previews", action="store_true", help="verify and replace docs/media previews")
    args = parser.parse_args()
    for film in FILMS:
        with TemporaryDirectory(prefix="nothing-film-") as temp:
            check(film, args, Path(temp))


if __name__ == "__main__":
    main()
