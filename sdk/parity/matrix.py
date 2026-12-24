"""Check the SDK capability contract against public output and the NCF model."""

import argparse
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

# Isolated Python omits the script directory. Load only the checkout's audit helpers.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python/parity"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from report import REPORT, examples, level, observations, read_model, report, rules
from review_table import table


HERE = Path(__file__).resolve().parent
CONTRACT = HERE / "capabilities.md"
FAMILIES = "| Family | NCF elements | Python | TypeScript | Native reader | Evaluation, picture or mix | Transport |"
TYPESCRIPT = "| Element | Children | Fields | Choices | Tracks |"
TOTALS = "| Profile | Elements | Children | Fields | Choices | Tracks | Morph targets | Total |"
KINDS = ("element", "child", "field", "choice", "track", "morph")


def compare(label, expected, actual):
    missing = sorted(set(expected) - set(actual))
    extra = sorted(set(actual) - set(expected))
    if missing or extra:
        raise ValueError(f"{label}: missing {missing}, unexpected {extra}")


def typescript_profile(text):
    """Expand the independently reviewed subset. Never infer scope from examples."""
    profile = set()
    for owner, *columns in table(text, TYPESCRIPT):
        entries = [("element", owner)]
        for kind, cell in zip(("child", "field", "choice", "track"), columns, strict=True):
            if cell != "-":
                join = "/" if kind == "child" else "."
                entries.extend((kind, owner + join + name) for name in cell.split())
        for key in entries:
            if key in profile:
                raise ValueError(f"Duplicate TypeScript entry {key}")
            profile.add(key)
    return profile


def families(text, model, typescript):
    assignment = {}
    shared = {name for kind, name in typescript if kind == "element"}
    for family, owners, python, ts, *_ in table(text, FAMILIES):
        names = owners.split()
        if python == "Outside":
            raise ValueError(f"Python must cover all NCF families, including {family}")
        if (ts == "Outside") != shared.isdisjoint(names):
            raise ValueError(f"Review TypeScript scope for {family}")
        for owner in names:
            if owner in assignment:
                raise ValueError(f"Multiple families for {owner}")
            assignment[owner] = family
    compare("NCF element families", model, assignment)
    return assignment


def counts(keys):
    by_kind = Counter(kind for kind, _ in keys)
    return [by_kind[k] for k in KINDS] + [len(keys)]


def witnesses(model, files):
    found = defaultdict(list)
    for name, data in sorted(files.items()):
        for key in observations(model, {name: data}):
            found[key].append(name)
    return found


def typescript_files():
    result = subprocess.check_output(["node", HERE.parent / "js/test/profile.ts"])
    return {name: data.encode() for name, data in json.loads(result).items()}


def open_files(executable, files):
    """Open every entry of one delivery in isolation, including its sibling assets."""
    with TemporaryDirectory() as tmp:
        for name, data in files.items():
            if Path(name).name != name:
                raise ValueError(f"Expected a flat witness file name, got {name!r}")
            (Path(tmp) / name).write_bytes(data)
        for path in sorted(Path(tmp).glob("*.nothing")):
            subprocess.run([executable, "check", path], check=True, stdout=subprocess.PIPE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rows", action="store_true", help="print the expanded inventory as TSV")
    parser.add_argument("--nothing", type=Path,
                        help="also open both sets of files with this native CLI")
    args = parser.parse_args()
    text = CONTRACT.read_text(encoding="utf-8")
    model = read_model()
    full = read_model(include_trials=True)
    required = set(rules(model))
    excluded = rules(full).keys() - required
    ts = typescript_profile(text)
    groups = families(text, model, ts)
    l1 = {key for key in required if level(key[1]) == 1}
    if ts - required:
        raise ValueError(f"TypeScript profile outside the format: {sorted(ts - required)}")

    py_files = examples()
    ts_files = typescript_files()
    python = witnesses(model, py_files)
    typescript = witnesses(model, ts_files)
    compare("Python structural coverage", required, python)
    compare("TypeScript structural coverage", ts, typescript)
    if report(model, py_files, including_trials=full) != REPORT.read_text(encoding="utf-8"):
        raise ValueError("NCF inventory changed. Review the diff from sdk/python/parity/test_parity.py")

    totals = {"Python L1": counts(l1), "Python L2": counts(required - l1),
              "TypeScript L1": counts(ts & l1), "TypeScript L2": counts(ts - l1)}
    expected = [[name, *map(str, values)] for name, values in totals.items()]
    if table(text, TOTALS) != expected:
        raise ValueError(f"Review structural counts in {CONTRACT.name}: {expected}")
    if args.nothing:
        open_files(args.nothing, py_files)
        open_files(args.nothing, ts_files)
    admission = "opened" if args.nothing else "unchecked"
    if not args.rows:
        for name, values in totals.items():
            print(f"{name}: {values[-1]} structural observations")
        print(f"{len(excluded)} trial rows excluded. Native reader: {admission}. No playback claim.")
        return

    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(["profile", "family", "kind", "address", "python_files", "typescript_files", "nothing_reader"])
    for key in sorted(required | excluded):
        kind, address = key
        if key in excluded:
            out.writerow(["trial", "-", kind, address, "excluded", "excluded", "excluded"])
            continue
        owner = address.partition("/" if kind == "child" else ".")[0]
        out.writerow([f"L{level(address)}", groups[owner], kind, address, ",".join(python[key]),
                      ",".join(typescript[key]) if key in ts else "outside", admission])


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        sys.exit(str(error))
