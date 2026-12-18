"""Print a runnable Python example without creating any project files."""

import argparse
from importlib.resources import files
import sys


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="python -m nothing",
        description=__doc__,
        epilog="In a new folder, run python -m nothing > short.py, then python short.py.",
    )
    parser.parse_args()
    sys.stdout.write(files("nothing").joinpath("_example.py").read_text(encoding="utf-8"))


if __name__ == "__main__":
    main()
