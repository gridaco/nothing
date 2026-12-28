"""Copy a UTF-8 scene, updating only the two private extension declarations."""

import argparse
import ast
from pathlib import Path
import re
import subprocess
from xml.etree import ElementTree
from xml.parsers import expat


# Read the exact names from the archived writers as data. No compatibility
# aliases in the format, and no executing Python from an older checkout.
REVISION = "81334ab59baf9a8e88e0573a88c667585d92afee"


def archived(path):
    return subprocess.check_output(
        ["git", "show", f"{REVISION}:{path}"], cwd=Path(__file__).resolve().parent
    )


def namespaces():
    scene = ElementTree.fromstring(archived("runtime/examples/aperture/studio/main.nothing"))
    studio = scene.find("{*}studio").tag[1:-len("}studio")]
    source = ast.parse(archived("sdk/python/experiments/attachment/_attachment.py"))
    mesh = next(
        ast.literal_eval(node.value)
        for node in source.body
        if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name)
        and node.targets[0].id == "NS"
    )
    return {
        studio: "https://nothing.graphics/ns/spatial-trial",
        mesh: "urn:nothing:mesh-point:1",
    }


# Expat supplies the byte offset of each real start tag and its decoded
# declarations. Walk quoted attributes just on that tag to retain the author's
# prefixes, comments, character references, line endings and source layout.
ATTRIBUTE = re.compile(rb"""\s+([^\s=/>]+)\s*=\s*(["'])(.*?)\2""", re.DOTALL)


def migrate(data, replacements):
    data.decode("utf-8")
    parser = expat.ParserCreate(encoding="UTF-8", namespace_separator=" ")
    declarations = {}
    edits = []

    def reject_doctype(*_):
        raise ValueError("Scene extensions do not support a document type")

    def declaration(prefix, uri):
        if uri in replacements:
            name = "xmlns:" + prefix if prefix else "xmlns"
            declarations[name.encode()] = replacements[uri].encode()

    def element(_, attrs):
        if not declarations:
            return
        pos = parser.CurrentByteIndex
        while data[pos] not in b" \r\n\t":
            pos += 1
        while declarations:
            match = ATTRIBUTE.match(data, pos)
            if not match:
                raise ValueError("Could not locate namespace declaration")
            name = match[1]
            if name in declarations:
                edits.append((*match.span(3), declarations.pop(name)))
            pos = match.end()

    parser.StartDoctypeDeclHandler = reject_doctype
    parser.StartNamespaceDeclHandler = declaration
    parser.StartElementHandler = element
    parser.Parse(data, True)
    if not edits:
        raise ValueError("No previous studio or mesh-point declaration found")
    result = bytearray(data)
    for start, end, uri in reversed(edits):
        result[start:end] = uri
    # Reject collisions with attributes already in the new namespace.
    expat.ParserCreate(namespace_separator=" ").Parse(result, True)
    return bytes(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path, help="new .nothing file")
    args = parser.parse_args()
    try:
        replacements = namespaces()
    except subprocess.CalledProcessError:
        parser.error(f"Migration needs the archived sources. Run git fetch origin {REVISION}")
    try:
        data = migrate(args.source.read_bytes(), replacements)
        with args.destination.open("xb") as output:
            output.write(data)
    except (OSError, ValueError, expat.ExpatError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
