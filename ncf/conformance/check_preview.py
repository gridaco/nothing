"""Probe sampled SVGs with resvg and Pillow. Pass the path to the built preview CLI."""

from copy import deepcopy
from math import erf, sqrt
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
EXAMPLES = HERE.parent / "examples"
MINT = (85, 224, 184, 255)


def check_backdrop(render, directory):
    folder = HERE / "backdrop"
    panel = ET.parse(folder / "panel.nothing").getroot()
    sampled = render(panel)
    assert sampled.getpixel((21, 2)) == (255, 255, 255, 255)
    assert sampled.getpixel((28, 14)) == (255, 255, 0, 255)
    sigma = panel.find("shape/backdrop-filter/blur")
    sigma.set("sigma", "0")
    sharp = render(panel)
    assert sampled.getpixel((21, 14))[0] < sharp.getpixel((21, 14))[0]
    assert sampled.getpixel((25, 14))[0] > sharp.getpixel((25, 14))[0]
    assert sampled.getpixel((51, 16)) == sharp.getpixel((51, 16))
    assert sampled.getpixel((51, 16))[0] > 0
    sigma.set("sigma", "3")
    panel.find("shape/filter/drop-shadow").set("dx", "0")
    assert render(panel).getpixel((21, 14)) == sampled.getpixel((21, 14))

    shutil.copy(folder / "window.nothing", directory)
    scopes = ET.parse(folder / "scopes.nothing").getroot()
    outside = render(scopes, "--frame", "0")
    scoped = render(scopes, "--frame", "1")
    black, white = (0, 0, 0, 255), (255, 255, 255, 255)
    assert outside.getpixel((22, 16)) == black
    assert scoped.getpixel((6, 16)) == scoped.getpixel((29, 16)) == black
    assert scoped.getpixel((6, 15)) == white
    r, g, b, a = scoped.getpixel((22, 16))
    assert 0 < r == g == b < 255 and a == 255
    assert render(scopes, "--time", "1/24s").tobytes() == scoped.tobytes()

    camera = render(ET.parse(folder / "camera.nothing").getroot())
    assert camera.getpixel((0, 16))[3] == 128
    assert abs(camera.getpixel((35, 16))[3] - 24) <= 5
    assert camera.getpixel((63, 16))[3] == 0

    shutil.copy(folder / "camera.nothing", directory)
    rotated = render(ET.fromstring("""
        <scene width="112" height="96" frame-rate="24">
          <sequence href="camera.nothing" begin="0f" dur="1f" source-start="0s"
                    translate-x="40" translate-y="20" rotate="30"/>
        </scene>
    """), "--frame", "0")
    # Interior samples near the oblique left viewport edge and across the
    # original half-plane edge carry the referenced camera's alpha response.
    assert rotated.getpixel((33, 35))[3] == 128
    assert abs(rotated.getpixel((62, 52))[3] - 24) <= 5

    # At the black side of a bright edge, mask alpha and owner opacity
    # multiply once. The mask's left edge must not crop the blur's input.
    weighted = ET.fromstring("""
        <scene width="64" height="32" background="#000000FF">
          <shape><rect anchor-u="0" anchor-v="0" width="32" height="32"/>
            <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          </shape>
          <group opacity="0.5">
            <backdrop-filter><blur sigma="4"/></backdrop-filter>
            <mask type="alpha"><shape><rect anchor-u="0" anchor-v="0" offset-x="32" width="32" height="32"/>
              <fill><paint><solid color="#FFFFFF80"/></paint></fill>
            </shape></mask>
          </group>
        </scene>
    """)
    mixed = render(weighted)
    weighted.find("group").set("opacity", "1")
    weighted.find("group/mask/shape/fill/paint/solid").set("color", "#FFFFFFFF")
    full = render(weighted)
    assert mixed.getpixel((31, 16)) == full.getpixel((31, 16)) == white
    r, g, b, a = mixed.getpixel((32, 16))
    uncovered = full.getpixel((32, 16))[0]
    assert uncovered > 128 and a == 255 and r == g == b
    assert abs(r - uncovered * 0.5 * 128 / 255) <= 2


def check_drawable_blending(render, directory):
    folder = HERE / "blending"
    scene = ET.parse(folder / "source-filter.nothing").getroot()
    zero, first, end = (render(scene, "--frame", str(frame)) for frame in (0, 1, 4))
    for image in (zero, first):
        assert image.getpixel((20, 4)) == (0, 0, 0, 255)
        assert image.getpixel((44, 4)) == (255, 255, 0, 255)
        assert image.getpixel((31, 30)) == (0, 0, 255, 255)
        assert image.getpixel((32, 30)) == (255, 255, 255, 255)
    assert zero.getpixel((20, 20)) == (255, 255, 0, 255)
    assert first.getpixel((20, 20))[0] >= 253
    assert zero.getpixel((20, 13)) == (0, 0, 255, 255)
    assert 0 < first.getpixel((20, 13))[0] < end.getpixel((20, 13))[0]

    assert render(scene, "--frame", "0").tobytes() == zero.tobytes()

    plate = render(ET.parse(folder / "plate.nothing").getroot())
    for point, value in [((8, 4), 64), ((24, 4), 128), ((40, 4), 192),
                         ((8, 20), 96), ((24, 20), 96), ((40, 20), 96)]:
        *rgb, alpha = plate.getpixel(point)
        assert alpha == 255 and all(abs(c - value) <= 1 for c in rgb), (point, rgb)

    shutil.copy(folder / "plate.nothing", directory)
    placement = ET.parse(folder / "placement.nothing").getroot()
    for frame, value in enumerate((64, 64, 192, 128)):
        *rgb, alpha = render(placement, "--frame", str(frame)).getpixel((24, 4))
        assert alpha == 255 and all(abs(c - value) <= 1 for c in rgb), (frame, rgb)

    group = scene.findall("group")[1]
    group.find("filter").clear()
    empty = render(scene, "--frame", "0")
    assert empty.getpixel((20, 20)) == (0, 0, 0, 255)


    frost = ET.fromstring("""
        <scene width="64" height="32" background="#000000FF">
          <shape><rect anchor-u="0" anchor-v="0" width="32" height="32"/>
            <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          </shape>
          <group opacity="0.5">
            <mask type="alpha"><shape><rect anchor-u="0" anchor-v="0" offset-x="32" width="32" height="32"/>
              <fill><paint><solid color="#FFFFFF80"/></paint></fill>
            </shape></mask>
            <shape><rect anchor-u="0" anchor-v="0" offset-x="32" width="32" height="32"/>
              <backdrop-filter><blur sigma="4"/></backdrop-filter>
            </shape>
          </group>
        </scene>
    """)
    mixed = render(frost)
    frost.find("group").set("opacity", "1")
    frost.find("group").remove(frost.find("group/mask"))
    full = render(frost)
    uncovered = full.getpixel((32, 16))[0]
    assert uncovered > 128
    assert abs(mixed.getpixel((32, 16))[0] - uncovered * 0.5 * 128 / 255) <= 2
    frost.find("group").set("blend-mode", "normal")
    assert render(frost).getpixel((32, 16)) == (0, 0, 0, 255)


