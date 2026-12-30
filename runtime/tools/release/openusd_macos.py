"""The small OpenUSD reader SDK used to build the Apple silicon runtime."""

import json
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile


PIN = Path(__file__).with_name("openusd-macos.json")
SCHEMA = re.compile(r"usd/(?:plugInfo\.json|[a-zA-Z0-9_]+/resources/(?:plugInfo\.json|generatedSchema\.usda))")
LIBRARY = re.compile(r"lib(?:usd_[a-zA-Z0-9_]+|c\+\+\.1|python3\.12|tbb\.12)\.dylib")


def sdk_input(path):
    if path.startswith(("include/pxr/", "include/oneapi/", "include/tbb/", "include/python3.12/")):
        return True
    if not path.startswith("lib/"):
        return False
    name = path[4:]
    return bool(SCHEMA.fullmatch(name) or LIBRARY.fullmatch(name) or name in (
        "libc++.1.0.dylib", "libc++.dylib", "libtbb.12.18.dylib", "libtbb.dylib",
    ))


def extract(archive, section, destination, keep):
    """Read the two zstd tar streams of a verified .conda without installing it."""
    with zipfile.ZipFile(archive) as package, tempfile.TemporaryFile() as compressed, tempfile.TemporaryFile() as raw:
        with package.open(f"{section}-{archive.stem}.tar.zst") as entry:
            shutil.copyfileobj(entry, compressed)
        compressed.seek(0)
        subprocess.run(["zstd", "-dq"], stdin=compressed, stdout=raw, check=True)
        raw.seek(0)
        with tarfile.open(fileobj=raw) as contents:
            contents.extractall(destination, members=(f for f in contents if keep(f.name)), filter="data")


def provision(sdk, notices, downloads, download):
    sdk.mkdir()
    notices.mkdir(parents=True)
    shutil.copyfile(PIN, notices / PIN.name)
    for name, pin in json.loads(PIN.read_text(encoding="utf-8")).items():
        archive = download(downloads, Path(pin["url"]).name, pin["url"], pin["sha256"])
        extract(archive, "pkg", sdk, sdk_input)
        extract(archive, "info", notices / name, lambda path: path.startswith("info/licenses/"))
        if not any(p.is_file() for p in (notices / name).rglob("*")):
            raise ValueError(f"Missing license notices for {name}")
    for name in ("include/pxr/pxr.h", "include/python3.12/Python.h", "lib/libusd_usdShade.dylib",
                 "lib/libpython3.12.dylib", "lib/libtbb.12.dylib", "lib/libc++.1.dylib",
                 "lib/usd/usdGeom/resources/generatedSchema.usda"):
        if not (sdk / name).is_file():
            raise ValueError(f"Incomplete OpenUSD SDK: {name}")
