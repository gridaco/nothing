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
from native import FLAGS, compile_conditions, play
from playback import score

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
    require(receipt["schema"] == 2 and sha(profile) == receipt["profile_sha256"],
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
    plan = {"schema": 2, "pair": str(pair), "project": str(project), "walk": walk,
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
    require(plan["schema"] == 2, "unsupported protocol")
    if "protocol_sha256" in plan:
        require(sha(case / "protocol.md") == plan["protocol_sha256"], "changed criteria")
    return plan


def confirm(case, plan):
    require(read_plan(case) == plan, "plan changed")
    require(identity(case, Path(plan["pair"]), Path(plan["project"])) == plan["identity"],
            "pair, input, environment or protocol changed")
    for name in os.environ:
        # The archived engine in a comparison can still read its original overrides.
        require(not name.startswith(("NOTHING_", "N4_", "WGPU_", "SDL_", "DYLD_")), f"unset {name}")


def sequence(plan, block):
    """Ordered process names and requests. None means the entire timeline."""
    require(block in BLOCKS, "unknown block")
    if block in ("ABBA", "BAAB"):
        return [[f"{i}{side}", None] for i, side in enumerate(block, 1)]
    walk = plan["walk"]
    requests = [[f] for f in dict.fromkeys(walk)] if block == "fresh" else [
        None if block == "linear" else walk]
    order = "ABBA" if block == "walk" else "AB"
    return [[f"{i}{side}-{j}", frames] for i, side in enumerate(order, 1)
            for j, frames in enumerate(requests)]


def validate_block(raw, record, plan):
    timing = record["block"] in ("ABBA", "BAAB")
    extensions = ("json", "err", "argv", "jsonl") if timing else ("json", "err")
    expected = {f"{tag}.{suffix}" for tag, _ in record["sequence"] for suffix in extensions}
    if timing:
        expected.add("before.json")
    require(set(record["files"]) == expected, "wrong receipt inventory")
    summaries = record["summary"]
    if timing:
        require([x["run"] for x in summaries] == [tag for tag, _ in record["sequence"]],
                "wrong timing order")
    for i, (tag, frames) in enumerate(record["sequence"]):
        path = raw / (tag + ".json")
        report = load(path)
        if timing:
            player = Path(plan["pair"]) / tag[1] / "n4-player"
            args = ["/usr/bin/time", "-l", str(player), plan["project"], *FLAGS, "--report", str(path)]
            require(load(raw / (tag + ".argv")) == args, "wrong playback command")
            verified = score(report)
            require(not verified["delivery_issues"] and
                    all(summaries[i][k] == v for k, v in verified.items()), "wrong playback score")
        else:
            expected_frames = frames if frames is not None else list(range(report["project"]["duration"]))
            require([r["address"] for r in report["rows"]] == expected_frames,
                    "wrong frame history")


def history(case, block):
    plan = read_plan(case)
    for number, folder in enumerate(sorted(case.glob(block + "-*")), 1):
        require(folder.name == f"{block}-{number:03d}" and not folder.is_symlink(),
                "missing or moved attempt")
        path = folder / "result.json"
        if not (folder / "result.sha256").exists():
            yield folder, {"state": "incomplete"}
            continue
        require(sha(path) == (folder / "result.sha256").read_text(), "changed checkpoint")
        result = load(path)
        require(result["plan"] == sha(case / "plan.json"), "result from another plan")
        require(result["block"] == block and result["attempt"] == number
                and result["sequence"] == sequence(plan, block), "wrong checkpoint identity")
        require(result["files"] == inventory(folder / "raw", allow_empty=True), f"evidence changed: {folder.name}")
        if result["state"] == "complete":
            validate_block(folder / "raw", result, plan)
        yield folder, result


def attempt(case, block, action):
    previous = list(history(case, block))
    require(all(r["state"] != "complete" for _, r in previous), "block already complete")
    folder = case / f"{block}-{len(previous) + 1:03d}"
    folder.mkdir()
    raw = folder / "raw"
    raw.mkdir()
    plan = read_plan(case)
    result = {"plan": sha(case / "plan.json"), "start": time.time(), "state": "incomplete",
              "block": block, "attempt": len(previous) + 1, "sequence": sequence(plan, block)}
    try:
        result["summary"] = action(raw)
        result["files"] = inventory(raw)
        validate_block(raw, result, plan)
        result["state"] = "complete"
    except BaseException as exc:
        result["reason"] = f"{type(exc).__name__}: {exc}"
        raise
    finally:
        result["end"] = time.time()
        if result["state"] != "complete":
            result.pop("summary", None)
            result["files"] = inventory(raw, allow_empty=True)
        save(folder / "result.json", result)
        digest = folder / "result.tmp"
        digest.write_text(sha(folder / "result.json"))
        digest.replace(folder / "result.sha256")
    return result["summary"]


def pictures(raw, pair, project, plan, block):
    reports = []
    for tag, requests in sequence(plan, block):
        side, name = tag[1], tag + ".json"
        report = capture(pair / side / "verify_frames", project, requests, plan["painter"],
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
                for tag, _ in record["sequence"]:
                    path = folder / "raw" / (tag + ".json")
                    report = load(path)
                    reports.append((tag[1], str(path.relative_to(case)), report))
                    rows = report["rows"]
                    # The probe holds a device clone through engine destruction.
                    result[block][folder.name].setdefault("device_samples", {})[tag] = {
                        "open_bytes": report["project"]["open_bytes"],
                        "first_bytes": rows[0]["device_bytes"], "last_bytes": rows[-1]["device_bytes"],
                        "sampled_max_bytes": report["sampled_max_bytes"],
                        "generation_changes": [i for i, row in enumerate(rows)
                                               if row["generation"] != (rows[i-1]["generation"] if i else 0)],
                        **report["release"],
                    }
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
