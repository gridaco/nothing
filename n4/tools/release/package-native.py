#!/usr/bin/env python3
"""Build the redistributable N4 npm runtime from pinned inputs."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

import linux_runtime
from runtime_notices import copy_runtime_notices


TOOLS = Path(__file__).resolve().parent
N4 = TOOLS.parents[1]
sys.path.insert(0, str(TOOLS.parent))
from source_archive import digest, download


MACOS_FLOOR = "13.0"
GLIBC_FLOOR = ".".join(map(str, linux_runtime.GLIBC_BASELINE))
LINUX_LLVM = "22"
FEATURES = ("host-audio", "native-decode", "skia-gpu")
TARGETS = {
    ("Darwin", "arm64"): ("darwin-arm64", "darwin", "arm64", "aarch64-apple-darwin"),
    ("Linux", "x86_64"): ("linux-x64-gnu", "linux", "x64", "x86_64-unknown-linux-gnu"),
}
FFMPEG_CONFIG = TOOLS.parent / "ffmpeg.json"
FFMPEG_PIN = json.loads(FFMPEG_CONFIG.read_text(encoding="utf-8"))
FFMPEG_VERSION = FFMPEG_PIN["version"]
FFMPEG_FOLDER = f"ffmpeg-{FFMPEG_VERSION}"
FFMPEG_SOURCE = f"{FFMPEG_FOLDER}.tar.xz"
SYSTEM_PATHS = ("/usr/lib/", "/System/Library/", "/Library/Apple/")
SOURCES = {
    FFMPEG_SOURCE: {
        "url": f"https://ffmpeg.org/releases/{FFMPEG_SOURCE}",
        "sha256": FFMPEG_PIN["sha256"],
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


def build_worker(source, build, prefix, jobs, rust_target, macos):
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", build / "cargo-target")).resolve()
    sdl_lib = prefix / "sdl2/lib"
    webp_lib = prefix / "webp/lib"
    ffmpeg_lib = prefix / "ffmpeg/lib"
    env = {**os.environ}
    for name in (
        "SKIA_SOURCE_DIR", "SKIA_LIBRARY_SEARCH_PATH", "SKIA_USE_SYSTEM_LIBRARIES",
        "DYLD_LIBRARY_PATH", "LD_LIBRARY_PATH", "CPATH", "RUSTFLAGS", "PKG_CONFIG_LIBDIR",
    ):
        env.pop(name, None)
    env.update(
        CARGO_TARGET_DIR=str(target_dir),
        FFMPEG_DIR=str(prefix / "ffmpeg"),
        WEBP_DIR=str(prefix / "webp"),
        LIBRARY_PATH=str(sdl_lib),
        PKG_CONFIG_PATH=str(sdl_lib / "pkgconfig"),
        FORCE_SKIA_BUILD="1",
        SKIA_NINJA_COMMAND=shutil.which("ninja"),
    )
    if macos:
        env.update(
            MACOSX_DEPLOYMENT_TARGET=MACOS_FLOOR,
            SDKROOT=output("xcrun", "--sdk", "macosx", "--show-sdk-path"),
            CC="/usr/bin/clang", CXX="/usr/bin/clang++",
        )
        link_args = [f"-Clink-arg=-Wl,-rpath,{directory}" for directory in (sdl_lib, webp_lib)]
    else:
        env.update(
            CC=f"clang-{LINUX_LLVM}", CXX=f"clang++-{LINUX_LLVM}",
            CLANG_PATH=shutil.which(f"clang-{LINUX_LLVM}"),
            LIBCLANG_PATH=f"/usr/lib/llvm-{LINUX_LLVM}/lib",
        )
        link_args = [
            f"-Clink-arg=-Wl,-rpath-link,{directory}" for directory in (sdl_lib, webp_lib, ffmpeg_lib)
        ]
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join((f"-Lnative={sdl_lib}", *link_args))
    subprocess.run([
        "cargo", "build", "--locked", "-p", "n4-engine", "--no-default-features",
        "--features", ",".join(FEATURES), "--release", "--target", rust_target,
        "--jobs", str(jobs), "--bin", "n4-host",
    ], check=True, cwd=source, env=env)
    metadata = json.loads(output(
        "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform",
        rust_target, "--no-default-features",
        "--features", ",".join(f"n4-engine/{feature}" for feature in FEATURES),
        cwd=source, env=env,
    ))
    return target_dir / rust_target / "release/n4-host", metadata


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


def stage_runtime(source, package, host, prefix, macos):
    native = package / "native"
    if not macos:
        dump(package / "native-closure.json", linux_runtime.stage_runtime(native, host, prefix, digest))
        return
    script = source / "hosts/electron/package-macos.py"
    spec = importlib.util.spec_from_file_location("n4_electron_packager", script)
    relocator = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(relocator)
    relocator.copy_runtime(host, native, media_bin=prefix / "ffmpeg/bin")
    dump(package / "native-closure.json", audit_runtime(native, relocator))


def copy_media_notices(source, extracted, downloads, package):
    third = package / "third-party"
    for name, folder, files in (
        ("ffmpeg", FFMPEG_FOLDER, ("COPYING.LGPLv2.1", "LICENSE.md")),
        ("sdl2", "SDL2-2.32.10", ("LICENSE.txt",)),
        ("webp", "libwebp-1.6.0", ("COPYING", "PATENTS")),
    ):
        destination = third / name
        destination.mkdir(parents=True)
        for file in files:
            shutil.copyfile(extracted / folder / file, destination / file)
    shutil.copyfile(downloads / FFMPEG_SOURCE, third / "ffmpeg" / FFMPEG_SOURCE)
    shutil.copyfile(TOOLS / "build-native-deps.sh", third / "build-native-deps.sh")
    shutil.copyfile(FFMPEG_CONFIG, third / FFMPEG_CONFIG.name)
    dump(third / "native-sources.json", SOURCES)
    shutil.copyfile(source / "LICENSE", package / "LICENSE")
    (package / "THIRD_PARTY_NOTICES.md").write_text(
        f"""# Third-party notices

