"""Reconcile the installed wheel with the review, including inherited member names."""

from collections import Counter
from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).resolve().parent
SURVEY = runpy.run_path(str(HERE.parent / "experiments/inspect_surface.py"))


class Surface(unittest.TestCase):
    def test_each_export_and_receiver_member_has_one_decision(self):
        roots = list(SURVEY["exports"]())
        calls = SURVEY["constructors"](roots)
        survey = list(SURVEY["results"](roots, calls=calls, include_empty=True))
        SURVEY["check_signatures"](calls)
        labels, expected = SURVEY["reviewed"]()
        actual = Counter(tuple(name.rsplit(".", 1)) for name, _ in roots)
        for route, names in survey:
            actual.update((route, name) for name in names or ["—"])
        self.assertCountEqual(labels.values(), [route for route, _ in survey])
        self.assertFalse(actual - expected, f"Review new names in surface.md: {actual - expected}")
        self.assertFalse(expected - actual, f"Stale or repeated decisions: {expected - actual}")
