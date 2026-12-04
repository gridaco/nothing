"""Download source archives and verify their pinned SHA-256 digests."""

import hashlib
from pathlib import Path
import subprocess
import tempfile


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
