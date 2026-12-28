"""Check the domain register, combined inventory and foundation cases. Python 3.11+."""

import argparse
import re
import sys
from collections import Counter
from datetime import date
from pathlib import Path

# Keep the review tooling out of the installed SDK.
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "sdk/parity"))
from review_table import table


LEDGER = Path(__file__).with_name("domain-ledger.md")
PRODUCTION = LEDGER.parent.parent / "research/video-editor/ledger.md"
INDEX = LEDGER.with_name("inventory.md")
CASES = LEDGER.parent.parent / "archetype-index.md"
COVERAGE = LEDGER.parent.parent / "ring-0.md"
PRIMITIVES = LEDGER.parent.parent / "ring-1.md"
FOUNDATION = (
    "| Inventory heading | Change that distinguishes two plausible results | "
    "Ring 0 | Ring 1 | Route | Derivation or missing condition |"
)
REGISTER = "| Term | Promise | Operation | Owner | Evidence | Decision |"
INVENTORY = "| Term | Production meaning | SDK check | Likely owner | Evidence | Decision |"
OWNERS = {
    "Project",
    "Library",
    "Producer",
    "SDK",
    "Format",
    "Evaluator",
    "Host",
    "Open",
}
STATES = {"Investigate", "Trial", "Local", "Redirect", "Adopt", "Retire"}


def check_evidence(cell, term):
    if cell == "None":
        return cell
    link = re.fullmatch(r"\[(Shown|Partial)\]\(([^#:\s]+\.md)#([\w-]+)\)", cell)
    if not link:
        raise ValueError(
            f"{term} needs None or a Shown/Partial link to a local section"
        )
    status, name, section = link.groups()
    path = (LEDGER.parent / name).resolve()
    runtime = LEDGER.resolve().parents[2]
    if (
        Path(name).is_absolute()
        or not (path.is_relative_to(runtime) or path.is_relative_to(runtime.parent / "sdk"))
        or not path.is_file()
    ):
        raise ValueError(f"{term} has missing or out-of-scope evidence {name}")
    # Evidence uses unique, plain Markdown headings with GitHub-style anchors.
    headings = re.findall(
        r"^#{1,6} (.+)$", path.read_text(encoding="utf-8"), re.MULTILINE
    )
    anchors = [re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings]
    if anchors.count(section) != 1:
        raise ValueError(f"{term} needs a unique evidence heading at {name}#{section}")
    return status


def decisions(text):
    current = {}
    for part in text.split("\n### ")[1:]:
        key, _, body = part.partition("\n")
        if not re.fullmatch(r"D[0-9]{2,}", key) or key in current:
            raise ValueError(f"invalid or duplicate decision {key}")
        previous = date.min
        for line in body.splitlines():
            if not re.match(r"^\*\*\d", line):
                continue
            record = re.match(r"^\*\*(\d{4}-\d{2}-\d{2}) · (\w+) · [^*]+\.\*\*", line)
            if not record:
                raise ValueError(f"malformed decision record in {key}")
            stamp, state = record.groups()
            day = date.fromisoformat(stamp)
            if day < previous or state not in STATES:
                raise ValueError(f"invalid decision sequence in {key}")
            previous = day
            current[key] = state
        if key not in current:
            raise ValueError(f"no dated record for {key}")
    return current


