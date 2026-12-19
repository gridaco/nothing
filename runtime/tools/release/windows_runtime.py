"""Stage and audit the PE dependencies of the Windows x64 Nothing runtime."""

import os
import re
import shutil
import subprocess


SYSTEM_LIBRARIES = {
    "advapi32.dll", "avicap32.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll",
    "comctl32.dll", "comdlg32.dll", "crypt32.dll", "d3d11.dll", "d3d12.dll", "d3d9.dll",
    "d3dcompiler_47.dll", "dbghelp.dll", "dinput8.dll", "dwmapi.dll", "dwrite.dll", "dxgi.dll",
    "dxva2.dll", "fontsub.dll", "gdi32.dll", "imm32.dll", "kernel32.dll", "kernelbase.dll",
    "ksuser.dll", "mf.dll", "mfplat.dll", "mfreadwrite.dll", "msimg32.dll", "msvcrt.dll",
    "ntdll.dll", "ole32.dll", "oleaut32.dll", "powrprof.dll", "propsys.dll", "psapi.dll",
    "rpcrt4.dll", "secur32.dll", "setupapi.dll", "shell32.dll", "shlwapi.dll", "ucrtbase.dll",
    "user32.dll", "userenv.dll", "usp10.dll", "uxtheme.dll", "version.dll", "winmm.dll",
    "winspool.drv", "ws2_32.dll",
}
VISUAL_CPP_LIBRARIES = {
    "concrt140.dll", "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll",
    "msvcp140_atomic_wait.dll", "msvcp140_codecvt_ids.dll", "vcomp140.dll",
    "vcruntime140.dll", "vcruntime140_1.dll", "vcruntime140_threads.dll",
}
IMPORT_NAME = re.compile(r"[a-z0-9][a-z0-9._+-]*\.(?:dll|drv)")


def inspect(file):
    report = subprocess.check_output(
        ["dumpbin.exe", "/nologo", "/headers", "/dependents", file],
        text=True, env={**os.environ, "VSLANG": "1033"},
    )
    if not re.search(r"^\s*8664 machine \(x64\)\s*$", report, re.M | re.I):
        raise ValueError(f"Expected x86-64 PE file: {file}")
    names = sorted(set(re.findall(r"^ {4}(\S+\.(?:dll|drv)) *$", report.lower(), re.M)))
    if not names or any(not IMPORT_NAME.fullmatch(name) for name in names):
        raise ValueError(f"Could not read the imports of {file}: {names}")
    return names


def stage_runtime(native, executables, prefix, export_helper, digest):
    native.mkdir()
    available = {}
    for name in ("ffmpeg", "sdl2", "webp"):
        directory = (prefix / name / "bin").resolve()
        for file in directory.glob("*.dll"):
            if file.name.lower() in available or file.is_symlink() or not file.is_file():
                raise ValueError(f"Unexpected Windows media library: {file}")
            available[file.name.lower()] = file

    pending = []
    for source in (*executables, prefix / "ffmpeg/bin/ffmpeg.exe", prefix / "ffmpeg/bin/ffprobe.exe", export_helper):
        target = native / source.name
        shutil.copy2(source, target)
        pending.append(target)

    copied = set()
    records = []
    while pending:
        file = pending.pop()
        imports = inspect(file)
        for name in imports:
            if name in SYSTEM_LIBRARIES or name.startswith(("api-ms-win-", "ext-ms-win-")):
                continue
            if file.name == export_helper.name:
                raise ValueError(f"The MP4 export helper imports a non-system library: {name}")
            if name in copied or name in VISUAL_CPP_LIBRARIES:
                continue
            if name not in available:
                raise ValueError(f"Missing Windows runtime DLL: {file.name} imports {name}")
            target = native / available[name].name
            shutil.copy2(available[name], target)
            copied.add(name)
            pending.append(target)
        records.append({
            "path": file.relative_to(native.parent).as_posix(),
            "bytes": file.stat().st_size,
            "sha256": digest(file),
            "architecture": "x64",
            "linkedLibraries": imports,
            "visualCppRuntime": sorted(VISUAL_CPP_LIBRARIES.intersection(imports)),
        })

    for pattern in (r"avcodec-\d+\.dll", r"sdl2\.dll", r"(?:lib)?webpdemux(?:-\d+)?\.dll"):
        if not any(re.fullmatch(pattern, name) for name in copied):
            raise ValueError(f"Incomplete Windows runtime closure: {pattern}")
    return sorted(records, key=lambda record: record["path"])
