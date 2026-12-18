"""Check the optional helpers against the ordinary authoring operations."""

from collections import UserDict, UserList, UserString
from unittest import TestCase

import nothing as n
from _batches import Cursor, Replay, Short
from nothing.recipes import Word, cue, during, pages


def line(parent):
    return parent.text("", at=(10, 32), font="Arial", size=24, fill="white")


class TimingRecipes(TestCase):
    def test_window_and_child_fade_use_the_scene_clock(self):
        trial = n.Scene(320, 80, fps=24)
        direct = n.Scene(320, 80, fps=24)
        window = during(trial, start=8, end=40, at=(2, 5))
        control = direct.group(at=(2, 5), opacity=0)
        control.opacity.hold([(8, 1), (40, 0)], fill="freeze")
        for group in (window, control):
            child = group.group()
            child.opacity.linear([(8, 0), (12, 1)], fill="freeze")
            child.circle(at=(32, 30), r=14, fill="red")
        self.assertEqual(trial.freeze(), direct.freeze())

    def test_finite_and_open_ended_cues_preserve_literal_spacing(self):
        trial = n.Scene(320, 80, fps=24)
        direct = n.Scene(320, 80, fps=24)
        a = line(during(trial, start=4))
        gate = direct.group(opacity=0)
        gate.opacity.hold([(0, 0), (4, 1)], fill="freeze")
        b = line(gate)
        cue(a, "Stay", start=0, active="red", idle="white")
        cue(a, " with", start=4, end=9, active="red", idle="white")
        cue(a, " me.", start=12, active="red", idle="white")
        b.span("Stay", fill="red")
        b.span(" with", fill="white").fill.hold([(4, "red"), (9, "white")], fill="freeze")
        b.span(" me.", fill="white").fill.hold([(0, "white"), (12, "red")], fill="freeze")
        self.assertEqual(trial.freeze(), direct.freeze())

    def test_break_survives_an_insertion_and_repeated_copy(self):
        a = Word("one", "Go", 0, 4)
        b = Word("two", "Go", 12, 16)
        extra = Word("now", " now", 4, 10)
        self.assertEqual(pages((a, b), break_before=("two",)), ((a,), (b,)))
        self.assertEqual(pages(iter([a, extra, b]), break_before=["two"]), ((a, extra), (b,)))
        self.assertEqual(pages([a, b]), ((a, b),))

    def test_missing_first_break_does_not_lose_either_break_on_retry(self):
        a, b, c = Word("a", "A", 0, 1), Word("b", "B", 1, 2), Word("c", "C", 2, 3)
        breaks = UserList(["b", "c"])
        original = iter([a, c])
        with self.assertRaisesRegex(ValueError, "break_before.*'b'"):
            pages(original, break_before=breaks)
        self.assertEqual(list(original), [])
        result = pages((word for word in [a, b, c]), break_before=breaks)
        self.assertEqual(result, ((a,), (b,), (c,)))
        self.assertIs(result[1][0], b)

    def test_breaks_are_read_once_before_the_word_stream_can_change_them(self):
        a, b, c = Word("a", "A", 0, 1), Word("b", "B", 1, 2), Word("c", "C", 2, 3)
        breaks = Replay(["b", "c"])

        def words():
            breaks.clear()
            yield from (a, b, c)

        self.assertEqual(pages(words(), break_before=breaks), ((a,), (b,), (c,)))

    def test_invalid_breaks_leave_words_and_iterator_inputs_unread(self):
        a, b = Word("a", "A", 0, 1), Word("b", "B", 1, 2)
        pending = iter(["b"])
        cursor = Cursor(["a", "b"])
        next(cursor)
        for error, invalid in (
            (TypeError, (pending, cursor, "", UserString(""), b"", bytearray(), memoryview(b""),
                         UserDict({"b": 1}), {"b"}, [1])),
            (ValueError, (Short(["b"]), [" "], ["b", "b"])),
        ):
            for breaks in invalid:
                words = iter([a, b])
                with self.subTest(breaks=breaks), self.assertRaisesRegex(error, "break_before"):
                    pages(words, break_before=breaks)
                self.assertEqual(tuple(words), (a, b))
        self.assertEqual(tuple(pending), ("b",))
        self.assertEqual(cursor.position, 1)

    def test_words_refuse_text_binary_mappings_and_sets_even_when_order_would_work(self):
        word = Word("a", "A", 0, 1)
        for words in ("", UserString(""), b"", bytearray(), memoryview(b""), {word},
                      UserDict({word: 1}), {word: 1}.keys()):
            with self.subTest(words=words), self.assertRaisesRegex(TypeError, "words"):
                pages(words)
        self.assertEqual(pages(UserList([word])), ((word,),))

    def test_refuse_ambiguous_transcripts_and_breaks(self):
        a, b, c = Word("a", "A", 1, 3), Word("b", "B", 3, 5), Word("c", "C", 5, 9)
        for words in ([], [a, a], [b, a], [a, Word("b", "x", 2, 5)],
                      [Word("", "a", 1, 2)], [Word("b", " ", 1, 3)],
                      [Word("b", "B", 1, None)], [Word("b", "B", 0, 0)]):
            with self.subTest(words=words), self.assertRaises(ValueError):
                pages(words)
        for breaks in (("a",), ("b", "b"), ("c", "b"), ("missing",)):
            with self.subTest(breaks=breaks), self.assertRaises(ValueError):
                pages([a, b, c], break_before=breaks)
        with self.assertRaises(TypeError):
            pages([a, b], break_before="b")

    def test_failed_additions_leave_no_partial_group_or_span(self):
        for fps in (None, 24):
            scene = n.Scene(320, 80, fps=fps)
            text = line(during(scene))
            before = scene.freeze()
            for start, end in ((False, 8), (3.5, 8), (0, True), (0, 1.5), (-1, 1.5)):
                with self.subTest(start=start, end=end):
                    with self.assertRaisesRegex(TypeError, "integer.*frame"):
                        during(scene, start=start, end=end)
                    with self.assertRaisesRegex(TypeError, "integer.*frame"):
                        cue(text, "X", start=start, end=end, active="red", idle="white")
                    with self.assertRaisesRegex(TypeError, r"words\[1\].*integer.*frame"):
                        pages([Word("a", "A", 0, 1), Word("b", "B", start, end)])
            intervals = [(-1, 4), (5, 5), (0, 2**32 - 1)]
            if fps is None:
                intervals.append((0, 4))
            for start, end in intervals:
                with self.subTest(start=start, end=end):
                    with self.assertRaises(ValueError):
                        during(scene, start=start, end=end)
                    with self.assertRaises(ValueError):
                        cue(text, "X", start=start, end=end, active="red", idle="white")
            with self.assertRaises(ValueError):
                cue(text, "X", start=2, active="unknown", idle="white")
            self.assertEqual(scene.freeze(), before)
