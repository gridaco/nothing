"""Inspect effect order, distinct editable owners and rejected edits in public output."""

from copy import copy
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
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

    def test_a_shader_is_one_step_and_each_control_keeps_its_own_track(self):
        page = n.Scene(96, 64, fps=24)
        knitter = page.group()
        knitter.blur(1)
        pencil = knitter.shader("../looks/pencil.wgsl", amount=0, paper="#F6EFE0FF")
        knitter.shader("grain.WGSL")
        knitter.drop_shadow("red")
        pencil.amount.linear([(46, 0), (64, 1)], fill="freeze")
        paper = pencil.paper.hold([(0, "white"), (seconds(1, 2), "#102030FF")], repeat=2)
        before = page.freeze()
        steps, = ET.fromstring(before.ncf()).findall("group/filter")
        self.assertEqual([step.tag for step in steps], ["blur", "shader", "shader", "drop-shadow"])
        self.assertEqual([step.get("href") for step in steps.findall("shader")],
                         ["../looks/pencil.wgsl", "grain.WGSL"])
        amount, sheet = steps[1]
        self.assertEqual(amount.attrib, {"name": "amount", "value": "0"})
        self.assertEqual(sheet.attrib, {"name": "paper", "value": "#F6EFE0FF"})
        self.assertEqual(amount.find("animate").attrib, {"attributeName": "value", "fill": "freeze"})
        self.assertEqual([key.attrib for key in amount.find("animate")], [
            {"frame": "46", "value": "0", "ease": "linear"}, {"frame": "64", "value": "1"},
        ])
        self.assertEqual([key.get("value") for key in sheet.find("animate")], ["#FFFFFFFF", "#102030FF"])
        self.assertEqual(sheet.find("animate").get("repeatCount"), "2")
        self.assertEqual(len(steps[2]), 0)

        # Another read of the same control is the same property.
        pencil.amount.set_key(frame=64, value=.75)
        paper.set_key(at=seconds(1, 2), value="red")
        self.assertEqual(page.freeze().ncf(), before.ncf()
                         .replace(b'<key frame="64" value="1" />', b'<key frame="64" value="0.75" />')
                         .replace(b"#102030FF", b"#FF0000FF"))

    def test_everything_with_a_filter_and_a_camera_take_a_shader(self):
        page = n.Scene(96, 64, fps=24)
        paint = page.path("M0 0H9V9H0Z", fill="red")
        shapes = [
            page.rect(at=(0, 0), width=5, height=9, fill="red"), page.circle(at=(0, 0), r=5, fill="red"),
            page.ellipse(at=(0, 0), rx=5, ry=3, fill="red"), page.polygon([(0, 0), (9, 0), (9, 9)], fill="red"),
            page.line((0, 0), (9, 9)), page.polyline([(0, 0), (9, 9)]), paint, page.group(),
            page.text("Gate", at=(0, 0), font="Arial", size=9, fill="red"),
        ]
        self.assertTrue(all(shape.shader("a.wgsl", size=2).size for shape in shapes))
        link = page.sequence("bird.nothing", start=0, duration=24)
        link.shader("a.wgsl", size=2).size.linear([(4, 1), (12, 2)])
        inline = page.sequence(start=0, duration=24)
        inline.content.circle(at=(0, 0), r=5, fill="red")
        inline.shader("a.wgsl")
        wide = page.camera("wide")
        close = page.camera("close", zoom=2)
        wide.drop_shadow("red")
        tint = wide.shader("dusk.wgsl", amount=.5)
        close.shader("dusk.wgsl", amount=1)
        tint.amount.linear([(0, 0), (24, 1)])
        scene = ET.fromstring(page.freeze().ncf())
        self.assertEqual(len(scene.findall(".//shader")), len(shapes) + 4)
        first, second = scene.findall("camera")
        self.assertEqual([step.tag for step in first.find("filter")], ["drop-shadow", "shader"])
        self.assertEqual(second.find("filter/shader/param").attrib, {"name": "amount", "value": "1"})
        self.assertFalse(hasattr(wide, "backdrop_blur"))
        film = Composition(96, 64, fps=24)
        bird = film.place(Shot("bird", page.freeze(), frames=24), start=0, duration=24)
        bird.shader("a.wgsl", size=2)
        self.assertIsNotNone(ET.fromstring(film.files()["main.nothing"]).find("sequence/filter/shader"))

    def test_brackets_reach_a_control_that_python_or_the_handle_has_a_use_for(self):
        page = n.Scene(96, 64, fps=24)
        names = ["lambda", "name", "remove", "linear", "_root", "_width", "Größe", "두께"]
        shader = page.group().shader("a.wgsl", **{name: i for i, name in enumerate(names)})
        for name in names:
            shader[name].hold([(0, 1), (6, 2)])
        self.assertEqual(list(shader), names)
        self.assertIn("lambda", shader)
        self.assertNotIn("amout", shader)
        written = ET.fromstring(page.freeze().ncf()).findall(".//param")
        self.assertEqual([param.get("name") for param in written], names)
        self.assertTrue(all(len(param) == 1 for param in written))
        shader.name.set_key(frame=6, value=3)
        shader._width.set_key(frame=6, value=3)
        self.assertEqual(copy(shader)["_root"].hold([(0, 1), (6, 2)], overlap=True).__class__,
                         shader.linear.linear([(0, 1), (6, 2)], overlap=True).__class__)
        with self.assertRaisesRegex(AttributeError, r"'amout' .*a\.wgsl.*It has lambda, name"):
            shader.amout
        with self.assertRaisesRegex(KeyError, "'amout'"):
            shader["amout"]
        with self.assertRaisesRegex(AttributeError, "It has none"):
            page.group().shader("a.wgsl").amount
        with self.assertRaisesRegex(AttributeError, "'name'.*linear or hold"):
            shader.name = 4

    def test_a_refused_shader_names_the_control_and_changes_nothing(self):
        page = n.Scene(96, 64, fps=24)
        group = page.group()
        blank = page.freeze()
        for reason, href, controls in (
            ("relative path of a .wgsl file", "looks/pencil.txt", {}),
            ("relative path of a .wgsl file", "looks/pencil:2.wgsl", {}),
            ("relative path of a .wgsl file", "looks/.wgsl", {}),
            ("relative file path", "/looks/pencil.wgsl", {}),
            ("relative file path", "C:\\looks\\pencil.wgsl", {}),
            ("relative file path", "https://example.com/pencil.wgsl", {}),
            ("^amount must be a number or a color", "a.wgsl", {"size": 1, "amount": None}),
            ("^amount must be a number or a color", "a.wgsl", {"amount": True}),
            ("^amount must be finite", "a.wgsl", {"amount": float("nan")}),
            ("^amount must be finite", "a.wgsl", {"amount": 1e39}),
            ("^paper: expected #RRGGBBAA", "a.wgsl", {"paper": "#FFF"}),
            ("^'loop' .*WGSL reserves", "a.wgsl", {"loop": 1}),
            ("^'self' .*WGSL reserves", "a.wgsl", {"self": 1}),
            ("^'__size' .*WGSL reserves", "a.wgsl", {"__size": 1}),
            ("^'color' .*the color there", "a.wgsl", {"color": "#FFFFFFFF"}),
            ("^'bounds' .*its box", "a.wgsl", {"bounds": 1}),
            ("^'nothing_ink' .*begin with nothing_", "a.wgsl", {"nothing_ink": "#FFFFFFFF"}),
            ("^'line width' .*letters, digits", "a.wgsl", {"line width": 1}),
            ("^'2nd' .*letters, digits", "a.wgsl", {"2nd": 1}),
            ("^'_' .*letters, digits", "a.wgsl", {"_": 1}),
        ):
            with self.subTest(href=href, controls=controls):
                with self.assertRaisesRegex((TypeError, ValueError), reason):
                    group.shader(href, **controls)
        self.assertEqual(page.freeze(), blank)

        shader = group.shader("a.wgsl", amount=0, paper="white")
        track = shader.amount.linear([(0, 0), (8, 1)])
        lift = page.action("lift", duration=8)
        lift.linear(group.y, [(0, 0), (8, 5)])
        lift.play(start=0)
        before = page.freeze()
        for reason, change in (
            ("amount holds a number", lambda: shader.amount.linear([(0, 0), (8, "red")], overlap=True)),
            ("amount holds a number", lambda: shader.amount.set_key(frame=8, value="#FFFFFFFF")),
            ("paper holds a color", lambda: shader.paper.hold([(0, "red"), (8, 1)])),
            ("amount must be finite", lambda: track.set_key(frame=8, value=float("inf"))),
            ("amount already has a track", lambda: shader.amount.hold([(0, 0), (8, 1)])),
            ("no amount key at frame 4", lambda: shader.amount.set_key(frame=4, value=1)),
            ("two paper keys", lambda: shader.paper.hold([(0, "red")])),
            ("use a group property", lambda: lift.linear(shader.amount, [(0, 0), (8, 1)])),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex((TypeError, ValueError), reason):
                change()
        self.assertEqual(ET.fromstring(page.freeze().ncf()).find("group/filter/shader/param[2]").attrib,
                         {"name": "paper", "value": "#FFFFFFFF"})
        self.assertEqual(page.freeze(), before)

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
        with self.assertRaises(ValueError):
            right.shader("a.wgsl")
        self.assertEqual(film.files(), before)
        film.dissolve(left, right, frames=0)
        left.blur(0)
        with self.assertRaises(ValueError):
            film.dissolve(left, right, frames=8)
