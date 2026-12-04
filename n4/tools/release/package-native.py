#!/usr/bin/env python3
"""Build the redistributable Apple Silicon npm runtime from pinned inputs."""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile

from runtime_notices import copy_runtime_notices


TOOLS = Path(__file__).resolve().parent
N4 = TOOLS.parents[1]
RUST_TARGET = "aarch64-apple-darwin"
MACOS_FLOOR = "13.0"
FEATURES = ("host-audio", "native-decode", "skia-gpu")
PACKAGE = "@nothing-sdk/n4-darwin-arm64"
FFMPEG_SOURCE = "ffmpeg-7.1.6.tar.xz"
SYSTEM_PATHS = ("/usr/lib/", "/System/Library/", "/Library/Apple/")
SOURCES = {
    FFMPEG_SOURCE: {
        "url": "https://ffmpeg.org/releases/ffmpeg-7.1.6.tar.xz",
        "sha256": "d1406dea139dba8b99409d78222272fe25fe30cc5dad7e11c70874f45e4ed17f",
        "license": "LGPL-2.1-or-later",
    },
    "SDL2-2.32.10.tar.gz": {
        "url": "https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-2.32.10.tar.gz",
        "sha256": "5f5993c530f084535c65a6879e9b26ad441169b3e25d789d83287040a9ca5165",
        "license": "Zlib",
    },
    "libwebp-1.6.0.tar.gz": {
        "url": "https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.6.0.tar.gz",
        "sha256": "e4ab7009bf0629fd11982d4c2aa83964cf244cffba7347ecd39019a9e38c4564",
        "license": "BSD-3-Clause",
    },
}


