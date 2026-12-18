"""An installed-wheel caller. Check its valid edits with strict mypy as well as Python."""

from collections import UserList
from fractions import Fraction
import unittest

from nothing import Drawing, Scene, Source
from nothing.animation import Spline, seconds
from nothing.edit import Composition, Shot
from nothing.recipes import vertex_progress
from nothing.timeline import Timeline


def return_trip() -> tuple[Drawing, Drawing, Drawing]:
    """Two detours. Keep the three stops in step with the same traveler's Y keys."""
    page = Scene(160, 90, fps=24, background="#10233CFF")
    points = [(140, 60), (80, 30), (20, 60)]
    route = page.polyline(points)
    route.stroke("#7BD8D1FF", width=3, join="round", cap="round")
    dot = page.circle(at=points[0], r=5, fill="#FF8747FF")
    frames = (0, 6, 12)
    horizontal = [(frame, x) for frame, (x, _) in zip(frames, points, strict=True)]
    dot.x.linear(horizontal, fill="freeze")
    vertical = tuple((frame, y) for frame, (_, y) in zip(frames, points, strict=True))
    height = dot.y.linear(vertical, fill="freeze")
    original = page.freeze()

    def detour(y: int) -> Drawing:
        points[1] = (80, y)
        route.set_points(points)
        height.set_key(frame=6, value=y)
        return page.freeze()

    return original, detour(18), detour(24)


