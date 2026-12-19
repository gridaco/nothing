"""Nothing project, editor commands and independent frame checks for this shoot."""

import os
from shutil import which
import json
import subprocess
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path

from PIL import Image

CLI = (os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or which("n4") or "nothing")
TIMELINE = """#timeline 0.9
composition fps 24/1 size 640x360
[0,48) V1 title.nothing
[48,54) V1 shot.nothing
[54,60) V1 shot.nothing in 2
[54,60) V2 label.nothing
[60,72) V1 end.nothing
"""
# Expected source numbers for the two 24 fps cuts of a 30 fps take.
ORDER = (1001, 1002, 1003, 1004, 1006, 1007, 1003, 1004, 1006, 1007, 1008, 1009)
# Probe the wall above the moving window, then the ten low-bit-first cells.
POINTS = [(40, 56), (56, 56), (40, 72), (56, 72), (48, 64)]
POINTS += [(40 + 20 * i, 318) for i in range(10)]
WALL = {(1, 0, 1, 0): "stripes", (1, 0, 0, 1): "checks", (0, 0, 0, 0): "dots"}


def read_plate(pixels):
    wall = tuple(int(g > 165) for _, g, *_ in pixels[:4])
    if wall not in WALL or (WALL[wall] == "dots" and pixels[4][1] <= 165):
        raise ValueError(f"Unrecognized wall {pixels[:5]}")
    number = sum((r > 128) << i for i, (r, *_) in enumerate(pixels[5:]))
    return WALL[wall], number


def identify(image):
    return read_plate([image.getpixel(point) for point in POINTS])


def text(copy, x, y, size, color):
    return (
        f'<shape><text x="{x}" y="{y}" font-size="{size}" text-anchor="middle" '
        f'font-family="Arial" font-weight="700">{copy}</text>'
        f'<fill><paint><solid color="{color}FF"/></paint></fill></shape>'
    )


def title_word(copy, x, start, color):
    return f"""<group opacity="0">
  <animate attributeName="opacity" fill="freeze">
    <key frame="{start}" value="0" ease="linear"/>
    <key frame="{start + 8}" value="1" ease="linear"/>
    <key frame="40" value="1" ease="linear"/>
    <key frame="46" value="0"/>
  </animate>
  {text(copy, x, 202, 68, color)}
</group>"""


def scene(layers, background="#102335FF"):
    return (
        f'<scene width="640" height="360" frame-rate="24" background="{background}">\n'
        f"{layers}\n</scene>\n"
    )


def create_film(folder: Path):
    folder.mkdir()
    (folder / "composition.timeline").write_text(TIMELINE)
    words = (
        title_word("FIELD", 189, 0, "#FFF4DC"),
        title_word("NOTES", 440, 6, "#83E7CC"),
    )
    (folder / "title.nothing").write_text(scene("\n".join(words)))
    (folder / "end.nothing").write_text(scene(text("07", 320, 208, 84, "#FFBB55")))
    sign = (
        '<shape><rect offset-x="154" offset-y="152" width="180" height="72" '
        'corner-radius="10"/><fill><paint><solid color="#FFBB55FF"/></paint></fill></shape>'
    )
    label = sign + "\n" + text("EAST", 154, 167, 44, "#102335")
    (folder / "label.nothing").write_text(scene(label, "#00000000"))
    (folder / "shot.nothing").write_text(scene(""))


def shot(movie):
    return scene(f'<sequence href="{movie}" begin="0s" dur="1/3s" source-start="0s"/>')


@contextmanager
def editor(film):
    """One real headless editor remains open through replacement."""
    with subprocess.Popen(
        [CLI, "editor", film], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
    ) as child:
        serial = 0

        def request(op, **args):
            nonlocal serial
            serial += 1
            print(
                json.dumps(dict(id=serial, op=op, **args)), file=child.stdin, flush=True
            )
            for line in child.stdout:
                reply = json.loads(line)
                # A disk notification can precede the command's actual reply.
                if reply.get("event") == "stateChanged" and "error" not in reply:
                    continue
                if (
                    op == "reload"
                    and reply.get("error", {}).get("code") == "staleRevision"
                ):
                    # The watcher already advanced the revision. Read it back.
                    return {"state": request("getState")}
                if reply.get("id") != serial or "error" in reply:
                    raise RuntimeError(reply)
                return reply["result"]
            raise RuntimeError("Nothing editor exited. Build the CLI with host-audio.")

        yield request
    if child.returncode:
        raise RuntimeError(f"Nothing editor exited with {child.returncode}")


def correct_label(request):
    request("seek", frame=54)
    revision = request("getState")["revision"]
    layer = {"occurrence": "V2:label.nothing@54", "layers": [1]}
    start = request("beginTextEdit", revision=revision, frame=54, layer=layer)
    edit = start["state"]["textEdit"]
    assert edit["selectedText"] == "EAST"
    args = {"revision": revision, "session": edit["session"]}
    request("textEditInput", **args, action={"kind": "insert", "text": "WEST"})
    state = request("finishTextEdit", **args, commit=True)["state"]
    assert not state["dirty"] and not state["conflict"]
    assert state["revision"] > revision
    return state["revision"]


def sample_editor(request, revision, pattern):
    for frame in [50, 54, 59, 48, 53, 54]:
        result = request("render", revision=revision, frame=frame, points=POINTS)
        assert read_plate(result["pixels"]) == (pattern, ORDER[frame - 48])


def cli(*args):
    return subprocess.run([CLI, *args], stdout=subprocess.PIPE, check=True).stdout


def pictures(film, output, pattern, frames):
    cli("check", film)
    cli(
        "render",
        film,
        "--strict",
        "--frames",
        ",".join(map(str, frames)),
        "--out",
        output,
    )
    receipt = json.loads((output / "receipt.json").read_bytes())
    assert not receipt["diagnostics"]
    files = {}
    for f, item in zip(frames, receipt["frames"], strict=True):
        assert (
            item["trace"]["request"]["timeline_frame"] == f and not item["diagnostics"]
        )
        picture = output / item["file"]
        if f in files:
            assert picture.read_bytes() == files[f].read_bytes()
        files[f] = picture
        if 48 <= f < 60:
            with Image.open(picture) as image:
                found = identify(image)
                assert found == (pattern, ORDER[f - 48]), (f, found)
    return files


def deliver(film, root, name, pattern):
    """Require the exact 72 rendered frames to feed the native encoder."""
    files = pictures(film, root / name, pattern, range(72))
    report = json.loads(cli("export", film, "--strict", "--out", root / f"{name}.mp4"))
    digest = sha256()
    for path in files.values():
        with Image.open(path) as image:
            digest.update(image.convert("RGBA").tobytes())
    assert report["frames"] == 72 and not report["diagnostics"]
    assert digest.hexdigest() == report["rgba_sha256"]
    return files, report["rgba_sha256"]
