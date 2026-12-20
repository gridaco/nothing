"""Compare the same Level 1 edits within each reader, on temporary copies."""

import argparse
import io
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from PIL import Image

HERE = Path(__file__).resolve().parent
FONT = HERE.parents[2] / "fixtures/fonts/PT_Serif/PTSerif-Bold.ttf"
FRAMES = (8, 16, 4, 8)


def pictures(reader, project, native, name):
    if native:
        output = project.parent / name
        subprocess.run(
            [reader, "render", "--strict", project, "--frames", ",".join(map(str, FRAMES)),
             "--out", output], check=True, stdout=subprocess.DEVNULL,
        )
        sources = sorted(output.glob("*.png"))
    else:
        sources = [
            io.BytesIO(subprocess.check_output([reader, project, "--frame", str(frame), "--png"]))
            for frame in FRAMES
        ]
    images = []
    for source in sources:
        with Image.open(source) as image:
            assert image.size == (968, 176)
            images.append(image.convert("RGBA"))
    assert len(images) == len(FRAMES)
    assert images[0] == images[-1], "frame 8 changed after a backward seek"
    return images


def boards(image):
    return tuple(image.crop((x, 16, x + 464, 160)) for x in (16, 488))


def check(reader, folder, native):
    if native:
        shutil.copyfile(FONT, folder / FONT.name)
        binding = {"family": "PT Serif", "weight": 700, "path": FONT.name}
        (folder / "ncf-fonts.json").write_text(json.dumps([binding]), encoding="utf-8")

    project = folder / "departures.nothing"
    source = folder / "sign.nothing"
    pair = (HERE / project.name).read_bytes()
    sign = (HERE / source.name).read_bytes()
    project.write_bytes(pair)
    source.write_bytes(sign)

    def render(name):
        return pictures(reader, project, native, name)

    def slow(art):
        return art.replace(b'frame="8"', b'frame="16"')

    original = render("original")
    left, right = boards(original[0])
    assert left != right
    project.write_bytes(pair.replace(b"destination=1", b"destination=0"))
    assert boards(render("harbor")[0]) == (left, left)
    project.write_bytes(pair.replace(b"destination=1", b"destination=2"))
    assert render("clamped") == original

    project.write_bytes(pair.replace(b"destination=1", b"destination=WATERFRONT"))
    args = ["check", project] if native else [project, "--frame", "8"]
    refused = subprocess.run([reader, *args], capture_output=True)
    assert refused.returncode and b"WATERFRONT" in refused.stderr, refused.stderr

    project.write_bytes(pair)
    source.write_bytes(slow(sign))
    later = render("shared")
    assert later[0] == original[2] and later[1] == original[1]
    for before, after in zip(boards(original[0]), boards(later[0])):
        assert before != after
        # Compare just the lettering, clear of the plate's rounded corners.
        assert before.crop((12, 52, 452, 126)) == after.crop((12, 60, 452, 134))

    # A recipient keeps Quay in the original and redirects only the second use.
    before, href, after = pair.rpartition(b'href="sign.nothing"')
    assert href and href in before
    project.write_bytes(before + b'href="special.nothing"' + after)
    source.write_bytes(sign)
    copy = folder / "special.nothing"
    new_name = sign.replace(b"QUAY", b"WATERFRONT")
    copy.write_bytes(new_name)
    detached = render("detached")
    unchanged, waterfront = boards(detached[0])
    assert unchanged == left and waterfront != right

    source.write_bytes(slow(sign))
    stale = render("stale")
    assert boards(stale[0]) == (boards(later[0])[0], waterfront)
    assert stale[1] == detached[1]
    copy.write_bytes(slow(new_name))
    repaired = render("repaired")
    assert repaired[0] == detached[2] and repaired[1] == detached[1]
    assert boards(repaired[0])[1] != waterfront
    print(f"{reader.name} passed shared, clamped, refused, detached and repaired edits")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O so the comparisons are enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preview", type=Path)
    parser.add_argument("--nothing", dest="n4", metavar="EXECUTABLE", type=Path)
    args = parser.parse_args()
    for binary, native in [(args.preview, False), (args.n4, True)]:
        if binary is not None:
            with TemporaryDirectory() as tmp:
                check(binary.resolve(), Path(tmp), native)