def check_layer_filters(render, directory):
    def assert_pixel(image, point, expected):
        pixel = image.getpixel(point)
        # resvg can round through 8-bit linear RGB inside an SVG filter.
        assert all(abs(a - b) <= 2 for a, b in zip(pixel, expected)), (point, pixel)

    shutil.copytree(EXAMPLES / "linked-artwork", directory / "linked-artwork")
    scene = ET.parse(EXAMPLES / "layer-filters.nothing").getroot()
    sharp = render(scene, "--frame", "0")

    # Both geometry shadows cast from the bare rectangle, including its
    # actual rounded corner. No cast is visible through the panel interior.
    assert sharp.getpixel((17, 17)) == (179, 79, 233, 255)
    assert sharp.getpixel((74, 35)) == (67, 141, 235, 255)
    assert sharp.getpixel((76, 35))[3] == 0
    assert sharp.getpixel((35, 35))[3] == 0
    assert sharp.getpixel((7, 7))[3] == 0
    assert sharp.getpixel((56, 35)) == MINT

    # A hard cast exposes the alpha of an image fill without a blur tail.
    assert_pixel(sharp, (140, 72), (249, 171, 82, 255))
    assert sharp.getpixel((160, 72))[3] == 128
    assert sharp.getpixel((140, 57))[3] == 0
    assert_pixel(sharp, (140, 28), (0, 120, 128, 255))

    # Check widening tails and a later seek back to the opening frame.
    point = (254, 40)
    middle = render(scene, "--frame", "12")
    soft = render(scene, "--frame", "24")
    assert sharp.getpixel(point)[3] == 0
    assert 5 < middle.getpixel(point)[3] < soft.getpixel(point)[3] < 100
    static_middle = deepcopy(scene)
    blur = static_middle.find("shape/filter/blur")
    blur.remove(blur.find("animate"))
    blur.set("sigma", "4")
    assert render(static_middle).tobytes() == middle.tobytes()
    assert render(scene, "--frame", "0").tobytes() == sharp.tobytes()
    scene.find("shape/filter/blur/animate/key[@frame='24']").set("value", "4")
    assert render(scene, "--frame", "24").tobytes() == middle.tobytes()

    # A vertical step at x=64 has an analytic Gaussian response. Check
    # alpha on transparency, then the same edge between opaque black and
    # white. The second case distinguishes linear from encoded sRGB blur.
    edge = ET.fromstring("""
        <scene width="128" height="64"><group>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="64" offset-y="0" width="64" height="64"/>
            <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          </shape>
          <filter><blur sigma="8"/></filter>
        </group></scene>
    """)
    transparent_edge = render(edge)
    edge.find("group").insert(0, ET.fromstring("""
        <shape><rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="128" height="64"/>
          <fill><paint><solid color="#000000FF"/></paint></fill></shape>
    """))
    opaque_edge = render(edge)
    for x in (56, 63, 64, 71):
        energy = (1 + erf((x + 0.5 - 64) / (8 * sqrt(2)))) / 2
        alpha = transparent_edge.getpixel((x, 32))[3]
        r, g, b, a = opaque_edge.getpixel((x, 32))
        encoded = 1.055 * energy ** (1 / 2.4) - 0.055
        # A raster backend may approximate the Gaussian with box kernels.
        assert abs(alpha - 255 * energy) <= 6, (x, alpha, energy)
        assert a == 255 and r == g == b and abs(r - 255 * encoded) <= 6, (x, r, encoded)

    # Geometry shadows are independent. Two image drop shadows instead
    # feed forward, so the second cast also includes the first cast's alpha.
    chained = ET.fromstring("""
        <scene width="96" height="44">
          <shape>
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" dy="0" sigma="0" color="#FF0000FF"/>
              <drop-shadow dx="24" dy="0" sigma="0" color="#0000FFFF"/>
            </filter>
          </shape>
        </scene>
    """)
    normal = render(chained)
    assert_pixel(normal, (25, 20), MINT)
    assert normal.getpixel((40, 20)) == (255, 0, 0, 255)
    assert normal.getpixel((54, 20)) == (0, 0, 255, 255)
    assert normal.getpixel((66, 20)) == (0, 0, 255, 255)
    assert normal.getpixel((46, 20)) == (255, 0, 0, 255)
    filters = chained.find("shape/filter")
    filters[:] = reversed(list(filters))
    swapped = render(chained)
    assert swapped.getpixel((66, 20)) == (255, 0, 0, 255)
    assert swapped.getpixel((46, 20)) == (0, 0, 255, 255)

    for shadow in filters:
        shadow.tag = "box-shadow"
        shadow.set("spread", "0")
        chained.find("shape").append(shadow)
    chained.find("shape").remove(filters)
    independent = render(chained)
    assert independent.getpixel((40, 20)) == (255, 0, 0, 255)
    assert independent.getpixel((54, 20)) == (0, 0, 255, 255)
    assert independent.getpixel((66, 20))[3] == 0
    assert independent.getpixel((46, 20)) == (255, 0, 0, 255)

    # The blur tail is visible outside the geometry; the filter also
    # receives the assembled box shadow when the shape has no paint.
    combined = ET.fromstring("""
        <scene width="96" height="56">
          <shape>
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <box-shadow dx="18" sigma="2" color="#FF0000FF"/>
            <filter><drop-shadow dy="16" color="#0000FFFF"/></filter>
          </shape>
        </scene>
    """)
    cast = render(combined)
    assert cast.getpixel((25, 20))[3] == 0
    assert 5 < cast.getpixel((35, 21))[3] < 80
    red = cast.getpixel((43, 21))
    blue = cast.getpixel((43, 37))
    assert red == (255, 0, 0, blue[3]) and red[3] > 230
    assert blue[:3] == (0, 0, 255)

    # Let the mask retain the cast while discarding its source. A second
    # cast overlaps the first, so opacity must apply after the filter stack.
    masked = ET.fromstring("""
        <scene width="96" height="44">
          <shape opacity="0.5">
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" dy="0" sigma="0" color="#FF0000FF"/>
              <drop-shadow dx="24" dy="0" sigma="0" color="#0000FFFF"/>
            </filter>
            <mask type="geometry">
              <shape><rect anchor-u="0" anchor-v="0" offset-x="44" offset-y="16" width="12" height="12"/></shape>
            </mask>
          </shape>
        </scene>
    """)
    crop = render(masked)
    assert crop.getpixel((25, 20))[3] == 0
    assert crop.getpixel((40, 20))[3] == 0
    assert_pixel(crop, (46, 20), (255, 0, 0, 128))
    assert_pixel(crop, (54, 20), (0, 0, 255, 128))
    assert crop.getpixel((66, 20))[3] == 0

    # Groups and compound clips filter their assembled children. The same
    # mask and opacity work on the result for all three owners.
    shape = masked.find("shape")
    filters = shape.find("filter")
    mask = shape.find("mask")
    shape.remove(filters)
    shape.remove(mask)
    del shape.attrib["opacity"]
    masked.remove(shape)
    layer = ET.SubElement(masked, "group", {"opacity": "0.5"})
    layer.extend((shape, filters, mask))
    assert render(masked).tobytes() == crop.tobytes()
    masked.set("frame-rate", "24")
    layer.tag = "sequence"
    layer.attrib.update({"begin": "0s", "dur": "1s", "source-start": "0s"})
    assert render(masked, "--frame", "0").tobytes() == crop.tobytes()
    source = ET.Element("scene", {"width": "32", "height": "44"})
    layer.remove(shape)
    source.append(shape)
    ET.ElementTree(source).write(directory / "filter-source.nothing", encoding="utf-8")
    layer.set("href", "./filter-source.nothing")
    assert render(masked, "--frame", "0").tobytes() == crop.tobytes()


