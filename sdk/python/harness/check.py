"""Run the maintained consumer cases against an installed libnothing package."""

import argparse
from importlib.metadata import version
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
TRIALS = HERE.parent / "experiments"
PARITY = HERE.parent / "parity"


def motion():
    """Run the numeric comparison without a renderer or instrumentation."""
    folder = TRIALS / "swing_pair"
    target = folder / "target"
    for command in ("test", "build"):
        subprocess.run(
            ["cargo", command, "--manifest-path", folder / "Cargo.toml", "--target-dir", target],
            cwd=folder,
            check=True,
        )
    sys.path.append(str(TRIALS))
    from swing_pair.cases import build
    from swing_pair.verify import verify

    with TemporaryDirectory() as tmp:
        cases = Path(tmp) / "cases"
        build(cases)
        verify(target / "debug/swing-pair", cases)
    print("Swing pair matched fresh reads, both histories and the independent recurrence.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--motion", action="store_true", help="also run the Rust swing comparison")
    parser.add_argument("--pictures", action="store_true", help="also compare strict Nothing renders")
    parser.add_argument(
        "--preview", action="store_true", help="also compare standalone NCF samples"
    )
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with assertions enabled")
    if args.pictures and not (os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")):
        parser.error("--pictures requires NOTHING_BIN pointing to a Metal-enabled Nothing CLI")
    if args.preview and not os.environ.get("NCF_PREVIEW_BIN"):
        parser.error("--preview requires NCF_PREVIEW_BIN pointing to ncf-preview")
    print(f"libnothing {version('libnothing')} on Python {sys.version.split()[0]}", flush=True)

    files = [
        HERE / "test_surface.py",
        TRIALS / "station_recut/test_cut.py",
        HERE / "test_windows.py",
        TRIALS / "producer_handoff/test_handoff.py",
        HERE / "test_composition.py",
        HERE / "test_handles.py",
        HERE / "test_route.py",
        HERE / "test_contour_edits.py",
        HERE / "test_received.py",
        TRIALS / "rig/test_repair.py",
    ]
    suite = unittest.TestSuite()

    def include(path, name=None):
        loader = unittest.TestLoader()
        if name:
            loader.testNamePatterns = [f"*.{name}"]
        # Discovery prepends its directory. Leaving parity/ in the search path
        # would shadow the rig fixture's own examples.py during the test run.
        with patch.object(sys, "path", sys.path.copy()):
            cases = loader.discover(str(path.parent), pattern=path.name)
        if not cases.countTestCases():
            raise SystemExit(f"No consumer tests found in {path} for {name or 'all cases'}")
        suite.addTests(cases)

    for path in files:
        include(path)
    if args.pictures:
        include(HERE / "pictures.py")
        include(HERE / "measurement_pictures.py")
        include(HERE / "delivery_pictures.py")
        include(HERE / "received_pictures.py")
        include(HERE / "graphics_limits.py")
        include(PARITY / "test_audio.py")
        include(PARITY / "test_pictures.py", "test_route_marker_follows_the_new_vertex_on_the_cut")
        include(
            PARITY / "test_pictures.py", "test_an_earlier_disabled_track_can_outlast_the_last_row"
        )
    if args.preview:
        include(HERE / "graphics_preview.py")
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if not result.wasSuccessful() or result.skipped:
        raise SystemExit("A required consumer case failed or was skipped.")
    if args.motion:
        motion()


if __name__ == "__main__":
    main()
