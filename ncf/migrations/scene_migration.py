"""Visit NCF source elements and apply byte-preserving migrations."""

import argparse
from pathlib import Path
from xml.parsers import expat


def visit_elements(source, visit):
    """Call visit(parser, name, parent, attributes) outside foreign subtrees."""
    parser = expat.ParserCreate(encoding="UTF-8", namespace_separator=" ")
    owners = []

    def start(name, attributes):
        if not owners and name != "scene":
            raise ValueError("expected an unqualified NCF <scene> root")
        parent = owners[-1] if owners else None
        if " " in name or (owners and parent is None):
            owners.append(None)
            return
        visit(parser, name, parent, attributes)
        owners.append(name)

    def reject_doctype(*_):
        raise ValueError("DOCTYPE is outside the NCF source grammar")

    parser.StartElementHandler = start
    parser.EndElementHandler = lambda _: owners.pop()
    parser.StartDoctypeDeclHandler = reject_doctype
    parser.Parse(source, True)


def run(description, rewrite):
    cli = argparse.ArgumentParser(description=description)
    cli.add_argument("--write", action="store_true", help="apply the changes")
    cli.add_argument("scenes", nargs="+", type=Path, metavar="SCENE")
    args = cli.parse_args()
    updates = []
    for path in args.scenes:
        try:
            old = path.read_bytes()
            # Expat also detects UTF-16. Our source edits index UTF-8 bytes.
            if b"\0" in old:
                raise ValueError("expected UTF-8 XML")
            new = rewrite(old)
        except (OSError, ValueError, expat.ExpatError) as error:
            cli.exit(1, f"{path}: {error}\n")
        if old != new:
            updates.append((path, new))
    for path, content in updates:
        if args.write:
            path.write_bytes(content)
        print(path)
