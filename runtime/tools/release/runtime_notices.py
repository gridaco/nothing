"""Collect the runtime's Cargo and built Skia license notices."""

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
    return sorted(
        (packages[key] for key in reachable if packages[key]["source"] is not None),
        key=lambda package: (package["name"], package["version"]),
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


def copy_skia_notices(packages, destination):
    skia = next(
        Path(package["manifest_path"]).parent / "skia"
        for package in packages if package["name"] == "skia-bindings"
    )
    files = {skia / "LICENSE"}
    externals = skia / "third_party/externals"
    if not externals.is_dir():
        raise ValueError("Skia build did not fetch the source dependencies used to collect notices")
    for root in (skia / "modules", skia / "third_party/wuffs", externals):
        for child in root.glob("*/"):
            files.update(file for file in child.iterdir() if is_notice(file))
            if root == externals:
                for name in ("docs", "LICENSES", "licenses", "include", "third_party"):
                    files.update(file for file in (child / name).rglob("*") if is_notice(file))
    copy_files(skia, destination, files)


def copy_runtime_notices(metadata, destination, pins_file, downloads, download, rust_target):
    packages = runtime_packages(metadata)
    notice_pins = json.loads(pins_file.read_text(encoding="utf-8"))
    copy_rust_notices(packages, destination, notice_pins, downloads, download, rust_target)
    copy_skia_notices(packages, destination / "skia")
