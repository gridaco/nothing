#!/usr/bin/env python3
"""Rewrite `scale-x` and `scale-y` attributes of artwork files as one `scale`.

    python3 format/migrations/convert-transforms.py FOLDER [FOLDER ...]

A layer's scale is one value: `scale="0.8"` for both axes, or `scale="0.8 1"`
for each. This rewrites every `.xml` file under the folders in place and leaves
every other byte as written. Keys are untouched: `<animate
attributeName="scale-x">` is still how one axis is keyed. Run it once on a film
made before the change. It prints each file it rewrites.
"""
import pathlib
import re
import sys

# A start tag, quotes and all, that is not a comment or a declaration.
TAG = re.compile(r"<[A-Za-z][^<>\"']*(?:(?:\"[^\"]*\"|'[^']*')[^<>\"']*)*>")
AXIS = re.compile(r"(\s+)scale-([xy])\s*=\s*(\"[^\"]*\"|'[^']*')")


def convert_tag(tag: str) -> str:
    found = {match.group(2): match for match in AXIS.finditer(tag)}
    if not found:
        return tag
    if re.search(r"\sscale\s*=", tag):
        raise ValueError(f"both scale and scale-x or scale-y: {tag}")
    factor = lambda axis: found[axis].group(3)[1:-1].strip() if axis in found else "1"
    first = min(found.values(), key=lambda match: match.start())
    merged = f'{first.group(1)}scale="{factor("x")} {factor("y")}"'
    # Replace the first of the two where it stands and drop the other.
    pieces, cursor = [], 0
    for match in sorted(found.values(), key=lambda match: match.start()):
        pieces.append(tag[cursor:match.start()])
        if match is first:
            pieces.append(merged)
        cursor = match.end()
    pieces.append(tag[cursor:])
    return "".join(pieces)


def convert(text: str) -> str:
    # Comments and character data are passed over whole, so a tag written inside one stays.
    parts = re.split(r"(<!--.*?-->|<!\[CDATA\[.*?\]\]>)", text, flags=re.S)
    return "".join(
        part if index % 2 else TAG.sub(lambda match: convert_tag(match.group(0)), part)
        for index, part in enumerate(parts)
    )


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    changed = 0
    for folder in sys.argv[1:]:
        root = pathlib.Path(folder)
        files = [root] if root.is_file() else sorted(root.rglob("*.xml"))
        for file in files:
            text = file.read_text(encoding="utf-8")
            converted = convert(text)
            if converted != text:
                file.write_text(converted, encoding="utf-8")
                print(file)
                changed += 1
    print(f"{changed} file{'s' if changed != 1 else ''} rewritten", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
