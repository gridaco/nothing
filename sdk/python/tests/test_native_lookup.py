"""Compatibility checks at the Python SDK's native command boundary."""

from pathlib import Path
import subprocess
from unittest import TestCase
from unittest.mock import patch

from nothing.editor import Project
from nothing.typography import measure


class NativeLookup(TestCase):
    def test_project_open_precedence(self):
        paths = {"nothing": "/bin/nothing", "n4": "/bin/n4"}
        cases = (
            ({"NOTHING_BIN": "/new", "N4_BIN": "/old"}, Path("/explicit/n4"), "/explicit/n4"),
            ({"NOTHING_BIN": "/new", "N4_BIN": "/old"}, None, "/new"),
            ({"NOTHING_BIN": "", "N4_BIN": "/old"}, None, "/old"),
            ({}, None, "/bin/nothing"),
        )
        response = subprocess.CompletedProcess([], 0, b'{"detail_files": {}}', b"")
        for env, explicit, expected in cases:
            with (
                self.subTest(env=env, explicit=explicit),
                patch.dict("os.environ", env, clear=True),
                patch("shutil.which", side_effect=paths.get),
                patch("subprocess.run", return_value=response) as run,
            ):
                Project.open("scene.nothing", n4=explicit)
                self.assertEqual(run.call_args.args[0][0], expected)

    def test_package_with_just_the_legacy_command_on_path(self):
        response = subprocess.CompletedProcess([], 0, b'{"detail_files": {}}', b"")
        with (
            patch.dict("os.environ", {}, clear=True),
            patch("shutil.which", side_effect={"n4": "/bin/n4"}.get),
            patch("subprocess.run", return_value=response) as run,
        ):
            Project.open("scene.nothing")
            self.assertEqual(run.call_args.args[0][0], "/bin/n4")

    def test_explicit_executable_keeps_its_exit_and_diagnostic(self):
        response = subprocess.CompletedProcess([], 7, b"", b"sample diagnostic")
        with (
            patch.dict("os.environ", {"NOTHING_BIN": "/new", "N4_BIN": "/old"}, clear=True),
            patch("subprocess.run", return_value=response) as run,
        ):
            with self.assertRaisesRegex(RuntimeError, "n4 measure-text exited with status 7\nsample diagnostic"):
                measure("A", font="Test Face", size=10, executable=Path("/explicit/n4"))
            self.assertEqual(run.call_args.args[0][0], Path("/explicit/n4"))
            self.assertEqual(run.call_count, 1)
