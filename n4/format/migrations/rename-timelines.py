#!/usr/bin/env python3
"""Rename the indexes in a development film to composition.timeline."""

import argparse
import os
from pathlib import Path


def rename_timelines(folder):
    old_name = "composition.n4"
    new_name = "composition.timeline"
    if not (folder / old_name).is_file() and not (folder / new_name).is_file():
        raise ValueError(f"{folder}: expected a film folder with {old_name} or {new_name}")

    sources = sorted(folder.rglob(old_name))
    pairs = [(source, source.with_name(new_name)) for source in sources]
    for source, target in pairs:
        if not source.is_file() or source.is_symlink():
            raise ValueError(f"{source}: expected a regular file")
        if os.path.lexists(target):
            raise ValueError(f"{target}: already exists")
    for source, target in pairs:
        source.rename(target)
    return len(pairs)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="film folder containing the indexes to rename")
    args = parser.parse_args()
    try:
        count = rename_timelines(args.folder)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
    print(f"Renamed {count} timeline {'index' if count == 1 else 'indexes'}.")
