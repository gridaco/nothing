"""Generate the authoring vocabulary and check spellings in current examples."""

import argparse
import csv
import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHARED = ROOT / "spec/vocabulary.tsv"
OUTPUT = ROOT / "docs/vocabulary.md"
PERFORMANCE_ELEMENTS = {"action", "play", "performance", "follow", "aim"}
SHADER_ELEMENTS = {"shader", "param"}
# Host metadata on these has to be namespaced.
STRICT_ELEMENTS = PERFORMANCE_ELEMENTS | SHADER_ELEMENTS
ACTION_TRACK_OWNERS = {"shape", "group", "morph", "mesh", "warp", "ik", "follow", "aim"}
RIG_ELEMENTS = {
    "morph", "morph-target", "drive", "combine", "ik", "skin",
    "spring", "pose", "clip", "input", "warp", "mesh",
    "action", "play", "follow", "aim",
}


def read_inventory(path):
    with path.open() as source:
        return list(csv.DictReader(source, delimiter="\t"))


def code_list(words):
    return ", ".join(f"`{word}`" for word in words.split())


def render(rows):
    lines = [
        "# .nothing vocabulary",
        "",
        "Generated from the [shared inventory](../spec/vocabulary.tsv). "
        "Each row gives the owning element and its local spellings. "
        "For a value such as a color, number, path, or resource reference, "
        "the Meaning column describes the value grammar. "
        "The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.",
        "",
        "A rig element, a group ID or a track on `order` activates the rig vocabulary "
        "in that document. A `performance` on a placement leaves the enclosing "
        "document's profile unchanged. Without rig syntax a bare `order` remains "
        "[host metadata](../spec/README.md#rig-syntax-and-host-attributes).",
        "",
        "The [performance](../spec/performances.md) fields `inputs`, `rate`, "
        "`fade-in`, `fade-out`, `axis` and `action` stay opaque on older owners "
        "even in a rig. On `animate`, `action` becomes a reference only when the "
        "scene declares an action. Namespaced attributes always remain metadata.",
        "",
        "A [shader](../spec/filters.md#shaders) and a `filter` on a camera belong to Level 2 "
        "and are provisional. The control's `name` stays opaque on every other element.",
        "",
        "Spatial trial rows list candidate spellings accepted by the runnable perspective subset. "
        "[Scene camera RFC](../rfcs/spatial-cameras.md) · "
        "[Focus trial](../conformance/README.md#perspective-focus-pull)",
        "",
        "A Level 1 brush stretches opaque artwork to fit each trimmed piece. "
        "Level 2 adds tonal artwork, width profiles, protected ends, closing loops, "
        "progressive reveal and scattered copies. "
        "[Brush strokes](../spec/brush-strokes.md) · "
        "[Progressive reveal](../spec/brush-strokes.md#progressive-reveal) · "
        "[Scattered copies](../spec/brush-strokes.md#scattered-copies)",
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
    for path in sorted((ROOT / "conformance/performances").rglob("*.nothing")):
        yield path, path.read_bytes(), set()


def snippets():
    guide = ROOT / "llms.txt"
    for path in [guide, *sorted((ROOT / "spec").glob("*.md"))]:
        text = path.read_text()
        for block in re.findall(r"^```xml\n(.*?)^```", text, re.M | re.S):
            yield path, block, set()


def uses_rig(root):
    return any(node.tag in RIG_ELEMENTS
               or (node.tag == "group" and "id" in node.attrib)
               or (node.tag == "animate" and node.get("attributeName") == "order")
               for node in root.iter())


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
    # Prior scenes, including existing rigs, could already use these names
    # as labels. A performance on a placement does not turn on rig syntax.
    scoped = core_names - {
        name for owner, name in attributes
        if owner not in STRICT_ELEMENTS and (owner, name) != ("animate", "action")
    }
    rig_names = core_names - scoped - {
        name for owner, name in attributes
        if owner not in RIG_ELEMENTS and name != "order"
    }
    for path, xml, host_names in documents:
        host_names = host_names | extra_host_names
        root = ET.fromstring(xml)
        if path.suffix == ".nothing" and root.tag != "scene":
            raise SystemExit(f"{path}: expected a scene root")
        opaque = set() if uses_rig(root) else rig_names
        actions = root.tag == "scene" and root.find("action") is not None

        def host_field(owner, name):
            if owner in STRICT_ELEMENTS:
                return name in host_names and name.startswith("{")
            if name in scoped:
                return not (actions and owner == "animate" and name == "action")
            return name in opaque or (name in host_names and name not in core_names)

        for node in root.iter():
            if node.tag not in parents:
                raise SystemExit(f"{path}: unlisted element {node.tag}")
            for name, value in node.attrib.items():
                if host_field(node.tag, name):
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
                            or node.tag in {"skin", "drive", "combine", "spring", "pose", "clip", "input",
                                            "action", "play", "performance", "animate", "key"}
                            or (node.tag == "morph" and name != "weight")
                            or (node.tag in {"ik", "follow", "aim"} and name != "mix")
                            or node.tag == "shader" or (node.tag == "param" and name != "value")
                            or (actions and "action" in child.attrib and node.tag not in ACTION_TRACK_OWNERS)
                            or node.tag == "morph-target"):
                        raise SystemExit(f"{path}: unlisted animation target {node.tag}.{name}")
                    continue
                if node.tag not in parents.get(child.tag, ()):
                    raise SystemExit(f"{path}: unlisted child {child.tag} of {node.tag}")
                if child.tag == "morph-target":
                    for name, value in child.attrib.items():
                        if name in {"morph", "at"} or host_field(child.tag, name):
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
    host_names = host_spellings(args.host_attributes) if args.host_attributes else set()
    if args.scenes:
        check_spellings(shared, ((p, p.read_bytes(), set()) for p in args.scenes), host_names)
        return
    check_spellings(shared, examples(), host_names)
    check_spellings(shared, snippets(), host_names)
    table = render(shared)
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text() != table:
            raise SystemExit("Stale vocabulary. Run python3 ncf/tools/vocabulary.py")
    else:
        OUTPUT.write_text(table)


if __name__ == "__main__":
    main()
