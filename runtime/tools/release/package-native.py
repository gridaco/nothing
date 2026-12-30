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
import tomllib

import linux_runtime
import openusd_macos
import windows_runtime
from runtime_notices import copy_runtime_notices, runtime_packages


TOOLS = Path(__file__).resolve().parent
RUNTIME = TOOLS.parents[1]
sys.path.insert(0, str(TOOLS.parent))
from source_archive import digest, download


MACOS_FLOOR = "13.0"
AFTERGLOW = ("main.nothing", "paint.usda", "set.usdc")
GLIBC_FLOOR = ".".join(map(str, linux_runtime.GLIBC_BASELINE))
LINUX_LLVM = "22"
FEATURES = ("host-audio", "native-decode")
EXECUTABLES = ("nothing-host", "nothing")
TARGETS = {
    ("Darwin", "arm64"): ("darwin-arm64", "darwin", "arm64", "aarch64-apple-darwin"),
    ("Linux", "x86_64"): ("linux-x64-gnu", "linux", "x64", "x86_64-unknown-linux-gnu"),
    ("Windows", "AMD64"): ("win32-x64", "win32", "x64", "x86_64-pc-windows-msvc"),
}
NATIVE_PACKAGES = json.loads((RUNTIME.parent / "sdk/js/native-packages.json").read_text(encoding="utf-8"))["runtimes"]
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
EXPORT_HELPER = "ffmpeg-nothing-export"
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


def release_rust_version(source):
    # Check before building native dependencies. A rustup override or a
    # system compiler earlier on PATH can bypass the workspace pin.
    with (source / "rust-toolchain.toml").open("rb") as file:
        pin = tomllib.load(file)["toolchain"]["channel"]
    compiler = os.getenv("RUSTC") or os.getenv("CARGO_BUILD_RUSTC") or "rustc"
    rust = output(compiler, "--version", cwd=source)
    cargo = output("cargo", "--version", cwd=source)
    if rust.split()[:2] != ["rustc", pin] or cargo.split()[:2] != ["cargo", pin]:
        raise ValueError(f"Expected Rust {pin} from {source / 'rust-toolchain.toml'}, got {rust} and {cargo}")
    return rust


def features(system):
    return (*FEATURES, "openusd", "n3") if system == "darwin" else FEATURES


def check_renderers(system, names):
    """Check normal dependencies, independent of other workspace members and tests."""
    studio = {"nothing-spatial-n3", "n3-render"}
    allowed = studio if system == "darwin" else set()
    renderers = studio | {"nothing-spatial-wgpu", "nothing-spatial-cycles", "cycles-rs"}
    actual = names & renderers
    if actual != allowed:
        raise ValueError(f"Expected 3D renderers {sorted(allowed)} on {system}, got {sorted(actual)}")


def build_executables(source, build, prefix, jobs, rust_target, system, sdk=None):
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", build / "cargo-target")).resolve()
    sdl_lib = prefix / "sdl2/lib"
    webp_lib = prefix / "webp/lib"
    ffmpeg_lib = prefix / "ffmpeg/lib"
    env = {**os.environ}
    for name in ("DYLD_LIBRARY_PATH", "LD_LIBRARY_PATH", "CPATH", "RUSTFLAGS", "PKG_CONFIG_LIBDIR"):
        env.pop(name, None)
    env.update(
        CARGO_TARGET_DIR=str(target_dir),
        FFMPEG_DIR=str(prefix / "ffmpeg"),
        WEBP_DIR=str(prefix / "webp"),
        LIBRARY_PATH=str(sdl_lib),
        PKG_CONFIG_PATH=str(sdl_lib / "pkgconfig"),
    )
    if system == "darwin":
        env.update(
            OPENUSD_DIR=str(sdk),
            MACOSX_DEPLOYMENT_TARGET=MACOS_FLOOR,
            SDKROOT=output("xcrun", "--sdk", "macosx", "--show-sdk-path"),
            CC="/usr/bin/clang", CXX="/usr/bin/clang++",
        )
        link_args = [f"-Clink-arg=-Wl,-rpath,{directory}" for directory in (sdl_lib, webp_lib)]
    elif system == "linux":
        env.update(CC=f"clang-{LINUX_LLVM}", CXX=f"clang++-{LINUX_LLVM}")
        link_args = [
            f"-Clink-arg=-Wl,-rpath-link,{directory}" for directory in (sdl_lib, webp_lib, ffmpeg_lib)
        ]
    else:
        # The media adapters in C take the compiler of the MSVC shell.
        for name in ("CC", "CXX"):
            env.pop(name, None)
        link_args = []
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join((f"-Lnative={sdl_lib}", *link_args))
    subprocess.run([
        "cargo", "build", "--locked", "-p", "nothing-engine", "--no-default-features",
        "--features", ",".join(features(system)), "--release", "--target", rust_target,
        "--jobs", str(jobs),
        *(arg for name in EXECUTABLES for arg in ("--bin", name)),
    ], check=True, cwd=source, env=env)
    metadata = json.loads(output(
        "cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform",
        rust_target, "--no-default-features",
        "--features", ",".join(f"nothing-engine/{feature}" for feature in features(system)),
        cwd=source, env=env,
    ))
    check_renderers(system, {p["name"] for group in runtime_packages(metadata) for p in group})
    suffix = ".exe" if system == "win32" else ""
    release = target_dir / rust_target / "release"
    return tuple(release / f"{name}{suffix}" for name in EXECUTABLES), metadata


