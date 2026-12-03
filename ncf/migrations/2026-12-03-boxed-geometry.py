#!/usr/bin/env python3
"""Rename boxed coordinates in pre-2026-12-03 NCF sources."""

import argparse
import re
from pathlib import Path
from xml.parsers import expat


COORDINATES = {
    "rect": {"x": "offset-x", "y": "offset-y"},
    "circle": {"cx": "offset-x", "cy": "offset-y"},
    "ellipse": {"cx": "offset-x", "cy": "offset-y"},
}
NEW_NAMES = {"anchor-u", "anchor-v", "offset-x", "offset-y"}
TAG = re.compile(rb"<[^\s/>]+((?:[^>'\"]|'[^']*'|\"[^\"]*\")*)>")
ATTRIBUTE = re.compile(rb"""([^\s=]+)\s*=\s*(["'])(.*?)\2""", re.DOTALL)


def rewrite(source):
    parser = expat.ParserCreate(encoding="UTF-8", namespace_separator=" ")
    owners = []
    edits = []

    def start(name, attributes):
        if not owners and name != "scene":
            raise ValueError("expected an unqualified NCF <scene> root")
        owner = COORDINATES.get(owners[-1], {}) if owners else {}
        owners.append(name)
        coordinates = COORDINATES.get(name, {})
        target = attributes.get("attributeName") if name == "animate" else None
        if coordinates and NEW_NAMES.intersection(attributes):
            collision = ", ".join(sorted(NEW_NAMES.intersection(attributes)))
            raise ValueError(f"line {parser.CurrentLineNumber}: already uses {collision}; review its ownership first")
        if target in NEW_NAMES and owner:
            raise ValueError(f"line {parser.CurrentLineNumber}: already uses track {target}; review its ownership first")
        if not (coordinates.keys() & attributes.keys() or target in owner):
            return
        tag = TAG.match(source, parser.CurrentByteIndex)
        for attribute in ATTRIBUTE.finditer(tag[1]):
            spelling = attribute[1].decode("utf-8")
            if spelling in coordinates:
                start, end = attribute.span(1)
                replacement = coordinates[spelling]
            elif spelling == "attributeName" and target in owner:
                start, end = attribute.span(3)
                replacement = owner[target]
            else:
                continue
            edits.append((tag.start(1) + start, tag.start(1) + end, replacement.encode()))

    def reject_doctype(*_):
        raise ValueError("DOCTYPE is outside the NCF source grammar")

    parser.StartElementHandler = start
    parser.EndElementHandler = lambda _: owners.pop()
    parser.StartDoctypeDeclHandler = reject_doctype
    parser.Parse(source, True)
    if not edits:
        return source
    pieces = []
    previous_end = 0
    for start, end, replacement in edits:
        pieces.extend((source[previous_end:start], replacement))
        previous_end = end
    return b"".join((*pieces, source[previous_end:]))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--write", action="store_true", help="apply the replacements")
    cli.add_argument("scenes", nargs="+", type=Path, metavar="SCENE")
    args = cli.parse_args()
    updates = []
    for path in args.scenes:
        try:
            old = path.read_bytes()
            new = rewrite(old)
        except (OSError, ValueError, expat.ExpatError) as error:
            cli.exit(1, f"{path}: {error}\n")
        if old != new:
            updates.append((path, new))
    for path, content in updates:
        if args.write:
            path.write_bytes(content)
        print(path)


if __name__ == "__main__":
    main()