def check_attachments(render, directory):
    scene = ET.fromstring("""
        <scene width="64" height="48">
          <shape opacity="0.5">
            <shape u="0" v="0" translate-x="-4"><rect anchor-u="0" anchor-v="0" width="14" height="12"/>
              <fill><paint><solid color="#00FF00FF"/></paint></fill></shape>
            <rect anchor-u="0" anchor-v="0" offset-x="10" offset-y="10" width="20" height="12"/>
            <shape u="1" v="0" translate-x="-6"><rect anchor-u="0" anchor-v="0" width="14" height="12"/>
              <fill><paint><solid color="#0000FFFF"/></paint></fill></shape>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>
    """)
    # Opacity covers the assembled surface once, including both overlaps.
    image = render(scene)
    for x, rgb in [(8, (0, 255, 0)), (12, (255, 0, 0)), (26, (0, 0, 255)), (34, (0, 0, 255))]:
        assert image.getpixel((x, 15)) == (*rgb, 128), (x, image.getpixel((x, 15)))
    assert render(scene, "--inspect-attachments").tobytes() == image.tobytes()

    host = scene.find("shape")
    # The bottom paint's mode sees the green attachment beneath the red fill.
    # The siblings outside this host do not form part of its backdrop.
    paint = host.find("fill/paint")
    paint.set("blend-mode", "multiply")
    scene.set("background", "#0000FFFF")
    host.set("opacity", "1")
    blended = render(scene)
    assert blended.getpixel((12, 15)) == (0, 0, 0, 255)
    assert blended.getpixel((22, 15)) == (255, 0, 0, 255)
    assert render(scene, "--inspect-attachments").tobytes() == blended.tobytes()
    # An opaque white upper paint replaces red inside the stack. Applying the
    # bottom multiply once to the assembled white turns it green over green.
    # Blending both paints separately onto the attachment would leave it white.
    top = ET.fromstring('<paint><solid color="#FFFFFFFF"/></paint>')
    host.find("fill").append(top)
    stacked = render(scene)
    assert stacked.getpixel((12, 15)) == (0, 255, 0, 255)
    assert stacked.getpixel((22, 15)) == (255, 255, 255, 255)
    host.find("fill").remove(top)
    del paint.attrib["blend-mode"]
    del scene.attrib["background"]
    for child in host.findall("shape"):
        host.remove(child)
    del host.attrib["opacity"]
    mask = ET.fromstring("""
        <mask><shape u="0.5" v="0">
          <rect anchor-u="0" anchor-v="0" width="4" height="12"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          <shape u="1" v="0"><rect anchor-u="0" anchor-v="0" width="4" height="12"/>
            <fill><paint><solid color="#000000FF"/></paint></fill></shape>
        </shape></mask>
    """)
    host.append(mask)
    for kind, expected_attached_alpha in [("geometry", 0), ("alpha", 255), ("luminance", 0)]:
        mask.set("type", kind)
        image = render(scene)
        assert image.getpixel((18, 15))[3] == 0
        assert image.getpixel((22, 15))[3] == 255
        assert image.getpixel((26, 15))[3] == expected_attached_alpha, kind

    # A referenced scene starts with its own canvas as the nearest host.
    source = ET.fromstring("""
        <scene width="8" height="12"><shape u="0.5" v="0.5">
          <rect anchor-u="0" anchor-v="0" width="4" height="4"/><fill><paint><solid color="#0000FFFF"/></paint></fill>
        </shape></scene>
    """)
    ET.ElementTree(source).write(directory / "attachment-source.nothing", encoding="utf-8")
    host.remove(mask)
    scene.set("frame-rate", "24")
    ET.SubElement(host, "sequence", {"u": "0.5", "v": "0", "begin": "0s", "dur": "1s",
                                     "source-start": "0s", "href": "attachment-source.nothing"})
    image = render(scene, "--frame", "0")
    assert image.getpixel((25, 17)) == (0, 0, 255, 255)
    assert image.getpixel((22, 17)) == (255, 0, 0, 255)

    # Inline content has a slipped clock, but its host's bounds were sampled
    # in the parent. At frame zero the host is 20 wide and the child's u is 1.
    slip = ET.fromstring("""
        <scene width="64" height="16" frame-rate="24"><shape>
          <rect anchor-u="0" anchor-v="0" width="20" height="16"><animate attributeName="width" fill="freeze">
            <key frame="0" value="20" ease="hold"/><key frame="8" value="40"/>
          </animate></rect>
          <sequence begin="0s" dur="1s" source-start="1/2s">
            <shape u="0"><animate attributeName="u" fill="freeze">
              <key frame="0" value="0" ease="hold"/><key frame="8" value="1"/>
            </animate><rect anchor-u="0" anchor-v="0" width="4" height="16"/>
              <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>
          </sequence></shape></scene>
    """)
    early, late = (render(slip, "--frame", str(f)) for f in (0, 12))
    assert (early.getpixel((22, 8))[3], early.getpixel((42, 8))[3]) == (255, 0)
    assert (late.getpixel((22, 8))[3], late.getpixel((42, 8))[3]) == (0, 255)


