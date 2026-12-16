"""Checkpoint independent qualification blocks for one immutable input and pair."""

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import time
import tomllib

from build_pair import HERE, ROOT, PROBE, output, require, save, sha
from frames import capture, compare
from native import compile_conditions, play

BLOCKS = ("linear", "walk", "fresh", "ABBA", "BAAB")


def load(path):
    return json.loads(path.read_text())


def inventory(root, *, allow_empty=False):
    require(root.is_dir() and not root.is_symlink(), "expected a real directory")
    files = {}
    for path in root.rglob("*"):
        require(not path.is_symlink(), f"freeze linked asset before use: {path}")
        if path.is_dir():
            continue
        require(path.is_file(), f"unsupported input: {path}")
        files[str(path.relative_to(root))] = sha(path)
    require(files or allow_empty, "empty input")
    return files


def input_id(project, manifest=None):
    files = inventory(project)
    if manifest:
        expected = {}
        for line in manifest.read_text().splitlines():
            digest, name = line.split("  ./", 1)
            require(name not in expected, "duplicate manifest entry")
            expected[name] = digest
        require(files == expected, "input differs from frozen manifest")
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def check_pair(pair):
    receipt = load(pair / "pair.json")
    profile = ROOT / "performance/machines" / (receipt["machine"] + ".toml")
    require(receipt["schema"] == 1 and sha(profile) == receipt["profile_sha256"],
            "incompatible pair or profile")
    require(sha(HERE / "build_pair.py") == receipt["builder_sha256"], "different builder")
    hw = tomllib.loads(profile.read_text())["hardware"]
    actual = output("sysctl", "-n", "hw.model", "hw.memsize", "hw.ncpu",
                    "machdep.cpu.brand_string").splitlines()
    require(actual == [hw["model"], str(hw["memory_gb"] * 2**30), str(hw["cpu_cores"]),
                       hw["chip"]] and platform.machine() == hw["architecture"],
            "hardware differs from profile")
    for side in "AB":
        for binary in ("n4-player", "verify_frames"):
            require(sha(pair / side / binary) == receipt[side][binary], f"{side} binary changed")
        require(sha(PROBE) == receipt[side]["probe"], "frame reader differs")
    return sha(pair / "pair.json")


def identity(case, pair, project, manifest=None):
    tools = [HERE / name for name in ("qualify.py", "build_pair.py", "frames.py",
                                     "native.py", "conditions.m", "playback.py")]
    return {"pair_sha256": check_pair(pair), "input_sha256": input_id(project, manifest),
            "os": output("sw_vers", "-buildVersion"), "python": platform.python_version(),
            "tools": {path.name: sha(path) for path in tools + [case / "conditions"]}}


def init(args):
    case, pair, project = args.case.resolve(), args.pair.resolve(), args.project.absolute()
    require(not case.is_relative_to(project.resolve()), "keep evidence outside input")
    walk = [int(x) for x in args.walk.split(",")]
    require(min(walk) >= 0 and args.timeout > 0, "invalid walk or timeout")
    case.mkdir(mode=0o700)
    compile_conditions(case / "conditions")
    plan = {"schema": 1, "pair": str(pair), "project": str(project), "walk": walk,
            "painter": args.painter, "power": args.power, "timeout": args.timeout,
            "manifest_sha256": sha(args.manifest) if args.manifest else None,
            "identity": identity(case, pair, project, args.manifest)}
    if args.protocol:
        protocol = case / "protocol.md"
        protocol.write_bytes(args.protocol.read_bytes())
        plan["protocol_sha256"] = sha(protocol)
    save(case / "plan.json", plan)
    (case / "plan.sha256").write_text(sha(case / "plan.json"))


def read_plan(case):
    require(sha(case / "plan.json") == (case / "plan.sha256").read_text(), "changed protocol")
    plan = load(case / "plan.json")
    require(plan["schema"] == 1, "unsupported protocol")
    if "protocol_sha256" in plan:
        require(sha(case / "protocol.md") == plan["protocol_sha256"], "changed criteria")
    return plan


def confirm(case, plan):
    require(read_plan(case) == plan, "plan changed")
    require(identity(case, Path(plan["pair"]), Path(plan["project"])) == plan["identity"],
            "pair, input, environment or protocol changed")
    for name in os.environ:
        require(not name.startswith(("N4_", "WGPU_", "SDL_", "DYLD_")), f"unset {name}")


