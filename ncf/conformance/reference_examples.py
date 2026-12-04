"""Regenerate or verify published examples using the authored conformance scenes."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree
from xml.parsers import expat

from PIL import Image, ImageDraw


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MEDIA = ROOT / "ncf/docs/media"
RESVG_VERSION = "0.44.0"
CWEBP_VERSION = "1.6.0"


def run(*command):
    return subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout


def require_version(program, option, expected):
    actual = run(program, option).decode().splitlines()[0].strip()
    if actual != expected:
        raise ValueError(f"{program}: expected version {expected}, found {actual}")


def example_xml(source, excerpt, occurrence):
    parser = expat.ParserCreate()
    depth = 0
    matched = 0
    excerpt_depth = None
    start = end = None

    def open_element(name, _attrs):
        nonlocal depth, matched, excerpt_depth, start
        if name == excerpt and start is None:
            matched += 1
            if matched == occurrence:
                start = parser.CurrentByteIndex
                excerpt_depth = depth
        depth += 1

    def close_element(name):
        nonlocal depth, end
        depth -= 1
        if depth == excerpt_depth and start is not None and end is None:
            offset = parser.CurrentByteIndex
            closing_tag = f"</{name}".encode("ascii")
            end = source.index(b">", offset) + 1 if source.startswith(closing_tag, offset) else offset

    parser.StartElementHandler = open_element
    parser.EndElementHandler = close_element
    parser.Parse(source, True)
    if start is None or end is None:
        raise ValueError(f"expected {excerpt} #{occurrence} for the displayed XML")
    line_start = source.rfind(b"\n", 0, start) + 1
    if not source[line_start:start].strip():
        start = line_start
    return source[start:end].decode("utf-8")


def referenced_inputs(scene_path, source):
    # Resolve NCF's local hrefs relative to their declaring scene, following nested scenes.
    pending = [(scene_path, source)]
    seen = {scene_path.resolve()}
    resources = set()
    while pending:
        path, xml = pending.pop()
        for node in ElementTree.fromstring(xml).iter():
            href = node.get("href")
            if href is None:
                continue
            resource = (path.parent / href).resolve()
            if not resource.is_relative_to(ROOT):
                raise ValueError(f"{path}: reference outside repository: {href}")
            resources.add(resource)
            if resource.suffix.lower() == ".nothing" and resource not in seen:
                seen.add(resource)
                pending.append((resource, resource.read_bytes()))
    return resources


def read_rgba(path):
    with Image.open(path) as image:
        return image.convert("RGBA")


def compare_rgba(actual, expected, context):
    if actual.size != expected.size:
        raise ValueError(f"{context}: expected size {expected.size}, got {actual.size}")
    if actual.tobytes() != expected.tobytes():
        for y in range(expected.height):
            for x in range(expected.width):
                point = (x, y)
                a, b = actual.getpixel(point), expected.getpixel(point)
                if a != b:
                    raise ValueError(f"{context}: pixel {point} expected {b}, got {a}")


def check_painted_boxes(raster, size, boxes, color, context):
    expected = Image.new("RGBA", size)
    draw = ImageDraw.Draw(expected)
    for x0, y0, x1, y1 in boxes:
        draw.rectangle((x0, y0, x1 - 1, y1 - 1), fill=color)
    compare_rgba(raster, expected, context)


def check_sample(raster, size, example, sample, context):
    if raster.size != size:
        raise ValueError(f"{context}: expected size {size}, got {raster.size}")
    if "paintedBox" in sample:
        boxes = [sample["paintedBox"], *example.get("registrationBoxes", [])]
        color = tuple(example.get("paintedColor", (255, 255, 255, 255)))
        check_painted_boxes(raster, size, boxes, color, context)
    elif not sample.get("pixels"):
        raise ValueError(f"{context}: missing independent observations")
    for probe in sample.get("pixels", []):
        point = tuple(probe["at"])
        actual = raster.getpixel(point)
        minimum, maximum = (probe["rgba"], probe["rgba"]) if "rgba" in probe else probe["range"]
        if not all(lo <= value <= hi for lo, value, hi in zip(minimum, actual, maximum, strict=True)):
            raise ValueError(f"{context}: pixel {point} expected {probe}, got {actual}")


def check_webp(path, raster):
    header = path.read_bytes()[:16]
    if header[:4] != b"RIFF" or header[8:] != b"WEBPVP8L":
        raise ValueError(f"{path}: expected a lossless WebP")
    compare_rgba(read_rgba(path), raster, path)


def check_directory(directory, files, directories, write, message):
    if directory.is_symlink() or (directory.exists() and not directory.is_dir()):
        raise ValueError(f"{directory}: expected a directory")
    actual_files = set()
    actual_directories = set()
    if directory.exists():
        for path in directory.iterdir():
            if path.is_symlink():
                raise ValueError(f"{path}: unexpected symbolic link")
            if path.is_dir():
                actual_directories.add(path.name)
            elif path.is_file():
                actual_files.add(path.name)
            else:
                raise ValueError(f"{path}: expected a regular file or directory")
    unexpected = (actual_files - files) | (actual_directories - directories)
    missing = (files - actual_files) | (directories - actual_directories)
    if unexpected or (missing and not write):
        raise ValueError(f"{directory}: {message}; unexpected {sorted(unexpected)}, missing {sorted(missing)}")


def check_media_root(examples, write):
    ids = [example["id"] for example in examples]
    for example_id in ids:
        if not re.fullmatch(r"[a-z][a-z0-9-]*", example_id):
            raise ValueError(f"invalid reference example ID: {example_id!r}")
    if len(set(ids)) != len(ids):
        raise ValueError("duplicate reference example ID")
    check_directory(MEDIA, set(), set(ids), write, "published examples differ from the manifest")


def check_example_directory(output, files, write):
    parents = {parent for path in files for parent in path.parents}
    if files & parents:
        raise ValueError(f"{output}: conflicting published paths: {sorted(files & parents)}")
    for parent in sorted(parents, key=lambda path: (len(path.parts), path)):
        check_directory(
            output / parent,
            {path.name for path in files if path.parent == parent},
            {path.name for path in parents if path != parent and path.parent == parent},
            write,
            "published files differ from the manifest",
        )


def process_example(example, preview, directory, write):
    example_id = example["id"]
    scene = ROOT / example["source"]
    source = scene.read_bytes()
    resources = [ROOT / path for path in example["resources"]]
    if {path.resolve() for path in resources} != referenced_inputs(scene, source):
        raise ValueError(f"{example_id}: manifest resources differ from scene hrefs")

    font_args = ["--fonts-only"]
    for font in example["fonts"]:
        font_args.extend(("--font", f"{font['binding']}={ROOT / font['path']}"))
    paths = sorted(set(example["resources"]) | {font["path"] for font in example["fonts"]})
    viewport = example["viewport"]
    size = viewport["width"], viewport["height"]
    public = {
        "id": example_id,
        "source": example["source"],
        "sourceSha256": sha256(source).hexdigest(),
        "resourceSha256": {path: sha256((ROOT / path).read_bytes()).hexdigest() for path in paths},
        "renderer": example["renderer"],
        "viewport": viewport,
        "xml": example_xml(source, example.get("excerpt", "shape"), example.get("excerptOccurrence", 1)),
        "frames": [],
    }
    if example["fonts"]:
        public["fontBindings"] = example["fonts"]
    if "description" in example:
        public["description"] = example["description"]
    if example["renderer"] != "ncf-preview":
        raise ValueError(f"{example_id}: unsupported renderer {example['renderer']}")

    output = MEDIA / example_id
    manifest = output / "example.json"
    source_files = {Path("source.nothing"): source}
    downloads = {}
    frames = [sample["frame"] for sample in example["frames"]]
    if any(type(frame) is not int or frame < 0 for frame in frames):
        raise ValueError(f"{example_id}: expected nonnegative integer sample frames")
    if len(set(frames)) != len(frames):
        raise ValueError(f"{example_id}: duplicate sample frame")
    frame_names = {Path(f"{frame}.webp") for frame in frames}
    reserved_files = {Path("example.json"), *frame_names}
    for path in resources:
        relative_path = path.relative_to(scene.parent)
        if ".." in relative_path.parts or relative_path in source_files or relative_path in reserved_files:
            raise ValueError(f"{example_id}: invalid published resource path: {relative_path}")
        source_files[relative_path] = path.read_bytes()
        downloads[path.relative_to(ROOT).as_posix()] = f"/format/{example_id}/{relative_path.as_posix()}"
    check_example_directory(output, reserved_files | source_files.keys(), write)
    if downloads:
        public["downloads"] = downloads
    rasters = {}
    for sample in example["frames"]:
        frame = sample["frame"]
        svg, png = directory / "frame.svg", directory / "frame.png"
        address = ("--time", sample["time"]) if "time" in sample else ("--frame", str(frame))
        run(preview, scene, *address, "--viewport", f"{size[0]}x{size[1]}",
            *font_args, "-o", svg)
        run("resvg", "--skip-system-fonts", svg, png)
        raster = read_rgba(png)
        check_sample(raster, size, example, sample, f"{example_id} frame {frame}")

        image_name = f"{frame}.webp"
        if write:
            webp = directory / image_name
            run("cwebp", "-quiet", "-lossless", "-exact", png, "-o", webp)
            check_webp(webp, raster)
        rasters[image_name] = raster
        public["frames"].append({
            "frame": frame,
            "label": sample["label"],
            "description": sample["description"],
            "src": f"/format/{example_id}/{image_name}",
        })
        if "time" in sample:
            public["frames"][-1]["time"] = sample["time"]

    metadata = (json.dumps(public, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    if write:
        output.mkdir(parents=True, exist_ok=True)
        for relative_path, data in source_files.items():
            destination = output / relative_path
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
        for image_name in rasters:
            (output / image_name).write_bytes((directory / image_name).read_bytes())
        manifest.write_bytes(metadata)
    else:
        if manifest.read_bytes() != metadata:
            raise ValueError(f"{manifest}: stale source, resource or metadata; rerun with --write")
        for relative_path, data in source_files.items():
            if (output / relative_path).read_bytes() != data:
                raise ValueError(f"{output / relative_path}: stale source bytes; rerun with --write")
        for image_name, raster in rasters.items():
            check_webp(output / image_name, raster)
    print(f"{example_id}: verified {len(rasters)} samples")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preview", type=Path, help="path to the built ncf-preview CLI")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    args = parser.parse_args()
    try:
        require_version("resvg", "--version", RESVG_VERSION)
        if args.write:
            require_version("cwebp", "-version", CWEBP_VERSION)
        examples = json.loads((HERE / "reference-examples.json").read_text())
        check_media_root(examples, args.write)
        for example in examples:
            with TemporaryDirectory(prefix="ncf-reference-") as directory:
                process_example(example, args.preview.resolve(), Path(directory), args.write)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
