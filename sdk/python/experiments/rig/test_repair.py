"""Compare a selected part in an accepted copy with keeping just its evidence."""

from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from grid import Grid
import grid_case
from markup import Markup

# Import only the fixture. Keep the installed nothing.editor module used by revision.
EDITOR = Path(__file__).resolve().parents[4] / "sdk/python"
with patch.object(sys, "path", [*sys.path, str(EDITOR)]):
    from experiments.attachment import map_case


MAP = grid_case.SELECTION["map"]


def shadow_record(data):
    """Only this map's one-line polygon opening and one drawing per line."""
    grid = Grid(data, *MAP)
    shadow = grid_case.paper(grid.xml.root)["shadow"]
    lines = data.splitlines(keepends=True)
    return shadow.get("points"), b"".join(lines[grid.xml.line(t) - 1] for t in shadow)


def missing_shadow():
    with patch.object(sys, "path", [*sys.path, str(grid_case.GRIDS)]):
        hand = grid_case.hand_edit(grid_case.base("map"), "map")
    accepted = Grid(hand, *MAP).insert(0.25)
    expected = grid_case.correct("map", accepted)
    # Remove all targets on the first contour independently of the record.
    received = re.sub(rb" *<morph-target [^>]+/>\n", b"", expected, count=12)
    return expected, received, shadow_record(accepted)


def restore_shadow(data, record):
    basis, drawings = record
    xml = Markup(data)
    owner = grid_case.paper(xml.root)["shadow"]
    if owner.get("points") != basis:
        raise ValueError("Review the changed shadow contour")
    if len(owner) == 0:
        lines = data.splitlines(keepends=True)
        lines.insert(xml.line(owner), drawings)
        data = b"".join(lines)
    if shadow_record(data) != record:
        raise ValueError("Review later shadow corrections")
    return data


def fold_target(xml, group):
    return grid_case.unique(xml.root, f".//group[@id='{group}']/morph-target[@morph='fold']")


def restore_fold(data, group, accepted_x, *, reviewed_x):
    xml = Markup(data)
    target = fold_target(xml, group)
    if target.get("translate-x") not in (accepted_x, reviewed_x):
        raise ValueError("Review the new fold correction")
    xml.set(target, "translate-x", accepted_x)
    return xml.result()


class ReviewedRepair(unittest.TestCase):
    def test_missing_shadow_after_a_route_retake(self):
        expected, received, record = missing_shadow()

        # The two surviving grids are complete. Selection names the missing
        # owner but cannot supply its drawings.
        def survivors(root):
            return {k: v for k, v in grid_case.paper(root).items() if len(v)}

        self.assertEqual(set(Grid(received, MAP[0], survivors).parts), {"paper", "route"})
        with self.assertRaisesRegex(ValueError, "shadow .*0 of 12"):
            Grid(received, *MAP)

        # After review, recover only those rows. A whole-file rollback loses
        # the independent route correction and its note.
        repaired = restore_shadow(received, record)
        self.assertIn(b"224.25,123", repaired)
        self.assertIn(b"Artist B: keep the upper correction", repaired)
        self.assertEqual(repaired, expected)
        self.assertEqual(restore_shadow(repaired, record), repaired)
        with self.assertRaisesRegex(ValueError, "changed shadow"):
            restore_shadow(received.replace(b"70,95", b"72,95", 1), record)
        with self.assertRaisesRegex(ValueError, "later shadow"):
            restore_shadow(repaired.replace(b"48,75", b"50,75", 1), record)
        moved = Grid(repaired, *MAP).move(0.25, 1 / 3)
        self.assertEqual(moved, expected.replace(b"0 0.25 1", f"0 {1 / 3} 1".encode()))
        self.assertNotEqual(moved, repaired)

    def test_review_only_one_coordinate_and_keep_the_new_lift_timing(self):
        # The independent hand-authored control has the same translations as
        # the native binding. It keeps them on the pin itself.
        with TemporaryDirectory() as tmp:
            map_case.write(Path(tmp))
            accepted = (Path(tmp) / "reference.nothing").read_bytes()
        group = map_case.CONTENT
        record = (group, "-40")
        expected = accepted.replace(b'frame="10" value="0"', b'frame="7" value="0"')
        received = expected.replace(b'translate-x="-40"', b'translate-x="-39"')
        self.assertNotEqual(accepted, expected)
        self.assertNotEqual(received, expected)

        repaired = restore_fold(received, *record, reviewed_x="-39")
        selected = fold_target(Markup(accepted), group)
        self.assertEqual(fold_target(Markup(repaired), group).attrib, selected.attrib)
        self.assertEqual(repaired, expected)
        self.assertEqual(restore_fold(repaired, *record, reviewed_x="-39"), repaired)
        later = received.replace(b'translate-x="-39"', b'translate-x="-38"')
        with self.assertRaisesRegex(ValueError, "new fold"):
            restore_fold(later, *record, reviewed_x="-39")