def history(case, block):
    for folder in sorted(case.glob(block + "-*")):
        path = folder / "result.json"
        if not (folder / "result.sha256").exists():
            yield folder, {"state": "incomplete"}
            continue
        require(sha(path) == (folder / "result.sha256").read_text(), "changed checkpoint")
        result = load(path)
        require(result["plan"] == sha(case / "plan.json"), "result from another plan")
        require(result["files"] == inventory(folder / "raw", allow_empty=True), f"evidence changed: {folder.name}")
        yield folder, result


def attempt(case, block, action):
    previous = list(history(case, block))
    require(all(r["state"] != "complete" for _, r in previous), "block already complete")
    folder = case / f"{block}-{len(previous) + 1:03d}"
    folder.mkdir()
    raw = folder / "raw"
    raw.mkdir()
    result = {"plan": sha(case / "plan.json"), "start": time.time(), "state": "incomplete"}
    try:
        result["summary"] = action(raw)
        result["state"] = "complete"
    except BaseException as exc:
        result["reason"] = f"{type(exc).__name__}: {exc}"
        raise
    finally:
        result["end"] = time.time()
        result["files"] = inventory(raw, allow_empty=True)
        save(folder / "result.json", result)
        digest = folder / "result.tmp"
        digest.write_text(sha(folder / "result.json"))
        digest.replace(folder / "result.sha256")
    return result["summary"]


def pictures(raw, pair, project, plan, block):
    requests = plan["walk"]
    order = "ABBA" if block == "walk" else "AB"
    sequences = [[f] for f in dict.fromkeys(requests)] if block == "fresh" else [
        None if block == "linear" else requests]
    reports = []
    for i, side in enumerate(order, 1):
        for j, sequence in enumerate(sequences):
            name = f"{i}{side}-{j}.json"
            report = capture(pair / side / "verify_frames", project, sequence, plan["painter"],
                             raw / name)
            reports.append((side, name, report))
    return compare(reports)


def run(case, block, plan):
    pair, project = Path(plan["pair"]), Path(plan["project"])

    def execute(raw):
        confirm(case, plan)
        if block in ("ABBA", "BAAB"):
            require(plan["painter"] == "gpu", "native trials require the default painter")
            result = play(raw, case / "conditions", pair, project, block, plan["power"],
                          plan["timeout"])
        else:
            result = pictures(raw, pair, project, plan, block)
        confirm(case, plan)
        return result

    with (pair / "pair.json").open() as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        status(case)  # Check all earlier evidence before resuming.
        summary = attempt(case, block, execute)
        if block in ("ABBA", "BAAB"):
            return summary
        return {"block": summary, "all_histories": status(case)["all_histories"]}


def status(case):
    result = {}
    reports = []
    for block in BLOCKS:
        result[block] = {}
        for folder, record in history(case, block):
            result[block][folder.name] = {k: record[k] for k in ("state", "reason", "summary")
                                          if k in record}
            if block in ("linear", "walk", "fresh") and record["state"] == "complete":
                for path in sorted((folder / "raw").glob("*.json")):
                    reports.append((path.name[1], str(path.relative_to(case)), load(path)))
    if reports:
        result["all_histories"] = compare(reports)
    return result


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    setup = commands.add_parser("init")
    setup.add_argument("pair", type=Path)
    setup.add_argument("project", type=Path)
    setup.add_argument("--manifest", type=Path)
    setup.add_argument("--protocol", type=Path, help="private claim and acceptance criteria")
    setup.add_argument("--walk", required=True, help="ordered zero-based addresses, e.g. 0,7,0")
    setup.add_argument("--painter", choices=("gpu", "cpu"), default="gpu")
    setup.add_argument("--power", choices=("ac", "battery"), default="ac")
    setup.add_argument("--timeout", type=int, default=900, help="seconds per native process")
    commands.add_parser("status")
    commands.add_parser("run").add_argument("block", choices=BLOCKS)
    args = parser.parse_args()
    if args.command == "init":
        init(args)
        return
    case = args.case.resolve()
    with (case / "plan.json").open() as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        plan = read_plan(case)
        result = status(case) if args.command == "status" else run(case, args.block, plan)
        print(json.dumps(result, indent=2))
        comparisons = result.get("all_histories", result) if isinstance(result, dict) else {}
        if any(comparisons.get(k, {}).get("exact_output") == "contradicted"
               for k in ("A/A", "B/B", "A/B")):
            raise SystemExit(2)


if __name__ == "__main__":
    main()
