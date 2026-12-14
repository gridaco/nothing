"""Edit UTF-8 XML at the locations found in one immutable scene revision."""

import re
from xml.etree import ElementTree as ET
from xml.parsers import expat
from xml.sax.saxutils import escape


class SourceError(ValueError):
    """The requested edit has no unambiguous source location."""


# Expat validates the tag and resolves namespaces. Only the offsets of its
# quoted values and the end of the tag are missing from the start callback.
_TOKEN = re.compile(rb"""\s([^\s=/>]+)\s*=\s*("[^"]*"|'[^']*')|/?>""")


def _expanded(name):
    return "{" + name if "}" in name else name


def _unsupported(*args):
    raise SourceError("NCF does not permit a DTD or processing instructions")


class Source:
    """A selection tree and a batch of byte-local edits. Never serialize the tree."""

    def __init__(self, text: str):
        self._data = data = text.encode("utf-8")
        self._elements = {}
        self._attributes = {}
        self._changes = {}
        parser = expat.ParserCreate(encoding="utf-8", namespace_separator="}")
        parser.ordered_attributes = True
        tree = ET.TreeBuilder()
        stack = []

        def start(tag, fields):
            attrs = {_expanded(k): v for k, v in zip(fields[::2], fields[1::2])}
            node = tree.start(_expanded(tag), attrs)
            begin = parser.CurrentByteIndex
            spans = []
            for token in _TOKEN.finditer(data, begin):
                name = token[1]
                if name is None:
                    break
                # Namespace declarations are absent from Expat's attribute list.
                if name != b"xmlns" and not name.startswith(b"xmlns:"):
                    spans.append((token.start(2) + 1, token.end(2) - 1))
            if len(spans) != len(attrs):
                raise SourceError(f"Cannot locate attributes of <{tag}> on line {parser.CurrentLineNumber}")
            self._attributes[node] = dict(zip(attrs, spans))
            stack.append((begin, token[0] == b"/>"))

        def end(tag):
            node = tree.end(_expanded(tag))
            begin, empty = stack.pop()
            # For an empty element Expat already points past the entire tag.
            pos = parser.CurrentByteIndex
            self._elements[node] = (begin, pos if empty else data.index(b">", pos) + 1)

        parser.StartElementHandler = start
        parser.EndElementHandler = end
        parser.CharacterDataHandler = tree.data
        parser.StartDoctypeDeclHandler = _unsupported
        parser.ProcessingInstructionHandler = _unsupported
        try:
            parser.Parse(data, True)
        except expat.ExpatError as exc:
            raise SourceError(str(exc)) from exc
        self.root = tree.close()

    def set_attribute(self, node: ET.Element, name: str, value: str):
        """Replace an existing value. Qualify host fields as {namespace}local."""
        try:
            span = self._attributes[node][name]
        except KeyError:
            raise SourceError(f"Cannot locate {name!r} on <{node.tag}> in this revision") from None
        if span in self._changes:
            raise SourceError(f"Duplicate edit to {name!r} on <{node.tag}>")
        if node.get(name) == value:
            return  # Preserve character references even in the selected value.
        quote = chr(self._data[span[0] - 1])
        quoted = escape(value, {
            quote: "&quot;" if quote == '"' else "&apos;",
            "\t": "&#9;", "\r": "&#13;", "\n": "&#10;",
        })
        self._changes[span] = quoted.encode("utf-8")

    def wrap(self, node: ET.Element, opening: str, closing: str):
        """Insert markup on either side of a drawable, keeping its original bytes."""
        if node not in self._elements:
            raise SourceError(f"Cannot locate <{node.tag}> in this revision")
        start, end = self._elements[node]
        if (start, start) in self._changes or (end, end) in self._changes:
            raise SourceError(f"Conflicting wrapper around <{node.tag}>")
        data = self._data
        line = max(data.rfind(b"\n", 0, start), data.rfind(b"\r", 0, start)) + 1
        indent = data[line:start]
        left, right = opening.encode("utf-8"), closing.encode("utf-8")
        if line and not indent.strip():
            newline = b"\r\n" if data[line - 2:line] == b"\r\n" else data[line - 1:line]
            prefix = newline + indent
            left = left.replace(b"\n", prefix) + prefix + b"  "
            right = prefix + right
        else:
            left = left.replace(b"\n", b" ")
        self._changes[start, start] = left
        self._changes[end, end] = right

    def result(self) -> str:
        """Assemble the candidate once, with every location relative to the input."""
        chunks = []
        pos = 0
        for (start, end), replacement in sorted(self._changes.items()):
            if start < pos:
                raise SourceError(f"Overlapping source edits at byte {start}")
            chunks.extend((self._data[pos:start], replacement))
            pos = end
        chunks.append(self._data[pos:])
        return b"".join(chunks).decode("utf-8")
