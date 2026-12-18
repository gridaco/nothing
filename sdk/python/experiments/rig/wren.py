"""One local, unbounded, driven morph whose only consumers are ordinary targets."""

import re
from dataclasses import dataclass

from markup import Markup, references


@dataclass(frozen=True)
class Rename:
    declaration: int
    # Source lines identify unnamed owners and targets in this revision only.
    uses: tuple[tuple[int, tuple[int, ...]], ...]
    data: bytes


def rename(data, old, new):
    xml = Markup(data)
    control = xml.morphs.get(old)
    if (control is None or control.find("drive") is None or
            {"min", "max"}.intersection(control.attrib)):
        raise ValueError(f"Expected a private driven morph {old}")
    if not re.fullmatch(r"[A-Za-z0-9_-]+", new):
        raise ValueError("Invalid morph name")
    if new != old and any(n.get("id") == new for n in xml.at):
        raise ValueError(f"Occupied name {new}")

    owners = {}
    xml.set(control, "id", new)
    for node in xml.at:
        if old not in references(node):
            continue
        owner = xml.parents[node]
        if node.tag != "morph-target" or owner.tag != "path":
            raise ValueError(f"Review {node.tag} at line {xml.line(node)} before renaming")
        owners.setdefault(owner, []).append(xml.line(node))
        xml.set(node, "morph", new)
    if not owners:
        raise ValueError(f"No path targets for {old}")
    uses = tuple((xml.line(owner), tuple(lines)) for owner, lines in owners.items())
    return Rename(xml.line(control), uses, xml.result())
