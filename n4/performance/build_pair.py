"""Build trusted local commits with identical, explicitly bounded instrumentation."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROBE = HERE / "verify_frames.rs"
DEPS = ("ncf", "libs", "fixtures", "third_party", "timeline", "bin")
OVERLAY = (
    "n4/engine/src/host/sound.rs",
    "n4/hosts/native/src/player/main.rs",
    "n4/hosts/native/src/player/playback_trial.rs",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def save(path, value):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(value, sort_keys=True, indent=2, allow_nan=False) + "\n")
    temporary.replace(path)


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def git(*args):
    return output("git", "-C", ROOT, *args)


def revision(ref):
    return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}")


def dependencies(commits):
    require(not git("status", "--porcelain", "--ignore-submodules=none", "--", *DEPS),
            "dirty shared inputs")
    objects = {}
    for dep in DEPS:
        trees = {git("rev-parse", rev + ":" + dep) for rev in [*commits, "HEAD"]}
        require(len(trees) == 1, f"shared dependency differs: {dep}")
        objects[dep] = trees.pop()
    return objects


def entries(commit, *paths):
    records = git("ls-tree", "-rz", commit, "--", *paths)
    result = {}
    for row in records.rstrip("\0").split("\0"):
        meta, path = row.split("\t", 1)
        mode, kind, oid = meta.split()
        require(kind == "blob", f"unsupported archive entry: {path}")
        result[path] = (mode, oid)
    return result


def verify_archive(dest, expected):
    found = {}
    for path in (dest / "n4").rglob("*"):
        if path.is_symlink():
            mode, data = "120000", os.fsencode(os.readlink(path))
        elif path.is_file():
            mode = "100755" if os.access(path, os.X_OK) else "100644"
            data = path.read_bytes()
        else:
            continue
        content = b"blob %d\0" % len(data) + data
        found[str(path.relative_to(dest))] = (mode, hashlib.sha1(content).hexdigest())
    require(found == expected, "archive differs from pinned Git blobs or modes")


def prepare(dest, commit, overlay):
    dest.mkdir()
    expected = entries(commit, "n4")
    sources = [(commit, ("n4",))]
    if overlay:
        sources.append((overlay, OVERLAY))
    for rev, paths in sources:
        archive = dest / "source.tar"
        subprocess.run(["git", "-C", ROOT, "archive", "-o", archive, rev, *paths], check=True)
        subprocess.run(["tar", "-xf", archive, "-C", dest], check=True)
        archive.unlink()
        if paths == OVERLAY:
            expected.update(entries(rev, *paths))
        verify_archive(dest, expected)
    for dep in DEPS:
        (dest / dep).symlink_to(ROOT / dep)
    example = dest / "n4/engine/examples" / PROBE.name
    with example.open("xb") as stream:
        stream.write(PROBE.read_bytes())
    return {"commit": commit, "tree": git("rev-parse", commit + "^{tree}"),
            "lock": sha(dest / "n4/Cargo.lock"), "probe": sha(example)}


def artifacts(messages, target, workspace):
    """Only use executables emitted for these targets by this Cargo invocation."""
    found = {}
    expected = {"n4-player": ["bin"], "verify_frames": ["example"]}
    for line in messages:
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message.get("executable"):
            continue
        crate = message["target"]
        name = crate["name"]
        if name not in expected or crate["kind"] != expected[name]:
            continue
        require(Path(message["manifest_path"]).resolve() == workspace / "engine/Cargo.toml",
                "unexpected artifact owner")
        path = Path(message["executable"]).resolve(strict=True)
        require(path.is_relative_to(target) and path.is_file() and name not in found,
                f"ambiguous or unexpected executable: {name}")
        found[name] = path
    require(found.keys() == expected.keys(), "missing Cargo executable")
    return found


def toolchain(workspace):
    compiler = os.getenv("RUSTC") or os.getenv("CARGO_BUILD_RUSTC") or "rustc"
    return {label: subprocess.check_output([program, "-Vv"], cwd=workspace, text=True).strip()
            for label, program in (("rustc", compiler), ("cargo", "cargo"))}


def build(args):
    pair = args.pair.resolve()
    pair.mkdir(mode=0o700)
    commits = [revision(args.base), revision(args.candidate)]
    overlay = revision(args.overlay) if args.overlay else None
    if overlay:
        require(entries(commits[0], *OVERLAY) == entries(commits[1], *OVERLAY),
                "overlay would hide a change under test")
    deps = dependencies(commits)
    subprocess.run([ROOT / "bin/check-fixtures"], cwd=ROOT, check=True)
    profile = ROOT / "performance/machines" / (args.machine + ".toml")
    machine = tomllib.loads(profile.read_text())
    require(machine["id"] == args.machine and machine["schema"] == 1, "invalid machine profile")
    target = (args.target_dir or pair / "target").resolve()
    command = ["cargo", "build", "--locked", "--release", "--message-format=json-render-diagnostics",
               "--target-dir", str(target),
               "-p", "n4-engine", "--features", "device-probe,native-decode",
               "--bin", "n4-player", "--example", "verify_frames"]
    receipt = {
        "schema": 2, "machine": args.machine, "profile_revision": machine["profile_revision"],
        "profile_sha256": sha(profile), "shared": deps, "overlay": overlay,
        "overlay_files": entries(overlay, *OVERLAY) if overlay else {},
        "sdk": output("xcrun", "--show-sdk-version"), "sdl": output("sdl2-config", "--version"),
        "build": command, "builder_sha256": sha(Path(__file__)),
        "environment": {k: os.getenv(k) for k in ("OPENUSD_DIR", "RUSTFLAGS", "LIBRARY_PATH",
                                                   "SDKROOT", "MACOSX_DEPLOYMENT_TARGET",
                                                   "RUSTC", "CARGO_BUILD_RUSTC", "CARGO_BUILD_TARGET")},
    }
    for side, commit in zip("AB", commits):
        receipt[side] = prepare(pair / side, commit, overlay)
    require(receipt["A"]["probe"] == receipt["B"]["probe"] == sha(PROBE), "probe changed")
    for side in "AB":
        dest = pair / side
        workspace = dest / "n4"
        receipt[side]["toolchain"] = toolchain(workspace)
        require(receipt[side]["toolchain"] == receipt["A"]["toolchain"], "different toolchains")
        messages = dest / "cargo.jsonl"
        with (dest / "build.log").open("x") as log, messages.open("x") as stream:
            subprocess.run(command, cwd=workspace, stdout=stream, stderr=log, check=True)
        with messages.open() as stream:
            outputs = artifacts(stream, target, workspace)
        receipt[side]["artifacts"] = {k: str(v.relative_to(target)) for k, v in outputs.items()}
        require(sha(dest / "n4/engine/examples" / PROBE.name) == receipt[side]["probe"],
                "frame reader changed during build")
        for name, path in outputs.items():
            binary = dest / name
            shutil.copy(path, binary)
            binary.chmod(0o500)
            receipt[side][binary.name] = sha(binary)
        print(side, receipt[side]["commit"], "built", flush=True)
    require(dependencies(commits) == deps, "shared dependency changed during build")
    require(sha(Path(__file__)) == receipt["builder_sha256"], "builder changed during build")
    save(pair / "pair.json", receipt)


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pair", type=Path, help="new private directory")
    parser.add_argument("base")
    parser.add_argument("candidate")
    parser.add_argument("--machine", required=True)
    parser.add_argument("--overlay", help="common native playback instrumentation commit")
    parser.add_argument("--target-dir", type=Path, help="exclusive, disposable Cargo cache")
    build(parser.parse_args())
