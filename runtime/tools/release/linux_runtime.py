"""Stage and verify a self-contained Nothing Linux media runtime."""

import os
import re
import shutil
import subprocess


GLIBC_BASELINE = (2, 35)
# Keep the host C/C++ runtime and distro font services outside the npm payload.
CORE_LIBRARIES = {
    "ld-linux-x86-64.so.2", "libc.so.6", "libdl.so.2", "libm.so.6",
    "libpthread.so.0", "librt.so.1", "libresolv.so.2", "libgcc_s.so.1",
}
SYSTEM_LIBRARIES = CORE_LIBRARIES | {"libstdc++.so.6", "libfontconfig.so.1", "libfreetype.so.6", "libz.so.1"}
LIBRARY_NAME = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9._+-]*\.so(?:\.[0-9]+)*")
GLIBC_VERSION = re.compile(r"GLIBC_(\d+(?:\.\d+)+)")


def inspect(*args):
    return subprocess.check_output(args, text=True, env={**os.environ, "LC_ALL": "C"}).strip()


def dependencies(file):
    return inspect("patchelf", "--print-needed", file).splitlines()


def find_dependency(name, directories):
    if not LIBRARY_NAME.fullmatch(name):
        raise ValueError(f"Invalid native dependency name: {name}")
    for directory in directories:
        source = (directory / name).resolve()
        if source.is_relative_to(directory) and source.is_file():
            return source
    raise ValueError(f"Native dependency is neither bundled nor system-provided: {name}")


def glibc_requirement(file):
    versions = re.findall(r"\bName: (GLIBC_\w+(?:\.\w+)*)", inspect("readelf", "-WV", file))
    requirements = []
    for version in versions:
        match = GLIBC_VERSION.fullmatch(version)
        if not match:
            raise ValueError(f"Unsupported glibc symbol version in {file}: {version}")
        requirements.append(tuple(map(int, match[1].split("."))))
    minimum = max(requirements, default=(0,))
    if minimum > GLIBC_BASELINE:
        raise ValueError(f"{file} requires glibc {minimum}; build on glibc {GLIBC_BASELINE} or older")
    return ".".join(map(str, minimum)) if requirements else None


def stage_runtime(native, executables, prefix, export_helper, digest):
    library_dir = native / "lib"
    library_dir.mkdir(parents=True)
    paths = []
    for source in (*executables, prefix / "ffmpeg/bin/ffmpeg", prefix / "ffmpeg/bin/ffprobe", export_helper):
        target = native / source.name
        shutil.copy2(source, target)
        paths.append(target)

    directories = [(prefix / name / "lib").resolve() for name in ("ffmpeg", "sdl2", "webp")]
    copied = set()
    pending = paths.copy()
    while pending:
        file = pending.pop()
        needed = dependencies(file)
        if file.name == export_helper.name and (non_system := set(needed) - CORE_LIBRARIES):
            raise ValueError(f"The MP4 export helper links non-system libraries: {sorted(non_system)}")
        for name in needed:
            if name in copied or name in SYSTEM_LIBRARIES:
                continue
            target = library_dir / name
            shutil.copy2(find_dependency(name, directories), target)
            copied.add(name)
            paths.append(target)
            pending.append(target)
    for prefix_name in ("libavcodec.so.", "libSDL2-", "libwebpdemux.so."):
        if not any(name.startswith(prefix_name) for name in copied):
            raise ValueError(f"Incomplete native dependency closure: {prefix_name}")

    records = []
    for file in sorted(paths):
        library = file.parent == library_dir
        relative_search = ""
        if file.name != export_helper.name:
            relative_search = "$ORIGIN" if library else "$ORIGIN/lib"
            subprocess.run(["patchelf", "--set-rpath", relative_search, file], check=True)
        if inspect("patchelf", "--print-rpath", file) != relative_search:
            raise ValueError(f"Unexpected runtime library search path: {file}")
        if library and inspect("patchelf", "--print-soname", file) != file.name:
            raise ValueError(f"Bundled library does not match its SONAME: {file}")
        header = inspect("readelf", "-hW", file)
        if not re.search(r"^\s*Machine:\s+Advanced Micro Devices X86-64$", header, re.M):
            raise ValueError(f"Expected x86-64 ELF file: {file}")
        records.append({
            "path": file.relative_to(native.parent).as_posix(),
            "bytes": file.stat().st_size,
            "sha256": digest(file),
            "architecture": "x64",
            "minimumGlibc": glibc_requirement(file),
            "linkedLibraries": dependencies(file),
        })
    return records
