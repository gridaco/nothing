"""Convert only scenes from the earlier namespaced performance trial."""

from pathlib import Path
import re
import sys
from xml.etree import ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "migrations"))
from scene_migration import run, visit_elements

OLD = "urn:nothing:trial:performance inputs"
TAG = re.compile(rb"""<sequence((?:[^>'"]|'[^']*'|"[^"]*")*)>""")
ATTRIBUTE = re.compile(rb"""\s+([^\s=]+)\s*=\s*(["'])(.*?)\2""", re.DOTALL)


def rewrite(source):
    edits = []

    def start(parser, name, parent, attributes):
        if OLD not in attributes:
            return
        if name != "sequence" or not attributes.get("href", "").lower().endswith(".nothing"):
            raise ValueError(f"line {parser.CurrentLineNumber} requires a .nothing sequence")
        # Expat reports expanded names in source order, excluding namespace
        # declarations. Match that index so other prefixes retain their values.
        tag = TAG.match(source, parser.CurrentByteIndex)
        written = [
            a
            for a in ATTRIBUTE.finditer(source, tag.start(1), tag.end(1))
            if a[1] != b"xmlns" and not a[1].startswith(b"xmlns:")
        ]
        if len(written) != len(attributes):
            raise ValueError(f"line {parser.CurrentLineNumber} has ambiguous attributes")
        old = written[list(attributes).index(OLD)]
        if not old[1].endswith(b":inputs"):
            raise ValueError(f"line {parser.CurrentLineNumber} has ambiguous input attributes")
        edits.append((*old.span(), b""))
        child = b"<performance inputs=" + old[2] + old[3] + old[2] + b"/>"
        if tag[1].endswith(b"/"):
            edits.append((tag.end() - 2, tag.end(), b">" + child + b"</sequence>"))
        else:
            edits.append((tag.end(), tag.end(), child))

    visit_elements(source, start)
    if not edits:
        return source
    pieces = []
    pos = 0
    for start, end, data in edits:
        pieces.extend((source[pos:start], data))
        pos = end
    result = b"".join((*pieces, source[pos:]))
    if any(len(n.findall("performance")) > 1 for n in ET.fromstring(result).iter("sequence")):
        raise ValueError("a sequence already has a performance, review both versions")
    return result


if __name__ == "__main__":
    run(__doc__, rewrite)
