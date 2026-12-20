#!/usr/bin/env python3
"""Build the pinned FFmpeg with the codecs used by Nothing contributor checks."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

from source_archive import download


def build(build_dir, prefix):
    pin = json.loads(Path(__file__).with_name("ffmpeg.json").read_text(encoding="utf-8"))
    version = pin["version"]
    name = f"ffmpeg-{version}"
    archive = download(
        build_dir / "downloads", f"{name}.tar.xz",
        f"https://ffmpeg.org/releases/{name}.tar.xz", pin["sha256"],
    )
    with tempfile.TemporaryDirectory(dir=build_dir) as temporary:
        work = Path(temporary)
        with tarfile.open(archive) as source:
            source.extractall(work, filter="data")
        subprocess.run([
            work / name / "configure", f"--prefix={prefix}",
            "--enable-shared", "--disable-static", "--enable-rpath",
            "--disable-autodetect", "--disable-doc", "--disable-debug", "--disable-ffplay",
            "--enable-gpl", "--enable-libx264", "--enable-zlib",
        ], check=True, cwd=work)
        subprocess.run(["make", "-j", str(os.cpu_count() or 1)], check=True, cwd=work)
        subprocess.run(["make", "install"], check=True, cwd=work)
    for program in ("ffmpeg", "ffprobe"):
        output = subprocess.check_output([prefix / "bin" / program, "-version"], text=True)
        reported = output.splitlines()[0]
        if reported.split()[2] != version:
            raise ValueError(f"Expected {program} {version}, got {reported}")
        print(reported)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--build-dir", type=Path, required=True)
    cli.add_argument("--prefix", type=Path, required=True)
    args = cli.parse_args()
    build(args.build_dir.resolve(), args.prefix.resolve())
