#!/usr/bin/env python3
"""Build the redistributable Nothing npm runtime from pinned inputs."""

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
import windows_runtime
from runtime_notices import copy_runtime_notices


TOOLS = Path(__file__).resolve().parent
RUNTIME = TOOLS.parents[1]
sys.path.insert(0, str(TOOLS.parent))
from source_archive import digest, download


MACOS_FLOOR = "13.0"
GLIBC_FLOOR = ".".join(map(str, linux_runtime.GLIBC_BASELINE))
LINUX_LLVM = "22"
FEATURES = ("host-audio", "native-decode", "skia-gpu")
WINDOWS_FEATURES = ("host-audio", "native-decode", "wgpu/dx12")
EXECUTABLES = ("n4-host", "n4", "nothing-host", "nothing")
TARGETS = {
    ("Darwin", "arm64"): ("darwin-arm64", "darwin", "arm64", "aarch64-apple-darwin"),
    ("Linux", "x86_64"): ("linux-x64-gnu", "linux", "x64", "x86_64-unknown-linux-gnu"),
    ("Windows", "AMD64"): ("win32-x64", "win32", "x64", "x86_64-pc-windows-msvc"),
}
PACKAGE_SETS = json.loads((RUNTIME.parent / "sdk/js/package-sets.json").read_text(encoding="utf-8"))
FFMPEG_CONFIG = TOOLS.parent / "ffmpeg.json"
FFMPEG_PIN = json.loads(FFMPEG_CONFIG.read_text(encoding="utf-8"))
FFMPEG_VERSION = FFMPEG_PIN["version"]
FFMPEG_FOLDER = f"ffmpeg-{FFMPEG_VERSION}"
FFMPEG_SOURCE = f"{FFMPEG_FOLDER}.tar.xz"
X264_CONFIG = TOOLS / "x264.json"
X264_PIN = json.loads(X264_CONFIG.read_text(encoding="utf-8"))
X264_SNAPSHOT = X264_PIN["snapshot"]
X264_FOLDER = f"x264-{X264_SNAPSHOT}"
X264_SOURCE = f"x264_{X264_SNAPSHOT}.orig.tar.xz"
EXPORT_HELPER = "ffmpeg-n4-export"
SYSTEM_PATHS = ("/usr/lib/", "/System/Library/", "/Library/Apple/")
SOURCES = {
    FFMPEG_SOURCE: {
        "url": f"https://ffmpeg.org/releases/{FFMPEG_SOURCE}",
        "sha256": FFMPEG_PIN["sha256"],
        "license": "LGPL-2.1-or-later for the playback build; GPL-2.0-or-later for the export build",
    },
    X264_SOURCE: {
        "url": f"https://deb.debian.org/debian/pool/main/x/x264/{X264_SOURCE}",
        "sha256": X264_PIN["sha256"],
        "license": "GPL-2.0-or-later",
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


def build_executables(source, build, prefix, jobs, rust_target, system, features):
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
    if system == "darwin":
        env.update(
            MACOSX_DEPLOYMENT_TARGET=MACOS_FLOOR,
            SDKROOT=output("xcrun", "--sdk", "macosx", "--show-sdk-path"),
            CC="/usr/bin/clang", CXX="/usr/bin/clang++",
        )
        link_args = [f"-Clink-arg=-Wl,-rpath,{directory}" for directory in (sdl_lib, webp_lib)]
    elif system == "linux":
        env.update(
            CC=f"clang-{LINUX_LLVM}", CXX=f"clang++-{LINUX_LLVM}",
            CLANG_PATH=shutil.which(f"clang-{LINUX_LLVM}"),
            LIBCLANG_PATH=f"/usr/lib/llvm-{LINUX_LLVM}/lib",
        )
        link_args = [
            f"-Clink-arg=-Wl,-rpath-link,{directory}" for directory in (sdl_lib, webp_lib, ffmpeg_lib)
        ]
    else:
        # Avoid using different C/C++ compilers for the MSVC Skia bindings and
        # the C media adapters. Both are selected by the native toolchains.
        for name in ("CC", "CXX"):
            env.pop(name, None)
        # Skia clones source dependencies inside Cargo's registry. Some of
        # their file names exceed Git for Windows' default path limit there.
        git_config_count = int(env.get("GIT_CONFIG_COUNT", "0"))
        env[f"GIT_CONFIG_KEY_{git_config_count}"] = "core.longpaths"
        env[f"GIT_CONFIG_VALUE_{git_config_count}"] = "true"
        env["GIT_CONFIG_COUNT"] = str(git_config_count + 1)
        link_args = []
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join((f"-Lnative={sdl_lib}", *link_args))
    # skia-bindings invokes curl directly for Dawn's pinned sources. Match
    # contributor CI so transient 503s retry even with macOS curl --fail.
    curl_home = build / "skia-curl"
    curl_home.mkdir(exist_ok=True)
    (curl_home / ".curlrc").write_text("http1.1\nretry = 8\nretry-max-time = 300\n", encoding="ascii")
    env["CURL_HOME"] = str(curl_home)
    subprocess.run([
        "cargo", "build", "--locked", "-p", "nothing-engine", "--no-default-features",
        "--features", ",".join(features), "--release", "--target", rust_target,
        "--jobs", str(jobs),
        *(arg for name in EXECUTABLES for arg in ("--bin", name)),
    ], check=True, cwd=source, env=env)
    metadata = json.loads(output(
        "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform",
        rust_target, "--no-default-features",
        "--features", ",".join(feature if "/" in feature else f"nothing-engine/{feature}" for feature in features),
        cwd=source, env=env,
    ))
    suffix = ".exe" if system == "win32" else ""
    release = target_dir / rust_target / "release"
    return tuple(release / f"{name}{suffix}" for name in EXECUTABLES), metadata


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
            if file.name == EXPORT_HELPER:
                raise ValueError(f"The MP4 export helper links a non-system library: {dep}")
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
    if not {*EXECUTABLES, "ffmpeg", "ffprobe", EXPORT_HELPER} <= names or not all(
        any(name.startswith(stem) for name in names)
        for stem in ("libavcodec", "libSDL2", "libwebpdemux")
    ):
        raise ValueError(f"Incomplete runtime closure: {sorted(names)}")
    return records


def stage_runtime(source, package, executables, prefix, system):
    native = package / "native"
    suffix = ".exe" if system == "win32" else ""
    export_helper = prefix / "export/bin" / f"{EXPORT_HELPER}{suffix}"
    if system == "win32":
        records = windows_runtime.stage_runtime(native, executables, prefix, export_helper, digest)
    elif system == "linux":
        records = linux_runtime.stage_runtime(native, executables, prefix, export_helper, digest)
    else:
        script = source / "hosts/electron/package-macos.py"
        spec = importlib.util.spec_from_file_location("nothing_electron_packager", script)
        relocator = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(relocator)
        host, cli, *canonical = executables
        relocator.copy_runtime(
            host, native, media_bin=prefix / "ffmpeg/bin", cli=cli,
            extra_executables=canonical,
        )
        shutil.copy2(export_helper, native / export_helper.name)
        subprocess.run(["codesign", "--force", "--sign", "-", native / export_helper.name], check=True)
        records = audit_runtime(native, relocator)
    dump(package / "native-closure.json", records)
    return records


def copy_media_notices(source, extracted, export_sources, downloads, package):
    third = package / "third-party"
    for name, folder, files in (
        ("ffmpeg", FFMPEG_FOLDER, ("COPYING.LGPLv2.1", "COPYING.GPLv2", "LICENSE.md")),
        ("sdl2", "SDL2-2.32.10", ("LICENSE.txt",)),
        ("webp", "libwebp-1.6.0", ("COPYING", "PATENTS")),
    ):
        destination = third / name
        destination.mkdir(parents=True)
        for file in files:
            shutil.copyfile(extracted / folder / file, destination / file)
    shutil.copyfile(downloads / FFMPEG_SOURCE, third / "ffmpeg" / FFMPEG_SOURCE)
    x264 = third / "x264"
    x264.mkdir()
    for file in ("COPYING", "AUTHORS"):
        shutil.copyfile(export_sources / X264_FOLDER / file, x264 / file)
    shutil.copyfile(downloads / X264_SOURCE, x264 / X264_SOURCE)
    for file in (TOOLS / "build-native-deps.sh", TOOLS / "build-export-helper.sh", X264_CONFIG):
        shutil.copyfile(file, third / file.name)
    shutil.copyfile(FFMPEG_CONFIG, third / FFMPEG_CONFIG.name)
    dump(third / "native-sources.json", SOURCES)
    shutil.copyfile(source / "LICENSE", package / "LICENSE")
    (package / "THIRD_PARTY_NOTICES.md").write_text(
        f"""# Third-party notices

Nothing is distributed under the Apache License, Version 2.0. See LICENSE.

The worker, CLI, and playback tools use FFmpeg {FFMPEG_VERSION} under the GNU Lesser General
Public License, version 2.1 or later. The playback build recipe and its pin are
in third-party/build-native-deps.sh and third-party/ffmpeg.json.

Nothing includes an FFmpeg {FFMPEG_VERSION} executable built with x264 {X264_SNAPSHOT}
for H.264/AAC MP4 export. The executable is native/ffmpeg-n4-export (.exe on
Windows), distributed under the GNU General Public License, version 2 or later.
The corresponding source archives, licenses, and notices are in
third-party/ffmpeg and third-party/x264. See third-party/build-export-helper.sh
for the build recipe and third-party/native-sources.json for the archive pins.
Gridaco grants no license to third-party codec patents. Additional licensing
requirements may apply depending on your use and jurisdiction.

The package includes SDL 2.32.10 under the zlib license and libwebp 1.6.0 under
its BSD-style license with the upstream patent notice. See third-party/sdl2,
third-party/webp, and third-party/native-sources.json.

The Cargo dependency list, Rust notices, and Skia notices are in
third-party/rust-skia.
""",
        encoding="utf-8",
    )


def pack_runtime(package, work, build, version, out, target, system, arch, package_set="legacy"):
    package_name = PACKAGE_SETS[package_set]["runtimes"][target]
    metadata = json.loads((TOOLS / "npm-metadata.json").read_text(encoding="utf-8"))
    repository = metadata["repository"]
    manifest = {
        "name": package_name, "version": version, "license": "SEE LICENSE IN THIRD_PARTY_NOTICES.md",
        "description": f"Nothing native editor worker, CLI, and media tools for {target}.",
        "keywords": metadata["keywords"]["native"],
        "homepage": metadata["homepage"],
        "bugs": {"url": f"{repository}/issues"},
        "os": [system], "cpu": [arch], "exports": {"./package.json": "./package.json"},
        "files": ["native", "native-closure.json", "third-party", "THIRD_PARTY_NOTICES.md", "native-build.json"],
        "publishConfig": {"access": "public", "tag": output("node", TOOLS / "channels.mjs", version)},
        "repository": {"type": "git", "url": f"git+{repository}.git", "directory": "runtime"},
    }
    if system == "linux":
        manifest["libc"] = ["glibc"]
    dump(package / "package.json", manifest)
    if system == "win32":
        node = Path(shutil.which("node"))
        npm = [node, os.environ.get("N4_NPM_CLI", node.parent / "node_modules/npm/bin/npm-cli.js")]
    else:
        npm = ["npm"]
    packed, = json.loads(output(
        *npm, "pack", str(package), "--ignore-scripts", "--json",
        "--pack-destination", work, "--cache", build / "npm-cache",
    ))
    if packed["name"] != package_name or packed["version"] != version:
        raise ValueError("Unexpected native tarball identity")
    suffix = ".exe" if system == "win32" else ""
    expected = {
        *(f"native/{name}{suffix}" for name in EXECUTABLES),
        f"native/ffmpeg{suffix}", f"native/ffprobe{suffix}",
        f"native/{EXPORT_HELPER}{suffix}", "native/n4-runtime.json",
        "native-build.json", "native-closure.json", "LICENSE", "THIRD_PARTY_NOTICES.md",
        "third-party/native-sources.json", "third-party/build-native-deps.sh", "third-party/build-export-helper.sh",
        "third-party/ffmpeg/COPYING.GPLv2", "third-party/ffmpeg/COPYING.LGPLv2.1", "third-party/ffmpeg/LICENSE.md",
        "third-party/x264/COPYING", "third-party/x264/AUTHORS",
        f"third-party/{FFMPEG_CONFIG.name}", f"third-party/ffmpeg/{FFMPEG_SOURCE}",
        f"third-party/{X264_CONFIG.name}", f"third-party/x264/{X264_SOURCE}",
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


def package_native(source, version, out, build, package_set="legacy"):
    host_system, host_arch = platform.system(), platform.machine()
    if host_system == "Windows":
        host_arch = host_arch.upper()
    try:
        target, system, arch, rust_target = TARGETS[(host_system, host_arch)]
    except KeyError as error:
        raise ValueError("The npm native runtime requires macOS arm64, Linux x64 GNU, or Windows x64") from error
    jobs = int(os.environ.get("N4_BUILD_JOBS", os.cpu_count() or 1))
    if jobs < 1:
        raise ValueError("N4_BUILD_JOBS must be positive")
    if system == "win32":
        platform_tools = ("clang", "clang++", "cl.exe", "dumpbin.exe", "node")
    elif system == "darwin":
        platform_tools = ("pkg-config", "npm", "xcrun")
    else:
        platform_tools = (
            "pkg-config", "npm", "clang", "clang++", f"clang-{LINUX_LLVM}", f"clang++-{LINUX_LLVM}",
            "nasm", "patchelf", "readelf",
        )
    for tool in ("cmake", "ninja", "cargo", *platform_tools):
        if not shutil.which(tool):
            raise ValueError(f"Required build tool is missing: {tool}")
    revision = output("git", "-C", source, "rev-parse", "HEAD")
    build_env = {**os.environ}
    recipe = ["bash"]
    features = FEATURES
    if system == "win32":
        msys_bash = os.environ.get("N4_MSYS_BASH", "")
        if not Path(msys_bash).is_file() or not all(os.environ.get(name) for name in (
            "N4_MSVC_BIN", "VCToolsVersion", "WindowsSDKVersion",
        )):
            raise ValueError("Use an MSVC x64 developer shell with N4_MSVC_BIN and N4_MSYS_BASH set")
        recipe = [
            msys_bash, "-lc", 'exec bash "$(cygpath -u "$1")" "${@:2}"', "--",
        ]
        build_env["MSYS2_PATH_TYPE"] = "inherit"
        platform_requirements = {}
        build_sdk = os.environ["WindowsSDKVersion"].rstrip("\\/")
        compiler = "MSVC " + os.environ["VCToolsVersion"]
        features = WINDOWS_FEATURES
    elif system == "darwin":
        build_env["MACOSX_DEPLOYMENT_TARGET"] = MACOS_FLOOR
        platform_requirements = {"minimumMacOS": MACOS_FLOOR}
        build_sdk = output("xcrun", "--sdk", "macosx", "--show-sdk-version")
        compiler = output("/usr/bin/clang", "--version").splitlines()[0]
    else:
        platform_requirements = {"minimumGlibc": GLIBC_FLOOR}
        build_sdk = output("getconf", "GNU_LIBC_VERSION")
        build_env.update(CC=f"clang-{LINUX_LLVM}", CXX=f"clang++-{LINUX_LLVM}")
        compiler = output(f"clang-{LINUX_LLVM}", "--version").splitlines()[0]
    downloads = build / "downloads"
    build.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=build) as temporary:
        work = Path(temporary)
        extracted = work / "sources"
        export_sources = work / "export-sources"
        prefix = build / "prefix"
        for name, pin in SOURCES.items():
            archive = download(downloads, name, pin["url"], pin["sha256"])
            with tarfile.open(archive) as tar:
                tar.extractall(export_sources if name == X264_SOURCE else extracted, filter="data")
        with tarfile.open(downloads / FFMPEG_SOURCE) as tar:
            tar.extractall(export_sources, filter="data")
        subprocess.run([
            *recipe, TOOLS / "build-native-deps.sh",
            extracted, work / "native-build", prefix, str(jobs), FFMPEG_CONFIG,
        ], check=True, env=build_env)
        subprocess.run([
            *recipe, TOOLS / "build-export-helper.sh",
            export_sources, work / "export-build", prefix / "export", str(jobs), FFMPEG_CONFIG,
        ], check=True, env=build_env)
        executables, metadata = build_executables(source, build, prefix, jobs, rust_target, system, features)

        package = work / "package"
        package.mkdir()
        records = stage_runtime(source, package, executables, prefix, system)
        if system == "win32":
            crt = sorted({name for record in records for name in record["visualCppRuntime"]})
            platform_requirements["visualCppRuntime"] = crt
        copy_media_notices(source, extracted, export_sources, downloads, package)
        copy_runtime_notices(
            metadata, package / "third-party/rust-skia", TOOLS / "rust-notice-sources.json",
            downloads, download, rust_target,
        )
        dump(package / "native/n4-runtime.json", {
            "version": version, "target": target, "platform": system, "arch": arch,
            **platform_requirements, "protocol": 6, "ffmpeg": FFMPEG_VERSION,
            "mpeg4Export": True, "sourceRevision": revision,
        })
        dump(package / "native-build.json", {
            "nothingCommit": revision, "target": rust_target, **platform_requirements, "buildSDK": build_sdk,
            "rust": output("rustc", "--version", cwd=source),
            "compiler": compiler,
            "cargoLockSha256": digest(source / "Cargo.lock"),
            "engineCargoFeatures": list(features),
        })
        print(pack_runtime(package, work, build, version, out, target, system, arch, package_set))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--version", required=True)
    cli.add_argument("--output", type=Path, required=True)
    cli.add_argument("--build-dir", type=Path, required=True)
    cli.add_argument("--package-set", choices=PACKAGE_SETS, default="legacy")
    args = cli.parse_args()
    package_native(RUNTIME, args.version, args.output.resolve(), args.build_dir.resolve(), args.package_set)
