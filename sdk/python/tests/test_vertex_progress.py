"""Distance fractions for a supplied polyline, independent of any scene clock."""

from math import inf, nan, nextafter
from unittest import TestCase

import nothing as n
from nothing.recipes import vertex_progress


class VertexProgressTests(TestCase):
    def test_a_pause_keeps_both_observations_and_a_reroute_leaves_the_snapshot_alone(self):
        points = [[0, 0], [3, 0], [3, 0], [3, 4]]
        before = vertex_progress(points)
        points[-1][1] = 9
        self.assertEqual(vertex_progress(points), (0, 0.25, 0.25, 1))
        self.assertEqual(before, (0, 3 / 7, 3 / 7, 1))
        self.assertTrue(all(type(value) is float for value in before))

    def test_a_return_trip_counts_both_legs_and_keeps_repeated_endpoints(self):
        a, b = (-0.5, 0), (2.5, 4)
        self.assertEqual(vertex_progress((a, a, b, a, a)), (0, 0, 0.5, 1, 1))
        # The diagonal is five units. An open polyline has no implicit closing edge.
        self.assertEqual(vertex_progress((a, b, (-0.5, 4))), (0, 5 / 8, 1))

    def test_valid_coordinates_can_span_more_than_single_precision_distance(self):
        limit = float.fromhex("0x1.fffffep127")
        points = [(limit, 0), (-limit, 0), (-limit, limit)]
        self.assertEqual(vertex_progress(points), (0, 2 / 3, 1))
        self.assertEqual(vertex_progress([(0, 0), (2**-149, 0)]), (0, 1))

    def test_geometry_can_stand_still_but_fractions_require_travel(self):
        scene = n.Scene(80, 60)
        for points in ([], [(1, 2)], [(1, 2), (1, 2), (1, 2)]):
            with self.subTest(points=points):
                scene.polyline(points)
                with self.assertRaisesRegex(ValueError, "zero length.*two distinct points"):
                    vertex_progress(points)

    def test_bad_points_follow_polyline_limits_and_identify_the_offending_coordinate(self):
        scene = n.Scene(80, 60)
        too_big = nextafter(float.fromhex("0x1.fffffep127"), inf)
        for points, error, message in (
            ("0,0 3,4", TypeError, "list or tuple"),
            (iter([(0, 0), (3, 4)]), TypeError, "list or tuple"),
            ([(0, 0), (1,)], TypeError, r"pair.*points\[1\]"),
            ([(0, 0), (1, False)], TypeError, r"points\[1\]\.y.*int or float"),
            ([(0, 0), ("1", 0)], TypeError, r"points\[1\]\.x.*int or float"),
            *[([(0, 0), (x, 0)], ValueError, r"points\[1\]\.x.*single-precision")
              for x in (inf, nan, too_big, -(10**400))],
        ):
            with self.subTest(points=points):
                with self.assertRaises(error):
                    scene.polyline(points)
                with self.assertRaisesRegex(error, message):
                    vertex_progress(points)