class RouteInputs(unittest.TestCase):
    def test_cut_the_return_trip_on_each_clock(self) -> None:
        shot = Shot("trip", return_trip()[0], frames=13)
        film = Composition(160, 90, fps=24)
        use = film.place(shot, start=0, duration=12)
        row = Timeline(160, 90, fps=24).place("trip.nothing", start=0, duration=12)
        layer = Scene(160, 90, fps=24).sequence("trip.nothing", start=0, duration=12)
        for clip in (use, row, layer):
            clip.crop(end=11)
            clip.crop(start=2, end=10)
            clip.move(start=4)
            self.assertEqual(clip.source_time(4), seconds(2, 24))
        with self.assertRaises(TypeError):
            use.replace_window(start=4, duration=9)  # type: ignore[call-arg]
        with self.assertRaises(TypeError):
            row.slip(source_start=seconds(0))  # type: ignore[arg-type]
        with self.assertRaises(TypeError):
            layer.slip(source_start=1)  # type: ignore[arg-type]
        use.replace_window(start=4, duration=9, source_start=1)
        row.slip(source_start=1)
        layer.slip(source_start=seconds(1, 24))
        for clip in (use, row, layer):
            self.assertEqual(clip.source_time(4), seconds(1, 24))

    def test_the_return_trip_reuses_a_gesture_on_its_own_clock(self) -> None:
        page = Scene(160, 90, fps=Fraction(24000, 1001))
        dot = page.group()
        dot.circle(at=(0, 0), r=5, fill="#FF8747FF")
        trip = page.action("trip", duration=12)
        rate: Fraction | None = dot.fps
        self.assertEqual(rate, Fraction(24000, 1001))
        points = [(0, 140), (6, 80), (12, 20)]
        travel = trip.linear(dot.x, points)
        trip.play(start=0)
        returning = trip.play(start=24)
        first = page.freeze()
        # Strict mypy flags an unused suppression if a track regains either power.
        with self.assertRaises(AttributeError):
            travel.hold(points, overlap=True)  # type: ignore[attr-defined]
        with self.assertRaises(TypeError):
            trip.linear(travel, points, overlap=True)  # type: ignore[arg-type]
        self.assertEqual(first, page.freeze())
        returning.retime(start=seconds(1001, 1000))
        at = returning.start
        if isinstance(at, int):
            self.fail("The revised cue should still be in seconds")
        returning.start = at.frame(fps=Fraction(24000, 1001))
        self.assertEqual(first, page.freeze())
        travel.set_key(frame=6, value=72)
        self.assertNotEqual(first, page.freeze())

    def test_a_rejected_detour_keeps_the_attached_stop(self) -> None:
        page = Scene(160, 90, fps=24)
        route = page.polyline([(140, 60), (80, 30), (20, 60)])
        route.at_vertex(2).circle(at=(0, 0), r=4, fill="red")
        original = page.freeze()
        stops = UserList([(140, 60), (80, 18), (20, 60)])
        with self.assertRaisesRegex(TypeError, "list or tuple"):
            route.set_points(stops)
        with self.assertRaisesRegex(TypeError, r"points\[2\]\.y"):
            route.set_points([*stops[:2], (20, "bad")])  # type: ignore[list-item]
        # A short replacement would strand the existing vertex attachment.
        with self.assertRaises(ValueError):
            route.set_points(list(stops[:2]))
        self.assertEqual(page.freeze().ncf(), original.ncf())
        vertices = list(stops)
        route.set_points(vertices)
        revised = page.freeze()
        vertices.clear()
        self.assertEqual(page.freeze().ncf(), revised.ncf())
        self.assertIn(b'points="140,60 80,18 20,60"', revised.ncf())
        self.assertIn(b'vertex="2"', revised.ncf())
        self.assertIn(b'points="140,60 80,30 20,60"', original.ncf())

    def test_keep_the_completed_pairs_for_a_second_attempt(self) -> None:
        page = Scene(160, 90, fps=24)
        dot = page.circle(at=(140, 60), r=5, fill="red")
        keys = UserList([(0, 140), (6, 80), (12, 20)])
        # The read-only hint accepts the wrapper, the writer requires a list or tuple.
        with self.assertRaisesRegex(TypeError, "list or tuple"):
            dot.x.linear(keys)
        dot.x.linear(list(keys), fill="freeze")
        before = page.freeze()
        rows = [iter(pair) for pair in ((0, 60), (6, 30), (5, 60))]
        with self.assertRaisesRegex(TypeError, r"keys\[0\]"):
            dot.y.linear(rows)  # type: ignore[arg-type]
        vertical = [(frame, y) for frame, y in rows]
        with self.assertRaisesRegex(ValueError, r"keys\[1\].*keys\[2\].*24 fps"):
            dot.y.linear(vertical)
        self.assertEqual(page.freeze(), before)
        vertical[2] = (12, 60)
        height = dot.y.linear(vertical, fill="freeze")
        height.set_key(frame=6, value=18)
        self.assertIn(b'frame="6" value="18"', page.freeze().ncf())

    def test_one_materialization_for_the_shape_and_its_schedule(self) -> None:
        page = Scene(160, 90, fps=24)
        stops = iter([(140, 60), (80, 18), (20, 60)])
        # These are deliberately ill-typed calls. A rejection must not take a prefix.
        with self.assertRaises(TypeError):
            page.polyline(stops)  # type: ignore[arg-type]
        with self.assertRaises(TypeError):
            vertex_progress(stops)  # type: ignore[arg-type]
        points = list(stops)
        self.assertEqual(points, [(140, 60), (80, 18), (20, 60)])
        path = page.polyline(points)
        path.stroke("red", width=2)
        progress = vertex_progress(points)
        self.assertEqual(progress, (0, 0.5, 1))
        tip = path.attach()
        tip.circle(at=(0, 0), r=3, fill="white")
        keys = list(zip((0, 6, 12), progress, strict=True))
        ease = [Spline(0.1, 0.1, 0.9, 0.9)] * 2
        tip.along.animate(keys, ease=ease, fill="freeze")
        tip.opacity.linear([(0, 0), (seconds(1, 4), 1), (12, 0)])
        self.assertEqual(page.freeze().ncf().count(b"<polyline "), 1)

    def test_the_frame_request_accepts_the_wrapper_in_order(self) -> None:
        trips = return_trip()
        self.assertEqual(len({take.ncf() for take in trips}), 3)
        seen: list[Fraction] = []

        def sample(time: Fraction) -> Drawing:
            seen.append(time)
            return trips[int(time * 24)]

        takes = Source(duration=Fraction(3, 24), fps=24, sample=sample)
        with self.assertRaisesRegex(ValueError, r"frames\[2\].*frame 3"):
            takes.request(frames=UserList([2, 0, 3]))
        self.assertEqual(seen, [])
        request = UserList([2, 0, 2, 1])
        self.assertEqual(takes.request(frames=request), (trips[2], trips[0], trips[2], trips[1]))
        self.assertEqual(seen, [Fraction(frame, 24) for frame in request])
