"""Reconcile the installed wheel with the review, including inherited member names."""

from collections import Counter
from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).resolve().parent
SURVEY = runpy.run_path(str(HERE.parent / "experiments/inspect_surface.py"))


def reviewed():
    """Read the index. Expand shared contracts once per named receiver."""
    receivers = {}
    expected = Counter()
    for line in (HERE / "surface.md").read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith(("| Label |", "| Owners |", "| ---")):
            continue
        fields = [part.strip() for part in line.strip("|").split("|")]
        if len(fields) == 2:
            label, route = fields
            if not label or not route or label in receivers or route in receivers.values():
                raise ValueError(f"Missing or duplicate receiver in {line}")
            receivers[label] = route
        else:
            owners, names, review = fields
            if not owners or not names or "](" not in review:
                raise ValueError(f"Missing review in {line}")
            for owner in owners.split():
                module = owner == "nothing" or owner.startswith("nothing.")
                route = owner if module else receivers[owner]
                expected.update((route, name) for name in names.split())
    return receivers, expected


class Surface(unittest.TestCase):
    def test_each_export_and_receiver_member_has_one_decision(self):
        roots = list(SURVEY["exports"]())
        calls = SURVEY["constructors"](roots)
        survey = list(SURVEY["results"](roots, calls=calls, include_empty=True))
        SURVEY["check_signatures"](calls)
        labels, expected = reviewed()
        actual = Counter(tuple(name.rsplit(".", 1)) for name, _ in roots)
        for route, names in survey:
            actual.update((route, name) for name in names or ["—"])
        self.assertCountEqual(labels.values(), [route for route, _ in survey])
        self.assertFalse(actual - expected, f"Review new names in surface.md: {actual - expected}")
        self.assertFalse(expected - actual, f"Stale or repeated decisions: {expected - actual}")
