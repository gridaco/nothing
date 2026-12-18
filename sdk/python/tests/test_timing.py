"""Plan integer key boundaries without an editor, renderer or live scene."""

from unittest import TestCase

from nothing.timing import beat, parallel, sequence, wait


class Choreography(TestCase):
    def test_nested_delays_and_order_independent_finish(self):
        left = sequence(beat("lift", 12), beat("settle", 6))
        right = beat("shake", 20)
        for group in (parallel(left, right), parallel(right, left)):
            plan = sequence(group, wait(4), beat("show", 8), wait(4))
            self.assertEqual(plan.duration, 36)
            self.assertEqual(plan.at(24, by=60), {
                "lift": (24, 36), "settle": (36, 42),
                "shake": (24, 44), "show": (48, 56),
            })

        # Moving the settle outside the lift branch changes the story.
        flat = sequence(parallel(beat("lift", 12), right), beat("settle", 6),
                        wait(4), beat("show", 8), wait(4))
        with self.assertRaisesRegex(ValueError, "ends at 66, deadline 60, short by 6 frames"):
            flat.at(24, by=60)

    def test_retime_and_retry_without_changing_the_plan(self):
        plan = sequence(wait(0), beat("rise", 12), wait(4))
        first = plan.at(12)
        self.assertEqual(first["rise"].start, 12)
        self.assertEqual(first["rise"].end, 24)
        first.clear()
        with self.assertRaisesRegex(ValueError, "short by 1 frame$"):
            plan.at(45, by=60)
        self.assertEqual(plan.at(44, by=60), {"rise": (44, 56)})
        self.assertEqual(plan.at(), {"rise": (0, 12)})
        self.assertEqual(wait(0).at(by=0), {})

    def test_refuse_mistaken_parts_and_ambiguous_labels(self):
        with self.assertRaises(ValueError):
            beat(" ", 3)
        with self.assertRaises(ValueError):
            beat("in", 0)
        for combine in (parallel, sequence):
            with self.assertRaises(ValueError):
                combine()
            with self.assertRaisesRegex(TypeError, r"parts\[1\].*wait"):
                combine(beat("a", 1), 2)
            with self.assertRaisesRegex(ValueError, "duplicate beat name 'a'"):
                combine(beat("a", 1), sequence(wait(4), beat("a", 2)))

    def test_wrong_frame_kind_names_the_argument(self):
        for value in (True, False, 1.0, "1"):
            for name, call in (("frames", wait), ("frames", lambda n: beat("a", n)),
                               ("start", wait(0).at), ("by", lambda n: wait(0).at(by=n))):
                with self.subTest(name=name, value=value), self.assertRaisesRegex(
                    TypeError, f"{name}.*integer"
                ):
                    call(value)

    def test_enforce_integer_key_range_including_unnamed_time(self):
        last = 2**32 - 2
        for invalid in (-1, last + 1):
            with self.subTest(value=invalid):
                for call in (wait, lambda n: beat("a", n), wait(0).at,
                             lambda n: wait(0).at(by=n)):
                    with self.assertRaises(ValueError):
                        call(invalid)
        self.assertEqual(beat("end", 1).at(last - 1)["end"].end, last)
        with self.assertRaises(ValueError):
            wait(1).at(last)
        with self.assertRaises(ValueError):
            sequence(wait(last), wait(1))
