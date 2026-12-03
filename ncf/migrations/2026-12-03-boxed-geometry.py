#!/usr/bin/env python3
"""Rename boxed coordinates in pre-2026-12-03 NCF sources."""

import re

from scene_migration import run, visit_elements


COORDINATES = {
    "rect": {"x": "offset-x", "y": "offset-y"},
    "circle": {"cx": "offset-x", "cy": "offset-y"},
    "ellipse": {"cx": "offset-x", "cy": "offset-y"},
}
NEW_NAMES = {"anchor-u", "anchor-v", "offset-x", "offset-y"}
TAG = re.compile(rb"<[^\s/>]+((?:[^>'\"]|'[^']*'|\"[^\"]*\")*)>")
ATTRIBUTE = re.compile(rb"""([^\s=]+)\s*=\s*(["'])(.*?)\2""", re.DOTALL)


def rewrite(source):
    edits = []

    def start(parser, name, parent, attributes):
        owner = COORDINATES.get(parent, {})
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

    visit_elements(source, start)
    if not edits:
        return source
    pieces = []
    previous_end = 0
    for start, end, replacement in edits:
        pieces.extend((source[previous_end:start], replacement))
        previous_end = end
    return b"".join((*pieces, source[previous_end:]))


if __name__ == "__main__":
    run(__doc__, rewrite)