def check_inner_shadows(render):
    scene = ET.parse(EXAMPLES / "inner-shadows.nothing").getroot()
    start, middle, end = (render(scene, "--frame", str(frame)) for frame in (0, 12, 24))

    # The inset follows the rounded geometry above fill and under strokes.
    assert start.getpixel((21, 35)) == (179, 79, 233, 255)
    assert start.getpixel((16, 35)) == MINT
    assert start.getpixel((17, 17))[3] == 0
    assert start.getpixel((13, 35))[3] == 0
    assert start.getpixel((35, 35))[3] == 0
    panel = scene.find("shape")
    fill = ET.fromstring('<fill><paint><solid color="#FFFFFFFF"/></paint></fill>')
    panel.insert(1, fill)
    filled = render(scene)
    assert filled.getpixel((21, 35)) == (179, 79, 233, 255)
    assert filled.getpixel((35, 35)) == (255, 255, 255, 255)
    panel.remove(fill)
    inset = panel.find("box-shadow")
    inset.set("spread", "-2")
    contracted = render(scene)
    assert contracted.getpixel((21, 35)) == (179, 79, 233, 255)
    assert contracted.getpixel((23, 35))[3] == 0
    assert start.getpixel((23, 35)) == (179, 79, 233, 255)
    inset.set("spread", "20")
    collapsed = render(scene)
    assert collapsed.getpixel((35, 35)) == (179, 79, 233, 255)
    assert collapsed.getpixel((17, 17))[3] == 0
    inset.set("spread", "2")
    inset.set("sigma", "3")
    soft_panel = render(scene)
    assert soft_panel.getpixel((13, 35))[3] == 0
    assert 0 < soft_panel.getpixel((28, 35))[3] < soft_panel.getpixel((24, 35))[3] < 255
    inset.set("sigma", "0")

    # An animated positive offset moves the inner tint across the opaque
    # disc. The separate translucent dot and its drop cast retain alpha.
    def teal(image, point):
        pixel = image.getpixel(point)
        assert all(abs(a - b) <= 2 for a, b in zip(pixel, (0, 120, 128, 255))), pixel

    teal(start, (129, 27))
    assert middle.getpixel((129, 27)) == (255, 0, 0, 255)
    teal(middle, (136, 27))
    assert end.getpixel((136, 27)) == (255, 0, 0, 255)
    for sample in (start, middle, end):
        assert sample.getpixel((122, 27))[3] == 0
        assert sample.getpixel((160, 27))[3] == 128
        assert sample.getpixel((160, 71))[3] == 128
        assert sample.getpixel((140, 71))[3] == 255
    assert middle.getpixel((160, 27))[0] > start.getpixel((160, 27))[0] + 8
    assert middle.getpixel((160, 27))[0] >= 250

    picture = scene.findall("shape")[1]
    filters = picture.find("filter")
    inner = filters.find("inner-shadow")
    static_middle = deepcopy(scene)
    static_inner = static_middle.find("shape/filter/inner-shadow")
    static_inner.remove(static_inner.find("animate"))
    static_inner.set("dx", "6")
    assert render(static_middle).tobytes() == middle.tobytes()
    inner.find("animate/key[@frame='24']").set("value", "6")
    assert render(scene, "--frame", "24").tobytes() == middle.tobytes()
    assert render(scene, "--frame", "0").tobytes() == start.tobytes()
    filters.remove(inner)
    no_inner = render(scene)
    for sample in (start, middle, end):
        # Compare the entire linked picture and its cast, including the
        # translucent disc, antialiased edges and fully transparent gaps.
        delta = [abs(a - b) for a, b in zip(
            sample.getchannel("A").crop((100, 8, 180, 92)).getdata(),
            no_inner.getchannel("A").crop((100, 8, 180, 92)).getdata(),
        )]
        assert max(delta) <= 1

    # With half-alpha white over transparency and an opaque black tint,
    # the unshifted center has about half its original linear light.
    # The uncovered left edge is fully tinted. Both keep the input alpha.
    translucent = ET.fromstring("""
        <scene width="40" height="24"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="32" height="16"/>
          <fill><paint><solid color="#FFFFFF80"/></paint></fill>
          <filter><inner-shadow dx="6" color="#000000FF"/></filter>
        </shape></scene>
    """)
    shaded = render(translucent)
    assert shaded.getpixel((6, 12)) == (0, 0, 0, 128)
    r, g, b, a = shaded.getpixel((20, 12))
    assert a == 128 and r == g == b and abs(r - 188) <= 2
    assert shaded.getpixel((37, 12))[3] == 0

    # A hole casts an inner edge just like the outer silhouette. Full
    # shadow color never supplies coverage inside the hole.
    cutout = ET.fromstring("""
        <scene width="64" height="48"><shape>
          <boolean type="subtraction">
            <shape><rect anchor-u="0" anchor-v="0" offset-x="8" offset-y="8" width="48" height="32"/></shape>
            <shape><rect anchor-u="0" anchor-v="0" offset-x="24" offset-y="16" width="16" height="16"/></shape>
          </boolean>
          <fill><paint><solid color="#55E0B8FF"/></paint></fill>
          <filter><inner-shadow dx="6" color="#FF0000FF"/></filter>
        </shape></scene>
    """)
    cut = render(cutout)
    mint = cut.getpixel((22, 24))
    assert all(abs(a - b) <= 2 for a, b in zip(mint, MINT)), mint
    assert cut.getpixel((32, 24))[3] == 0
    assert cut.getpixel((41, 24)) == (255, 0, 0, 255)
    cutout.find("shape/filter/inner-shadow").set("sigma", "2")
    soft_cut = render(cutout)
    assert soft_cut.getchannel("A").tobytes() == cut.getchannel("A").tobytes()
    assert soft_cut.getpixel((46, 24))[0] > cut.getpixel((46, 24))[0] + 30

    # When the drop comes first, its coverage participates in the inner
    # operation. Swapping them shifts the tinted strip onto the drop.
    chain = ET.fromstring("""
        <scene width="48" height="32"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="8" width="12" height="16"/>
          <fill><paint><solid color="#55E0B8FF"/></paint></fill>
          <filter>
            <inner-shadow dx="6" color="#FF0000FF"/>
            <drop-shadow dx="-6" color="#0000FFFF"/>
          </filter>
        </shape></scene>
    """)
    normal = render(chain)
    assert normal.getpixel((16, 16)) == (0, 0, 255, 255)
    assert normal.getpixel((22, 16)) == (255, 0, 0, 255)
    chain_filter = chain.find("shape/filter")
    chain_filter[:] = reversed(list(chain_filter))
    swapped = render(chain)
    assert swapped.getpixel((16, 16)) == (255, 0, 0, 255)
    mint = swapped.getpixel((22, 16))
    assert all(abs(a - b) <= 2 for a, b in zip(mint, MINT)), mint
    assert swapped.getchannel("A").tobytes() == normal.getchannel("A").tobytes()


