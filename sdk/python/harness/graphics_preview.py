"""Check artwork and placement boundaries in the standalone NCF previewer."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from glass import compare_glass, panes
from graphics_limits import compare_brush_change, compare_tiles, rectangle, stripes
from playback import preview
from test_contour_edits import compare_closure, compare_rim
from test_windows import compare_half_frame


def picture(path, frame):
    result = preview(path, frame)
    if result.returncode:
        raise RuntimeError(result.stderr.decode())
    if not result.stdout.startswith(b"\x89PNG\r\n\x1a\n"):
        raise AssertionError("Expected a PNG from the standalone preview")
    return result.stdout


def pictures(path, frames):
    return tuple(picture(path, frame) for frame in frames)


class GraphicsPreview(unittest.TestCase):
    def test_cross_the_seam_only_after_the_path_closes(self):
        compare_closure(self, pictures)

    def test_trim_one_edge_before_and_after_a_hole_opens(self):
        compare_rim(self, pictures, preview=True)

    def test_change_from_taper_to_marks(self):
        def refused(path, frame):
            failure = preview(path, frame)
            self.assertGreater(failure.returncode, 0)
            self.assertIn(b"<stroke>: a width profile needs a stretch brush", failure.stderr)

        compare_brush_change(self, pictures, refused)

    def test_half_frame_crop(self):
        compare_half_frame(self, pictures)

    def test_inside_and_outside_on_one_closed_rectangle(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "box.nothing"
            path.write_bytes(rectangle("inside"))
            actual = picture(path, 0)
            path.write_bytes(rectangle("inside", reference=True))
            self.assertTrue(actual == picture(path, 0))
            path.write_bytes(rectangle("outside"))
            result = preview(path, 0)
            self.assertGreater(result.returncode, 0)
            self.assertIn(b"<stroke>: preview requires center alignment here", result.stderr)

    def test_glass_accepts_both_clips_and_the_mask(self):
        compare_glass(self, pictures)

    def test_stroking_a_union_boundary(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "panes.nothing"
            path.write_bytes(panes("union"))
            result = preview(path, 1)
            self.assertGreater(result.returncode, 0)
            self.assertIn(b"preview cannot stroke a derived boolean boundary", result.stderr)
            path.write_bytes(panes("reference"))
            self.assertNotEqual(picture(path, 1), picture(path, 2))

    def test_unsupported_right_tile_and_revised_sample(self):
        def refused(path, tag, location):
            failure = preview(path, 2)
            self.assertGreater(failure.returncode, 0)
            reason = "diamond gradients" if tag == "gradient" else "several subpaths"
            self.assertIn(f"{location}: <{tag}>", failure.stderr.decode())
            self.assertIn(reason, failure.stderr.decode())

        compare_tiles(self, pictures, refused)

    def test_nine_stops_match_the_padded_ramp(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "bee.nothing"
            path.write_bytes(stripes(9))
            expected = picture(path, 0)
            for count in (8, 7):
                path.write_bytes(stripes(count))
                self.assertTrue(picture(path, 0) == expected)
