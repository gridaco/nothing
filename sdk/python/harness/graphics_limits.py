"""Compare the second tile before and after a revision, preserving the first."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from nothing import Scene, paint

from glass import compare_glass, panes
from playback import check, sample
from test_contour_edits import compare_closure, compare_rim

INK = "#392235FF"
GOLD = "#FFB62AFF"
STOPS = [(0, INK), (0.5, GOLD), (1, "white")]


def tiles(value):
    scene = Scene(160, 64, fps=24, background="white")
    left = scene.group(name="left", at=(40, 32))
    left.x.hold([(0, 40), (2, 36), (3, 40)], fill="freeze")
    right = scene.group(name="right", at=(120, 32))
    if value == "diamond":
        ramp = paint.gradient(
            "linear", STOPS, start=(-26, 0), end=(26, 0), center=(0, 0), radii=(26, 20)
        )
        left.rect(at=(0, 0), width=52, height=40, fill=ramp)
        tile = right.rect(at=(0, 0), width=52, height=40, fill=ramp)
        channel, fallback = tile.paints[0].type, "linear"
    else:
        outline = "M-26 -20h52v40h-52Z M-14 -8h28v16h-28Z"
        left.path(outline).stroke(INK, width=4)
        channel = right.path(outline).stroke(INK, width=4).align
        fallback = "center"
    track = channel.hold([(0, fallback), (2, value), (3, fallback)], fill="freeze")
    return scene, track, fallback


def reference(value, x, *, switched=False):
    """Place both marks directly, without held switches or a compound path."""
    scene = Scene(160, 64, fps=24, background="white")
    for center in (x, 120):
        active = switched and center == 120
        if value == "diamond":
            ramp = (paint.diamond((0, 0), (26, 20), STOPS) if active
                    else paint.linear((-26, 0), (26, 0), STOPS))
            scene.rect(
                at=(center, 32), width=52, height=40, fill=ramp
            )
        elif active:
            # Both contours wind clockwise. The inner band lies entirely
            # inside the filled region, with no outside ink.
            inside = value == "inside"
            d = -4 if inside else 4
            scene.rect(at=(center, 32), width=52 + d, height=40 + d).stroke(INK, width=4)
            if inside:
                scene.rect(at=(center, 32), width=28, height=16).stroke(INK, width=8)
        else:
            for width, height in ((52, 40), (28, 16)):
                scene.rect(at=(center, 32), width=width, height=height).stroke(INK, width=4)
    return scene.freeze().ncf()


def rectangle(alignment, *, reference=False):
    """Four units of ink wholly on one side of a single closed contour."""
    scene = Scene(80, 64, fps=24, background="white")
    if reference:
        width, height = (52, 40) if alignment == "inside" else (60, 48)
        scene.rect(at=(40, 32), width=width, height=height, fill=INK)
        scene.rect(at=(40, 32), width=width - 8, height=height - 8, fill="white")
    else:
        scene.rect(at=(40, 32), width=52, height=40).stroke(INK, width=4, align=alignment)
    return scene.freeze().ncf()


def right_owner(data, tag):
    """The location should distinguish the two uses of the same paint or stroke."""
    marker = b"<" + tag.encode() + b" "
    _, second = [
        f":{i}:{line.index(marker) + 1}"
        for i, line in enumerate(data.splitlines(), 1)
        if marker in line
    ]
    return second


def stripes(count):
    """Reproduce the bee's ramp workload. Only the right ellipse changes."""
    scene = Scene(352, 132, fps=24, background="white")
    base = [
        (0, GOLD),
        (0.25, GOLD),
        (0.375, INK),
        (0.5, GOLD),
        (0.625, GOLD),
        (0.75, INK),
        (0.875, GOLD),
    ]
    # Padding past .875 and both extra stops have the same color.
    end = {7: [], 8: [(1, GOLD)], 9: [(0.9375, GOLD), (1, GOLD)]}
    for x, name, size in ((88, "left", 8), (264, "right", count)):
        group = scene.group(name=name, at=(x, 66))
        ramp = paint.linear((-64, 0), (64, 0), base + end[size])
        group.ellipse(at=(0, 0), rx=73, ry=48, fill=ramp)
    return scene.freeze().ncf()


def compare_brush_change(case, pictures, refused):
    """A tapered line turns into separate marks as its width track ends."""
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "nib.svg").write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="8">'
            '<path fill="#000000" d="M0 0H10V8H0Z"/></svg>',
            encoding="utf-8",
        )
        path = root / "line.nothing"

        def line(**options):
            page = Scene(96, 64, fps=24)
            stroke = page.line((12, 24), (84, 24)).stroke("white", width=8)
            return page, stroke.brush("nib.svg", spacing=24, **options)

        def still(**options):
            page, _ = line(**options)
            path.write_bytes(page.freeze().ncf())
            return pictures(path, [0])[0]

        taper = still(widths=[0, 1, 2])
        reverse = still(widths=[2, 1, 0])
        marks = still(type="scatter")
        case.assertEqual(len({taper, reverse, marks}), 3)

        page, brush = line()
        widths = brush.widths.hold([(0, [0, 1, 2]), (6, [1, 2, 1])])
        mode = brush.type.hold([(0, "stretch"), (5, "stretch"), (6, "scatter"), (10, "stretch")])
        original = page.freeze()
        path.write_bytes(original.ncf())
        case.assertTrue(pictures(path, [5, 6, 7, 5]) == (taper, marks, marks, taper))

        mode.set_key(frame=5, value="scatter")
        path.write_bytes(page.freeze().ncf())
        case.assertTrue(pictures(path, [4, 6, 4]) == (taper, marks, taper))
        refused(path, 5)
        mode.set_key(frame=5, value="stretch")
        with case.assertRaises(ValueError):
            widths.set_key(frame=0, value=[0, 1, -2])
        case.assertEqual(page.freeze(), original)
        widths.set_key(frame=0, value=[2, 1, 0])
        path.write_bytes(page.freeze().ncf())
        case.assertTrue(pictures(path, [6, 5, 7, 5]) == (marks, reverse, marks, reverse))


