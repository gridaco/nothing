"""Checks at the Python SDK's native command boundary."""

from pathlib import Path
import subprocess
from unittest import TestCase
from unittest.mock import patch

from nothing.editor import Project
from nothing.typography import measure


class NativeLookup(TestCase):
    def test_project_open_precedence(self):
        paths = {"nothing": "/bin/nothing"}
        cases = (
            ({"NOTHING_BIN": "/new"}, Path("/explicit/nothing"), "/explicit/nothing"),
            ({"NOTHING_BIN": "/new"}, None, "/new"),
            ({"NOTHING_BIN": ""}, None, "/bin/nothing"),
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
                Project.open("scene.nothing", executable=explicit)
                self.assertEqual(run.call_args.args[0][0], expected)

    def test_unrelated_command_and_override_do_not_supply_the_cli(self):
        with (
            patch.dict("os.environ", {"OTHER_BIN": "/old/other-cli"}, clear=True),
            patch("shutil.which", side_effect={"other-cli": "/bin/other-cli"}.get) as which,
            patch("subprocess.run", side_effect=FileNotFoundError) as run,
        ):
            with self.assertRaisesRegex(FileNotFoundError, "Set NOTHING_BIN or pass executable="):
                Project.open("scene.nothing")
            which.assert_called_once_with("nothing")
            self.assertEqual(run.call_args.args[0][0], "nothing")

    def test_explicit_executable_keeps_its_exit_and_diagnostic(self):
        response = subprocess.CompletedProcess([], 7, b"", b"sample diagnostic")
        with (
            patch.dict("os.environ", {"NOTHING_BIN": "/new"}, clear=True),
            patch("subprocess.run", return_value=response) as run,
        ):
            with self.assertRaisesRegex(RuntimeError, "nothing measure-text exited with status 7\nsample diagnostic"):
                measure("A", font="Test Face", size=10, executable=Path("/explicit/nothing"))
            self.assertEqual(run.call_args.args[0][0], Path("/explicit/nothing"))
            self.assertEqual(run.call_count, 1)
