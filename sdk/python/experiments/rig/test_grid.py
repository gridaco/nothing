"""Also test valid NCF that is unsafe to edit as a rectangular pose grid."""

import os
from pathlib import Path
import re
import tempfile
import unittest

from grid import Grid
import grid_case as case
from revision import Revision


def failures(data):
    row = rb' *<morph-target morph="pose-[^"]+" points="[^"]+"/>'
    yield "missing", re.sub(row, b"", data, count=1)
    # Remove every cell of the first contour. The others still look complete.
    yield "shadow at line 24 has 0 of 9 grid targets", re.sub(row, b"", data, count=9)
    shared = b'<morph id="extra"><drive morph="pose-left-up" weight-at="0 1" weight="0 1"/></morph>'
    yield "Shared helper", data.replace(b"<group>", b"<group>" + shared, 1)
    twin = (b'<morph id="twin"><drive morph="fold-x" weight-at="-1 0 1" weight="0 1 2"/></morph>'
            b'<morph id="tip"><drive morph="twin" weight-at="0 1" weight="1 0"/></morph>')
    yield "2 possible", data.replace(b"<group>", b"<group>" + twin, 1)


class GridTest(unittest.TestCase):
    def test_interpolate_received_drawings_after_reordering_and_renaming(self):
        for subject, selection in case.SELECTION.items():
            hand = case.hand_edit(case.base(subject), subject)
            inserted = Grid(hand, *selection).insert(.25)
            case.check_column(subject, hand, inserted)
            corrected = case.correct(subject, inserted)
            moved = Grid(corrected, *selection).move(.25, 1/3)
            self.assertEqual(moved, corrected.replace(b'weight-at="-1 0 0.25 1"',
                                                     f'weight-at="-1 0 {1/3} 1"'.encode()))
            self.assertEqual(Grid(moved, *selection).move(1/3, 1/3), moved)

    def test_reject_coincident_outside_and_crossing_stops(self):
        selected = case.SELECTION["map"]
        data = case.base("map")
        for bad in (0, -2, 1, float("nan"), float("inf")):
            with self.assertRaises(ValueError):
                Grid(data, *selected).insert(bad)
            with self.assertRaises(ValueError):
                Grid(data, *selected).move(0, bad if bad else -1)

    def test_reject_ambiguous_incomplete_or_shared_recipes(self):
        for reason, data in failures(case.base("map")):
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                Grid(data, *case.SELECTION["map"])

    def test_new_helpers_do_not_claim_existing_ids(self):
        data = case.base("map").replace(b"<group>", b'<group id="column-0">', 1)
        data = data.replace(b'id="beacon"', b'id="cell-0"').replace(b'morph="beacon"', b'morph="cell-0"')
        edited = Grid(data, *case.SELECTION["map"]).insert(.25)
        self.assertEqual(edited.count(b'id="column-0"'), 1)
        self.assertEqual(edited.count(b'id="cell-0"'), 1)

    def test_insertion_preserves_the_comment_above_the_drawing(self):
        tag = b'<morph-target morph="pose-right-down"'
        note = b'<!-- Edge detail -->\n        <!-- Shadow -->\n        ' + tag
        source = case.base("map").replace(tag, note, 1)
        inserted = Grid(source, *case.SELECTION["map"]).insert(.25)
        self.assertIn(note, inserted)

    def test_move_preserves_line_breaks_and_tabs_in_the_attribute(self):
        selected = case.SELECTION["map"]
        inserted = Grid(case.base("map"), *selected).insert(.25)
        spaced = inserted.replace(b"-1 0 0.25 1", b"-1\t0\r\n  .25  1")
        self.assertNotEqual(inserted, spaced)
        moved = Grid(spaced, *selected).move(.25, 1/3)
        self.assertEqual(moved, spaced.replace(b"\r\n  .25  1", f"\r\n  {1/3}  1".encode()))

    @unittest.skipUnless((os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")), "set NOTHING_BIN to check valid sparse NCF")
    def test_native_acceptance_does_not_authorize_grid_repair(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "sparse.nothing"
            for reason, data in failures(case.base("map")):
                path.write_bytes(data)
                before = Revision.read(path)
                with self.assertRaisesRegex(ValueError, reason):
                    Grid(before.data, *case.SELECTION["map"])
                self.assertEqual(path.read_bytes(), data)