def compare_tiles(case, pictures, refused=None):
    """Compare every sample against a reference in the same renderer."""
    for value in ("diamond", "inside", "outside"):
        with case.subTest(value=value), TemporaryDirectory() as tmp:
            path = Path(tmp) / "tiles.nothing"
            control = Path(tmp) / "control.nothing"
            scene, key, fallback = tiles(value)
            old = scene.freeze()
            before = old.ncf()
            path.write_bytes(before)
            control.write_bytes(reference(value, 40))
            (still,) = pictures(control, [0])
            case.assertTrue(pictures(path, [1, 3, 1]) == (still,) * 3)
            if refused is not None:
                tag = "gradient" if value == "diamond" else "stroke"
                refused(path, tag, right_owner(before, tag))
            else:
                control.write_bytes(reference(value, 36, switched=True))
                (switched,) = pictures(control, [0])
                case.assertTrue(pictures(path, [2, 1, 2]) == (switched, still, switched))
            with case.assertRaises(ValueError):
                key.set_key(frame=2, value="unknown")
            case.assertEqual(path.read_bytes(), before)
            case.assertEqual(scene.freeze().ncf(), before)

            key.set_key(frame=2, value=fallback)
            after = scene.freeze().ncf()
            case.assertEqual(old.ncf(), before)
            case.assertEqual(after, before.replace(value.encode(), fallback.encode(), 1))
            path.write_bytes(after)
            control.write_bytes(reference(value, 36))
            (moved,) = pictures(control, [0])
            if refused is None:
                case.assertTrue(switched != moved)
            case.assertFalse(still == moved)
            case.assertTrue(pictures(path, [2, 1, 3, 2]) == (moved, still, still, moved))


class GraphicsLimits(unittest.TestCase):
    @staticmethod
    def checked_pictures(path, frames):
        check(path).check_returncode()
        return sample(path, frames)

    def test_change_from_taper_to_marks(self):
        def refused(path, frame):
            with self.assertRaisesRegex(
                RuntimeError, "<stroke>: a width profile needs a stretch brush"
            ):
                sample(path, [frame])

        compare_brush_change(self, self.checked_pictures, refused)

    def test_cross_the_seam_only_after_the_path_closes(self):
        compare_closure(self, self.checked_pictures)

    def test_trim_one_edge_before_and_after_a_hole_opens(self):
        compare_rim(self, self.checked_pictures)

    def test_glass_accepts_both_clips_and_the_mask(self):
        compare_glass(self, self.checked_pictures)

    def test_join_the_panes_before_painting_the_rim(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "panes.nothing"

            def draw(mode, frames, *, frosted=True):
                path.write_bytes(panes(mode, frosted=frosted))
                return self.checked_pictures(path, frames)

            frames = [1, 0, 2, 4, 1, 3, 2]
            joined = draw("union", frames)
            separate = draw("separate", frames)
            touch, overlap = draw("reference", [1, 2])
            clear = draw("reference", [1, 2], frosted=False)
            self.assertTrue(touch != clear[0] and overlap != clear[1])
            for frame, actual, pair in zip(frames, joined, separate, strict=True):
                with self.subTest(frame=frame):
                    if frame in (1, 2):
                        self.assertTrue(actual == (touch if frame == 1 else overlap))
                        self.assertTrue(actual != pair)
                    else:
                        self.assertTrue(actual == pair)

    def test_inside_and_outside_on_one_closed_rectangle(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "box.nothing"
            for alignment in ("inside", "outside"):
                path.write_bytes(rectangle(alignment))
                actual = self.checked_pictures(path, [0])
                path.write_bytes(rectangle(alignment, reference=True))
                self.assertTrue(actual == sample(path, [0]), alignment)

    def test_revise_the_right_key_without_losing_the_left_move(self):
        compare_tiles(self, self.checked_pictures)

    def test_long_ramp_preserves_the_plateau(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "bee.nothing"
            before = stripes(9)
            path.write_bytes(before)
            # Each strict request runs in its own CLI process. Keep both
            # controls on the same painter path for exact edge comparisons.
            (nine,) = self.checked_pictures(path, [0])
            path.write_bytes(before.replace(b'offset="0.9375"', b'offset="0.90625"'))
            self.assertTrue(sample(path, [0]) == (nine,))
            path.write_bytes(before.replace(b'offset="0.9375" stop-color="#FFB62AFF"',
                                            b'offset="0.9375" stop-color="#392235FF"'))
            self.assertTrue(sample(path, [0]) != (nine,))
            retry = stripes(8)
            self.assertEqual(before.count(b'offset="0.9375"'), 1)
            self.assertEqual(
                retry,
                b"".join(
                    line for line in before.splitlines(True) if b'offset="0.9375"' not in line
                ),
            )
            path.write_bytes(retry)
            actual = sample(path, [0])
            path.write_bytes(stripes(7))
            self.assertTrue(actual == sample(path, [0]))
