"""Inspect effect order, distinct editable owners and rejected edits in public output."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.edit import Composition, Shot


class EffectTests(TestCase):
    def test_repeated_source_operations_share_a_filter_and_keep_separate_tracks(self):
        page = n.Scene(96, 64, fps=24)
        group = page.group()
        group.blur(0)
        badge = group.path("M16 16H80V48H16Z", fill="white")
        first = badge.inner_shadow("#102030B0", dx=-2, dy=3, sigma=1.5)
        badge.blur(4)
        last = badge.drop_shadow("red", dy=5)
        badge.blur(0).sigma.linear([(0, 2), (12, 0)])
        first.dx.hold([(0, -2), (4, 1)])
        last.color.linear([(0, "red"), (12, "#FF000000")], fill="freeze")
        before = page.freeze()
        owner = ET.fromstring(before.ncf()).find("group")
        self.assertEqual(owner.find("filter/blur").attrib, {"sigma": "0"})
        source, = owner.findall("shape/filter")
        self.assertEqual([op.tag for op in source], ["inner-shadow", "blur", "drop-shadow", "blur"])
        self.assertEqual(
            source[0].attrib, {"color": "#102030B0", "dx": "-2", "dy": "3", "sigma": "1.5"}
        )
        self.assertEqual(source[0].find("animate").get("attributeName"), "dx")
        self.assertIsNone(source[1].find("animate"))
        self.assertEqual(
            source[2].attrib, {"color": "#FF0000FF", "dx": "0", "dy": "5", "sigma": "0"}
        )
        self.assertEqual(source[2].find("animate").attrib, {"attributeName": "color", "fill": "freeze"})
        self.assertEqual(source[3].find("animate").get("attributeName"), "sigma")
        last.color.set_key(frame=12, value="white")
        self.assertEqual(page.freeze().ncf(), before.ncf().replace(b"#FF000000", b"#FFFFFFFF"))

    def test_backdrop_and_box_shadows_have_independent_geometry_and_tracks(self):
        page = n.Scene(96, 64, fps=24)
        glass = page.rect(at=(48, 32), width=60, height=32, radius=5, fill=None)
        shadow = glass.box_shadow("#00000080", dy=3, sigma=4, spread=-2)
        glass.backdrop_blur(2).sigma.linear([(0, 2), (12, 6)])
        glass.box_shadow("white", inset=True, spread=1)
        glass.blur(0)
        shadow.dy.linear([(0, 3), (12, -1)])
        shadow.spread.linear([(0, -2), (12, 2)])
        shadow.inset.hold([(0, False), (12, True)])
        shape = ET.fromstring(page.freeze().ncf()).find("shape")
        self.assertIsNone(shape.find("fill"))
        self.assertEqual(shape.find("filter/blur").attrib, {"sigma": "0"})
        blur, = shape.find("backdrop-filter")
        self.assertEqual((blur.tag, blur.get("sigma")), ("blur", "2"))
        self.assertEqual(blur.find("animate").get("attributeName"), "sigma")
        outer, inner = shape.findall("box-shadow")
        self.assertEqual(outer.get("spread"), "-2")
        self.assertEqual(outer.get("inset"), "false")
        self.assertEqual(inner.get("inset"), "true")
        self.assertEqual([t.get("attributeName") for t in outer], ["dy", "spread", "inset"])
        self.assertEqual(outer[2][0].get("ease"), "hold")
        self.assertEqual([key.get("value") for key in outer[2]], ["false", "true"])
        self.assertFalse(hasattr(shadow.inset, "linear"))

    def test_invalid_operations_leave_no_empty_filter_or_partial_shadow(self):
        page = n.Scene(96, 64, fps=24)
        group = page.group()
        shape = group.rect(at=(0, 0), width=5, height=9, fill="white")
        path = group.path("M0 0L1 1")
        self.assertFalse(hasattr(path, "box_shadow"))
        before = page.freeze()
        for make in (
            lambda: shape.blur(-1),
            lambda: group.backdrop_blur(3),
            lambda: path.backdrop_blur(float("nan")),
            lambda: path.drop_shadow("red", dy=True),
            lambda: path.drop_shadow("red", sigma=-1),
            lambda: path.inner_shadow("red", dx=float("inf")),
            lambda: group.inner_shadow("#fff"),
            lambda: shape.box_shadow("white", spread=-1e40),
            lambda: shape.box_shadow("white", inset=1),
        ):
            with self.assertRaises((TypeError, ValueError)):
                make()
        self.assertEqual(page.freeze(), before)
        blur = path.backdrop_blur(0)
        shadow = shape.box_shadow("white")
        shadow.inset.hold([(0, False), (1, True)])
        before = page.freeze()
        with self.assertRaises(ValueError):
            path.backdrop_blur(2)
        with self.assertRaises(ValueError):
            blur.sigma.linear([(0, 1), (12, -1)])
        with self.assertRaises(TypeError):
            shadow.inset.set_key(frame=1, value="false")
        with self.assertRaises(ValueError):
            shadow.color.hold([(0, "white"), (1, "#ddd")])
        self.assertEqual(page.freeze(), before)

    def test_placement_filter_uses_parent_frames_and_leaves_source_alone(self):
        page = n.Scene(96, 64, fps=24)
        page.group().blur(1)
        shot = Shot("plate", page.freeze(), frames=32)
        film = Composition(96, 64, fps=24)
        placed = film.place(shot, start=30, duration=24, source_start=6)
        placed.blur(4).sigma.linear([(30, 4), (42, 0)], fill="freeze")
        placed.drop_shadow("white")
        before = film.files()
        with self.assertRaisesRegex(ValueError, "mask"):
            placed.backdrop_blur(1)
        self.assertEqual(film.files(), before)
        self.assertEqual(before["plate.nothing"], page.freeze().ncf())
        source = ET.fromstring(before["main.nothing"]).find("sequence/filter")
        self.assertEqual([op.tag for op in source], ["blur", "drop-shadow"])
        self.assertEqual([k.get("frame") for k in source.find("blur/animate")], ["30", "42"])

    def test_filters_do_not_bypass_the_dissolve_guard(self):
        scene = n.Scene(96, 64, fps=24, background="white")
        shot = Shot("plate", scene.freeze(), frames=36)
        film = Composition(96, 64, fps=24)
        left = film.place(shot, start=0, duration=24)
        right = film.place(shot, start=24, duration=24, source_start=6)
        film.dissolve(left, right, frames=8)
        before = film.files()
        with self.assertRaises(ValueError):
            right.blur(1)
        self.assertEqual(film.files(), before)
        film.dissolve(left, right, frames=0)
        left.blur(0)
        with self.assertRaises(ValueError):
            film.dissolve(left, right, frames=8)