N4 is distributed under the Apache License, Version 2.0. See LICENSE.

This package dynamically links FFmpeg {FFMPEG_VERSION} under the GNU Lesser General
Public License, version 2.1 or later. The exact matching unmodified source is
included in third-party/ffmpeg. The build recipe and its pin are in
third-party/build-native-deps.sh and third-party/ffmpeg.json. The recipe
disables GPL and nonfree components.

The package includes SDL 2.32.10 under the zlib license and libwebp 1.6.0 under
its BSD-style license with the upstream patent notice. See third-party/sdl2,
third-party/webp, and third-party/native-sources.json.

The Cargo dependency list, Rust notices, and Skia notices are in
third-party/rust-skia.
""",
        encoding="utf-8",
    )


def pack_runtime(package, work, build, version, out, target, system, arch):
    package_name = f"@nothing-sdk/n4-{target}"
    macos = system == "darwin"
    manifest = {
        "name": package_name, "version": version, "license": "Apache-2.0",
        "description": f"N4 native editor runtime for {target}",
        "os": [system], "cpu": [arch], "exports": {"./package.json": "./package.json"},
        "files": ["native", "native-closure.json", "third-party", "THIRD_PARTY_NOTICES.md", "native-build.json"],
        "publishConfig": {"access": "public", "tag": "next"},
        "repository": {"type": "git", "url": "git+https://github.com/gridaco/nothing.git", "directory": "n4"},
    }
    if not macos:
        manifest["libc"] = ["glibc"]
    dump(package / "package.json", manifest)
    packed, = json.loads(output(
        "npm", "pack", str(package), "--ignore-scripts", "--json",
        "--pack-destination", work, "--cache", build / "npm-cache",
    ))
    if packed["name"] != package_name or packed["version"] != version:
        raise ValueError("Unexpected native tarball identity")
    expected = {
        "native/n4-host", "native/ffmpeg", "native/ffprobe", "native/n4-runtime.json",
        "native-build.json", "native-closure.json", "third-party/build-native-deps.sh",
        f"third-party/{FFMPEG_CONFIG.name}", f"third-party/ffmpeg/{FFMPEG_SOURCE}",
    }
    expected.update(entry["path"] for entry in json.loads((package / "native-closure.json").read_text(encoding="utf-8")))
    packed_files = {entry["path"] for entry in packed["files"]}
    if not expected <= packed_files:
        raise ValueError(f"Files missing from native tarball: {sorted(expected - packed_files)}")
    out.mkdir(parents=True, exist_ok=True)
    result = out / packed["filename"]
    with (work / packed["filename"]).open("rb") as tarball, result.open("xb") as destination:
        shutil.copyfileobj(tarball, destination)
    return result


def package_native(source, version, out, build):
    try:
        target, system, arch, rust_target = TARGETS[(platform.system(), platform.machine())]
    except KeyError as error:
        raise ValueError("The npm native runtime requires Apple Silicon macOS or Linux x86-64 with glibc") from error
    macos = system == "darwin"
    jobs = int(os.environ.get("N4_BUILD_JOBS", os.cpu_count() or 1))
    if jobs < 1:
        raise ValueError("N4_BUILD_JOBS must be positive")
    platform_tools = ("xcrun",) if macos else (
        "clang", "clang++", f"clang-{LINUX_LLVM}", f"clang++-{LINUX_LLVM}",
        "nasm", "patchelf", "readelf",
    )
    for tool in ("cmake", "ninja", "pkg-config", "cargo", "npm", *platform_tools):
        if not shutil.which(tool):
            raise ValueError(f"Required build tool is missing: {tool}")
    revision = output("git", "-C", source, "rev-parse", "HEAD")
    minimum = {"minimumMacOS": MACOS_FLOOR} if macos else {"minimumGlibc": GLIBC_FLOOR}
    build_sdk = (
        output("xcrun", "--sdk", "macosx", "--show-sdk-version") if macos
        else output("getconf", "GNU_LIBC_VERSION")
    )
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
        subprocess.run([
            "bash", TOOLS / "build-native-deps.sh", extracted, work / "native-build",
            prefix, str(jobs), FFMPEG_CONFIG,
        ], check=True, env={**os.environ, "MACOSX_DEPLOYMENT_TARGET": MACOS_FLOOR})
        host, metadata = build_worker(source, build, prefix, jobs, rust_target, macos)

        package = work / "package"
        package.mkdir()
        stage_runtime(source, package, host, prefix, macos)
        copy_media_notices(source, extracted, downloads, package)
        copy_runtime_notices(
            metadata, package / "third-party/rust-skia", TOOLS / "rust-notice-sources.json",
            downloads, download, rust_target,
        )
        dump(package / "native/n4-runtime.json", {
            "version": version, "target": target, "platform": system, "arch": arch,
            **minimum, "protocol": 6, "ffmpeg": FFMPEG_VERSION,
            "mpeg4Export": False, "sourceRevision": revision,
        })
        dump(package / "native-build.json", {
            "nothingCommit": revision, "target": rust_target, **minimum, "buildSDK": build_sdk,
            "rust": output("rustc", "--version", cwd=source),
            "compiler": output("/usr/bin/clang" if macos else f"clang-{LINUX_LLVM}", "--version").splitlines()[0],
            "cargoLockSha256": digest(source / "Cargo.lock"),
            "engineCargoFeatures": list(FEATURES),
        })
        print(pack_runtime(package, work, build, version, out, target, system, arch))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--version", required=True)
    cli.add_argument("--output", type=Path, required=True)
    cli.add_argument("--build-dir", type=Path, required=True)
    args = cli.parse_args()
    package_native(N4, args.version, args.output.resolve(), args.build_dir.resolve())
