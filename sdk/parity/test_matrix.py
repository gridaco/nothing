"""Negative controls for the scope contract. Run with the installed Python wheel."""

import ast
import unittest
from xml.etree import ElementTree as ET

from matrix import (
    CONTRACT, FAMILIES, compare, families, read_model, table, typescript_profile, typescript_files, witnesses,
)


class Contract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = CONTRACT.read_text(encoding="utf-8")
        cls.model = read_model()
        cls.scope = typescript_profile(cls.text)

    def test_unassigned_and_duplicate_elements_require_review(self):
        with self.assertRaisesRegex(ValueError, "missing .*new-element"):
            families(self.text, {**self.model, "new-element": {}}, self.scope)
        duplicate = self.text.replace("| Scene | scene group |", "| Scene | scene group camera |")
        with self.assertRaisesRegex(ValueError, "Multiple families for camera"):
            families(duplicate, self.model, self.scope)

    def test_existing_field_does_not_cover_a_lost_track(self):
        files = typescript_files()
        root = ET.fromstring(files["main.nothing"])
        placement = root.find("sequence")
        placement.remove(placement.find("animate[@attributeName='scale-x']"))
        files["main.nothing"] = ET.tostring(root)
        actual = witnesses(self.model, files)
        self.assertIn(("field", "sequence.scale-x"), actual)
        self.assertNotIn(("track", "sequence.scale-x"), actual)
        with self.assertRaisesRegex(ValueError, r"missing .*track.*sequence.scale-x"):
            compare("TypeScript", self.scope, actual)

    def test_equal_counts_cannot_hide_a_different_track(self):
        proposed = set(self.scope)
        proposed.remove(("track", "group.opacity"))
        proposed.add(("track", "group.rotate"))
        with self.assertRaisesRegex(ValueError, r"missing .*group.opacity.*unexpected .*group.rotate"):
            compare("TypeScript", self.scope, proposed)

    def test_declaring_a_family_outside_cannot_erase_its_obligations(self):
        proposed = self.text.replace("| Solid RGBA |", "| Outside |")
        with self.assertRaisesRegex(ValueError, "TypeScript scope for Paint"):
            families(proposed, self.model, self.scope)

    def test_each_family_keeps_its_semantic_review(self):
        review = CONTRACT.with_name("semantics.md").read_text(encoding="utf-8")
        rows = table(review, "| Family | Python cases | TypeScript case | Selected edit and picture control |")
        scope = {name: ts for name, _, _, ts, *_ in table(self.text, FAMILIES)}
        self.assertCountEqual((row[0] for row in rows), scope.keys())
        listed = set()
        for name, python, ts, _ in rows:
            self.assertEqual(ts == "Outside", scope[name] == "Outside", name)
            self.assertNotEqual(python, "Outside")
            listed.update(python.split())
            if ts != "Outside":
                listed.update(ts.split())

        # New or renamed tests need an evidence entry. Results still require review.
        methods = set()
        for source in CONTRACT.parent.glob("test_*.py"):
            if source.name == "test_matrix.py":
                continue
            module = source.stem.removeprefix("test_")
            for node in ast.walk(ast.parse(source.read_text(encoding="utf-8"))):
                if isinstance(node, ast.FunctionDef) and node.name.startswith("test_"):
                    methods.add(module + "." + node.name.removeprefix("test_"))
        self.assertEqual(listed, methods)