def check_boolean_text(render, cutout, normal):
    blue = (41, 84, 126, 255)
    # The stems disappear from the painted card. The counters and the
    # unchanged horizontal rule remain visible.
    for x in (148, 175, 209, 229, 243):
        assert normal.getpixel((x, 30))[3] == 0, x
    for x in (156, 185, 202, 219):
        assert normal.getpixel((x, 24)) == blue, x
    without_line = deepcopy(cutout)
    without_line.remove(without_line.findall("shape")[-1])
    assert render(without_line).getpixel((148, 36))[3] == 0
    assert all(normal.getpixel((x, 36)) == (255, 255, 255, 255) for x in range(113, 296))
    assert normal.getpixel((113, 50)) == blue

    edited = deepcopy(cutout)
    right = edited.findall("shape")[1]
    operand = right.find("boolean/shape[text]")
    assert operand.find("text").text == "BOOK"
    operand.find("text").text = "INK"
    ink = render(edited)
    assert ink.crop((0, 0, 104, 64)).tobytes() == normal.crop((0, 0, 104, 64)).tobytes()
    assert ink.getpixel((148, 30)) == blue
    assert all(ink.getpixel((x, 36)) == (255, 255, 255, 255) for x in range(113, 296))
    assert normal.getpixel((220, 30)) == blue
    assert ink.getpixel((220, 30))[3] == 0

    held = deepcopy(cutout)
    held.set("frame-rate", "24")
    text = held.findall("shape")[1].find("boolean/shape/text")
    text.append(ET.fromstring("""
        <animate attributeName="value" fill="freeze">
          <key frame="0" value="BOOK" ease="hold"/>
          <key frame="24" value="INK"/>
        </animate>
    """))
    for frame, expected in ((0, normal), (12, normal), (24, ink), (48, ink)):
        assert render(held, "--frame", str(frame)).tobytes() == expected.tobytes(), frame

    # Source appearance is irrelevant even when it would omit all glyphs
    # or create ink beyond the glyph outlines in a painted shape.
    operand.set("opacity", "0")
    operand.extend(ET.fromstring("""
        <appearance>
          <fill><paint><solid color="#FF000000"/></paint></fill>
          <stroke stroke-width="12"><paint><solid color="#FF0000FF"/></paint></stroke>
          <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="1" height="1"/></shape></mask>
        </appearance>
    """))
    assert render(edited).tobytes() == ink.tobytes()

    # Compare all operations to independently rendered operands. A 3x3
    # neighborhood excludes boundary pixels where samples are antialiased.
    text = deepcopy(cutout.findall("shape")[1].find("boolean/shape[text]"))
    text.set("translate-x", "8")
    rectangle = ET.fromstring('<shape><rect anchor-u="0" anchor-v="0" offset-x="124" offset-y="8" width="84" height="46"/></shape>')
    paint = ET.fromstring('<fill><paint><solid color="#FFFFFFFF"/></paint></fill>')

    def coverage(source):
        standalone = ET.Element("scene", cutout.attrib)
        shape = deepcopy(source)
        shape.append(deepcopy(paint))
        standalone.append(shape)
        alpha = render(standalone).getchannel("A")
        return tuple(zip(alpha.filter(ImageFilter.MinFilter(3)).getdata(),
                         alpha.filter(ImageFilter.MaxFilter(3)).getdata()))

    rect_coverage, text_coverage = coverage(rectangle), coverage(text)
    stable = {pair: [] for pair in ((False, False), (False, True), (True, False), (True, True))}
    for index, (r, t) in enumerate(zip(rect_coverage, text_coverage)):
        if r in ((0, 0), (255, 255)) and t in ((0, 0), (255, 255)):
            stable[(bool(r[0]), bool(t[0]))].append(index)
    assert all(len(indices) > 50 for indices in stable.values())

    geometry = ET.Element("scene", cutout.attrib)
    shape = ET.SubElement(geometry, "shape")
    operands = ET.SubElement(shape, "boolean")
    shape.append(paint)
    for kind, contains in (
        ("union", lambda a, b: a or b),
        ("intersection", lambda a, b: a and b),
        ("subtraction", lambda a, b: a and not b),
        ("exclusion", lambda a, b: a != b),
    ):
        operands.set("type", kind)
        for reverse in (False, True):
            operands[:] = (text, rectangle) if reverse else (rectangle, text)
            alphas = list(render(geometry).getchannel("A").getdata())
            for (r, t), indices in stable.items():
                expected = 255 * (contains(t, r) if reverse else contains(r, t))
                assert all(alphas[index] == expected for index in indices), (kind, reverse, r, t)

    # Closely spaced baselines overlap two O glyphs. Sample the shared
    # stems against two standalone glyphs to distinguish a union from XOR.
    first, second = (deepcopy(text) for _ in range(2))
    for glyph, baseline in ((first, "40"), (second, "48")):
        glyph.find("text").text = "O"
        glyph.find("text").set("y", baseline)
    lines = deepcopy(first)
    lines.find("text").text = "O\nO"
    lines.find("text").set("line-height", "8")
    operands.set("type", "subtraction")
    full = ET.fromstring('<shape><rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="304" height="64"/></shape>')
    operands[:] = (full, lines)
    alphas = list(render(geometry).getchannel("A").getdata())
    overlap = []
    for index, (a, b) in enumerate(zip(coverage(first), coverage(second))):
        if a in ((0, 0), (255, 255)) and b in ((0, 0), (255, 255)):
            assert alphas[index] == 255 - max(a[0], b[0]), index
            if a[0] and b[0]:
                overlap.append(index)
    assert len(overlap) > 20


def check_placement_units(render):
    scene = ET.fromstring("""
        <scene width="2" height="1" frame-rate="24">
          <sequence begin="48f" dur="12f" source-start="0s">
            <shape><rect anchor-u="0" anchor-v="0" width="1" height="1"/>
              <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>
          </sequence>
        </scene>
    """)
    seconds_clip = deepcopy(scene.find("sequence"))
    seconds_clip.attrib.update({"begin": "2s", "dur": "0.5s", "translate-x": "1"})
    scene.append(seconds_clip)
    for rate, frame_start, frame_end in [(24, 120, 150), (30, 96, 120)]:
        scene.set("frame-rate", str(rate))
        # Render the boundary samples on an independent 60 fps grid.
        for boundary in {frame_start, frame_end, 120, 150}:
            for n in [boundary - 1, boundary]:
                picture = render(scene, "--time", f"{n}/60s")
                expected = [frame_start <= n < frame_end, 120 <= n < 150]
                assert list(picture.getchannel("A").getdata()) == [255 * v for v in expected], (rate, n)


def check_cameras(render, binary, directory):
    case = HERE / "cameras"
    scene = ET.parse(case / "index.nothing").getroot()
    shutil.copyfile(case / "child.nothing", directory / "child.nothing")
    red = (233, 52, 52, 255)
    background = (16, 24, 32, 255)
    samples = {
        frame: render(scene, "--frame", str(frame))
        for frame in (0, 11, 12, 24, 36, 48)
    }
    for frame, point in ((0, (32, 22)), (11, (32, 22)), (12, (44, 44)),
                         (24, (32, 58)), (36, (32, 22))):
        picture = samples[frame]
        assert picture.getpixel(point) == red, (frame, point)
        assert picture.getpixel((0, 0)) == background, frame
    assert samples[12].getpixel((32, 22)) == background
    assert samples[24].getpixel((44, 44)) == background
    assert samples[0].getpixel((80, 22)) == red
    assert samples[0].getpixel((71, 13)) == (33, 48, 64, 255)
    assert samples[0].tobytes() == samples[36].tobytes()
    assert samples[0].getpixel((50, 40)) == background
    assert samples[48].getpixel((50, 40)) == (69, 207, 128, 255)

    def rejects(case, message):
        source = directory / "invalid-camera.nothing"
        ET.ElementTree(case).write(source, encoding="utf-8")
        reply = subprocess.run([binary, source, "--frame", "0"], capture_output=True, text=True)
        assert reply.returncode and message in reply.stderr and str(source) in reply.stderr, reply

    missing = deepcopy(scene)
    del missing.attrib["camera"]
    rejects(missing, "require an authored scene camera")
    unknown = deepcopy(scene)
    unknown.find("animate/key[@frame='24']").set("value", "missing")
    rejects(unknown, "unknown camera")
    repeated = deepcopy(scene)
    repeated.find("camera[@id='tracking']").set("id", "wide")
    rejects(repeated, "duplicate camera id")
    invalid_id = deepcopy(scene)
    invalid_id.find("camera[@id='tracking']").set("id", "wide view")
    rejects(invalid_id, "invalid camera id")
    zero = deepcopy(scene)
    zero.find("camera[@id='tracking']").set("zoom", "0")
    rejects(zero, "invalid zoom")