def check(text):
    operations = table(
        text, "| Operation | What goes in and what must come out | Nearby distinction |"
    )
    allowed = {row[0] for row in operations}
    if len(allowed) != len(operations):
        raise ValueError("duplicate operation")
    records = decisions(text.partition("\n## Decisions by ID\n")[2])
    names = set()
    linked = set()
    counts = Counter()
    rows = table(text, REGISTER)
    for term, _, operation, owner, evidence, decision in rows:
        for name in term.split("/"):
            alias = " ".join(name.casefold().split())
            if not alias or alias in names:
                raise ValueError(f"empty or duplicate term {name!r}")
            names.add(alias)
        if operation not in allowed | {"Unclassified"} or owner not in OWNERS:
            raise ValueError(f"unknown operation or owner for {term}")
        counts[check_evidence(evidence, term)] += 1
        if decision == "—":
            continue
        link = re.fullmatch(r"\[(D[0-9]+) (\w+)\]\(#(d[0-9]+)\)", decision)
        if not link or link[1].lower() != link[3] or records.get(link[1]) != link[2]:
            raise ValueError(f"missing or stale decision for {term}")
        linked.add(link[1])
    if records.keys() - linked:
        raise ValueError(f"unreferenced decisions {sorted(records.keys() - linked)}")
    return (
        f"{len(rows)} terms, {len(records)} decisions, {counts['Shown']} shown, "
        f"{counts['Partial']} partial, {counts['None']} without evidence"
    )


