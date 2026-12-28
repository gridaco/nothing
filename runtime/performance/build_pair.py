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
    "engine/src/host/sound.rs",
    "hosts/native/src/player/main.rs",
    "hosts/native/src/player/playback_trial.rs",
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


def workspace_at(commit):
    paths = git("ls-tree", "-rz", "--name-only", commit).split("\0")
    roots = [path.split("/")[0] for path in paths
             if path.count("/") == 2 and path.endswith("/engine/Cargo.toml")]
    require(len(roots) == 1, f"expected one native workspace in {commit}")
    return roots[0]


def workspace_in(checkout):
    manifests = list(checkout.glob("*/engine/Cargo.toml"))
    require(len(manifests) == 1, f"expected one native workspace in {checkout}")
    return manifests[0].parents[1]


def manifest(workspace):
    return tomllib.loads((workspace / "engine/Cargo.toml").read_text())


def probe_entry(workspace):
    cargo = manifest(workspace)
    engine = cargo.get("lib", {}).get("name") or cargo["package"]["name"].replace("-", "_")
    require(engine.isascii() and engine.isidentifier(), "invalid engine crate name")
    return f'use {engine} as verification_engine;\ninclude!("verify_frames.inc");\n'.encode()


def install_probe(workspace):
    examples = workspace / "engine/examples"
    body = examples / "verify_frames.inc"
    with body.open("xb") as stream:
        stream.write(PROBE.read_bytes())
    with (examples / PROBE.name).open("xb") as stream:
        stream.write(probe_entry(workspace))
    return sha(body)


def verify_archive(dest, folder, expected):
    found = {}
    for path in (dest / folder).rglob("*"):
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


def prepare(dest, commit, folder, overlay, overlay_paths):
    dest.mkdir()
    expected = entries(commit, folder)
    sources = [(commit, (folder,))]
    if overlay:
        sources.append((overlay, overlay_paths))
    for rev, paths in sources:
        archive = dest / "source.tar"
        subprocess.run(["git", "-C", ROOT, "archive", "-o", archive, rev, *paths], check=True)
        subprocess.run(["tar", "-xf", archive, "-C", dest], check=True)
        archive.unlink()
        if paths == overlay_paths:
            expected.update(entries(rev, *paths))
        verify_archive(dest, folder, expected)
    for dep in DEPS:
        (dest / dep).symlink_to(ROOT / dep)
    return {"commit": commit, "tree": git("rev-parse", commit + "^{tree}"),
            "lock": sha(dest / folder / "Cargo.lock"), "probe": install_probe(dest / folder)}


def player_target(workspace):
    cargo = manifest(workspace)
    bins = {target["name"] for target in cargo.get("bin", [])}
    command = cargo["package"]["default-run"]
    require(command in bins and command + "-player" in bins,
            f"Native player target not found in {workspace}")
    return command + "-player"


def engine_names(pair):
    # The archive can still read overrides and run jobs under its own name.
    return {"nothing"} | {player_target(workspace_in(pair / side)).removesuffix("-player")
                          for side in "AB"}


def artifacts(messages, target, workspace, player):
    """Only use executables emitted for these targets by this Cargo invocation."""
    found = {}
    expected = {player: ["bin"], "verify_frames": ["example"]}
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
    # Keep the replay filename and receipt identifier independent of the Cargo target.
    return {"nothing-player": found[player], "verify_frames": found["verify_frames"]}


def toolchain(workspace):
    compiler = os.getenv("RUSTC") or os.getenv("CARGO_BUILD_RUSTC") or "rustc"
    return {label: subprocess.check_output([program, "-Vv"], cwd=workspace, text=True).strip()
            for label, program in (("rustc", compiler), ("cargo", "cargo"))}


def build(args):
    pair = args.pair.resolve()
    pair.mkdir(mode=0o700)
    commits = [revision(args.base), revision(args.candidate)]
    folders = [workspace_at(commit) for commit in commits]
    overlay = revision(args.overlay) if args.overlay else None
    overlay_paths = tuple(f"{folders[0]}/{path}" for path in OVERLAY)
    if overlay:
        require(folders[0] == folders[1] == workspace_at(overlay),
                "instrumentation overlays require the same workspace layout")
        require(entries(commits[0], *overlay_paths) == entries(commits[1], *overlay_paths),
                "overlay would hide a change under test")
    deps = dependencies(commits)
    subprocess.run([ROOT / "bin/check-fixtures"], cwd=ROOT, check=True)
    profile = ROOT / "performance/machines" / (args.machine + ".toml")
    machine = tomllib.loads(profile.read_text())
    require(machine["id"] == args.machine and machine["schema"] == 1, "invalid machine profile")
    target = (args.target_dir or pair / "target").resolve()
    build_command = ["cargo", "build", "--locked", "--release", "--message-format=json-render-diagnostics",
                     "--target-dir", str(target), "--features", "device-probe,native-decode"]
    receipt = {
        "schema": 3, "machine": args.machine, "profile_revision": machine["profile_revision"],
        "profile_sha256": sha(profile), "shared": deps, "overlay": overlay,
        "overlay_files": entries(overlay, *overlay_paths) if overlay else {},
        "sdk": output("xcrun", "--show-sdk-version"), "sdl": output("sdl2-config", "--version"),
        "builder_sha256": sha(Path(__file__)),
        "environment": {k: os.getenv(k) for k in ("OPENUSD_DIR", "RUSTFLAGS", "LIBRARY_PATH",
                                                   "SDKROOT", "MACOSX_DEPLOYMENT_TARGET",
                                                   "RUSTC", "CARGO_BUILD_RUSTC", "CARGO_BUILD_TARGET")},
    }
    for side, commit, folder in zip("AB", commits, folders):
        receipt[side] = prepare(pair / side, commit, folder, overlay, overlay_paths)
    require(receipt["A"]["probe"] == receipt["B"]["probe"] == sha(PROBE), "probe changed")
    for side, folder in zip("AB", folders):
        dest = pair / side
        workspace = dest / folder
        player = player_target(workspace)
        command = [*build_command, "--bin", player, "--example", "verify_frames"]
        # Record both commands when the archives spell their player target differently.
        if side == "A":
            receipt["build"] = command
        receipt[side]["build"] = command
        receipt[side]["toolchain"] = toolchain(workspace)
        require(receipt[side]["toolchain"] == receipt["A"]["toolchain"], "different toolchains")
        messages = dest / "cargo.jsonl"
        with (dest / "build.log").open("x") as log, messages.open("x") as stream:
            subprocess.run(command, cwd=workspace / "engine", stdout=stream, stderr=log, check=True)
        with messages.open() as stream:
            outputs = artifacts(stream, target, workspace, player)
        receipt[side]["artifacts"] = {k: str(v.relative_to(target)) for k, v in outputs.items()}
        examples = workspace / "engine/examples"
        require(sha(examples / "verify_frames.inc") == receipt[side]["probe"]
                and (examples / PROBE.name).read_bytes() == probe_entry(workspace),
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
