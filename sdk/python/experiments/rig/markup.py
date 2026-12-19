"""One private, disposable index into a validated UTF-8 scene. No disk access."""

import re
from xml.etree import ElementTree as ET
from xml.parsers import expat


class Markup:
    def __init__(self, data):
        self.data = data
        self.pending = {}
        locations = []
        parser = expat.ParserCreate("utf-8")

        def reject(*_):
            raise ValueError("Unexpected XML instruction or DTD")

        def start(*_):
            locations.append((parser.CurrentByteIndex, parser.CurrentLineNumber))

        parser.StartElementHandler = start
        parser.StartDoctypeDeclHandler = parser.ProcessingInstructionHandler = reject
        parser.Parse(data, True)
        self.root = ET.fromstring(data)
        self.at = dict(zip(self.root.iter(), locations, strict=True))
        self.parents = {child: owner for owner in self.at for child in owner}
        self.morphs = {m.attrib["id"]: m for m in self.root.iter("morph")}
        if len(self.morphs) != len(list(self.root.iter("morph"))):
            raise ValueError("Duplicate morph declaration")

    def line(self, node):
        return self.at[node][1]

    def _put(self, start, end, replacement):
        if (start, end) in self.pending:
            raise ValueError(f"Conflicting edits at byte {start}")
        self.pending[start, end] = replacement

    def _span(self, node, key):
        pos, line = self.at[node]
        # Consume quoted values whole, including > or fake attributes in notes.
        pos = re.compile(rb"<[^\s/>]+").match(self.data, pos).end()
        while match := _FIELD.match(self.data, pos):
            if match[1] == key.encode():
                return match.span(3)
            pos = match.end()
        raise ValueError(f"Line {line} has no {key}")

    def set(self, node, key, value):
        """Only unqualified attributes and ASCII ids or numbers in this trial."""
        if node.attrib[key] == value:
            return
        if not re.fullmatch(r"[-+., a-zA-Z0-9_]+", value):
            raise ValueError(f"Unsupported value for {key}")
        self._put(*self._span(node, key), value.encode())

    def move_number(self, node, key, index, value):
        # XML attribute normalization loses tabs and CRLF. Work on the actual
        # token. Refuse entities here rather than guess their byte boundaries.
        start, end = self._span(node, key)
        raw = self.data[start:end]
        if b"&" in raw or not re.fullmatch(r"[-+.eE0-9]+", str(value)):
            raise ValueError(f"Expected literal numbers on line {self.line(node)}")
        token = list(re.finditer(rb"\S+", raw))[index]
        self._put(start + token.start(), start + token.end(), str(value).encode())

    def insert_before(self, node, lines):
        pos, _ = self.at[node]
        # Keep an immediately preceding block of artist comments with its
        # following sibling. NCF itself gives comments no ownership semantics.
        previous = self.data[:pos].rstrip()
        while previous.endswith(b"-->"):
            pos = previous.rindex(b"<!--")
            previous = previous[:pos].rstrip()
        row = self.data.rfind(b"\n", 0, pos) + 1
        indent = self.data[row:pos]
        newline = b"\r\n" if self.data[:row].endswith(b"\r\n") else b"\n"
        separator = b"" if indent.strip() else newline + indent
        self._put(pos, pos, b"".join(line.encode() + separator for line in lines))

    def result(self):
        parts = []
        pos = 0
        for (begin, end), value in sorted(self.pending.items()):
            if begin < pos:
                raise ValueError(f"Overlapping changes at byte {begin}")
            parts.extend((self.data[pos:begin], value))
            pos = end
        return b"".join([*parts, self.data[pos:]])


_FIELD = re.compile(rb"""\s+([^\s=/>]+)\s*=\s*(['"])(.*?)\2""", re.S)


def references(node):
    """Only the NCF weight edges. Never match text, comments or namespaced fields."""
    if node.tag in ("morph-target", "drive", "input", "pose"):
        return [node.get("morph")] if "morph" in node.attrib else []
    if node.tag in ("combine", "spring"):
        return node.get("morphs", "").split()
    return []