def inventory(register, production):
    """Join primary terms only. Retain each source's distinct claim and links."""
    sdk = {row[0].split(" / ")[0].casefold(): row for row in table(register, REGISTER)}
    techniques = {}
    header = "| Term | Meaning on a production | Picture or sound check | Delivery route and evidence |"
    for part in production.split("\n## ")[1:]:
        title = part.splitlines()[0]
        anchor = re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
        for name, meaning, _, _ in table(part, header):
            primary = re.match(r"\*\*(.+?)\*\*", name)
            if not primary or primary[1].casefold() in techniques:
                raise ValueError(f"missing or repeated production term {name}")
            techniques[primary[1].casefold()] = (
                name.replace("**", ""),
                f"[{meaning}](../research/video-editor/ledger.md#{anchor})",
            )
    if not techniques:
        raise ValueError("no production terms")
    subjects = sdk.keys() | techniques.keys()
    result = [
        "# Production and SDK inventory",
        "",
        (
            f"{len(techniques)} [production rows](../research/video-editor/ledger.md) and "
            f"{len(sdk)} [SDK rows](domain-ledger.md#register) share "
            f"{len(sdk.keys() & techniques.keys())} primary names, giving **{len(subjects)} headings**."
        ),
        "",
        "Read across a row to compare the production meaning with the specific SDK check.",
        "Grouped terms stay together. Follow the production link for its original test.",
        "The owner, evidence and decision apply only to the SDK check. A dash means",
        "no entry in that column. None means a check has no recorded demonstration.",
        "A demonstrated outcome may use an external tool or an experiment.",
        "",
        "[Promotion doctrine](domains.md) · [First five candidates](promotion-01.md) · [Independent architecture record](../archetypes.md)",
        "",
        "Edit the source ledgers. Regenerate this index from `runtime/` with",
        "`python3 wg/sdk-harness/check_ledger.py --write-index`.",
        "",
        INVENTORY,
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for key in sorted(subjects):
        name, meaning = techniques.get(key, ("", "—"))
        term, promise, _, owner, evidence, decision = sdk.get(key, ["—"] * 6)
        decision = decision.replace("](#", "](domain-ledger.md#")
        result.append(
            f"| {name or term} | {meaning} | {promise} | {owner} | {evidence} | {decision} |"
        )
    return "\n".join(result) + "\n"


def contracts(document, pattern):
    names = re.findall(rf"^## ({pattern})$", document, re.MULTILINE)
    if not names or len(names) != len(set(names)):
        raise ValueError(f"missing or repeated contract headings for {pattern}")
    return set(names)


def references(term, cell, allowed):
    ids = cell.split(", ")
    if ids != sorted(set(ids)) or not set(ids) <= allowed:
        raise ValueError(f"{term}: unknown, repeated or unordered references {cell}")
    return set(ids)


def check_foundation(index, cases, coverage, primitives):
    """Each heading gets one comparison, including work outside the SDK."""
    rows = table(index, INVENTORY)
    expected = Counter(row[0] for row in rows)
    # Ring 0 repeats the comparison without the original five trials.
    # Cuts and chapters shared one trial. Later decisions do not change this cohort.
    excluded = {
        "Hard cut (straight cut)", "Chapter marker", "Find uses / source usage",
        "Animate on twos (shoot on twos, animation on twos)", "Stagger",
        "Bake a drawing sequence",
    }
    if excluded - expected.keys():
        raise ValueError("review the original six Ring 0 exclusions after a rename")

    rules = contracts(coverage, r"R0\.\d+")
    operations = contracts(primitives, r"P\d+")
    access = table(primitives, "| Operation | Python | Saved meaning | Native access | Host authority |")
    mapped = [name.partition("]")[0].removeprefix("[") for name, *_ in access]
    if len(mapped) != len(operations) or set(mapped) != operations:
        raise ValueError("Ring 1 access map and operation headings disagree")
    seen = Counter()
    retained_rules = set()
    retained_operations = set()
    routes = Counter()
    groups = {}
    for section in cases.split("\n## ")[1:]:
        title = section.splitlines()[0]
        if title in groups:
            raise ValueError(f"duplicate foundation group: {title}")
        comparisons = table(section, FOUNDATION)
        group_rules = set()
        remaining = 0
        for name, change, ring0, ring1, route, reason in comparisons:
            if route not in {"Direct", "Compose", "External", "Open"}:
                raise ValueError(f"{name}: unknown foundation route {route}")
            if change == "—" or reason == "—" or change == reason:
                raise ValueError(f"{name}: supply both a comparison and a derivation or limit")
            related = references(name, ring0, rules)
            used = set() if ring1 == "—" else references(name, ring1, operations)
            if route == "Direct" and not used:
                raise ValueError(f"{name}: a direct route requires a Ring 1 operation")
            group_rules.update(related)
            seen[name] += 1
            routes[route] += 1
            if name not in excluded:
                remaining += 1
                retained_rules.update(related)
                retained_operations.update(used)
        groups[title] = (", ".join(sorted(group_rules)), len(comparisons), remaining)
    if expected != seen:
        raise ValueError(
            f"review archetype-index.md: missing {sorted((expected - seen).elements())}, "
            f"extra or repeated {sorted((seen - expected).elements())}"
        )

    missing = (rules - retained_rules) | (operations - retained_operations)
    if missing:
        raise ValueError(f"review contracts without cases outside the first trials: {sorted(missing)}")
    summary = table(coverage, "| Case group | Rules to check | All | Remaining |")
    total = summary.pop()
    count = len(groups)
    for group, listed, all_cases, remaining in summary:
        title = group.removeprefix("[").partition("]")[0]
        if groups.pop(title, None) != (listed, int(all_cases), int(remaining)):
            raise ValueError(f"review ring-0.md rules, counts or grouping for {title}")
    if groups:
        raise ValueError(f"missing Ring 0 groups: {sorted(groups)}")
    retained = len(rows) - len(excluded)
    if total != ["**Total**", f"**{count} groups**", f"**{len(rows)}**", f"**{retained}**"]:
        raise ValueError("review totals in ring-0.md")
    return (
        f"{len(rows)} foundation cases in {count} groups, {retained} after exclusions\n"
        f"{len(rules)} invariants, {len(operations)} capabilities. "
        + ", ".join(f"{n} {route.lower()}" for route, n in sorted(routes.items()))
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--write-index", action="store_true", help="refresh inventory.md"
    )
    options = parser.parse_args()
    register = LEDGER.read_text(encoding="utf-8")
    summary = check(register)
    expected = inventory(register, PRODUCTION.read_text(encoding="utf-8"))
    if options.write_index:
        INDEX.write_text(expected, encoding="utf-8")
    elif not INDEX.exists() or INDEX.read_text(encoding="utf-8") != expected:
        raise ValueError("stale inventory.md, run check_ledger.py --write-index")
    print(summary)
    print(
        check_foundation(
            expected,
            CASES.read_text(encoding="utf-8"),
            COVERAGE.read_text(encoding="utf-8"),
            PRIMITIVES.read_text(encoding="utf-8"),
        )
    )


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        sys.exit(str(error))
