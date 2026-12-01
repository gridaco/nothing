"""Pack the original indexed card and texture into a deterministic USDZ fixture."""
from pathlib import Path
import struct
import tempfile
import zipfile


def generate():
    root = Path(__file__).resolve().parent
    output = root / "seam.generated.usdz"
    with tempfile.TemporaryDirectory(dir=root) as scratch:
        candidate = Path(scratch) / output.name
        with candidate.open("wb") as stream, zipfile.ZipFile(stream, "w") as archive:
            for name in ("seam.usda", "quadrants.png"):
                entry = zipfile.ZipInfo(name)  # Fixed timestamp, stored without compression.
                entry.create_system = 3
                entry.external_attr = 0o100644 << 16
                # USDZ member data starts on a 64-byte boundary. The ZIP local
                # header takes 30 bytes, followed by the name and extra field.
                start = stream.tell() + 30 + len(name) + 4
                padding = -start % 64
                entry.extra = struct.pack("<HH", 0x1986, padding) + bytes(padding)
                archive.writestr(entry, (root / name).read_bytes())
        candidate.replace(output)


if __name__ == "__main__":
    generate()
