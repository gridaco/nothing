"""Discover and run adjacent <name>.<ext>.py fixture recipes."""

import argparse
import os
from pathlib import Path
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--missing", action="store_true", help="keep existing outputs")
    args = parser.parse_args()

    fixtures = Path(__file__).resolve().parent
    root = fixtures.parent
    venv_python = root / ".venv/bin/python"
    python = os.environ.get("NOTHING_FIXTURE_PYTHON") or (
        str(venv_python) if venv_python.is_file() else sys.executable
    )

    for recipe in sorted(fixtures.rglob("*.*.py")):
        asset = recipe.with_suffix("")
        output = asset.with_stem(f"{asset.stem}.generated")
        if args.missing and output.is_file() and output.stat().st_size > 0:
            continue
        relative_recipe = recipe.relative_to(root)
        print(relative_recipe, flush=True)
        result = subprocess.run([python, "-B", relative_recipe], cwd=root)
        if result.returncode:
            print("Fixture recipe failed. See fixtures/README.md for dependencies.",
                  file=sys.stderr)
            return result.returncode
        if not output.is_file() or output.stat().st_size == 0:
            print(f"Recipe did not produce {output.relative_to(root)}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
