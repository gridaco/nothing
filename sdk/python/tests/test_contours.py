"""Exercise editable contour geometry, paint and attachments without a renderer."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n


class ContourTests(TestCase):
    def test_shared_geometry_survives_point_and_independent_key_edits(self):
        page = n.Scene(160, 120, fps=24)
        points = [[0, 0], [60, 0], [60, 40]]
        route = page.group(at=(30, 30)).polyline(points)
        route.stroke("#557085FF", width=12)
        stripe = route.stroke("white", width=5, cap="round", join="round", end=0)
        route.at_vertex(1).circle(at=(0, 0), r=5, fill="white")
        tip = route.attach(orient="auto")
        arrow = "M -6,-7 L 9,0 L -6,7 Z"
        tip.path(arrow, fill="red")
        tip.opacity.hold([(0, 0), (1, 1)], fill="freeze")
        keys = [[0, 0], [24, 1]]
        stripe.end.linear(keys, fill="freeze")
        tip.along.linear(keys, fill="freeze")
        first = page.freeze()
        saved = first.ncf()
        host = ET.fromstring(saved).find("group/shape")
        self.assertEqual(
            [c.tag for c in host], ["polyline", "stroke", "stroke", "group", "group"]
        )
        self.assertEqual(host[0].get("points"), "0,0 60,0 60,40")
        casing, ink = host.findall("stroke")
        self.assertEqual(casing.find("trim").attrib, {"start": "0", "end": "1"})
        self.assertIsNone(casing.find(".//animate"))
        self.assertEqual(casing.find("paint/solid").get("color"), "#557085FF")
        self.assertEqual(ink.get("stroke-width"), "5")
        self.assertEqual(ink.get("stroke-linecap"), "round")
        self.assertEqual(ink.get("stroke-linejoin"), "round")
        self.assertEqual(ink.find("trim").attrib, {"start": "0", "end": "0"})
        bend, follower = host.findall("group")
        self.assertEqual(bend.attrib, {"vertex": "1", "orient": "none"})
        self.assertEqual(follower.attrib, {"along": "0", "orient": "auto"})
        self.assertEqual(follower.find("shape/path").get("d"), arrow)
        self.assertEqual(follower.find("shape/fill/paint/solid").get("color"), "#FF0000FF")
        self.assertEqual(follower.find("animate").get("attributeName"), "opacity")
        for owner, name in [(ink.find("trim"), "end"), (follower, "along")]:
            track = owner.find(f"animate[@attributeName='{name}']")
            self.assertEqual(track.get("fill"), "freeze")
            self.assertEqual(
                [k.attrib for k in track],
                [
                    {"frame": "0", "value": "0", "ease": "linear"},
                    {"frame": "24", "value": "1"},
                ],
            )

        points[-1][-1] = 60
        keys.clear()
        self.assertEqual(page.freeze(), first)
        route.set_points(points)
        points.clear()
        moved = saved.replace(b"60,40", b"60,60")
        self.assertEqual(page.freeze().ncf(), moved)
        tip.along.set_key(frame=24, value=0.8)
        left, right = moved.rsplit(b'frame="24" value="1"', 1)
        self.assertEqual(page.freeze().ncf(), left + b'frame="24" value="0.8"' + right)
        self.assertEqual(first.ncf(), saved)

    def test_width_and_color_belong_to_the_selected_stroke_and_its_solid(self):
        page = n.Scene(100, 50, fps=24)
        route = page.polyline([(15, 25), (85, 25)])
        casing = route.stroke("red", width=12)
        stripe = route.stroke("white", width=5, end=0)
        casing.width.hold([(0, 12), (12, 14)], fill="freeze")
        casing.color.linear([(0, "red"), (12, "#FF000080")], fill="freeze")
        stripe.end.linear([(0, 0), (12, 1)], fill="freeze")
        stripe.width.linear([(12, 5), (16, 9), (20, 5)])
        stripe.color.hold([(0, "white"), (12, "#FFCE62FF")], fill="freeze")
        first = page.freeze()
        saved = first.ncf()
        base, top = ET.fromstring(saved).findall("shape/stroke")
        for stroke, width, color, width_ease, color_ease in (
            (base, "12", "#FF0000FF", "hold", "linear"),
            (top, "5", "#FFFFFFFF", "linear", "hold"),
        ):
            self.assertEqual(stroke.get("stroke-width"), width)
            solid = stroke.find("paint/solid")
            self.assertEqual(solid.get("color"), color)
            self.assertEqual(stroke.find("animate").get("attributeName"), "stroke-width")
            self.assertEqual(solid.find("animate").get("attributeName"), "color")
            self.assertEqual(stroke.find("animate/key").get("ease"), width_ease)
            self.assertEqual(solid.find("animate/key").get("ease"), color_ease)
        self.assertEqual(top.find("trim/animate").get("attributeName"), "end")
        stripe.width.set_key(frame=16, value=8.5)
        stripe.color.set_key(frame=12, value="red")
        expected = saved.replace(b'value="9"', b'value="8.5"')
        expected = expected.replace(b'value="#FFCE62FF"', b'value="#FF0000FF"')
        self.assertEqual(page.freeze().ncf(), expected)
        self.assertNotEqual(first, page.freeze())
        self.assertEqual(first.ncf(), saved)

    def test_failed_stroke_appearance_edits_leave_the_drawing_intact(self):
        page = n.Scene(100, 50, fps=24)
        route = page.path("M 0,0 L 40,20")
        stroke = route.stroke("white", width=2)
        for prop, keys, invalid in (
            (stroke.width, [(0, 2), (12, 0)], (-1, True, float("inf"), float("nan"))),
            (stroke.color, [(0, "white"), (12, "red")], ("#fff", "#12345ggg", None)),
        ):
            before = page.freeze()
            for value in invalid:
                with self.assertRaises((ValueError, TypeError)):
                    prop.linear([keys[0], (12, value)])
            self.assertEqual(page.freeze(), before)
            prop.linear(keys)
            valid = page.freeze()
            with self.assertRaises(ValueError):
                prop.hold(keys)
            for value in invalid:
                with self.assertRaises((ValueError, TypeError)):
                    prop.set_key(frame=12, value=value)
            self.assertEqual(page.freeze(), valid)

    def test_closed_path_keeps_authored_curves_and_unwrapped_positions(self):
        page = n.Scene(80, 40, fps=30)
        d = " M+1.0, 3.5 Q12,20 30,0.5\n C1e1,-2.25 22,-.3 30,20Z "
        loop = page.path(d, fill="red")
        stripe = loop.stroke(
            "white", width=2.5, cap="square", join="bevel", start=-0.15, end=0
        )
        stripe.start.hold([(0, -0.15), (24, 1.25)])
        stripe.end.linear([(0, 0), (24, 1.4)])
        stripe.start.set_key(frame=24, value=1.2)
        tip = loop.attach(along=-0.25)
        tip.along.linear([(0, -0.25), (24, 1.2)])
        tip.group().polyline(((1, 2), (3, 4))).stroke("red", width=0)
        loop.at_vertex(2, orient="auto")
        host = ET.fromstring(page.freeze().ncf()).find("shape")
        self.assertEqual(host.find("path").get("d"), d)
        self.assertEqual(host.find("fill/paint/solid").get("color"), "#FF0000FF")
        self.assertIsNotNone(host.find("group/group/shape/polyline"))
        trim = host.find("stroke/trim")
        self.assertEqual(trim.attrib, {"start": "-0.15", "end": "0"})
        start, end = trim.findall("animate")
        self.assertEqual(start.get("attributeName"), "start")
        self.assertEqual(start[0].get("ease"), "hold")
        self.assertEqual(start[-1].get("value"), "1.2")
        self.assertEqual(end[-1].get("value"), "1.4")
        self.assertEqual(host.find("group").get("along"), "-0.25")
        with self.assertRaises(ValueError):
            loop.at_vertex(3)  # Neither control points nor Z count.

    def test_bare_open_hosts_do_not_paint_or_gain_a_clock(self):
        page = n.Scene(30, 20)
        host = page.path("M0,0 C5,10 5,10 0,0")
        marker = host.attach(along=0.6)
        marker.rect(at=(0, 0), width=2, height=2, fill="red")
        line = page.polyline([(1, 1), (1, 1)])
        before = page.freeze()
        root = ET.fromstring(before.ncf())
        self.assertEqual([c.tag for c in root[0]], ["path", "group"])
        self.assertEqual([c.tag for c in root[1]], ["polyline"])
        with self.assertRaises(ValueError):
            marker.along.linear([(0, 0), (1, 1)])
        with self.assertRaises(ValueError):
            host.attach(along=1.25)
        self.assertEqual(page.freeze(), before)
        stroke = line.stroke("red", width=1, start=0.8, end=0.2)
        with self.assertRaises(ValueError):
            stroke.start.hold([(0, 0), (1, 1)])

    def test_vertex_keys_can_reach_a_new_endpoint_without_widening_the_base(self):
        page = n.Scene(160, 120, fps=24)
        start = [(10, 10), (25, 25)]
        route = page.polyline(start)
        tip = route.at_vertex(1)
        route.points.hold([(0, start), (12, [*start, (95, 40)])], fill="freeze")
        track = tip.vertex.hold([(0, 1), (12, 2)], fill="freeze")
        track.set_key(frame=12, value=1.5)
        saved = page.freeze()
        group = ET.fromstring(saved.ncf()).find("shape/group")
        self.assertEqual(group.get("vertex"), "1")
        self.assertEqual(group.find("animate/key[@frame='12']").get("value"), "1.5")
        with self.assertRaises(ValueError):
            tip.locate(vertex=2)
        for value in (-0.1, 2.1, True, float("nan")):
            with self.subTest(value=value), self.assertRaises((ValueError, TypeError)):
                track.set_key(frame=12, value=value)
        self.assertEqual(page.freeze(), saved)

    def test_path_keys_can_add_vertices_but_only_a_closed_contour_allows_laps(self):
        page = n.Scene(160, 120, fps=24)
        start = "M10 10 L25 25"
        end = start + " L95 40"
        route = page.path(start)
        geometry = route.d.hold([(0, start), (12, end)], fill="freeze")
        marker = route.at_vertex(1)
        move = marker.morph("move")
        move.weight.hold([(0, 0), (12, 1)], fill="freeze")
        marker.vertex.target(move, 2)
        tip = route.attach()
        for invalid in (end, end + " Z M30 30 L40 30 Z"):
            geometry.set_key(frame=12, value=invalid)
            before = page.freeze()
            with self.subTest(path=invalid), self.assertRaises(ValueError):
                tip.along.hold([(0, 0), (12, 1.25)], fill="freeze")
            self.assertEqual(page.freeze(), before)
        geometry.set_key(frame=12, value=end + " Z")
        track = tip.along.hold([(0, 0), (12, 1.25)], fill="freeze")
        saved = page.freeze()
        self.assertIn(b'frame="12" value="1.25"', saved.ncf())
        with self.assertRaises(ValueError):
            tip.locate(along=1.25)
        with self.assertRaises(ValueError):
            track.set_key(frame=12, value=float("inf"))
        self.assertEqual(page.freeze(), saved)

    def test_invalid_geometry_is_rejected_before_insertion_or_replacement(self):
        page = n.Scene(160, 120, fps=24)
        route = page.polyline([(0, 0), (10, 20)])
        before = page.freeze()
        for points in (
            [1, 2], [(0, 0), (0,)], [(0, 0), (True, 1)],
            [(0, 1), (float("nan"), 1)], [(0, 0), (1, 10**400)],
        ):
            for edit in (page.polyline, route.set_points):
                with (
                    self.subTest(points=points),
                    self.assertRaises((ValueError, TypeError)),
                ):
                    edit(points)
        with self.assertRaises(ValueError):
            route.set_points([(0, 0), (10, 20), (30, 10)])
        for d in (
            None, "L0 0 L1 1",
            "M0 0 L1 1foo", "M0 0 L1 1,", "M0 0 L1,,1", "M0 0 C1 2 3 4 5",
            "M0 0 Q1 2 3 4 5", "M0 0 L. 1", "M0 0 L1. 2", "M0 0 L1e 2",
            "M0 0 L1e39 0", "M0 0 L1e500 0", "M0 0 L1 NaN", "M0 0 L1 2\0",
        ):
            with self.subTest(d=d), self.assertRaises((ValueError, TypeError)):
                page.path(d)
        with self.assertRaises(ValueError):
            page.path("M0 0 L1 1", fill="invalid")
        self.assertEqual(page.freeze(), before)

    def test_rejected_strokes_locators_and_tracks_preserve_every_owner(self):
        page = n.Scene(160, 120, fps=24)
        route = page.polyline([(0, 0), (10, 20)])
        stripe = route.stroke("white", width=3)
        tip = route.attach()
        before = page.freeze()
        for options in (
            {"width": -1}, {"width": True}, {"width": float("inf")}, {"color": "#fff"},
            {"cap": "miter"}, {"join": "square"}, {"start": -1}, {"end": 1.1},
        ):
            with self.subTest(options=options), self.assertRaises((ValueError, TypeError)):
                route.stroke(**({"color": "white", "width": 1} | options))
        for index in (2, -1, 0.5, True):
            with self.subTest(index=index), self.assertRaises((ValueError, TypeError)):
                route.at_vertex(index)
        with self.assertRaises(ValueError):
            route.at_vertex(1, orient="bad")
        with self.assertRaises(ValueError):
            route.attach(orient="bad")
        for value in (-0.1, 1.1, True, float("nan"), float("inf")):
            with self.subTest(along=value), self.assertRaises((ValueError, TypeError)):
                route.attach(along=value)
            for prop in (stripe.start, stripe.end, tip.along):
                with self.assertRaises((ValueError, TypeError)):
                    prop.linear([(0, 0), (6, value)])
        self.assertEqual(page.freeze(), before)
        for prop in (stripe.start, stripe.end, tip.along):
            prop.linear([(0, 0), (6, 1)])
            valid = page.freeze()
            with self.assertRaises(ValueError):
                prop.hold([(0, 0), (6, 1)])
            with self.assertRaises(ValueError):
                prop.set_key(frame=6, value=1.1)
            with self.assertRaises(ValueError):
                prop.set_key(frame=3, value=0.5)
            self.assertEqual(page.freeze(), valid)
