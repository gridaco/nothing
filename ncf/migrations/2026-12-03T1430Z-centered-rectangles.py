#!/usr/bin/env python3
"""Preserve the implicit corner registration in NCF scenes authored before the centered rectangle decision."""

from scene_migration import run, visit_elements


def rewrite(source):
    pieces = []
    cursor = 0

    def start(parser, name, parent, attributes):
        nonlocal cursor
        if name == "rect" and parent == "shape":
            missing = [axis for axis in ("anchor-u", "anchor-v") if axis not in attributes]
            if missing:
                point = parser.CurrentByteIndex + len(b"<rect")
                pieces.append(source[cursor:point])
                pieces.extend(f' {axis}="0"'.encode("ascii") for axis in missing)
                cursor = point

    visit_elements(source, start)
    return b"".join((*pieces, source[cursor:])) if pieces else source


if __name__ == "__main__":
    run(__doc__, rewrite)
