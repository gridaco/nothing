"""Generate the authoring vocabulary and check spellings in current examples."""

import argparse
import csv
import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHARED = ROOT / "spec/vocabulary.tsv"
RIG_DRAFT = ROOT / "spec/rig-draft-vocabulary.tsv"
PAINTED_DRAFT = ROOT / "tools/ncf-preview/src/draft-vocabulary.tsv"
OUTPUT = ROOT / "docs/vocabulary.md"


def read_inventory(path):
    with path.open() as source:
        return list(csv.DictReader(source, delimiter="\t"))


def code_list(words):
    return ", ".join(f"`{word}`" for word in words.split())


def render(rows):
    lines = [
        "# .nothing draft vocabulary",
        "",
        "Generated from the [shared inventory](../spec/vocabulary.tsv), "
        "[general rig drafts](../spec/rig-draft-vocabulary.tsv) and "
        "[painted rig drafts](../tools/ncf-preview/src/draft-vocabulary.tsv). "
        "Each row gives the owning element and its local spellings. "
        "For a value such as a color, number, path, or resource reference, "
        "the Meaning column describes the value grammar. "
        "The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.",
        "",
        "Rows marked Draft describe [character and rig proposals](../spec/README.md) outside "
        "Level 1 and Level 2. The standalone preview reads both sets of drafts. "
        "The general [spring](../spec/springs.md) rows describe bone chains. "
        "[Physics](../spec/physics.md) also allows a spring with morph outputs "
        "and input children.",
        "",
        "Spatial trial rows list candidate spellings accepted by the runnable perspective subset. "
        "[Scene camera RFC](../rfcs/spatial-cameras.md) · "
        "[Focus trial](../conformance/README.md#perspective-focus-pull)",
        "",
        "Brush rows that begin Level 2 add to Level 1. The other brush rows are Level 1. "
        "[Brush strokes](../spec/brush-strokes.md) · [Level 2](../spec/README.md#level-2)",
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


def examples():
    for path in sorted((ROOT / "examples").rglob("*.nothing")):
        host_file = path.with_name("attributes.txt")
        yield path, path.read_bytes(), host_spellings(host_file) if host_file.is_file() else set()
    for path in sorted((ROOT / "conformance").glob("*.nothing")):
        yield path, path.read_bytes(), set()


def snippets(*, draft):
    """The spec marks whole chapters as Draft. The compact guide marks sections."""
    guide = ROOT / "llms.txt"
    for path in [guide, *sorted((ROOT / "spec").glob("*.md"))]:
        text = path.read_text()
        sections = re.split(r"(?=^## )", text, flags=re.M) if path == guide else [text]
        for section in sections:
            if section.partition("\n\n")[2].startswith("**Draft.**") != draft:
                continue
            for block in re.findall(r"^```xml\n(.*?)^```", section, re.M | re.S):
                yield path, block, set()


def host_spellings(path):
    return {line.strip() for line in path.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")}


def check_spellings(rows, documents, extra_host_names):
    parents = {}
    for r in rows:
        if r["kind"] == "element":
            parents.setdefault(r["name"], []).extend(r["owner"].split())
    attributes = {
        (owner, name): row["values"].split()
        for row in rows if row["kind"] == "attribute"
        for owner in row["owner"].split() for name in row["name"].split()
    }
    target_names = set(attributes) | {
        (owner, name) for row in rows if row["kind"] == "property"
        for owner in row["owner"].split() for name in row["name"].split()
    }
    core_names = {name for _, name in attributes}
    for path, xml, host_names in documents:
        host_names = host_names | extra_host_names
        root = ET.fromstring(xml)
        if path.suffix == ".nothing" and root.tag != "scene":
            raise SystemExit(f"{path}: expected a scene root")
        for node in root.iter():
            if node.tag not in parents:
                raise SystemExit(f"{path}: unlisted element {node.tag}")
            for name, value in node.attrib.items():
                if name in host_names and name not in core_names:
                    continue
                if node.tag == "morph-target" and name not in {"morph", "at"}:
                    continue  # a property of the parent, checked with the parent below
                allowed = attributes.get((node.tag, name))
                if allowed is None or (allowed and value not in allowed):
                    raise SystemExit(f"{path}: unlisted spelling {node.tag}.{name}={value!r}")
            for child in node:
                if child.tag == "animate":
                    name = child.get("attributeName")
                    if ((node.tag, name) not in target_names
                            or (node.tag == "scene" and name not in {"background", "camera"})
                            or (node.tag == "camera" and name in {"id", "projection"})
                            or (node.tag in {"group", "mesh"} and name == "id")
                            or (node.tag == "mesh" and name in {"triangles", "href"})
                            or (node.tag == "warp" and name != "points")
                            or node.tag in {"skin", "drive", "combine", "spring", "pose", "clip", "input"}
                            or (node.tag == "morph" and name != "weight")
                            or (node.tag == "ik" and name != "mix")
                            or node.tag == "morph-target"):
                        raise SystemExit(f"{path}: unlisted animation target {node.tag}.{name}")
                    continue
                if node.tag not in parents.get(child.tag, ()):
                    raise SystemExit(f"{path}: unlisted child {child.tag} of {node.tag}")
                if child.tag == "morph-target":
                    for name, value in child.attrib.items():
                        if name in {"morph", "at"} or (name in host_names and name not in core_names):
                            continue
                        if attributes.get((node.tag, name)) != []:
                            raise SystemExit(f"{path}: unlisted morph target property {node.tag}.{name}={value!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="check without writing")
    parser.add_argument("--host-attributes", type=Path, metavar="FILE",
                        help="additional attribute spellings, one XML expanded name per line")
    parser.add_argument("scenes", type=Path, nargs="*", help="lint these scenes without writing")
    args = parser.parse_args()
    shared = read_inventory(SHARED)
    preview = shared + read_inventory(RIG_DRAFT) + read_inventory(PAINTED_DRAFT)
    host_names = host_spellings(args.host_attributes) if args.host_attributes else set()
    if args.scenes:
        check_spellings(preview, ((p, p.read_bytes(), set()) for p in args.scenes), host_names)
        return
    check_spellings(shared, examples(), host_names)
    check_spellings(shared, snippets(draft=False), host_names)
    check_spellings(preview, snippets(draft=True), host_names)
    table = render(preview)
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text() != table:
            raise SystemExit("Stale vocabulary. Run python3 ncf/tools/vocabulary.py")
    else:
        OUTPUT.write_text(table)


if __name__ == "__main__":
    main()
