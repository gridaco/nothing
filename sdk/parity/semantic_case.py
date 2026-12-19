"""Portable edit checks. Set NOTHING_BIN to also open each repaired drawing."""

from collections.abc import Callable, Mapping
import os
from pathlib import Path
from runpy import run_path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from xml.etree import ElementTree as ET

from nothing import Drawing

playback = run_path(str(Path(__file__).resolve().parents[1] / "python/harness/playback.py"))
sample: Callable[[Path, list[int]], tuple[bytes, ...]] = playback["sample"]
native_override: Callable[[], str | None] = playback["native_override"]
native_cli: Callable[[], str] = playback["native_cli"]
PICTURES = os.environ.get("SDK_PICTURES") == "1"
if PICTURES and not native_override():
    raise RuntimeError("SDK_PICTURES=1 requires NOTHING_BIN")
Control = tuple[bytes, int]


class SemanticCase(unittest.TestCase):
    def check_drawing(
        self, drawing: Drawing, assets: Mapping[str, bytes] | None = None, *, frame: int = 0,
        control: Control,
    ) -> None:
        """The caller checks the edit. Admission is a distinct, optional stage."""
        self.assertEqual(ET.fromstring(drawing.ncf()).tag, "scene")
        if native_override() is not None:
            self.check_files(drawing.ncf(), assets or {}, frame=frame, control=control)

    def check_files(
        self, main: bytes, assets: Mapping[str, bytes], refusal: str | None = None, *, frame: int = 0,
        control: Control | None = None,
    ) -> None:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, data in assets.items():
                self.assertFalse(Path(name).is_absolute() or ".." in Path(name).parts)
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            entry = root / "main.nothing"
            entry.write_bytes(main)
            result = subprocess.run([native_cli(), "check", entry], capture_output=True, text=True)
            if refusal is None:
                self.assertEqual(result.returncode, 0, result.stderr)
                if PICTURES and control is not None:
                    first, _, again = sample(entry, [frame, 0, frame])
                    self.assertTrue(first == again, f"Frame {frame} changed on repeat")
                    reference = root / "reference.nothing"
                    reference.write_bytes(control[0])
                    expected, = sample(reference, [control[1]])
                    self.assertTrue(first == expected, f"Frame {frame} differs from control at {control[1]}")
            else:
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn(refusal, result.stderr)
