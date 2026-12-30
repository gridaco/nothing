"""Collect the license notices of the Rust crates in the runtime."""

import json
from pathlib import Path
import shutil


def is_notice(path):
    return path.is_file() and path.name.lower().startswith((
        "license", "licence", "copying", "copyright", "notice", "unlicense", "patents", "ofl",
    ))


def copy_files(root, destination, files):
    for file in sorted(files):
        target = destination / file.relative_to(root)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(file, target)


def runtime_packages(metadata):
    """The crates in the program, first ours and then the others."""
    packages = {entry["id"]: entry for entry in metadata["packages"]}
    nodes = {entry["id"]: entry for entry in metadata["resolve"]["nodes"]}
    pending = [next(entry["id"] for entry in packages.values() if entry["name"] == "nothing-engine")]
    reachable = set()
    while pending:
        package = pending.pop()
        if package in reachable:
            continue
        reachable.add(package)
        pending.extend(
            entry["pkg"] for entry in nodes[package]["deps"]
            if any(kind["kind"] is None for kind in entry["dep_kinds"])
        )
    used = sorted(
        (packages[key] for key in reachable), key=lambda package: (package["name"], package["version"]),
    )
    return (
        [package for package in used if package["source"] is None],
        [package for package in used if package["source"] is not None],
    )


def copy_rust_notices(packages, destination, notice_pins, downloads, download, rust_target):
    inventory = [f"Nothing Rust runtime dependencies from Cargo.lock for {rust_target}.", ""]
    for package in packages:
        source = Path(package["manifest_path"]).parent
        key = f"{package['name']}@{package['version']}"
        files = {file for file in source.iterdir() if is_notice(file)}
        if package["license_file"]:
            files.add(source / package["license_file"])
        for name in ("LICENSES", "licenses", "LICENSE", "license"):
            files.update(file for file in (source / name).rglob("*") if file.is_file())
        crate_destination = destination / "cargo" / key
        copy_files(source, crate_destination, files)
        if package["name"] == "n3-render":
            # Cargo pins the entire repository. Its MIT notice is at the
            # root and two translated shaders carry their own notices.
            crate_destination.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source.parents[1] / "LICENSE", crate_destination / "LICENSE")
            pbr = source / "src/openpbr"
            copy_files(pbr.parent, crate_destination, [pbr / "LICENSE"])
            for shader in (pbr / "openpbr.wgsl", source / "src/shaders/noise.wgsl"):
                notice = shader.read_text(encoding="utf-8").split("\n\n", 1)[0]
                if "Copyright" not in notice:
                    raise ValueError(f"Review N3 shader notice for {shader.name}")
                (crate_destination / (shader.stem + ".txt")).write_text(notice + "\n", encoding="utf-8")
            files.add(source.parents[1] / "LICENSE")
        upstream = notice_pins.get(key, [])
        for notice in upstream:
            cached = download(downloads, notice["sha256"], notice["url"], notice["sha256"])
            crate_destination.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(cached, crate_destination / notice["file"])
        if upstream:
            (crate_destination / "UPSTREAM.txt").write_text(
                "".join(notice["url"] + "\n" for notice in upstream), encoding="utf-8",
            )
        if not files and not upstream:
            raise ValueError(f"Missing license notice for {key}. Review the pinned release input.")
        inventory.append(f"{key}\t{package['license'] or 'see accompanying license'}")
    (destination / "cargo-dependencies.txt").write_text("\n".join(inventory) + "\n", encoding="utf-8")


def copy_our_notices(packages, destination):
    """What our own crates say about code that they took over from others."""
    for package in packages:
        source = Path(package["manifest_path"]).parent
        copy_files(source, destination / package["name"], filter(is_notice, source.iterdir()))


def copy_runtime_notices(metadata, destination, pins_file, downloads, download, rust_target):
    ours, others = runtime_packages(metadata)
    notice_pins = json.loads(pins_file.read_text(encoding="utf-8"))
    copy_our_notices(ours, destination)
    copy_rust_notices(others, destination, notice_pins, downloads, download, rust_target)
