"""Probe sampled SVGs with resvg and Pillow. Pass the path to the built preview CLI."""

from copy import deepcopy
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from PIL import Image

HERE = Path(__file__).resolve().parent
EXAMPLES = HERE.parent / "examples"
MINT = (85, 224, 184, 255)


def check(binary, directory):
    def render(scene, *clock):
        source = directory / "case.n0a"
        svg = directory / "sample.svg"
        png = directory / "sample.png"
        ET.ElementTree(scene).write(source, encoding="utf-8")
        subprocess.run([binary, source, *clock, "-o", svg], check=True)
        subprocess.run(["resvg", svg, png], check=True)
        with Image.open(png) as image:
            return image.convert("RGBA")

    rect = render(ET.parse(HERE / "rectangle.n0a").getroot())
    assert rect.getpixel((12, 12)) == (205, 104, 67, 255)
    assert rect.getpixel((4, 4))[3] == 0

    # Fitting an 80 x 40 PNG into a 40 x 40 rectangle keeps its middle 40 columns.
    texture = Image.new("RGBA", (80, 40), (255, 0, 0, 255))
    texture.paste(MINT, (20, 0, 40, 40))
    texture.paste((20, 40, 170, 128), (40, 0, 60, 40))
    texture.save(directory / "stripes.png")
    picture = render(ET.fromstring("""
        <scene width="56" height="56">
          <shape>
            <rect x="8" y="8" width="40" height="40"/>
            <fill><paint><image href="./stripes.png" preserveAspectRatio="xMidYMid slice"/></paint></fill>
          </shape>
        </scene>
    """))
    assert picture.getpixel((10, 20)) == MINT
    assert picture.getpixel((45, 20))[3] == 128
    assert picture.getpixel((5, 20))[3] == 0

    cutout = ET.parse(HERE / "cutout.n0a").getroot()
    normal = render(cutout)
    assert normal.getpixel((16, 32)) == (51, 102, 255, 255)
    assert normal.getpixel((48, 32))[3] == 0
    operands = cutout.find("shape/boolean")
    operands[:] = reversed(list(operands))
    assert render(cutout).getchannel("A").getbbox() is None

    # On this cubic, x(t) = 8 + 80t³. Half its length ends at x=48.
    cubic = ET.fromstring("""
        <scene width="96" height="32">
          <shape>
            <path d="M 8 16 C 8 16 8 16 88 16"/>
            <stroke stroke-width="8" stroke-linecap="butt">
              <trim start="0" end="0.5"/>
              <paint><solid color="#FFFFFFFF"/></paint>
            </stroke>
          </shape>
        </scene>
    """)
    butt = render(cubic)
    assert butt.getpixel((46, 16))[3] == 255
    assert butt.getpixel((50, 16))[3] == 0
    cubic.find("shape/stroke").set("stroke-linecap", "round")
    rounded = render(cubic)
    assert rounded.getpixel((50, 16))[3] == 255
    assert rounded.getpixel((54, 16))[3] == 0

    # One open band follows the last half of the left edge and the first
    # half of the top edge. Its miter fills the outer corner on the seam.
    rail = ET.fromstring("""
        <scene width="64" height="64">
          <shape>
            <path d="M 16 16 L 48 16 L 48 48 L 16 48 Z"/>
            <stroke stroke-width="8" stroke-linecap="butt" stroke-linejoin="miter">
              <trim start="0.875" end="1.125"/>
              <paint><solid color="#FFFFFF80"/></paint>
            </stroke>
          </shape>
        </scene>
    """)
    band = render(rail)
    for point in [(13, 13), (16, 30), (30, 16)]:
        assert band.getpixel(point)[3] == 128, point
    for point in [(16, 34), (34, 16), (48, 48)]:
        assert band.getpixel(point)[3] == 0, point

    card = ET.parse(EXAMPLES / "composition-card.n0a").getroot()
    shutil.copy(EXAMPLES / "card-picture.n0a", directory)
    def at(scene, frame=24):
        return render(scene, "--frame", str(frame))

    original = at(card)
    reordered = deepcopy(card)
    left = reordered.find("group/group")
    mask = left.find("mask")
    left.remove(mask)
    left.append(mask)
    assert at(reordered).tobytes() == original.tobytes()

    board = reordered.find("group")
    progress = board.find("shape[polyline]")
    board.remove(progress)
    left.append(progress)
    masked = at(reordered)
    assert original.getpixel((64, 174)) == MINT
    assert masked.getpixel((64, 174))[3] == 0
    assert masked.getpixel((274, 32)) == MINT

    edited = deepcopy(card)
    right = edited.findall("group/group/sequence")[1]
    right.set("source-start", "1.25s")
    slipped = at(edited)
    assert original.getpixel((272, 32)) == slipped.getpixel((278, 32)) == MINT
    assert slipped.getpixel((272, 32)) != MINT
    assert original.crop((0, 0, 176, 200)).tobytes() == slipped.crop((0, 0, 176, 200)).tobytes()

    edited.find(".//text").set("inline-size", "90")
    wrapped = at(edited)
    # Green ink comes only from the keyed span in this caption region.
    def green_rows(image):
        return {y for y in range(98, 165) for x in range(110, 210)
                if image.getpixel((x, y)) == (96, 192, 128, 255)}
    first = green_rows(original)
    assert first and max(first) <= 128
    assert green_rows(wrapped) == {y + 30 for y in first}

    earlier = at(card, 12)
    assert earlier.getpixel((74, 174)) == MINT and earlier.getpixel((78, 174)) != MINT
    fade = at(card, 60)
    assert fade.getpixel((35, 40))[3] in (127, 128)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 check_preview.py PATH_TO_N0A_PREVIEW")
    with TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
    print("Rectangle, PNG fill, cutout, mask membership, source slip, caption reflow, straight, cubic and seam-crossing trim, cap and fade probes passed.")
