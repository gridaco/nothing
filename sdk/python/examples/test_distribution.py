"""Run outside the source package with the candidate wheel installed."""

from importlib.metadata import distribution
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase

import nothing
from nothing import editor


class InstalledAlpha(TestCase):
    def test_distribution_matches_its_release_stage_and_includes_editor(self):
        dist = distribution("libnothing")
        self.assertEqual("Private :: Do Not Upload" in dist.metadata.get_all("Classifier"), ".dev" in dist.version)
        self.assertIn(".nothing scenes", dist.metadata["Summary"])
        self.assertIn("editable films", dist.metadata["Summary"])
        self.assertIn("Homepage, https://nothing.graphics/docs/sdk", dist.metadata.get_all("Project-URL"))
        self.assertEqual(dist.metadata["License-Expression"], "Apache-2.0")
        self.assertEqual(dist.metadata["Requires-Python"], ">=3.11")
        self.assertFalse(dist.requires)
        paths = {str(f) for f in dist.files}
        self.assertIn("nothing/py.typed", paths)
        self.assertTrue(any(f.endswith(".dist-info/licenses/LICENSE") for f in paths))
        self.assertTrue(all(path.startswith(("nothing/", f"libnothing-{dist.version}.dist-info/")) for path in paths))
        for module, path in ((nothing, "nothing/__init__.py"), (editor, "nothing/editor.py")):
            self.assertIn(path, paths)
            self.assertTrue(Path(module.__file__).samefile(dist.locate_file(path)))
        self.assertTrue(callable(editor.Project.open))

    def test_core_loads_and_runs_without_editor_cli_or_recipes(self):
        program = """
import sys
sys.modules["fcntl"] = None
import nothing as n

scene = n.Scene(64, 64)
scene.circle(at=(32, 32), r=8, fill="white")
assert b"<circle " in scene.freeze().ncf()
source = n.Source(duration=1, fps=24, sample=str)
assert source.request(frames=[12, 0, 12]) == ("1/2", "0", "1/2")
assert "nothing.editor" not in sys.modules
assert "nothing.recipes" not in sys.modules
assert "nothing.timing" not in sys.modules
"""
        with TemporaryDirectory() as folder:
            subprocess.run(
                [sys.executable, "-IB", "-c", program],
                cwd=folder, env=dict(os.environ, PATH=""), check=True,
            )

    def test_installed_description_and_module_are_runnable_in_an_empty_folder(self):
        description = distribution("libnothing").metadata["Description"]
        guide = Path(__file__).resolve().parents[1] / "README.md"
        self.assertEqual(description.strip(), guide.read_text(encoding="utf-8").strip())
        programs = re.findall(r"^```python\n(.*?)^```", description, re.M | re.S)
        self.assertGreaterEqual(len(programs), 4)
        with TemporaryDirectory() as directory:
            root = Path(directory)
            python = [sys.executable, "-IB"]
            for program in programs:
                subprocess.run([*python, "-c", program], cwd=root, check=True)
            script = subprocess.check_output([*python, "-m", "nothing"], cwd=root)
            self.assertFalse(list(root.iterdir()))
            (root / "short.py").write_bytes(script)
            subprocess.run([*python, "short.py"], cwd=root, check=True)
            project = root / "on-my-way"
            self.assertEqual(
                {p.name for p in project.iterdir()},
                {"way.nothing", "bed.nothing", "composition.timeline"},
            )