def check_font_resolution(render):
    scene = ET.parse(HERE / "fonts" / "caption.nothing").getroot()
    arithmetic = HERE / "attached-drawables" / "arithmetic.ttf"
    serif = HERE.parents[1] / "fixtures" / "fonts" / "PT_Serif" / "PTSerif-Regular.ttf"
    primary = f"NCF Arithmetic@400={arithmetic}"
    fallback = f"PT Serif@400={serif}"
    both = ("--fonts-only", "--font", primary, "--font", fallback)

    mixed = render(scene, *both)
    control = deepcopy(scene)
    caption = control.find("shape/text")
    caption.text = "AA "
    ET.SubElement(caption, "span", {"font-family": "PT Serif"}).text = "ЖЖ"
    assert mixed.tobytes() == render(control, *both).tobytes()
    # At 20 units the arithmetic face draws each A as a solid 12×13 rectangle.
    assert mixed.crop((0, 0, 120, 30)).getbbox() == (4, 12, 28, 25)
    assert mixed.crop((0, 30, 120, 80)).getbbox()

    substituted = render(scene, "--fonts-only", "--font", fallback)
    control = deepcopy(scene)
    control.find("shape/text").set("font-family", "PT Serif")
    assert substituted.tobytes() == render(control, *both).tobytes()
    assert substituted.tobytes() != mixed.tobytes()
    exhausted = render(scene, "--fonts-only", "--font", primary)
    assert exhausted.crop((0, 0, 120, 30)).tobytes() == mixed.crop((0, 0, 120, 30)).tobytes()
    marks = exhausted.crop((0, 30, 120, 80))
    assert marks.getbbox() and marks.tobytes() != mixed.crop((0, 30, 120, 80)).tobytes()


