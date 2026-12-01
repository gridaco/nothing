#!/usr/bin/env python3
"""Convert a project.proj film into a composition folder (RFC 0011).

    python3 format/migrations/convert-to-compositions.py OLD_PROJECT NEW_FOLDER

The old project is only read. NEW_FOLDER must not exist. The master becomes
composition.timeline, the files of sequences/ move beside it, and each inline nested
sequence becomes a subfolder with its own index. A nested index names the files
it uses as ../name, so no path inside an artwork file changes. Everything else
in the project is copied as it is. A symbolic link stays a link to the same place.
"""
import os
import re
import shutil
import sys
from pathlib import Path

ROW = re.compile(r"^( *)(\[\d+,\d+\))(\s+)(\S+)(\s+)(\S+)(.*)$", re.S)


def code(line):
    return line.split("#", 1)[0].rstrip()


def place(item: Path, target: Path):
    """Copy a file or folder. A symbolic link stays a link to the same place."""
    if item.is_symlink():
        to = os.readlink(item)
        if not os.path.isabs(to):
            # A relative link is written from where it lies, which changes here.
            to = os.path.relpath(os.path.normpath(item.parent / to), target.parent)
        os.symlink(to, target)
    elif item.is_dir():
        shutil.copytree(item, target, symlinks=True)
    else:
        shutil.copy2(item, target)


def convert(old: Path, new: Path):
    master = old / "project.proj"
    if not master.is_file():
        sys.exit(f"{old} has no project.proj")
    if new.exists():
        sys.exit(f"{new} already exists; choose a new folder")
    # Bytes in, bytes out: reading as text would turn every line ending into "\n".
    lines = master.read_bytes().decode().splitlines(keepends=True)
    head = next(i for i, line in enumerate(lines) if code(line))
    words = code(lines[head]).split()
    if len(words) != 6 or words[0] != "project" or words[2] != "fps" or words[4] != "size":
        sys.exit(f"{master}:{head + 1}: expected 'project <name> fps <rate> size <size>'")
    newline = "\r\n" if lines[head].endswith("\r\n") else "\n"
    header = f"composition fps {words[3]} size {words[5]}"
    tail = lines[head][len(code(lines[head])):] or newline

    # A row with indented V1, V2 or A1 rows beneath it is an inline nested sequence.
    rows = []
    for index, line in enumerate(lines[head + 1:], head + 1):
        match = ROW.match(line) if code(line) else None
        if match:
            rows.append((index, len(match[1]) // 2, match[4], match[6]))
    nested = {}
    for at, (index, depth, track, name) in enumerate(rows):
        children = [row for row in rows[at + 1:at + 2] if row[1] == depth + 1 and row[2] != "CAM"]
        if children:
            nested[index] = name

    # Each line belongs to the innermost nested sequence above it.
    files = {(): [header + tail]}
    scope = []  # (depth of the nested row, its name)
    pending = []  # comment and blank lines wait for the row that follows them
    for index, line in enumerate(lines[head + 1:], head + 1):
        match = ROW.match(line) if code(line) else None
        if not match:
            if code(line):  # the track directive
                files[()].extend(pending + [line])
                pending = []
            else:
                pending.append(line)
            continue
        depth = len(match[1]) // 2
        while scope and scope[-1][0] >= depth:
            scope.pop()
        owner = tuple(name for _, name in scope)
        indent = " " * (2 * (depth - len(scope)))
        name = match[6]
        # Files stay at the top. A nested index reaches them through its parents.
        if match[4] != "CAM" and index not in nested:
            name = "../" * len(scope) + name
        text = f"{indent}{match[2]}{match[3]}{match[4]}{match[5]}{name}{match[7]}"
        files[owner].extend([indent + extra.lstrip(" ") if extra.strip() else extra for extra in pending])
        files[owner].append(text)
        pending = []
        if index in nested:
            scope.append((depth, match[6]))
            files[owner + (match[6],)] = [header + newline]
            # A row that ended the file has no line ending. Its rows continue elsewhere now.
    files[()].extend(pending)

    new.mkdir(parents=True)
    for item in old.iterdir():
        if item.name in ("project.proj", "sequences"):
            continue
        place(item, new / item.name)
    sequences = old / "sequences"
    if sequences.is_dir():
        for item in sequences.iterdir():
            target = new / item.name
            if target.exists():
                sys.exit(f"{item.name} exists both in the project and in sequences/")
            place(item, target)
    for owner, text in files.items():
        folder = new.joinpath(*owner)
        if owner and folder.exists():
            sys.exit(f"nested sequence {'/'.join(owner)} collides with an existing file or folder")
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "composition.timeline").write_bytes("".join(text).encode())
    return sorted("/".join(owner + ("composition.timeline",)) for owner in files)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    for written in convert(Path(sys.argv[1]), Path(sys.argv[2])):
        print(written)