def audit_runtime(native, relocator):
    records = []
    paths = sorted(native.rglob("*"))
    floor = (*map(int, MACOS_FLOOR.split(".")), 0)
    for file in paths:
        if file.is_dir() and not file.is_symlink():
            continue
        if file.is_symlink() or not file.is_file():
            raise ValueError(f"Unexpected runtime member: {file}")
        if file.is_relative_to(native / "sdk"):
            name = file.relative_to(native / "sdk").as_posix()
            if openusd_macos.SCHEMA.fullmatch(name):
                records.append({
                    "path": file.relative_to(native.parent).as_posix(),
                    "bytes": file.stat().st_size, "sha256": digest(file), "kind": "usd-schema",
                })
                continue
            if not openusd_macos.LIBRARY.fullmatch(name):
                raise ValueError(f"Unexpected OpenUSD dependency: {name}")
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
    if not {*EXECUTABLES, "ffmpeg", "ffprobe", EXPORT_HELPER, "libusd_usdShade.dylib", "generatedSchema.usda"} <= names or not all(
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
        relocator.copy_runtime(
            native, {executable.name: executable for executable in executables},
            host=executables[0], media_bin=prefix / "ffmpeg/bin",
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
for H.264/AAC MP4 export. The executable is native/ffmpeg-nothing-export (.exe on
Windows), distributed under the GNU General Public License, version 2 or later.
The corresponding source archives, licenses, and notices are in
third-party/ffmpeg and third-party/x264. See third-party/build-export-helper.sh
for the build recipe and third-party/native-sources.json for the archive pins.
Gridaco grants no license to third-party codec patents. Additional licensing
requirements may apply depending on your use and jurisdiction.

The package includes SDL 2.32.10 under the zlib license and libwebp 1.6.0 under
its BSD-style license with the upstream patent notice. See third-party/sdl2,
third-party/webp, and third-party/native-sources.json.

The Cargo dependency list and the notices of its crates are in third-party/rust.
Nothing's search for installed fonts follows code of Skia. Its notice is
third-party/rust/nothing-installed-fonts/NOTICE.md.
""",
        encoding="utf-8",
    )


def pack_runtime(package, work, build, version, out, target, system, arch):
    package_name = NATIVE_PACKAGES[target]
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
    if system == "darwin":
        manifest["files"].append("examples/afterglow")
    if system == "linux":
        manifest["libc"] = ["glibc"]
    dump(package / "package.json", manifest)
    if system == "win32":
        node = Path(shutil.which("node"))
        npm = [node, os.environ.get("NOTHING_NPM_CLI", node.parent / "node_modules/npm/bin/npm-cli.js")]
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
        f"native/{EXPORT_HELPER}{suffix}", "native/nothing-runtime.json",
        "native-build.json", "native-closure.json", "LICENSE", "THIRD_PARTY_NOTICES.md",
        "third-party/native-sources.json", "third-party/build-native-deps.sh", "third-party/build-export-helper.sh",
        "third-party/ffmpeg/COPYING.GPLv2", "third-party/ffmpeg/COPYING.LGPLv2.1", "third-party/ffmpeg/LICENSE.md",
        "third-party/x264/COPYING", "third-party/x264/AUTHORS",
        f"third-party/{FFMPEG_CONFIG.name}", f"third-party/ffmpeg/{FFMPEG_SOURCE}",
        f"third-party/{X264_CONFIG.name}", f"third-party/x264/{X264_SOURCE}",
        "third-party/rust/cargo-dependencies.txt", "third-party/rust/nothing-installed-fonts/NOTICE.md",
    }
    if system == "darwin":
        expected.update({
            *(f"examples/afterglow/{file}" for file in AFTERGLOW),
            "examples/afterglow/CC0-1.0.txt",
            "third-party/openusd/openusd-macos.json",
            "third-party/openusd/openusd/info/licenses/LICENSE.txt",
            "third-party/rust/cargo/n3-render@0.1.0/LICENSE",
            "third-party/rust/cargo/n3-render@0.1.0/openpbr/LICENSE",
        })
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
    host_system, host_arch = platform.system(), platform.machine()
    if host_system == "Windows":
        host_arch = host_arch.upper()
    try:
        target, system, arch, rust_target = TARGETS[(host_system, host_arch)]
    except KeyError as error:
        raise ValueError("The npm native runtime requires macOS arm64, Linux x64 GNU, or Windows x64") from error
    jobs = int(os.environ.get("NOTHING_BUILD_JOBS", os.cpu_count() or 1))
    if jobs < 1:
        raise ValueError("NOTHING_BUILD_JOBS must be positive")
    if system == "win32":
        platform_tools = ("cl.exe", "dumpbin.exe", "node")
    elif system == "darwin":
        platform_tools = ("pkg-config", "npm", "xcrun", "zstd")
    else:
        platform_tools = (
            "pkg-config", "npm", "clang", "clang++", f"clang-{LINUX_LLVM}", f"clang++-{LINUX_LLVM}",
            "nasm", "patchelf", "readelf",
        )
    for tool in ("cmake", "ninja", "cargo", *platform_tools):
        if not shutil.which(tool):
            raise ValueError(f"Required build tool is missing: {tool}")
    rust = release_rust_version(source)
    revision = output("git", "-C", source, "rev-parse", "HEAD")
    build_env = {**os.environ}
    recipe = ["bash"]
    if system == "win32":
        msys_bash = os.environ.get("NOTHING_MSYS_BASH", "")
        if not Path(msys_bash).is_file() or not all(os.environ.get(name) for name in (
            "NOTHING_MSVC_BIN", "VCToolsVersion", "WindowsSDKVersion",
        )):
            raise ValueError("Use an MSVC x64 developer shell with NOTHING_MSVC_BIN and NOTHING_MSYS_BASH set")
        recipe = [
            msys_bash, "-lc", 'exec bash "$(cygpath -u "$1")" "${@:2}"', "--",
        ]
        build_env["MSYS2_PATH_TYPE"] = "inherit"
        platform_requirements = {}
        build_sdk = os.environ["WindowsSDKVersion"].rstrip("\\/")
        compiler = "MSVC " + os.environ["VCToolsVersion"]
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
        package = work / "package"
        package.mkdir()
        sdk = None
        if system == "darwin":
            sdk = work / "openusd"
            openusd_macos.provision(sdk, package / "third-party/openusd", downloads, download)
        executables, metadata = build_executables(source, build, prefix, jobs, rust_target, system, sdk)

        records = stage_runtime(source, package, executables, prefix, system)
        if system == "win32":
            crt = sorted({name for record in records for name in record["visualCppRuntime"]})
            platform_requirements["visualCppRuntime"] = crt
        copy_media_notices(source, extracted, export_sources, downloads, package)
        if system == "darwin":
            example = package / "examples/afterglow"
            example.mkdir(parents=True)
            for file in AFTERGLOW:
                shutil.copyfile(source / "examples/afterglow/studio" / file, example / file)
            shutil.copyfile(source / "LICENSES/CC0-1.0.txt", example / "CC0-1.0.txt")
            with (package / "THIRD_PARTY_NOTICES.md").open("a", encoding="utf-8") as notices:
                notices.write("""
The Apple silicon build includes N3 with Adobe OpenPBR and the MaterialX
noise function. See third-party/rust/cargo/n3-render@0.1.0. The OpenUSD
reader and its dependencies are listed with notices and archive pins in
third-party/openusd.

The original Afterglow example in examples/afterglow is dedicated to
the public domain under CC0 1.0. See examples/afterglow/CC0-1.0.txt.
""")
        copy_runtime_notices(
            metadata, package / "third-party/rust", TOOLS / "rust-notice-sources.json",
            downloads, download, rust_target,
        )
        dump(package / "native/nothing-runtime.json", {
            "version": version, "target": target, "platform": system, "arch": arch,
            **platform_requirements, "protocol": 6, "ffmpeg": FFMPEG_VERSION,
            "mpeg4Export": True, "sourceRevision": revision,
        })
        dump(package / "native-build.json", {
            "nothingCommit": revision, "target": rust_target, **platform_requirements, "buildSDK": build_sdk,
            "rust": rust,
            "compiler": compiler,
            "cargoLockSha256": digest(source / "Cargo.lock"),
            "engineCargoFeatures": list(features(system)),
        })
        print(pack_runtime(package, work, build, version, out, target, system, arch))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--version", required=True)
    cli.add_argument("--output", type=Path, required=True)
    cli.add_argument("--build-dir", type=Path, required=True)
    args = cli.parse_args()
    package_native(RUNTIME, args.version, args.output.resolve(), args.build_dir.resolve())