def check(binary, directory):
    def render(scene, *clock):
        source = directory / "case.nothing"
        svg = directory / "sample.svg"
        png = directory / "sample.png"
        ET.ElementTree(scene).write(source, encoding="utf-8")
        subprocess.run([binary, source, *clock, "-o", svg], check=True)
        subprocess.run(["resvg", svg, png], check=True)
        with Image.open(png) as image:
            return image.convert("RGBA")

    trim = ET.parse(HERE / "compound-trim.nothing").getroot()
    for frame in (7, 0, 5, 6, 8, 6):
        sample = render(trim, "--frame", str(frame))
        probes = [
            (8, 10, frame > 0), (56, 10, frame >= 6), (64, 10, False),
            (72, 10, frame > 6), (79, 10, frame > 6), (86, 10, frame == 8),
            (6, 28, frame >= 6), (72, 30, frame > 6),
            (38, 55, False), (47, 55, True), (57, 55, True),
            (64, 55, False), (70, 55, True), (81, 55, True), (86, 55, False),
        ]
        for x, y, covered in probes:
            assert sample.getpixel((x, y))[3] == (255 if covered else 0), (frame, x, y)

    compound = ET.parse(HERE / "compound-path.nothing").getroot()
    for args, filled in [((), True), (("--frame", "1"), False), (("--frame", "0"), True)]:
        sample = render(compound, *args)
        for x in (0, 24, 48):
            assert sample.getpixel((x + 4, 12)) == (255,) * 4
            assert sample.getpixel((x + 12, 12))[3] == (255 if filled else 0)

    # Reversing only the inner contour cuts the same hole under either rule.
    for path in compound.iter("path"):
        path.set("d", path.get("d").replace("M8 8H16V16H8Z", "M8 8V16H16V8Z"))
    nonzero = render(compound)
    assert nonzero.tobytes() == render(compound, "--frame", "1").tobytes()
    assert all(nonzero.getpixel((x, 12))[3] == 0 for x in (12, 36, 60))

    check_font_resolution(render)
    check_placement_units(render)
    check_cameras(render, binary, directory)
    check_layer_filters(render, directory)
    check_backdrop(render, directory)
    check_drawable_blending(render, directory)
    check_inner_shadows(render)
    check_attachments(render, directory)

    # A caller-sized scene colors its entire viewport underneath its artwork.
    canvas = ET.fromstring("""
        <scene frame-rate="24">
          <animate attributeName="background" fill="remove">
            <key frame="12" value="#FF000080" ease="linear"/>
            <key frame="24" value="#0000FF80"/>
          </animate>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="3" offset-y="2" width="4" height="4"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
          </shape>
        </scene>
    """)
    for frame, alpha in [(0, 0), (12, 128), (18, 128), (24, 0)]:
        sample = render(canvas, "--frame", str(frame), "--viewport", "12x8")
        pixel = sample.getpixel((11, 7))
        assert pixel[3] == alpha and sample.getpixel((5, 4)) == MINT
        if frame == 18:
            assert all(abs(a - b) <= 1 for a, b in zip(pixel, (128, 0, 128, 128))), pixel
    canvas.set("background", "#FF000080")
    larger = render(canvas, "--viewport", "20x16")
    assert larger.getpixel((19, 15)) == (255, 0, 0, 128)
    assert larger.getpixel((5, 4)) == MINT

    # A small placed scene contributes only on its viewport. Placement opacity
    # applies once to its translucent background before it meets the parent.
    (directory / "panel.nothing").write_text('<scene width="8" height="6" background="#FF000080"/>')
    parent = ET.fromstring("""
        <scene width="20" height="16" frame-rate="24" background="#0000FFFF">
          <sequence href="./panel.nothing" begin="0s" dur="1s" source-start="0s"
                    translate-x="4" translate-y="3" opacity="0.5"/>
        </scene>
    """)
    placed = render(parent, "--frame", "0")
    for point in ((4, 3), (11, 8)):
        assert all(abs(a - b) <= 1 for a, b in zip(placed.getpixel(point), (64, 0, 191, 255)))
    for point in ((3, 3), (12, 8), (11, 9)):
        assert placed.getpixel(point) == (0, 0, 255, 255)
    assert render(parent, "--frame", "24").getpixel((4, 3)) == (0, 0, 255, 255)

    rect = render(ET.parse(HERE / "rectangle.nothing").getroot())
    assert rect.getpixel((12, 12)) == (205, 104, 67, 255)
    assert rect.getpixel((4, 4))[3] == 0

    corners = ET.parse(EXAMPLES / "rectangle-corners.nothing").getroot()
    wide = render(corners, "--frame", "0")
    assert wide.getpixel((8, 8)) == MINT
    assert wide.getpixel((68, 11))[3] == 0
    assert wide.getpixel((64, 15)) == MINT
    assert wide.getpixel((64, 48))[3] == 0
    assert wide.getpixel((12, 51)) == MINT
    assert wide.getpixel((8, 55))[3] == 0

    # The right edge limits the wide rectangle by 48/60. The bottom edge
    # limits the resized rectangle by 30/50. Both factors apply to all corners.
    for frame, width, radii in [(0, 64, (16, 32, 8)), (24, 30, (12, 24, 6))]:
        expected = deepcopy(corners)
        geometry = expected.find("shape/rect")
        geometry.remove(geometry.find("animate"))
        geometry.set("width", str(width))
        for corner, radius in zip(("top-right", "bottom-right", "bottom-left"), radii):
            geometry.set(f"corner-{corner}-radius", str(radius))
        assert render(corners, "--frame", str(frame)).tobytes() == render(expected).tobytes()
    assert render(corners, "--frame", "48").tobytes() == wide.tobytes()

    # Ungroup a rotated square under a group stretched horizontally by two.
    grouped = ET.fromstring("""
        <scene width="96" height="64">
          <group translate-x="40" translate-y="8" scale-x="2">
            <shape rotate="45"><rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="16" height="16"/>
              <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            </shape>
          </group>
        </scene>
    """)
    expected = render(grouped)
    group = grouped.find("group")
    shape = group.find("shape")
    grouped.remove(group)
    grouped.append(shape)
    shape.attrib.update({"translate-x": "40", "translate-y": "8",
                         "rotate": "26.565051177078", "skew-x": "-36.869897645844",
                         "scale-x": "1.581138830084", "scale-y": "1.264911064067"})
    assert expected.getpixel((40, 20)) == MINT
    assert render(grouped).tobytes() == expected.tobytes()
    shape.set("skew-x", "0")
    assert render(grouped).tobytes() != expected.tobytes()

    paths = ET.parse(EXAMPLES / "path-syntax.nothing").getroot()
    compact_mask = paths.find("shape/mask/shape/path")
    compact_data = compact_mask.attrib["d"]
    absolute_data = (
        "M 12 32 L 20 20 L 32 20 L 32 16 C 36 16 40 12 44 12 "
        "C 48 12 52 16 56 16 Q 60 16 64 20 Q 68 24 72 24 "
        "A 8 8 0 0 1 80 32 L 80 40 L 12 40 Z"
    )
    first = render(paths, "--frame", "0")
    assert first.getpixel((44, 15)) == MINT
    assert first.getpixel((70, 35)) == MINT
    assert first.getpixel((15, 16))[3] == first.getpixel((79, 24))[3] == 0
    compact_mask.set("d", absolute_data)
    assert render(paths, "--frame", "0").tobytes() == first.tobytes()
    compact_mask.set("d", compact_data)

    # Render the same contour as a trimmed stroke to exercise its shorthand
    # through length measurement and subdivision as well as through a mask.
    outline = deepcopy(paths)
    outline.remove(outline.find("shape"))
    outline_path = outline.find("shape/path")
    outline_path.set("d", compact_data)
    trim = outline.find("shape/stroke/trim")
    trim.remove(trim.find("animate"))
    trim.set("start", "0.04")
    trim.set("end", "0.53")
    compact_outline = render(outline)
    assert compact_outline.getpixel((44, 13))[3] == 255
    assert compact_outline.getpixel((44, 40))[3] == 0
    outline_path.set("d", absolute_data)
    assert render(outline).tobytes() == compact_outline.tobytes()

    # The full ellipse arc runs above its endpoints. Half its length reaches
    # the top of the ellipse; a quarter-length edit stops before that crest.
    for frame, expected in [(0, (0, 0, 0)), (12, (255, 255, 0)),
                            (24, (255, 255, 255)), (12, (255, 255, 0))]:
        sample = render(paths, "--frame", str(frame))
        points = [(31, 64), (51, 56), (88, 64)]
        assert tuple(sample.getpixel(point)[3] for point in points) == expected, frame
        assert sample.crop((0, 0, 120, 44)).tobytes() == first.crop((0, 0, 120, 44)).tobytes()
        svg = ET.parse(directory / "sample.svg").getroot()
        strokes = [node for node in svg.iter("{http://www.w3.org/2000/svg}path")
                   if "stroke-width" in node.attrib]
        assert len(strokes) == (1 if frame else 0)
        assert all(node.get("stroke-dasharray") is None for node in strokes)

    end_key = paths.find("shape/stroke/trim/animate/key[@frame='24']")
    end_key.set("value", "0.25")
    edited_arc = render(paths, "--frame", "24")
    # A quarter of the length reaches x≈35.18. A quarter of the angle
    # reaches only x≈31.72 and would leave this pixel clear.
    assert edited_arc.getpixel((34, 62))[3] == 255
    assert edited_arc.getpixel((51, 56))[3] == edited_arc.getpixel((88, 64))[3] == 0

    # Fitting an 80 x 40 PNG into a 40 x 40 rectangle keeps its middle 40 columns.
    texture = Image.new("RGBA", (80, 40), (255, 0, 0, 255))
    texture.paste(MINT, (20, 0, 40, 40))
    texture.paste((20, 40, 170, 128), (40, 0, 60, 40))
    texture.save(directory / "stripes.png")
    picture = render(ET.fromstring("""
        <scene width="56" height="56">
          <shape>
            <rect anchor-u="0" anchor-v="0" offset-x="8" offset-y="8" width="40" height="40" corner-radius="12"
                  corner-bottom-right-radius="0"/>
            <fill><paint><image href="./stripes.png" preserveAspectRatio="xMidYMid slice"/></paint></fill>
          </shape>
        </scene>
    """))
    assert picture.getpixel((10, 20)) == MINT
    assert picture.getpixel((45, 20))[3] == 128
    assert picture.getpixel((5, 20))[3] == 0
    assert picture.getpixel((8, 8))[3] == 0
    assert picture.getpixel((47, 47))[3] == 128

    # An external SVG with a viewBox-only intrinsic ratio is an ordinary image.
    # It appears once at 2:1 and again as a centered slice on a square mask.
    case = EXAMPLES / "linked-artwork"
    mark = directory / "mark.svg"
    shutil.copyfile(case / "mark.svg", mark)
    artwork = ET.parse(case / "scene.nothing").getroot()
    for frame, cy in ((0, 28), (6, 34), (12, 40), (24, 28)):
        shot = render(artwork, "--frame", str(frame))
        assert shot.getpixel((44, cy)) == (0, 120, 128, 255)
        assert shot.getpixel((44, cy - 15))[3] == 0
        assert shot.getpixel((64, cy))[3] == 128
        assert shot.getpixel((120, 32)) == (115, 76, 203, 255)
        assert shot.getpixel((141, 32))[3] == 128
        assert shot.getpixel((98, 10))[3] == 0
        assert shot.getpixel((145, 32))[3] == 0
    travel = artwork.find("shape/animate/key[@frame='12']")
    travel.set("value", "4")
    assert render(artwork, "--frame", "12").getpixel((44, 20))[3] == 255
    travel.set("value", "12")

    # Replace the SVG in place. The scene bytes and both references stay fixed.
    mark.write_text(mark.read_text().replace('r="14"', 'r="2"'))
    replaced = render(artwork, "--frame", "0")
    assert replaced.getpixel((50, 28))[3] == replaced.getpixel((128, 32))[3] == 0
    assert replaced.getpixel((44, 28))[3] == replaced.getpixel((120, 32))[3] == 255

    # PNG and SVG paints share mask coverage, including transformed mask sources.
    mask_source = artwork.find("shape/mask/shape")
    mask_source.set("translate-x", "-4")
    mask_source.set("opacity", "0.5")
    mask_source.find("fill/paint/image").set("href", "./stripes.png")
    masked_png = render(artwork, "--frame", "0")
    assert masked_png.getpixel((104, 32))[3] == 128
    assert masked_png.getpixel((128, 32))[3] == 64
    assert masked_png.getpixel((142, 32))[3] == 0

    cutout = ET.parse(HERE / "cutout.nothing").getroot()
    normal = render(cutout)
    assert normal.getpixel((16, 32)) == (51, 102, 255, 255)
    assert normal.getpixel((48, 32))[3] == 0
    check_boolean_text(render, cutout, normal)
    operands = cutout.find("shape/boolean")
    operands[:] = reversed(list(operands))
    reversed_cutout = render(cutout)
    assert reversed_cutout.crop((0, 0, 104, 64)).getchannel("A").getbbox() is None
    assert reversed_cutout.crop((104, 0, 304, 64)).tobytes() == normal.crop((104, 0, 304, 64)).tobytes()

    # Subtract a translated rounded hole. Its square bottom-left corner
    # removes paint where the diagonally opposite round corner leaves it.
    rounded_cut = ET.fromstring("""
        <scene width="80" height="80">
          <shape>
            <boolean type="subtraction">
              <shape><rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="80" height="80" corner-radius="16"/></shape>
              <shape translate-x="20" translate-y="20">
                <rect anchor-u="0" anchor-v="0" offset-x="0" offset-y="0" width="40" height="40" corner-radius="16"
                      corner-bottom-left-radius="0"/>
              </shape>
            </boolean>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
          </shape>
        </scene>
    """)
    cut = render(rounded_cut)
    assert cut.getpixel((0, 0))[3] == 0
    assert cut.getpixel((58, 21)) == MINT
    assert cut.getpixel((21, 58))[3] == 0
    assert cut.getpixel((40, 40))[3] == 0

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

    # The trimmed band crosses the top-left arc and the seam at its top tangent.
    curved = ET.fromstring("""
        <scene width="80" height="80">
          <shape>
            <rect anchor-u="0" anchor-v="0" offset-x="16" offset-y="16" width="48" height="48" corner-top-left-radius="16"/>
            <stroke stroke-width="4" stroke-linecap="butt">
              <trim start="0.85" end="1.15"/>
              <paint><solid color="#FFFFFF80"/></paint>
            </stroke>
          </shape>
        </scene>
    """)
    curved_band = render(curved)
    for point in [(20, 20), (16, 33), (40, 16)]:
        assert curved_band.getpixel(point)[3] == 128, point
    for point in [(16, 16), (16, 40), (62, 16), (64, 64)]:
        assert curved_band.getpixel(point)[3] == 0, point

    card = ET.parse(EXAMPLES / "composition-card.nothing").getroot()
    shutil.copy(EXAMPLES / "card-picture.nothing", directory)
    def at(scene, frame=24):
        return render(scene, "--frame", str(frame))

    # A host-labeled placement has the same source clock and picture as the
    # unlabeled one. Exercise the shipped example and the optional spelling list.
    profile = EXAMPLES / "host-labels"
    host_source = profile / "card.nothing"
    checker = [sys.executable, HERE.parent / "tools/vocabulary.py"]
    listed = [*checker, "--host-attributes", profile / "attributes.txt"]
    subprocess.run([*listed, host_source], check=True)
    unlisted = subprocess.run([*checker, host_source], capture_output=True, text=True)
    assert unlisted.returncode and "unlisted spelling sequence.name" in unlisted.stderr

    # Retain the example's relative resource layout for each edited copy.
    shutil.copy(EXAMPLES / "composition-card.nothing", directory)
    host_dir = directory / "host-labels"
    host_dir.mkdir()
    edited_host = host_dir / "card.nothing"
    labeled = host_source.read_bytes()
    plain = labeled.replace(b' name="Status card" ui:color="blue"', b'')
    assert labeled != plain
    def sample_svg(path, frame):
        return subprocess.check_output([binary, path, "--frame", str(frame)])
    for frame in (0, 12, 24, 48):
        original_svg = sample_svg(host_source, frame)
        for metadata in (plain, labeled.replace(b'Status card', b'Renamed')):
            edited_host.write_bytes(metadata)
            assert sample_svg(edited_host, frame) == original_svg
            assert edited_host.read_bytes() == metadata

    for before, after, message in [
        (b'name=', b'nmae=', 'unlisted spelling sequence.nmae'),
        (b'begin=', b'width="12" begin=', 'unlisted spelling sequence.width'),
    ]:
        edited_host.write_bytes(labeled.replace(before, after))
        failure = subprocess.run([*listed, edited_host], capture_output=True, text=True)
        assert failure.returncode and message in failure.stderr, failure.stderr

    original = at(card)
    assert original.getpixel((55, 52)) == (84, 64, 72, 255)
    assert original.getpixel((210, 52)) == (148, 88, 88, 255)
    assert original.getpixel((0, 0))[3] == 0
    source_path = directory / "card-picture.nothing"
    source_bytes = source_path.read_bytes()
    original_key = b'frame="48" value="#945858FF"'
    assert source_bytes.count(original_key) == 1
    source_path.write_bytes(source_bytes.replace(original_key, b'frame="48" value="#142838FF"'))
    recolored = at(card)
    assert recolored.getpixel((55, 52)) == recolored.getpixel((210, 52)) == (20, 40, 56, 255)
    assert recolored.getpixel((272, 32)) == MINT
    assert recolored.crop((0, 96, 320, 200)).tobytes() == original.crop((0, 96, 320, 200)).tobytes()
    source_path.write_bytes(source_bytes)
    for frame, corner_alpha in [(0, (255, 255)), (12, (0, 255)), (24, (0, 0)),
                                (36, (0, 0)), (12, (0, 255))]:
        sample = at(card, frame)
        assert tuple(sample.getpixel(point)[3] for point in [(19, 19), (23, 23)]) == corner_alpha
        assert sample.getpixel((16, 87))[3] == 0
        assert sample.getpixel((176, 19))[3] == 255
    assert render(card, "--time", "0.5s").tobytes() == at(card, 12).tobytes()
    edited_corner = deepcopy(card)
    key = edited_corner.find("group/group/mask/shape/rect/animate"
                             "[@attributeName='corner-top-left-radius']/key[@frame='24']")
    key.set("value", "0")
    assert at(edited_corner).getpixel((19, 19))[3] == 255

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
    # The upright leg crosses the center of pixel row 140 at
    # x = 96 + (140.5 - 174) * tan(skew). Probe both its ink and empty space.
    for frame, ink_x in [(24, 96), (36, 110), (48, 129)]:
        sample = at(card, frame)
        for x in (96, 110, 129):
            if x == ink_x:
                assert sample.getpixel((x, 140)) == MINT, (frame, x)
            else:
                assert sample.getpixel((x, 140))[3] == 0, (frame, x)
        assert sample.getpixel((88, 174)) == MINT, frame

    midpoint = at(card, 36)
    assert render(card, "--time", "1.5s").tobytes() == midpoint.tobytes()
    straight = deepcopy(card)
    end_key = straight.find("group/shape/animate[@attributeName='skew-x']/key[@frame='48']")
    end_key.set("value", "0")
    edited_end = at(straight, 48)
    assert edited_end.getpixel((96, 140)) == MINT and edited_end.getpixel((129, 140))[3] == 0
    fade = at(card, 60)
    assert fade.getpixel((60, 44))[3] in (127, 128)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 check_preview.py PATH_TO_NCF_PREVIEW")
    with TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
    print("Mixed-script font fallback, named cameras, attached drawable order, isolation, masks and referenced scenes, inner shadows, source and backdrop filters, drawable blending, canvas background, rectangle corners, skewed ungroup, animated skew, linked SVG picture and mask, PNG fill, text and circle cutouts, mask membership, source slip, caption reflow, SVG path syntax, straight, cubic, elliptic arc and seam-crossing trim, cap and fade probes passed.")
