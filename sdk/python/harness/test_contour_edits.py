"""Which contour owns the trim at a switch and which side of a rim has ink?"""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from nothing import Scene


OPEN = "M12 12H60V60H12"
CLOSED = OPEN + "Z"


def closing_route(base):
    scene = Scene(80, 80, fps=24)
    route = scene.path(base)
    route.d.hold([(0, OPEN), (6, CLOSED)], fill="freeze")
    return scene, route.stroke("white", width=4, start=0.75, end=1).end


class ContourEdits(unittest.TestCase):
    def test_installing_and_revising_the_same_late_key_agree(self):
        # Both bases are overridden from frame zero. If an open base still
        # limits the late key, a refusal must leave the original handle usable.
        for base in (OPEN, CLOSED):
            with self.subTest(base=base):
                scene, end = closing_route(base)
                before = scene.freeze()
                try:
                    track = end.hold([(0, 1), (6, 1.25)], fill="freeze")
                except ValueError as error:
                    self.assertEqual(base, OPEN)
                    self.assertRegex(str(error), "trim.end key at frame 6: .*open contour")
                    self.assertEqual(scene.freeze(), before)
                    track = end.hold([(0, 1), (6, 1)], fill="freeze")
                    approved = scene.freeze()
                    with self.assertRaisesRegex(ValueError, "frame 6: .*open contour"):
                        track.set_key(frame=6, value=1.25)
                    self.assertEqual(scene.freeze(), approved)
                else:
                    approved = scene.freeze()
                    self.assertIn(b'frame="6" value="1.25"', approved.ncf())
                    track.set_key(frame=6, value=1)
                    track.set_key(frame=6, value=1.25)
                    self.assertEqual(scene.freeze(), approved)
                track.set_key(frame=6, value=0.875)
                self.assertIn(b'frame="6" value="0.875"', scene.freeze().ncf())
                self.assertNotEqual(approved, scene.freeze())


def compare_closure(case, pictures):
    """Compare the keyed route to two strokes with a fixed topology each."""
    with TemporaryDirectory() as tmp:
        route_file = Path(tmp) / "route.nothing"
        # The switch is at 6, then 7. Give each frozen tail one more frame.
        shot = Scene(80, 80, fps=24)
        shot.sequence(route_file.name, start=0, duration=9)
        path = Path(tmp) / "shot.nothing"
        path.write_bytes(shot.freeze().ncf())
        scene, end = closing_route(CLOSED)
        track = end.hold([(0, 1), (6, 1.25)], fill="freeze")
        route_file.write_bytes(scene.freeze().ncf())
        closed = pictures(path, [6, 7])
        # A reader may diagnose the future key or check only the active
        # value. In the latter case the open picture must match the control.
        try:
            opening = pictures(path, [5])
        except RuntimeError as error:
            case.assertRegex(str(error), r"<key>.*invalid end value 1\.25")
            opening = None

        # Isolate the format question. Moving the key onto the open part
        # makes its value invalid under either interpretation.
        early, early_end = closing_route(CLOSED)
        early_end.hold([(0, 1), (5, 1.25)], fill="freeze")
        route_file.write_bytes(early.freeze().ncf())
        with case.assertRaisesRegex(RuntimeError, r"<key>.*invalid end value 1\.25"):
            pictures(path, [5])

        track.set_key(frame=6, value=1)
        route_file.write_bytes(scene.freeze().ncf())
        (still_open,) = pictures(path, [5])
        if opening is not None:
            case.assertTrue(opening == (still_open,))

        def fixed(d, limit):
            control = Scene(80, 80, fps=24)
            control.path(d).stroke("white", width=4, start=0.75, end=limit)
            route_file.write_bytes(control.freeze().ncf())
            return pictures(path, [0])[0]

        case.assertTrue(still_open == fixed(OPEN, 1))
        previous = still_open
        for switch, limit in ((6, 1.25), (7, 1.125)):
            wrapped = fixed(CLOSED, limit)
            case.assertTrue(wrapped != previous)
            if switch == 6:
                case.assertTrue(closed == (wrapped, wrapped))
            separate = Scene(80, 80, fps=24)
            for d, after in ((OPEN, 0), (CLOSED, 1)):
                route = separate.path(d)
                route.opacity.hold([(0, 1 - after), (switch, after)], fill="freeze")
                route.stroke("white", width=4, start=0.75, end=limit if after else 1)
            route_file.write_bytes(separate.freeze().ncf())
            frames = [switch - 1, switch, switch + 1, switch - 1]
            case.assertTrue(pictures(path, frames) == (still_open, wrapped, wrapped, still_open))
            previous = wrapped


def compare_rim(case, pictures, *, preview=False):
    """The selected inner edge is unchanged while a hole opens beneath it."""
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "rim.nothing"
        control = Path(tmp) / "band.nothing"
        for alignment, bands in (("inside", [(20, 28), (20, 24)]), ("outside", [None, (24, 28)])):
            scene = Scene(64, 64, fps=24)
            rim = scene.path("M8 8H56V56H8Z M24 24H40V40H24Z")
            rim.fill_rule.hold([(0, "nonzero"), (1, "evenodd")], fill="freeze")
            # Perimeters are 192 and 64. Keep just the next 16 units after 192.
            rim.stroke("white", width=4, align=alignment, start=192 / 256, end=208 / 256)
            path.write_bytes(scene.freeze().ncf())
            for frame, band in enumerate(bands):
                with case.subTest(alignment=alignment, frame=frame):
                    try:
                        actual = pictures(path, [frame])
                    except RuntimeError as error:
                        if not preview:
                            raise
                        case.assertIn(
                            "preview requires center alignment for paths with several subpaths",
                            str(error),
                        )
                        continue
                    reference = Scene(64, 64, fps=24)
                    if band:
                        top, bottom = band
                        reference.rect(
                            at=(32, (top + bottom) / 2), width=16, height=bottom - top, fill="white"
                        )
                    control.write_bytes(reference.freeze().ncf())
                    case.assertTrue(actual == pictures(control, [0]))
