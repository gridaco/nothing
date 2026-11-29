"""Generate the authoring vocabulary and check spellings in current examples."""

import argparse
import csv
import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "spec/vocabulary.tsv"
OUTPUT = ROOT / "docs/vocabulary.md"


def code_list(words):
    return ", ".join(f"`{word}`" for word in words.split())


def render(rows):
    lines = [
        "# .n0a Level 1 draft vocabulary",
        "",
        "Generated from the [keyword inventory](../spec/vocabulary.tsv). "
        "Each row gives the owning element and its local spellings. "
        "For a value such as a color, number, path, or resource reference, "
        "the Meaning column describes the value grammar. "
        "The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.",
    ]
    for kind, heading in [("element", "Elements"), ("attribute", "Attributes"),
                          ("property", "Animation targets with no XML attribute")]:
        lines.extend(["", f"## {heading}", "", "| Owner | Spelling | Named values | Meaning |",
                      "| --- | --- | --- | --- |"])
        for row in rows:
            if row["kind"] == kind:
                owner = row["owner"]
                if owner not in {"document", "property owner"}:
                    owner = code_list(owner)
                lines.append(f"| {owner} | {code_list(row['name'])} | "
                             f"{code_list(row['values'])} | {row['meaning']} |")
    return "\n".join(lines) + "\n"


def check_examples(rows):
    parents = {r["name"]: r["owner"].split() for r in rows if r["kind"] == "element"}
    attributes = {
        (owner, name): row["values"].split()
        for row in rows if row["kind"] == "attribute"
        for owner in row["owner"].split() for name in row["name"].split()
    }
    target_names = set(attributes) | {
        (owner, name) for row in rows if row["kind"] == "property"
        for owner in row["owner"].split() for name in row["name"].split()
    }
    documents = []
    for name in ("canonical-draft.n0a", "graphic.n0a", "composition-card.n0a", "card-picture.n0a"):
        path = ROOT / "examples" / name
        documents.append((path, path.read_text()))
    for path in sorted((ROOT / "conformance").glob("*.n0a")):
        documents.append((path, path.read_text()))
    for path in [ROOT / "llms.txt", *sorted((ROOT / "spec").glob("*.md"))]:
        documents.extend((path, block) for block in
                         re.findall(r"^```xml\n(.*?)^```", path.read_text(), re.M | re.S))
    for path, xml in documents:
        for node in ET.fromstring(xml).iter():
            if node.tag not in parents:
                raise SystemExit(f"{path}: unlisted element {node.tag}")
            for name, value in node.attrib.items():
                allowed = attributes.get((node.tag, name))
                if allowed is None or (allowed and value not in allowed):
                    raise SystemExit(f"{path}: unlisted spelling {node.tag}.{name}={value!r}")
            for child in node:
                if child.tag == "animate":
                    name = child.get("attributeName")
                    if (node.tag, name) not in target_names:
                        raise SystemExit(f"{path}: unlisted animation target {node.tag}.{name}")
                elif node.tag not in parents.get(child.tag, ()):
                    raise SystemExit(f"{path}: unlisted child {child.tag} of {node.tag}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="check without writing")
    args = parser.parse_args()
    with SOURCE.open() as source:
        rows = list(csv.DictReader(source, delimiter="\t"))
    check_examples(rows)
    table = render(rows)
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text() != table:
            raise SystemExit("Stale vocabulary. Run python3 n0-format/tools/vocabulary.py")
    else:
        OUTPUT.write_text(table)


if __name__ == "__main__":
    main()
