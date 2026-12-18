"""The transcript and its pauses survive layout changes."""

import unittest

from captions import Word, paginate


class CaptionReview(unittest.TestCase):
    def setUp(self):
        self.words = (
            Word("a", "Next", 48, 56),
            Word("b", " stop,", 56, 66),
            Word("c", " East", 66, 78),
            Word("d", " Harbor.", 84, 108),
        )

    def test_move_a_break_without_rewriting_the_announcement(self):
        before = paginate(self.words, break_before=["d"])
        after = paginate(self.words, break_before=["c"])
        self.assertEqual(before, (self.words[:3], self.words[3:]))
        self.assertEqual(after, (self.words[:2], self.words[2:]))
        for pages in (before, after):
            self.assertEqual(
                "".join(word.text for page in pages for word in page),
                "Next stop, East Harbor.",
            )
        self.assertEqual(before[0][-1].end, 78)
        self.assertEqual(before[1][0].start, 84)
        self.assertEqual((after[1][0].start, after[1][-1].end), (66, 108))
        self.assertFalse(any(word.start <= 80 < word.end for word in after[1]))

    def test_inserting_a_token_before_the_break_keeps_the_selection(self):
        changed = (*self.words[:3], Word("new", " Port", 78, 84), self.words[3])
        first, second = paginate(changed, break_before=["d"])
        self.assertEqual(first[-1].text, " Port")
        self.assertEqual(second, self.words[3:])
        self.assertEqual(paginate(self.words), (self.words,))

    def test_reject_ambiguous_timing_and_missing_word_identity(self):
        for invalid in (
            (),
            (Word("", "A", 0, 1),),
            (Word("a", "", 0, 1),),
            (Word("a", "A", -1, 1),),
            (Word("a", "A", False, 1),),
            (Word("a", "A", 0, 0),),
            (Word("a", "A", 0, 1.5),),
            (*self.words, Word("d", "x", 108, 110)),
            (*self.words, Word("e", "x", 107, 110)),
            self.words[::-1],
        ):
            with self.subTest(words=invalid), self.assertRaises(ValueError):
                paginate(invalid)
        for breaks in (["a"], ["gone"], ["b", "b"]):
            with self.subTest(breaks=breaks), self.assertRaises(ValueError):
                paginate(self.words, break_before=breaks)
