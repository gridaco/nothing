"""A list can be a cursor, have a misleading length or change on a second read."""

from collections import UserList, namedtuple
import unittest

from nothing import Scene
from nothing.exposure import Sheet
from nothing.recipes import vertex_progress

from _batches import Cursor, Replay, Short


POINTS = [(2, 8), (5, 4), (8, 8)]


class AuthoringBatches(unittest.TestCase):
    def test_stop_at_the_first_unexpected_row(self):
        class Extra(list):
            def __iter__(self):
                yield from super().__iter__()
                yield (8, 8)
                raise RuntimeError("read beyond the first extra row")

        page = Scene(16, 16)
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "points.*2.*more"):
            page.polyline(Extra(POINTS[:2]))
        self.assertEqual(page.freeze(), before)
        page.polyline(POINTS)
        self.assertIn(b'points="2,8 5,4 8,8"', page.freeze().ncf())

    def test_a_partial_batch_cannot_strand_a_vertex_or_install_a_short_track(self):
        page = Scene(16, 16, fps=24)
        route = page.polyline(POINTS)
        marker = route.at_vertex(2).circle(at=(0, 0), r=1, fill="white")
        old = marker.y.linear([(0, 1), (6, 8)])
        before = page.freeze()
        for create, rows in (
            (route.set_points, POINTS),
            (marker.x.linear, [(0, 2), (6, 5)]),
            (vertex_progress, POINTS),
        ):
            pending = Cursor(rows)
            next(pending)
            with self.assertRaisesRegex(TypeError, "list or tuple"):
                create(pending)
            self.assertEqual(pending.position, 1)
            with self.assertRaises(ValueError):
                create(Short(rows))
            self.assertEqual(page.freeze(), before)
        route.set_points([(2, 8), (4, 4), (8, 8)])
        marker.x.linear([(0, 2), (6, 5)])
        old.set_key(frame=6, value=9)
        revised = page.freeze().ncf()
        self.assertIn(b'points="2,8 4,4 8,8"', revised)
        self.assertIn(b'vertex="2"', revised)
        self.assertIn(b'frame="6" value="9"', revised)

    def test_nested_cursors_are_rejected_without_pulling_a_row(self):
        page = Scene(16, 16, fps=24)
        route = page.polyline(POINTS)
        source = page.sequence("bird.nothing", start=0, duration=12)
        before = page.freeze()
        for values, create in (
            ((2, 8), lambda row: page.circle(at=row, r=2)),
            ((2, 8), lambda row: route.set_points([*POINTS[:2], row])),
            ((2, 8), lambda row: vertex_progress([row, *POINTS[1:]])),
            ((1, 2, 3, 4), lambda row: page.rect(at=(0, 0), width=8, height=8, corners=row)),
            ((0, 1), lambda row: page.camera("wide", center=row)),
            ((0, 1), lambda row: page.text("Hi", at=row, font="Arial", size=10)),
            ((0, 1), lambda row: route.x.hold([row, (6, 2)])),
            (POINTS, lambda row: route.points.linear([(0, POINTS), (6, row)])),
            (("linear",), lambda row: route.x.animate([(0, 1), (6, 2)], ease=row)),
            ((0, 1), lambda row: source.parameter("blink", [row])),
            ([(0, 1)], lambda row: source.parameter("blink", row)),
            ((0, 1, 2), lambda row: page.mesh("eye.png", points=POINTS, triangles=[row])),
            (("A", 1), lambda row: Sheet(iter([row]))),
        ):
            with self.subTest(create=create):
                pending = Cursor(values)
                with self.assertRaises(TypeError):
                    create(pending)
                self.assertEqual(pending.position, 0)
                self.assertEqual(page.freeze(), before)

    def test_counts_and_encoded_values_come_from_the_same_capture(self):
        page = Scene(16, 16, fps=24)
        xy = namedtuple("XY", "x y")
        line = page.polyline(Replay([xy(2, 8), [5, 4], (8, 8)]))
        line.set_points(Replay(map(Replay, POINTS)))
        line.x.animate(Replay([Replay([0, 5]), (6, 8)]), ease=Replay(["linear"]))
        mesh = page.mesh("eye.png", points=Replay(POINTS), triangles=Replay([Replay([0, 1, 2])]))
        mesh.points.linear([(0, Replay(POINTS)), (6, Replay(POINTS))])
        page.warp(width=8, height=8, columns=1, rows=1, points=Replay([*POINTS, (8, 4)]))
        self.assertEqual(vertex_progress(Replay(map(Replay, POINTS))), (0, 0.5, 1))
        self.assertIn(b'triangles="0 1 2"', page.freeze().ncf())

    def test_default_anchor_and_offset_omissions_use_the_validated_coordinates(self):
        page = Scene(16, 16)
        page.circle(at=(2, 2), r=1, anchor=Replay([0.5, 0.5]), offset=Replay([0, 0]))
        page.rect(at=(3, 3), width=4, height=4, anchor=Replay([0.5, 0.5]), offset=Replay([0, 0]))
        page.ellipse(at=(5, 5), rx=1, ry=2, anchor=Replay([0, 1]), offset=Replay([2, 0]))
        expected = Scene(16, 16)
        expected.circle(at=(2, 2), r=1)
        expected.rect(at=(3, 3), width=4, height=4)
        expected.ellipse(at=(5, 5), rx=1, ry=2, anchor=(0, 1), offset=(2, 0))
        self.assertEqual(page.freeze(), expected.freeze())

    def test_diagnostics_locate_the_slot_even_when_an_earlier_track_exists(self):
        page = Scene(16, 16, fps=24)
        line = page.polyline(POINTS)
        existing = line.x.linear([(0, 0), (6, 1)])
        use = page.sequence("bird.nothing", start=0, duration=12)
        before = page.freeze()
        with self.assertRaisesRegex(TypeError, r"points.*list\(rows\)"):
            page.polyline(UserList(POINTS))
        with self.assertRaisesRegex(TypeError, r"points\[0\] \(x, y\).*list or tuple"):
            line.set_points([iter((2, 8)), *POINTS[1:]])
        with self.assertRaisesRegex(TypeError, r"points\[2\]\.y.*int or float"):
            line.set_points([*POINTS[:2], (2, "down")])
        with self.assertRaisesRegex(TypeError, r"keys\[1\].*frame.*seconds"):
            line.x.linear([(0, 1), (0.5, 2)])
        with self.assertRaisesRegex(TypeError, r"keys\[1\].*frame 6.*int or float"):
            line.x.linear([(0, 1), (6, "right")])
        with self.assertRaisesRegex(ValueError, r"ease\[1\].*Spline"):
            line.x.animate([(0, 1), (3, 2), (6, 3)], ease=["linear", "spline"])
        with self.assertRaisesRegex(TypeError, r"ease\[1\].*Spline"):
            line.x.animate([(0, 1), (3, 2), (6, 3)], ease=["linear", False])
        with self.assertRaisesRegex(TypeError, r"keys\[1\].*points\[2\]\.x"):
            line.points.linear([(0, POINTS), (6, [*POINTS[:2], ("left", 8)])])
        with self.assertRaisesRegex(ValueError, r"triangles\[1\]\[2\].*3 points"):
            page.mesh("eye.png", points=POINTS, triangles=[(0, 1, 2), (2, 0, 3)])
        with self.assertRaisesRegex(TypeError, r"keys\[1\].*int or float"):
            use.parameter("blink", [(0, 1), (6, "open")])
        self.assertEqual(page.freeze(), before)
        existing.set_key(frame=6, value=2)
        self.assertIn(b'frame="6" value="2"', page.freeze().ncf())
