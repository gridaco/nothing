"""Hold cels on one integer clock, independently of sampling and drawing."""

from collections import UserDict, UserList, UserString
from fractions import Fraction
from unittest import TestCase

from nothing.exposure import Sheet


class ExposureTests(TestCase):
    def test_retiming_changes_the_next_sheet_and_keeps_the_first_one_intact(self):
        entries = [["A", 2], ["B", 3], ["C", 1]]
        first = Sheet(entries)
        entries[1][1] = 5
        second = Sheet(entries)
        entries.clear()
        self.assertEqual(first.duration, 6)
        self.assertEqual(first.spans(), ((0, 2, "A"), (2, 3, "B"), (5, 1, "C")))
        self.assertEqual(second.duration, 8)
        self.assertEqual(second.spans(), ((0, 2, "A"), (2, 5, "B"), (7, 1, "C")))
        self.assertEqual((first.at(5), second.at(5)), ("C", "B"))

    def test_cut_keeps_sheet_addresses_and_only_the_remaining_frames(self):
        sheet = Sheet([("A", 2), ("B", 5), ("C", 1)])
        self.assertEqual(sheet.spans(start=3), ((3, 4, "B"), (7, 1, "C")))
        self.assertEqual(sheet.spans(start=3, end=6), ((3, 3, "B"),))
        self.assertEqual(sheet.spans(start=1, end=4), ((1, 1, "A"), (2, 2, "B")))
        self.assertEqual(sheet.spans(start=2, end=7), ((2, 5, "B"),))
        self.assertEqual(sheet.spans(end=2), ((0, 2, "A"),))
        self.assertEqual(sheet.spans(start=7, end=8), ((7, 1, "C"),))
        frames = [7, 6, 5, 4, 3, 2, 1, 0, 7, 3]
        self.assertEqual([sheet.at(i) for i in frames], list("CBBBBBAACB"))

    def test_repeated_cels_keep_identity_and_separate_authored_holds(self):
        # Neither hashing nor value comparison can identify a drawing.
        a, b = [], []
        sheet = Sheet([(a, 2), (a, 2), (b, 1), (a, 1)])
        self.assertIs(sheet.at(4), b)
        self.assertIs(sheet.at(5), a)
        spans = sheet.spans(start=1)
        self.assertEqual([(s, d) for s, d, _ in spans], [(1, 1), (2, 2), (4, 1), (5, 1)])
        for (_, _, cel), expected in zip(spans, (a, a, b, a), strict=True):
            self.assertIs(cel, expected)

    def test_cutting_on_an_odd_frame_and_starting_fresh_choose_different_pairs(self):
        original = Sheet((address, 2) for address in range(0, 8, 2))
        fresh = Sheet((address, 2) for address in range(3, 8, 2))
        self.assertEqual([original.at(i) for i in range(3, 8)], [2, 4, 4, 6, 6])
        self.assertEqual([fresh.at(i) for i in range(5)], [3, 3, 5, 5, 7])
        self.assertEqual(original.spans(start=3, end=5), ((3, 1, 2), (4, 1, 4)))
        self.assertEqual(fresh.spans(end=2), ((0, 2, 3),))

    def test_seek_to_the_last_frame_of_a_huge_hold_without_expanding_it(self):
        count = 10**20
        sheet = Sheet([("still", count), ("next", 1)])
        self.assertEqual(sheet.duration, count + 1)
        self.assertEqual(sheet.at(count), "next")
        self.assertEqual(sheet.at(count - 1), "still")
        self.assertEqual(sheet.spans(start=count - 1),
                         ((count - 1, 1, "still"), (count, 1, "next")))
        with self.assertRaises(ValueError):
            sheet.at(count + 1)

    def test_reject_empty_unordered_or_malformed_schedules_and_nonpositive_holds(self):
        with self.assertRaisesRegex(ValueError, "at least one exposure"):
            Sheet([])
        for entries in ("", UserString(""), b"", bytearray(), memoryview(b""),
                        {("A", 2)}, {"A": 1}, UserDict({("A", 2): 1}), {("A", 2): 1}.keys(),
                        ["AB"], [(1,)], [(1, 2, 3)], [b"AB"]):
            with self.subTest(entries=entries), self.assertRaisesRegex(TypeError, "pair"):
                Sheet(entries)
        for frames in (0, -1):
            with self.assertRaisesRegex(ValueError, "index 1.*positive"):
                Sheet([("A", 2), ("B", frames)])

    def test_stop_at_the_first_invalid_pair_and_retry_from_the_saved_rows(self):
        rows = UserList([("A", 2), ("B", 0), ("C", 1)])
        stream = iter(rows)
        with self.assertRaisesRegex(ValueError, "index 1.*positive"):
            Sheet(stream)
        self.assertEqual(list(stream), [("C", 1)])
        rows[1] = ("B", 3)
        self.assertEqual(Sheet(rows).spans(), Sheet(zip("ABC", (2, 3, 1), strict=True)).spans())

    def test_refuse_implicit_clock_conversions_and_out_of_range_or_empty_cuts(self):
        sheet = Sheet([("A", 2)])
        for value in (True, False, 1.0, "1", Fraction(1)):
            with self.subTest(value=value):
                with self.assertRaisesRegex(TypeError, "frames"):
                    Sheet([("A", value)])
                with self.assertRaisesRegex(TypeError, "frame"):
                    sheet.at(value)
                with self.assertRaisesRegex(TypeError, "start"):
                    sheet.spans(start=value)
                with self.assertRaisesRegex(TypeError, "end"):
                    sheet.spans(end=value)
        for frame in (-1, 2, 3):
            with self.assertRaisesRegex(ValueError, "frame"):
                sheet.at(frame)
            with self.assertRaisesRegex(ValueError, "start"):
                sheet.spans(start=frame)
        for start, end in ((0, 0), (1, 1), (1, 0), (0, 3)):
            with self.assertRaisesRegex(ValueError, "end"):
                sheet.spans(start=start, end=end)
        self.assertEqual(sheet.at(1), "A")
