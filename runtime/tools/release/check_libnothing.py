"""Build or verify one local libnothing wheel and sdist against Nothing. Never publish."""

import argparse
from email.parser import BytesParser
from hashlib import sha256
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import tomllib
from zipfile import BadZipFile, ZipFile

RUNTIME = Path(__file__).resolve().parents[2]
SDK = RUNTIME.parent / "sdk/python"
NUMBER = r"(?:0|[1-9][0-9]*)"
TAG = re.compile(rf"(?:n4-)?v({NUMBER}\.{NUMBER})\.({NUMBER})(?:-(alpha|beta|rc)\.({NUMBER}))?")
PHASE = {"alpha": "a", "beta": "b", "rc": "rc"}
PRIVATE = "Private :: Do Not Upload"


def verify_pax_headers(archive: tarfile.TarFile) -> None:
    block = tarfile.BLOCKSIZE
    members = {member.offset_data - block: member for member in archive.getmembers()}
    offset = 0
    while members:
        archive.fileobj.seek(offset)
        raw = archive.fileobj.read(block)
        if len(raw) != block or raw[257:265] != tarfile.POSIX_MAGIC:
            raise ValueError("source distribution must use POSIX pax headers")
        header = tarfile.TarInfo.frombuf(raw, archive.encoding, archive.errors)
        member = members.pop(offset, None)
        if member is None:
            # tarfile hides extended headers from the logical member list.
            allowed = (tarfile.XHDTYPE, tarfile.XGLTYPE)
            size = header.size
        else:
            allowed = (tarfile.REGTYPE, tarfile.AREGTYPE, tarfile.DIRTYPE)
            size = member.size
        if header.type not in allowed or size < 0:
            raise ValueError("unexpected source archive record")
        offset += block * (1 + (size + block - 1) // block)


def expected_version(tag: str, *, development: str | None = None) -> str:
    match = TAG.fullmatch(tag)
    if not match:
        raise ValueError(f"unsupported Nothing release tag {tag!r}")
    line, patch, phase, serial = match.groups()
    if development is not None:
        if phase or not re.fullmatch(NUMBER, development):
            raise ValueError("a private build needs a final base tag and a development number")
        return f"{line}.{int(patch) + 1}.dev{development}"
    suffix = f"{PHASE[phase]}{serial}" if phase else ""
    return f"{line}.{patch}{suffix}"


def candidate_manifest(text: str, version: str) -> str:
    public = expected_version(f"v{version}")
    text, count = re.subn(rf'^version = "{NUMBER}\.{NUMBER}\.{NUMBER}\.dev{NUMBER}"$',
                          f'version = "{public}"', text, flags=re.MULTILINE)
    marker = f'    "{PRIVATE}",\n'
    if count != 1 or text.count(marker) != 1:
        raise ValueError("expected one private development version and classifier in pyproject.toml")
    return text.replace(marker, "")


def payloads(sdk: Path) -> tuple[dict[str, Path], dict[str, Path]]:
    files = {f"nothing/{p.name}": p for p in (sdk / "src/nothing").glob("*.py")}
    files["nothing/py.typed"] = sdk / "src/nothing/py.typed"
    sources = {name: sdk / name for name in ("LICENSE", "pyproject.toml", "README.md", "RENDER.md")}
    for folder in ("examples", "tests"):
        sources.update({f"{folder}/{p.name}": p for p in (sdk / folder).glob("*.py")})
    sources.update({f"src/{name}": p for name, p in files.items()})
    return files, sources


def verify(dist: Path, tag: str, *, private: bool, sdk: Path = SDK) -> None:
    project = tomllib.loads((sdk / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    version = project["version"]
    serial = version.partition(".dev")[2] if private else None
    expected = expected_version(tag, development=serial)
    if version != expected:
        raise ValueError(f"expected libnothing {expected} for {tag}, found {version}")

    base = f"libnothing-{version}"
    wheel = dist / f"{base}-py3-none-any.whl"
    source = dist / f"{base}.tar.gz"
    if {p for p in dist.iterdir() if p.name != ".gitignore"} != {wheel, source}:
        raise ValueError(f"expected only {wheel.name} and {source.name} in {dist}")

    info = f"{base}.dist-info"
    files, sources = payloads(sdk)
    # uv keeps the original manifest alongside the normalized one in the sdist.
    sources["pyproject.toml.orig"] = sources["pyproject.toml"]

    with ZipFile(wheel) as binary, tarfile.open(source, "r:gz") as archive:
        verify_pax_headers(archive)
        installed = [p.filename for p in binary.infolist() if not p.is_dir()]
        metadata_files = ("METADATA", "RECORD", "WHEEL", "licenses/LICENSE")
        expected_files = set(files) | {f"{info}/{name}" for name in metadata_files}
        if sorted(installed) != sorted(expected_files):
            raise ValueError("unexpected wheel contents")
        members = [p for p in archive if not p.isdir()]
        names = {f"{base}/{name}" for name in sources} | {f"{base}/PKG-INFO"}
        if any(not p.isfile() for p in members) or sorted(p.name for p in members) != sorted(names):
            raise ValueError("unexpected source archive contents")
        for name, path in sources.items():
            if archive.extractfile(f"{base}/{name}").read() != path.read_bytes():
                raise ValueError(f"source archive differs from checkout at {name}")
        for name, path in {**files, f"{info}/licenses/LICENSE": sdk / "LICENSE"}.items():
            if binary.read(name) != path.read_bytes():
                raise ValueError(f"wheel differs from checkout at {name}")

        raw = binary.read(f"{info}/METADATA")
        if raw != archive.extractfile(f"{base}/PKG-INFO").read():
            raise ValueError("wheel and source metadata differ")
        metadata = BytesParser().parsebytes(raw)
        fields = {
            "Name": "libnothing",
            "Version": expected,
            "Summary": project["description"],
            "Requires-Python": ">=3.11",
            "License-Expression": "Apache-2.0",
        }
        for key, value in fields.items():
            if metadata.get_all(key) != [value]:
                raise ValueError(f"expected {key} {value}")
        if "Requires-Dist" in metadata:
            raise ValueError("libnothing must install without runtime dependencies")
        urls = [f"{name}, {url}" for name, url in project["urls"].items()]
        if sorted(metadata.get_all("Project-URL", [])) != sorted(urls):
            raise ValueError("published project links differ from pyproject.toml")
        marked = PRIVATE in metadata.get_all("Classifier", [])
        if marked != private:
            raise ValueError("wrong publication status for this build")

    for path in (wheel, source):
        print(f"{sha256(path.read_bytes()).hexdigest()}  {path.name}")


def candidate(dist: Path, version: str) -> None:
    """Qualify the staged release before copying either archive to the output."""
    dist = dist.resolve()
    if dist.is_relative_to(RUNTIME.parent) or (dist.exists() and any(dist.iterdir())):
        raise ValueError("choose a new or empty output directory outside the checkout")
    manifest = candidate_manifest((SDK / "pyproject.toml").read_text(encoding="utf-8"), version)
    with TemporaryDirectory() as folder:
        root = Path(folder)
        sdk = root / "source"
        artifacts = root / "dist"
        _, sources = payloads(SDK)
        for name, path in sources.items():
            dest = sdk / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            if name == "pyproject.toml":
                dest.write_text(manifest, encoding="utf-8", newline="\n")
            else:
                shutil.copyfile(path, dest)

        # The pinned uv backend builds the wheel from the sdist without network access.
        subprocess.run(["uv", "build", "--offline", "--no-create-gitignore", "--python",
                        sys.executable, "--out-dir", artifacts, sdk], cwd=root, check=True)
        verify(artifacts, f"v{version}", private=False, sdk=sdk)
        subprocess.run([sys.executable, "-IB", "-m", "twine", "check", "--strict",
                        *artifacts.iterdir()], cwd=root, check=True)

        python = root / ("env/Scripts/python.exe" if sys.platform == "win32" else "env/bin/python")
        subprocess.run(["uv", "venv", "--offline", "--python", sys.executable, "env"],
                       cwd=root, check=True)
        subprocess.run(["uv", "pip", "install", "--offline", "--no-index", "--no-deps",
                        "--python", python, *artifacts.glob("*.whl")], cwd=root, check=True)
        probe = "from importlib.metadata import version; from nothing.editor import Project; print(version('libnothing'))"
        actual = subprocess.check_output([python, "-IB", "-c", probe], cwd=root, text=True).strip()
        if actual != expected_version(f"v{version}"):
            raise ValueError(f"installed libnothing {actual} does not match {version}")
        # Includes the installed starter film, an editorial revision and overwrite protection.
        subprocess.run([python, "-IB", "-m", "unittest", "discover", "-s", sdk / "tests"],
                       cwd=root, check=True)
        shutil.copytree(artifacts, dist, dirs_exist_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--after", help="last final Nothing release tag for a private next-patch build")
    mode.add_argument("--tag", help="exact Nothing release tag for a release build")
    mode.add_argument("--candidate", help="build and test X.Y.Z or X.Y.Z-{alpha,beta,rc}.N with uv and Twine")
    parser.add_argument("dist", type=Path)
    args = parser.parse_args()
    try:
        if args.candidate is not None:
            candidate(args.dist, args.candidate)
        else:
            private = args.after is not None
            verify(args.dist, args.after if private else args.tag, private=private)
    except (ValueError, OSError, BadZipFile, tarfile.TarError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
