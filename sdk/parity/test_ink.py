"""Revise one painted contribution and check the exact scope of the change."""

from collections.abc import Callable
from pathlib import Path
from xml.etree import ElementTree as ET

import nothing as n
from nothing import paint
from semantic_case import SemanticCase


ART = Path(__file__).resolve().parents[2] / "ncf/conformance/brush-strokes"


class Ink(SemanticCase):
    def check_key(
        self, page: n.Scene, owner: str, field: str, old: str, new: str,
        reject: Callable[[], None], repair: Callable[[], None], asset: str | None = None,
    ) -> None:
        """Only the named owner's key at frame 8 may change."""
        approved = page.freeze()
        saved = approved.ncf()
        expected = ET.fromstring(saved)
        key, = expected.findall(f"{owner}/animate[@attributeName='{field}']/key[@frame='8']")
        self.assertEqual(key.get("value"), old)
        with self.assertRaisesRegex(ValueError, "frame 8"):
            reject()
        self.assertEqual(page.freeze().ncf(), saved)
        repair()
        revised = page.freeze()
        self.assertEqual(approved.ncf(), saved)
        key.set("value", new)
        self.assertEqual(ET.tostring(ET.fromstring(revised.ncf())), ET.tostring(expected))
        assets = {Path(asset).name: (ART / asset).read_bytes()} if asset else None
        # At frame 8 the targeted field must equal its literal value. Keep
        # independent moving fields (phase, reveal, fill and source blur) live.
        node, = expected.findall(owner)
        track, = node.findall(f"animate[@attributeName='{field}']")
        self.assertEqual(track.get("fill"), "freeze")
        node.remove(track)
        node.set(field, new)
        animated = expected.find(".//animate") is not None
        self.check_drawing(revised, assets, frame=8, control=(ET.tostring(expected), 8 if animated else 0))

    def test_tonal(self) -> None:
        page = n.Scene(240, 80, fps=24)
        ink = page.line((20, 40), (220, 40)).stroke("red", width=40)
        plain = page.freeze()
        with self.assertRaisesRegex(ValueError, "relative"):
            ink.brush("/studio/steps.png")
        self.assertEqual(page.freeze(), plain)
        ink.brush("steps.png")
        toned = page.freeze()
        stroke, = ET.fromstring(toned.ncf()).findall("shape/stroke")
        brush, = stroke.findall("brush")
        self.assertEqual(brush.attrib, {"href": "steps.png", "type": "stretch"})
        solid, = stroke.findall("paint/solid")
        self.assertEqual(solid.attrib, {"color": "#FF0000FF"})
        reference = (ART / "tonal/01-tone.nothing").read_bytes()
        reference = reference.replace(b"#14120FFF", b"#FF0000FF").replace(b"./assets/", b"")
        self.check_drawing(toned, {"steps.png": (ART / "tonal/assets/steps.png").read_bytes()},
                           control=(reference, 0))

    def test_width_profile(self) -> None:
        page = n.Scene(240, 80, fps=24)
        ink = page.line((20, 40), (220, 40)).stroke("red", width=40)
        nib = ink.brush("steps.png", widths=(1, 1), positions=(0, 1))
        widths = nib.widths.hold([(0, (1, 1)), (8, (1, 0))], fill="freeze")
        self.check_key(
            page, "shape/stroke", "stroke-profile-widths", "1 0", "0.5 1",
            lambda: widths.set_key(frame=8, value=(1, -1)),
            lambda: widths.set_key(frame=8, value=(.5, 1)), "tonal/assets/steps.png",
        )

    def test_protected_ends(self) -> None:
        page = n.Scene(380, 120, fps=24)
        ink = page.line((40, 60), (340, 60)).stroke("white", width=60)
        nib = ink.brush("bristles.svg", slice=5)
        ends = nib.slice.hold([(0, 5), (8, (5, 10))], fill="freeze")
        self.check_key(
            page, "shape/stroke/brush", "slice", "5 10", "0 20",
            lambda: ends.set_key(frame=8, value=(0, -1)),
            lambda: ends.set_key(frame=8, value=(0, 20)), "assets/bristles.svg",
        )

    def test_extra_lap(self) -> None:
        page = n.Scene(200, 200, fps=24)
        ink = page.circle(at=(100, 100), r=50).stroke("white", width=20)
        ink.brush("rise.svg")
        end = ink.end.linear([(0, .5), (8, 1)], fill="freeze")
        self.check_key(
            page, "shape/stroke/trim", "end", "1", "1.25",
            lambda: end.set_key(frame=8, value=float("inf")),
            lambda: end.set_key(frame=8, value=1.25), "loop/assets/rise.svg",
        )

    def test_progressive(self) -> None:
        page = n.Scene(380, 120, fps=24)
        ink = page.line((40, 60), (340, 60)).stroke("red", width=60)
        ink.end.linear([(0, .04), (24, 1)], fill="freeze")
        nib = ink.brush("bristles.svg", slice=(0, 20))
        mode = nib.type.hold([(0, "stretch"), (8, "stretch")], fill="freeze")
        self.check_key(
            page, "shape/stroke/brush", "type", "stretch", "stretch-progressive",
            lambda: mode.set_key(frame=8, value="scatter"),
            lambda: mode.set_key(frame=8, value="stretch-progressive"), "assets/bristles.svg",
        )

    def test_scatter(self) -> None:
        page = n.Scene(240, 80, fps=24)
        ink = page.line((20, 40), (220, 40)).stroke("white", width=20)
        nib = ink.brush("tip.svg", type="scatter", spacing=30, size_variation=.5)
        nib.phase.linear([(0, 0), (12, 30)])
        seed = nib.seed.hold([(0, 0), (8, 1701)], fill="freeze")
        self.check_key(
            page, "shape/stroke/brush", "seed", "1701", "4294967295",
            lambda: seed.set_key(frame=8, value=2**32),
            lambda: seed.set_key(frame=8, value=2**32 - 1), "assets/tip.svg",
        )

    def test_paint(self) -> None:
        page = n.Scene(120, 60, fps=24)
        ramp = paint.linear((-20, 0), (20, 0), [(0, "white"), (1, "red")])
        face = page.circle(at=(60, 30), r=20, fill=ramp)
        rim = face.stroke(ramp, width=4)
        face.paints[0].stops[1].offset.linear([(0, 1), (8, .5)], fill="freeze")
        stop = rim.paints[0].stops[1].offset.linear([(0, 1), (8, .5)], fill="freeze")
        self.check_key(
            page, "shape/stroke/paint/gradient/stop[2]", "offset", "0.5", "0.75",
            lambda: stop.set_key(frame=8, value=1.1),
            lambda: stop.set_key(frame=8, value=.75),
        )

    def test_effects(self) -> None:
        page = n.Scene(120, 60, fps=24)
        page.circle(at=(24, 30), r=16, fill="red")
        pane = page.rect(at=(60, 30), width=80, height=50, fill="#FFFFFF33")
        pane.blur(0)
        pane.drop_shadow("#00000066", dy=2, sigma=2)
        pane.blur(2).sigma.linear([(0, 2), (8, 4)], fill="freeze")
        glass = pane.backdrop_blur(2).sigma.linear([(0, 2), (8, 4)], fill="freeze")
        self.check_key(
            page, "shape/backdrop-filter/blur", "sigma", "4", "0",
            lambda: glass.set_key(frame=8, value=-1),
            lambda: glass.set_key(frame=8, value=0),
        )

    def test_coverage(self) -> None:
        page = n.Scene(120, 60, fps=24)
        stamp = page.mesh("tip.svg", name="stamp", opacity=0,
                          points=[(0, 0), (100, 0), (100, 60)], triangles=[(0, 1, 2)])
        tile = page.group()
        tile.rect(at=(60, 30), width=100, height=48, fill="red")
        stencil = tile.mask(mode="alpha")
        stencil.line((10, 30), (110, 30)).stroke("#777777FF", width=32)
        mode = stencil.mode.hold([(0, "alpha"), (8, "alpha")], fill="freeze")
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "twice"):
            tile.clip(stamp, stamp)
        self.assertEqual(page.freeze(), before)
        tile.clip(stamp, invert=True)
        clip, = ET.fromstring(page.freeze().ncf()).findall("group/clip")
        self.assertEqual(clip.attrib, {"by": "stamp", "invert": "true"})
        self.check_key(
            page, "group/mask", "type", "alpha", "luminance",
            lambda: mode.set_key(frame=8, value="geometry"),
            lambda: mode.set_key(frame=8, value="luminance"), "assets/tip.svg",
        )
