"""The Station return must survive the next revision on each kind of parent."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from nothing.timeline import Timeline


def train():
    page = Scene(64, 32, fps=24)
    lamp = page.circle(at=(8, 16), r=4, fill="red")
    lamp.x.linear([(0, 8), (47, 55)])
    return Shot("train", page.freeze(), frames=48)


class StationWindows(unittest.TestCase):
    def test_revise_one_use_and_preserve_the_return(self):
        shot = train()

        def cut(owner, start, duration, head, alpha=0.5):
            parent = owner(64, 32, fps=24)
            if owner is Scene:
                first = parent.sequence(
                    "train.nothing",
                    start=start,
                    duration=duration,
                    source_start=seconds(head, 24),
                )
                again = parent.sequence("train.nothing", start=32, duration=8)
            else:
                target = shot if owner is Composition else "train.nothing"
                first = parent.place(target, start=start, duration=duration, source_start=head)
                again = parent.place(target, start=32, duration=8)
            if owner is Timeline:
                first.marker("light", at=26)
                fade = None
            else:
                fade = first.opacity.linear([(0, 1), (14, alpha), (40, 1)])
            return parent, first, again, fade

        def capture(parent):
            if isinstance(parent, Timeline):
                return parent.index()
            if isinstance(parent, Scene):
                return parent.freeze().ncf()
            return parent.files()

        for owner in (Timeline, Scene, Composition):
            with self.subTest(owner=owner.__name__):
                parent, first, again, fade = cut(owner, 0, 24, 12)
                original = capture(parent)

                def head(frame):
                    return seconds(frame, 24) if owner is Scene else frame

                def check(start, end, source_start, light, alpha=0.5):
                    for use, left, right, source in (
                        (first, start, end, source_start),
                        (again, 32, 40, 0),
                    ):
                        for frame in range(41):
                            if left <= frame < right:
                                expected = seconds(source + frame - left, 24)
                                self.assertEqual(use.source_time(frame), expected)
                            else:
                                with self.assertRaises(ValueError):
                                    use.source_time(frame)
                    self.assertEqual(first.source_time(light), seconds(26, 24))
                    expected = cut(owner, start, end - start, source_start, alpha)
                    self.assertEqual(capture(parent), capture(expected[0]))

                first.crop(start=6)
                check(6, 24, 18, 14)
                first.move(start=9)
                check(9, 27, 18, 17)
                first.slip(source_start=head(24))
                check(9, 27, 24, 11)

                with self.assertRaises(ValueError):
                    first.crop(start=2, end=28)
                if owner is Scene:
                    with self.assertRaises(TypeError):
                        first.replace_window(start=2, duration=26, source_start=6)
                if owner is Composition:
                    with self.assertRaises(ValueError):
                        first.replace_window(start=2, duration=26, source_start=24)
                check(9, 27, 24, 11)

                first.replace_window(start=2, duration=26, source_start=head(6))
                check(2, 28, 6, 22)
                first.move(start=3)
                check(3, 29, 6, 23)
                if fade is not None:
                    fade.set_key(frame=14, value=0.25)
                    check(3, 29, 6, 23, 0.25)
                self.assertEqual(original, capture(cut(owner, 0, 24, 12)[0]))

    def test_crop_between_frames_keeps_the_exact_source_head_and_end(self):
        _, exact = cropped_lamp()
        _, rounded = cropped_lamp(rounded=True)
        for use in (exact, rounded):
            self.assertEqual(use.source_time(6), seconds(11, 48))
            self.assertEqual(use.source_time(24), seconds(47, 48))
            with self.assertRaises(ValueError):
                use.source_time(25)
        with self.assertRaises(ValueError):
            exact.source_time(seconds(49, 48))
        self.assertEqual(rounded.source_time(seconds(49, 48)), seconds(1))


def cropped_lamp(*, rounded=False):
    page = Scene(64, 32, fps=24)
    if rounded:
        # Construct the tempting rounded result without relying on the crop under test.
        use = page.sequence(start=6, duration=19, source_start=seconds(11, 48))
    else:
        use = page.sequence(start=seconds(1, 48), duration=24)
    use.content.circle(at=(16, 16), r=8, fill="red")
    if not rounded:
        use.crop(start=6)
    return page.freeze(), use


def compare_half_frame(case, pictures):
    """At 24 fps both choices last through frame 24. At 48 fps only one ends at 49."""
    with TemporaryDirectory() as tmp:

        def samples(name, *, rounded=False):
            child = Path(tmp) / f"{name}.nothing"
            drawing, _ = cropped_lamp(rounded=rounded)
            child.write_bytes(drawing.ncf())
            page = Scene(64, 32, fps=48, background="#182030FF")
            page.sequence(child.name, start=0, duration=52)
            outer = Path(tmp) / f"{name}-parent.nothing"
            outer.write_bytes(page.freeze().ncf())
            return pictures(outer, [11, 12, 48, 49, 50, 12])

        exact = samples("exact")
        rounded = samples("rounded", rounded=True)
        off, on = exact[:2]
        case.assertTrue(off != on)
        case.assertTrue(exact == (off, on, on, off, off, on))
        case.assertTrue(rounded == (off, on, on, on, off, on))
