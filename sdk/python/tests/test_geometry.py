"""Shape control, geometry ownership and revision safety through public calls."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.edit import Composition, Shot


def tracks(owner):
    return {node.get("attributeName"): node for node in owner.findall("animate")}


class GeometryTests(TestCase):
    def test_box_registration_and_dimensions_stay_local_to_each_primitive(self):
        scene = n.Scene(160, 90, fps=24)
        box = dict(at=(50, 42), anchor=(-0.25, 1), offset=(10, -5))
        rect = scene.rect(**box, width=40, height=20)
        circle = scene.circle(**box, r=2)
        ellipse = scene.ellipse(**box, rx=4, ry=8)
        for obj in (rect, circle, ellipse):
            obj.x.linear([(0, 50), (8, 75)])
            obj.anchor_u.linear([(0, -0.25), (8, 2)])
            obj.anchor_v.hold([(0, 1), (8, 0)])
            obj.offset_x.linear([(0, 10), (8, 0)])
            obj.offset_y.linear([(0, -5), (8, 0)])
            obj.attach(along=1.25)
        rect.height.linear([(0, 20), (8, 0)])
        circle.r.linear([(0, 2), (8, 4)])
        ellipse.rx.linear([(0, 4), (8, 1)])
        ellipse.ry.hold([(0, 8), (8, 9)])
        root = ET.fromstring(scene.freeze().ncf())
        registration = {
            "anchor-u": "-0.25", "anchor-v": "1", "offset-x": "10", "offset-y": "-5",
        }
        for shape, dimensions in zip(root, ({"height"}, {"r"}, {"rx", "ry"})):
            self.assertEqual(shape.attrib, {"translate-x": "50", "translate-y": "42"})
            self.assertEqual(set(tracks(shape)), {"translate-x"})
            self.assertEqual(set(tracks(shape[0])), set(registration) | dimensions)
            self.assertEqual(shape.find("group").get("along"), "1.25")
            self.assertIsNone(shape.find("fill"))
            for name, value in registration.items():
                self.assertEqual(shape[0].get(name), value)
        self.assertEqual(root[-1][0].tag, "ellipse")

    def test_corners_keep_omission_distinct_from_an_explicit_zero(self):
        scene = n.Scene(120, 80, fps=30)
        corners = [None, 0, 6, None]
        card = scene.rect(at=(60, 40), width=40, height=32, radius=8, corners=corners)
        corners.clear()
        card.radius.linear([(0, 8), (6, 14)])
        card.top_left_radius.linear([(1, 2), (5, 8)])
        card.top_right_radius.hold([(2, 0), (4, 5)])
        card.bottom_right_radius.linear([(0, 6), (6, 3)])
        card.bottom_left_radius.linear([(1, 3), (3, 5)])
        before = scene.freeze()
        rect = ET.fromstring(before.ncf()).find("shape/rect")
        self.assertNotIn("corner-top-left-radius", rect.attrib)
        self.assertNotIn("corner-bottom-left-radius", rect.attrib)
        self.assertEqual(rect.get("corner-top-right-radius"), "0")
        self.assertEqual(rect.get("corner-bottom-right-radius"), "6")
        self.assertEqual(set(tracks(rect)), {
            "corner-radius", "corner-top-left-radius", "corner-top-right-radius",
            "corner-bottom-right-radius", "corner-bottom-left-radius",
        })
        with self.assertRaisesRegex(ValueError, "corner-top-left-radius.*frame 5"):
            card.top_left_radius.set_key(frame=5, value=-1)
        self.assertEqual(scene.freeze(), before)
        card.radius.set_key(frame=6, value=9)
        self.assertEqual(scene.freeze().ncf(), before.ncf().replace(b'value="14"', b'value="9"'))

    def test_line_endpoints_and_polygon_vertices_are_geometry_properties(self):
        scene = n.Scene(100, 60, fps=24)
        line = scene.line((0, 1), (70, 5))
        line.stroke("white", width=2)
        line.at_vertex(1).circle(at=(0, 0), r=2, fill="red")
        line.x1.linear([(0, 0), (2, 6)])
        line.y1.linear([(0, 1), (2, 8)])
        line.x2.linear([(0, 70), (2, 78)])
        line.y2.linear([(0, 5), (2, 2)])
        poly = scene.polygon([(10, 0), (40, 0), (25, 15)], fill="red")
        poly.at_vertex(2)
        poly.attach(along=-0.25, orient="auto")
        poly.set_points([(10, 0), (35, 0), (25, 15)])
        root = ET.fromstring(scene.freeze().ncf())
        self.assertEqual(root[0][0].tag, "line")
        self.assertEqual(set(tracks(root[0][0])), {"x1", "x2", "y1", "y2"})
        self.assertEqual(root[0][0].attrib, {"x1": "0", "y1": "1", "x2": "70", "y2": "5"})
        self.assertEqual(root[0].find("group").get("vertex"), "1")
        self.assertEqual(root[1].find("polygon").get("points"), "10,0 35,0 25,15")
        self.assertEqual(root[1].findall("group")[1].get("along"), "-0.25")

    def test_point_lists_switch_length_only_across_held_intervals(self):
        scene = n.Scene(100, 60, fps=24)
        poly = scene.polygon([])
        start, end = [(1, 2), (3, 4)], [(1, 2), (3, 4), (5, 6)]
        poly.points.hold([(0, []), (1, start), (2, end)])
        line = scene.polyline([(4, 5)])
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "equal counts"):
            line.points.linear([(0, start), (1, end)])
        self.assertEqual(scene.freeze(), before)
        line.points.linear([(0, start), (1, start), (2, start)])
        before = scene.freeze()
        for frame in (0, 1, 2):
            with self.assertRaisesRegex(ValueError, "equal counts"):
                line.points.set_key(frame=frame, value=end)
        self.assertEqual(scene.freeze(), before)
        poly.points.set_key(frame=2, value=[])
        root = ET.fromstring(scene.freeze().ncf())
        self.assertEqual(root.find("shape/polygon").get("points"), "")
        self.assertEqual([k.get("value") for k in root.findall("shape/polygon/animate/key")],
                         ["", "1,2 3,4", ""])

    def test_boolean_preserves_paint_nested_operand_order_and_copy(self):
        scene = n.Scene(160, 90, fps=24)
        sign = scene.boolean("subtraction", fill="white")
        base = sign.rect(at=(80, 45), width=90, height=50, fill="red")
        base.width.linear([(0, 90), (12, 105)])
        sign.operation.hold([(0, "subtraction"), (12, "exclusion")])
        with self.assertRaisesRegex(ValueError, "two operands"):
            scene.freeze()  # A track is not an operand.
        holes = sign.boolean("union")
        holes.transform(at=(68, 45), rotation=5)
        label = holes.text("8", at=(0, 0), font="Arial", size=20)
        label.value.hold([(0, "8"), (2, "9")])
        with self.assertRaisesRegex(ValueError, "two operands"):
            scene.freeze()
        path = holes.path("M0 0h8v8Z", fill_rule="evenodd")
        path.fill_rule.hold([(0, "evenodd"), (3, "nonzero")])
        sign.operation.set_key(frame=12, value="intersection")
        sign.stroke("red", width=1)
        before = scene.freeze()
        root = ET.fromstring(before.ncf())
        result = root.find("shape/boolean")
        first, second = result.findall("shape")
        self.assertEqual(result.get("type"), "subtraction")
        self.assertEqual(tracks(result)["type"][-1].get("value"), "intersection")
        self.assertEqual(first[0].tag, "rect")
        self.assertEqual(first.find("fill/paint/solid").get("color"), "#FF0000FF")
        self.assertEqual(second.attrib, {"translate-x": "68", "translate-y": "45", "rotate": "5"})
        operands = second[0].findall("shape")
        self.assertEqual([op[0].tag for op in operands], ["text", "path"])
        self.assertEqual(tracks(operands[0][0])["value"][-1].get("value"), "9")
        self.assertEqual(tracks(operands[1][0])["fill-rule"][-1].get("value"), "nonzero")
        self.assertIsNotNone(root.find("shape/stroke"))
        self.assertIsNone(root.find("shape/stroke/trim"))
        for edit in (
            lambda: holes.line((0, 2), (3, 4)),
            lambda: holes.polyline([(0, 2), (3, 4)]),
            lambda: holes.path("M0 0h2Z M2 3v6"),
            lambda: path.d.hold([(0, "M0 0h2Z"), (2, "M0 0h2")]),
            lambda: base.circle(uv=(1, 1), r=1),
            lambda: path.attach(),
            lambda: sign.operation.set_key(frame=12, value="xor"),
        ):
            with self.assertRaises(ValueError):
                edit()
        self.assertEqual(scene.freeze(), before)

    def test_transform_updates_are_atomic_and_do_not_replace_tracks(self):
        scene = n.Scene(60, 40, fps=24)
        group = scene.group(pivot=(4, 2), skew_x=-18, blend_mode="normal")
        shape = group.circle(at=(20, 30), r=2, fill="red")
        self.assertIs(shape.transform(scale=(-1, 2), pivot=(1, 5), rotation=30), shape)
        shape.pivot_x.linear([(0, 1), (5, 3)])
        shape.pivot_y.hold([(0, 5), (5, 2)])
        shape.skew_x.linear([(0, 0), (5, -20)])
        shape.blend_mode.hold([(0, "multiply"), (5, "screen")])
        shape.transform(blend_mode="pass-through", skew_x=10, opacity=0.75)
        before = scene.freeze()
        group_node = ET.fromstring(before.ncf())[0]
        self.assertEqual(group_node.get("pivot-x"), "4")
        self.assertEqual(group_node.get("blend-mode"), "normal")
        node = group_node[0]
        self.assertEqual(node.attrib, {
            "scale-x": "-1", "scale-y": "2", "pivot-x": "1", "pivot-y": "5",
            "rotate": "30", "translate-x": "20", "translate-y": "30",
            "skew-x": "10", "opacity": "0.75", "blend-mode": "pass-through",
        })
        self.assertEqual(set(tracks(node)), {"pivot-x", "pivot-y", "skew-x", "blend-mode"})
        for args in ({"blend_mode": "lighter"}, {"pivot": (0,)}, {"skew_x": 90},
                     {"skew_x": -90}, {"skew_x": True}, {"opacity": 1.01}):
            with self.assertRaises((TypeError, ValueError)):
                shape.transform(at=(1, 2), **args)
            with self.assertRaises((TypeError, ValueError)):
                group.group(**args)
        with self.assertRaises(ValueError):
            shape.skew_x.set_key(frame=5, value=90)
        self.assertEqual(scene.freeze(), before)

    def test_placement_modes_and_transforms_guard_dissolves_in_both_orders(self):
        picture = n.Scene(60, 40, fps=24, background="white").freeze()
        shot = Shot("a", picture, frames=24)
        film = Composition(60, 40, fps=24)
        with self.assertRaisesRegex(ValueError, "sequence blend"):
            film.place(shot, start=0, duration=8, blend_mode="pass-through")
        a = film.place(shot, start=0, duration=8, blend_mode="multiply")
        b = film.place(shot, start=8, source_start=4, duration=8)
        with self.assertRaisesRegex(ValueError, "unmodified"):
            film.dissolve(a, b, frames=4)
        a.transform(blend_mode="normal")
        mode = b.blend_mode
        film.dissolve(a, b, frames=4)
        before = film.files()
        with self.assertRaisesRegex(ValueError, "dissolve"):
            b.transform(skew_x=15)
        with self.assertRaisesRegex(ValueError, "dissolve"):
            mode.hold([(0, "normal"), (4, "screen")])
        self.assertEqual(film.files(), before)
        film.dissolve(a, b, frames=0)
        mode.hold([(0, "normal"), (4, "screen")])
        with self.assertRaisesRegex(ValueError, "sequence blend"):
            mode.set_key(frame=4, value="pass-through")
        root = ET.fromstring(film.files()["main.nothing"])
        self.assertEqual(len(root), 2)
        self.assertEqual(tracks(root[1])["blend-mode"][-1].get("value"), "screen")

    def test_invalid_constructors_never_attach_partial_shapes(self):
        scene = n.Scene(60, 40, fps=24)
        before = scene.freeze()
        for edit in (
            lambda: scene.rect(at=(3, 4), width=1, height=2, corners=(1, 2)),
            lambda: scene.rect(at=(3, 4), width=1, height=2, corners=(None, 0, 1, -2)),
            lambda: scene.circle(at=None, r=0),
            lambda: scene.ellipse(at=(4, 4), rx=0, ry=-1),
            lambda: scene.ellipse(at=(4, 4), rx=0, ry=1, offset=(False, 0)),
            lambda: scene.line((3, 4), (1, float("inf"))),
            lambda: scene.polygon([(2, 3), (4, 6), (None, 5)]),
            lambda: scene.path("M0 0", fill_rule="even"),
            lambda: scene.boolean("difference"),
        ):
            with self.assertRaises((TypeError, ValueError)):
                edit()
        self.assertEqual(scene.freeze(), before)
