from array import array
from collections import UserList, deque
from dataclasses import FrozenInstanceError
from fractions import Fraction
from unittest import TestCase

import nothing as n
from _batches import Cursor, Replay, Short


class SourceTests(TestCase):
    def test_requests_reject_partial_sequences_and_sample_one_complete_snapshot(self):
        calls = []
        source = n.Source(duration=1, fps=4, sample=calls.append)
        pending = Cursor([2, 0, 2])
        next(pending)
        with self.assertRaisesRegex(TypeError, "frames"):
            source.request(frames=pending)
        self.assertEqual(pending.position, 1)
        with self.assertRaisesRegex(ValueError, "frames"):
            source.request(frames=Short([2, 0, 2]))
        with self.assertRaisesRegex(TypeError, r"frames\[2\].*integer"):
            source.request(frames=[2, 0, False])
        with self.assertRaisesRegex(ValueError, r"frames\[2\].*frame 4.*seconds"):
            source.request(frames=[2, 0, 4])
        self.assertEqual(calls, [])

        for frames in (UserList([2, 0, 2]), deque([2, 0, 2]), array("i", [2, 0, 2]), Replay([2, 0, 2])):
            source.request(frames=frames)
            self.assertEqual(calls, [Fraction(1, 2), 0, Fraction(1, 2)])
            calls.clear()

    def test_cold_cover_and_repeated_seeks_call_the_producer_at_exact_local_times(self):
        calls = []

        def produce(seconds):
            calls.append(seconds)
            return str(seconds).encode("ascii")

        source = n.Source(duration=2, fps=24, sample=produce)
        self.assertEqual(calls, [])
        self.assertEqual(source.request(frames=[36]), (b"3/2",))
        self.assertEqual(calls, [Fraction(3, 2)])
        self.assertEqual(
            source.request(frames=(36, 0, 12, 36)), (b"3/2", b"0", b"1/2", b"3/2")
        )
        self.assertEqual(
            calls, [Fraction(3, 2)] * 2 + [0, Fraction(1, 2), Fraction(3, 2)]
        )
        self.assertTrue(all(type(time) is Fraction for time in calls))

    def test_rational_rate_and_partial_final_frame_use_a_half_open_interval(self):
        source = n.Source(
            duration=Fraction(1, 10),
            fps=Fraction(30000, 1001),
            sample=lambda time: time,
        )
        self.assertEqual(
            source.request(frames=range(3)),
            (Fraction(0), Fraction(1001, 30000), Fraction(1001, 15000)),
        )
        with self.assertRaisesRegex(ValueError, "frame 3"):
            source.request(frames=[3])

    def test_invalid_request_is_refused_before_any_sample_runs(self):
        calls = []
        source = n.Source(duration=2, fps=24, sample=calls.append)
        for frames in (
            [],
            [0, -1],
            [47, 48],
            [1, False],
            [0, 3.5],
            [1, Fraction(2)],
            "12",
            b"12",
            bytearray([1]),
            memoryview(b"0"),
            {1, 2},
            iter([0]),
        ):
            with (
                self.subTest(frames=frames),
                self.assertRaises((TypeError, ValueError)),
            ):
                source.request(frames=frames)
        self.assertEqual(calls, [])
        self.assertEqual(source.request(frames=[47, 0]), (None, None))
        self.assertEqual(calls, [Fraction(47, 24), 0])

    def test_callbacks_cannot_change_the_validated_batch_and_own_their_results(self):
        frames = [1, 0, 1]
        results = []

        def sample(time):
            frames.clear()
            results.append([time])
            return results[-1]

        source = n.Source(duration=1, fps=2, sample=sample)
        answers = source.request(frames=frames)
        self.assertEqual(answers, ([Fraction(1, 2)], [0], [Fraction(1, 2)]))
        self.assertIs(answers[0], results[0])
        self.assertIsNot(answers[0], answers[2])

    def test_callback_failure_stops_the_batch_and_keeps_prior_side_effects(self):
        calls = []

        def sample(time):
            calls.append(time)
            if time == 1:
                raise LookupError("missing input")
            return time

        source = n.Source(duration=3, fps=1, sample=sample)
        with self.assertRaisesRegex(LookupError, "missing input"):
            source.request(frames=[0, 1, 2])
        self.assertEqual(calls, [0, 1])
        self.assertEqual(source.request(frames=[2]), (2,))

    def test_source_preserves_stop_iteration_from_an_exhausted_supplier(self):
        exhausted = StopIteration("no more samples")

        def sample(time):
            if time == 1:
                raise exhausted
            return time

        source = n.Source(duration=2, fps=1, sample=sample)
        with self.assertRaises(StopIteration) as caught:
            source.request(frames=[0, 1])
        self.assertIs(caught.exception, exhausted)

    def test_source_requires_a_fixed_positive_exact_clock_and_a_callable(self):
        for invalid in (False, 0, -1, 2.0, Fraction(-1, 2), "24"):
            with self.subTest(fps=invalid), self.assertRaises((TypeError, ValueError)):
                n.Source(duration=1, fps=invalid, sample=str)
            with (
                self.subTest(duration=invalid),
                self.assertRaises((TypeError, ValueError)),
            ):
                n.Source(duration=invalid, fps=1, sample=str)
        with self.assertRaises(TypeError):
            n.Source(duration=1, fps=1, sample=b"payload")
        source = n.Source(duration=1, fps=2, sample=str)
        with self.assertRaises(FrozenInstanceError):
            source.fps = 4