def output(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def dump(path, payload):
    path.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def download(cache, name, url, checksum):
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / name
    if not path.exists():
        with tempfile.TemporaryDirectory(dir=cache) as temporary:
            received = Path(temporary) / name
            subprocess.run([
                "curl", "--fail", "--location", "--silent", "--show-error", "--retry", "3",
                "--proto", "=https", "--proto-redir", "=https", "--output", received, url,
            ], check=True)
            if digest(received) != checksum:
                raise ValueError(f"SHA-256 mismatch for {url}")
            received.replace(path)
    if digest(path) != checksum:
        raise ValueError(f"SHA-256 mismatch for {path}")
    return path


def build_worker(source, build, prefix, jobs):
    sdk = output("xcrun", "--sdk", "macosx", "--show-sdk-path")
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", build / "cargo-target")).resolve()
    sdl_lib = prefix / "sdl2/lib"
    webp_lib = prefix / "webp/lib"
    env = {**os.environ}
    for name in (
        "SKIA_SOURCE_DIR", "SKIA_LIBRARY_SEARCH_PATH", "SKIA_USE_SYSTEM_LIBRARIES",
        "DYLD_LIBRARY_PATH", "CPATH", "RUSTFLAGS",
    ):
        env.pop(name, None)
    env.update(
        CARGO_TARGET_DIR=str(target_dir),
        MACOSX_DEPLOYMENT_TARGET=MACOS_FLOOR,
        SDKROOT=sdk,
        CC="/usr/bin/clang",
        CXX="/usr/bin/clang++",
        FFMPEG_DIR=str(prefix / "ffmpeg"),
        WEBP_DIR=str(prefix / "webp"),
        LIBRARY_PATH=str(sdl_lib),
        PKG_CONFIG_PATH=str(sdl_lib / "pkgconfig"),
        FORCE_SKIA_BUILD="1",
        SKIA_NINJA_COMMAND=shutil.which("ninja"),
        CARGO_ENCODED_RUSTFLAGS="\x1f".join((
            f"-Lnative={sdl_lib}", f"-Clink-arg=-Wl,-rpath,{sdl_lib}",
            f"-Clink-arg=-Wl,-rpath,{webp_lib}",
        )),
    )
    subprocess.run([
        "cargo", "build", "--locked", "-p", "n4-engine", "--no-default-features",
        "--features", ",".join(FEATURES), "--release", "--target", RUST_TARGET,
        "--jobs", str(jobs), "--bin", "n4-host",
    ], check=True, cwd=source, env=env)
    metadata = json.loads(output(
        "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform",
        RUST_TARGET, "--no-default-features",
        "--features", ",".join(f"n4-engine/{feature}" for feature in FEATURES),
        cwd=source, env=env,
    ))
    return target_dir / RUST_TARGET / "release/n4-host", metadata


def audit_runtime(native, relocator):
    records = []
    library_dir = native / "lib"
    paths = sorted(file for file in native.iterdir() if file != library_dir)
    paths.extend(sorted(library_dir.iterdir()))
    floor = (*map(int, MACOS_FLOOR.split(".")), 0)
    for file in paths:
        if file.is_symlink() or not file.is_file():
            raise ValueError(f"Unexpected runtime member: {file}")
        if output("lipo", "-archs", file) != "arm64":
            raise ValueError(f"Expected arm64 Mach-O file: {file}")
        minimums = re.findall(r"^\s*minos (\d+(?:\.\d+)+)$", output("otool", "-l", file), flags=re.M)
        if len(minimums) != 1 or tuple(map(int, minimums[0].split("."))) > floor:
            raise ValueError(f"Runtime exceeds macOS {MACOS_FLOOR}: {file} ({minimums})")
        if relocator.rpaths(file):
            raise ValueError(f"Unexpected rpath in {file}")
        links = relocator.linked(file)
        for dep in links:
            if dep.startswith(SYSTEM_PATHS) or (file.suffix == ".dylib" and dep == "@rpath/" + file.name):
                continue
            target = (file.parent / dep.removeprefix("@loader_path/")).resolve()
            if not dep.startswith("@loader_path/") or not target.is_relative_to(native) or not target.is_file():
                raise ValueError(f"Dependency is outside the runtime: {file}: {dep}")
        subprocess.run(["codesign", "--verify", "--strict", file], check=True)
        records.append({
            "path": file.relative_to(native.parent).as_posix(),
            "bytes": file.stat().st_size,
            "sha256": digest(file),
            "architecture": "arm64",
            "minimumMacOS": minimums[0],
            "linkedLibraries": links,
        })
    names = {Path(item["path"]).name for item in records}
    if not {"n4-host", "ffmpeg", "ffprobe"} <= names or not all(
        any(name.startswith(stem) for name in names)
        for stem in ("libavcodec", "libSDL2", "libwebpdemux")
    ):
        raise ValueError(f"Incomplete runtime closure: {sorted(names)}")
    return records


def stage_runtime(source, package, host, prefix):
    script = source / "hosts/electron/package-macos.py"
    spec = importlib.util.spec_from_file_location("n4_electron_packager", script)
    relocator = importlib.util.module_from_spec(spec)
    native = package / "native"
    spec.loader.exec_module(relocator)
    relocator.copy_runtime(host, native, media_bin=prefix / "ffmpeg/bin")
    dump(package / "native-closure.json", audit_runtime(native, relocator))


def copy_media_notices(source, extracted, downloads, package):
    third = package / "third-party"
    for name, folder, files in (
        ("ffmpeg", "ffmpeg-7.1.6", ("COPYING.LGPLv2.1", "LICENSE.md")),
        ("sdl2", "SDL2-2.32.10", ("LICENSE.txt",)),
        ("webp", "libwebp-1.6.0", ("COPYING", "PATENTS")),
    ):
        destination = third / name
        destination.mkdir(parents=True)
        for file in files:
            shutil.copyfile(extracted / folder / file, destination / file)
    shutil.copyfile(downloads / FFMPEG_SOURCE, third / "ffmpeg" / FFMPEG_SOURCE)
    shutil.copyfile(TOOLS / "build-native-deps.sh", third / "build-native-deps.sh")
    dump(third / "native-sources.json", SOURCES)
    shutil.copyfile(source / "LICENSE", package / "LICENSE")
    (package / "THIRD_PARTY_NOTICES.md").write_text(
        """# Third-party notices

N4 is distributed under the Apache License, Version 2.0. See LICENSE.

This package dynamically links FFmpeg 7.1.6 under the GNU Lesser General
Public License, version 2.1 or later. The exact matching unmodified source is
included in third-party/ffmpeg. The shared-library build configuration is in
third-party/build-native-deps.sh. It disables GPL and nonfree components.

The package includes SDL 2.32.10 under the zlib license and libwebp 1.6.0 under
its BSD-style license with the upstream patent notice. See third-party/sdl2,
third-party/webp, and third-party/native-sources.json.

The Cargo dependency list, Rust notices, and Skia notices are in
third-party/rust-skia.
""",
        encoding="utf-8",
    )


def pack_runtime(package, work, build, version, out):
    dump(package / "package.json", {
        "name": PACKAGE, "version": version, "license": "Apache-2.0",
        "description": "N4 native editor runtime for macOS on Apple Silicon",
        "os": ["darwin"], "cpu": ["arm64"], "exports": {"./package.json": "./package.json"},
        "files": ["native", "native-closure.json", "third-party", "THIRD_PARTY_NOTICES.md", "native-build.json"],
        "publishConfig": {"access": "public", "tag": "next"},
        "repository": {"type": "git", "url": "git+https://github.com/gridaco/nothing.git", "directory": "n4"},
    })
    packed, = json.loads(output(
        "npm", "pack", str(package), "--ignore-scripts", "--json",
        "--pack-destination", work, "--cache", build / "npm-cache",
    ))
    if packed["name"] != PACKAGE or packed["version"] != version:
        raise ValueError("Unexpected native tarball identity")
    expected = {"native/n4-host", "native/ffmpeg", "native/ffprobe", "native/n4-runtime.json",
                "native-closure.json", f"third-party/ffmpeg/{FFMPEG_SOURCE}"}
    packed_files = {entry["path"] for entry in packed["files"]}
    if not expected <= packed_files:
        raise ValueError(f"Files missing from native tarball: {sorted(expected - packed_files)}")
    out.mkdir(parents=True, exist_ok=True)
    result = out / packed["filename"]
    with (work / packed["filename"]).open("rb") as tarball, result.open("xb") as destination:
        shutil.copyfileobj(tarball, destination)
    return result


def package_native(source, version, out, build):
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise ValueError("The npm native runtime requires an Apple Silicon macOS build")
    jobs = int(os.environ.get("N4_BUILD_JOBS", os.cpu_count() or 1))
    if jobs < 1:
        raise ValueError("N4_BUILD_JOBS must be positive")
    for tool in ("cmake", "ninja", "pkg-config", "cargo", "npm"):
        if not shutil.which(tool):
            raise ValueError(f"Required build tool is missing: {tool}")
    revision = output("git", "-C", source, "rev-parse", "HEAD")
    downloads = build / "downloads"
    build.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=build) as temporary:
        work = Path(temporary)
        extracted = work / "sources"
        prefix = build / "prefix"
        for name, pin in SOURCES.items():
            archive = download(downloads, name, pin["url"], pin["sha256"])
            with tarfile.open(archive) as tar:
                tar.extractall(extracted, filter="data")
        subprocess.run(
            ["bash", TOOLS / "build-native-deps.sh", extracted, work / "native-build", prefix, str(jobs)],
            check=True, env={**os.environ, "MACOSX_DEPLOYMENT_TARGET": MACOS_FLOOR},
        )
        host, metadata = build_worker(source, build, prefix, jobs)

        package = work / "package"
        package.mkdir()
        stage_runtime(source, package, host, prefix)
        copy_media_notices(source, extracted, downloads, package)
        copy_runtime_notices(
            metadata, package / "third-party/rust-skia", TOOLS / "rust-notice-sources.json",
            downloads, download,
        )
        dump(package / "native/n4-runtime.json", {
            "version": version, "target": "darwin-arm64", "platform": "darwin", "arch": "arm64",
            "minimumMacOS": MACOS_FLOOR, "protocol": 6, "ffmpeg": "7.1.6",
            "mpeg4Export": False, "sourceRevision": revision,
        })
        dump(package / "native-build.json", {
            "nothingCommit": revision, "target": RUST_TARGET, "minimumMacOS": MACOS_FLOOR,
            "buildSDK": output("xcrun", "--sdk", "macosx", "--show-sdk-version"),
            "rust": output("rustc", "--version", cwd=source),
            "cargoLockSha256": digest(source / "Cargo.lock"),
            "engineCargoFeatures": list(FEATURES),
        })
        print(pack_runtime(package, work, build, version, out))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--version", required=True)
    cli.add_argument("--output", type=Path, required=True)
    cli.add_argument("--build-dir", type=Path, required=True)
    args = cli.parse_args()
    package_native(N4, args.version, args.output.resolve(), args.build_dir.resolve())
