"""Structural inspection of one checked Nothing reply, without a native binary."""

from fractions import Fraction
import json
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

from nothing.delivery import inspect


class Inspection(unittest.TestCase):
    def setUp(self):
        self.entry = Path("project/cut").absolute()
        self.run_cli = self.enterContext(patch("nothing.delivery.subprocess.run"))
        self.nested = {
            "name": "frame.nothing", "definition": "../art/frame.nothing",
            "path": "V1:sub@6/V1:frame.nothing@0", "track": "V1", "enabled": True,
            "project": [6, 16], "in": 2,
        }
        self.data = {
            "fps": [24000, 1001], "duration": 16, "fontReport": {"missingFamilies": []},
            "inputs": [str(self.entry / name) for name in (
                "composition.timeline", "sub/composition.timeline",
                "../art/frame.nothing", "../art/other.nothing",
            )],
            "definitions": {"sub": {}, "../art/frame.nothing": {}, "../art/other.nothing": {}},
            "placements": [
                {"name": "sub", "definition": "sub", "path": "V1:sub@6", "track": "V1",
                 "enabled": True, "project": [6, 16], "in": 2, "children": [self.nested]},
                {"name": "frame.nothing", "definition": "../art/frame.nothing",
                 "path": "V2:frame.nothing@6", "track": "V2", "enabled": False,
                 "project": [6, 16]},
            ],
        }

    def read(self):
        reply = json.dumps(self.data).encode()
        self.run_cli.return_value = subprocess.CompletedProcess([], 0, reply, b"")
        return inspect(self.entry, executable="custom-other-cli")

    def assert_invalid_reply(self):
        with self.assertRaisesRegex(RuntimeError, "invalid native inspect"):
            self.read()

    def test_clipped_definition_and_artwork_dependency_can_have_identical_inputs_and_uses(self):
        clipped = self.read()
        other = "../art/other.nothing"
        del self.data["definitions"][other]
        dependency = self.read()
        self.assertEqual(clipped.inputs, dependency.inputs)
        self.assertEqual(clipped.placements, dependency.placements)
        self.assertIsInstance(clipped.definition_ids, frozenset)
        self.assertEqual(clipped.definition_ids, {"sub", "../art/frame.nothing", other})
        self.assertEqual(dependency.definition_ids, clipped.definition_ids - {other})
        for report in (clipped, dependency):
            self.assertEqual(report.uses(other), ())
            self.assertEqual(report.uses("typo"), ())
        self.assertEqual(self.run_cli.call_count, 2)

    def test_one_checked_read_preserves_nested_order_disabled_rows_and_exact_source_time(self):
        report = self.read()
        nested, off = report.uses("../art/frame.nothing")
        self.assertEqual(report.placements, (*report.uses("sub"), nested, off))
        self.assertEqual(nested.path, "V1:sub@6/V1:frame.nothing@0")
        self.assertEqual((nested.start, nested.end, nested.source_start), (6, 16, 2))
        self.assertEqual(nested.source_time(10).value, Fraction(6 * 1001, 24000))
        self.assertEqual((off.track, off.enabled, off.source_start), ("V2", False, 0))
        self.assertEqual(report.uses("frame.nothing"), ())
        for source in (None, 1, b"sub", Path("sub"), ["sub"]):
            with self.subTest(source=source), self.assertRaisesRegex(TypeError, "string"):
                report.uses(source)
        self.run_cli.assert_called_once_with(
            ["custom-other-cli", "inspect", "--check-inputs", self.entry],
            stdin=subprocess.DEVNULL, capture_output=True,
        )

    def test_standalone_uses_the_file_id_even_when_the_label_is_scene(self):
        self.entry = self.entry / "cover.nothing"
        self.data.update(
            inputs=[str(self.entry)], definitions={"cover.nothing": {}},
            placements=[{"name": "scene", "definition": "cover.nothing", "track": "V1",
                         "path": "V1:scene@0", "enabled": True, "project": [0, 16]}],
        )
        report = self.read()
        self.assertEqual(report.definition_ids, {"cover.nothing"})
        self.assertEqual(report.uses("cover.nothing")[0].path, "V1:scene@0")
        self.assertEqual(report.uses("scene"), ())

    def test_missing_or_unknown_nested_definition_never_falls_back_to_a_known_name(self):
        self.data["definitions"]["frame.nothing"] = {}
        del self.nested["definition"]
        self.assert_invalid_reply()
        for value in (None, 0, ["sub"], "unknown.nothing"):
            self.nested["definition"] = value
            with self.subTest(value=value):
                self.assert_invalid_reply()

    def test_incomplete_or_malformed_checked_reply_fails_the_open(self):
        valid = self.data.copy()
        del self.data["definitions"]
        self.assert_invalid_reply()
        for change in (
            {"definitions": list(valid["definitions"])}, {"definitions": {}},
            {"definitions": {**valid["definitions"], "extra": None}},
            {"placements": {}}, {"fps": [24]}, {"fps": [24, 0]}, {"duration": False},
            {"inputs": []}, {"inputs": ["relative"]}, {"fontReport": {"missingFamilies": {}}},
        ):
            self.data = valid | change
            with self.subTest(change=change):
                self.assert_invalid_reply()
        self.data = valid
        for change in ({"children": {}}, {"path": None}, {"track": 1}, {"enabled": 1},
                       {"project": [6, 17]}, {"project": [6, 6]}, {"in": True}):
            with self.subTest(change=change), patch.dict(self.nested, change):
                self.assert_invalid_reply()

    def test_missing_file_fails_instead_of_returning_an_empty_catalog(self):
        self.run_cli.return_value = subprocess.CompletedProcess([], 1, b"", b"missing other.nothing")
        with self.assertRaisesRegex(RuntimeError, "missing other.nothing"):
            inspect(self.entry)
        self.run_cli.assert_called_once()
