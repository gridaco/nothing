"""Write the PNG artwork of the tonal brush cases into assets/.

Run with `python3 -I ncf/conformance/brush-strokes/tonal/artwork.py`. Every
image is written with uncompressed deflate blocks, so the bytes do not depend
on the zlib a machine has.
"""

from pathlib import Path
import struct
import zlib

ASSETS = Path(__file__).resolve().parent / "assets"


def chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


def stored(data):
    """A zlib stream of uncompressed deflate blocks."""
    out = bytearray(b"\x78\x01")
    for start in range(0, max(len(data), 1), 65535):
        block = data[start:start + 65535]
        final = start + 65535 >= len(data)
        out += bytes([final]) + struct.pack("<HH", len(block), len(block) ^ 0xFFFF) + block
    return bytes(out) + struct.pack(">I", zlib.adler32(data))


def png(width, height, color_type, rows):
    """Encode 8-bit rows, each prefixed with filter type 0."""
    header = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", stored(raw))
            + chunk(b"IEND", b""))


def gray_alpha(width, height, alpha):
    """Black ink whose alpha at pixel (x, y) is alpha(x, y)."""
    return png(width, height, 4, [[v for x in range(width) for v in (0, alpha(x, y))]
                                  for y in range(height)])


def steps(x, y):
    # Four bands along the strip, and four clear rows above and below.
    if y < 4 or y >= 16:
        return 0
    return (255, 192, 128, 64)[x // 25]


def bristles(x, y):
    # Original CC0-1.0. Both rows skip, then resume at quarter tone.
    if 36 <= x < 46:
        return 0
    if 46 <= x < 50:
        return 64
    if x < 80:
        return 255
    # Only the bottom row reaches the end. Its last stroke of ink
    # is separated from the rest by eight clear columns.
    if y < 10:
        return 255 if x < 86 else 128 if x < 94 else 0
    return 0 if x < 88 else 128


FILES = {
    "bristles.png": gray_alpha(100, 20, bristles),
    "steps.png": gray_alpha(100, 20, steps),
    # One fully inked column inside the middle of the sliced corner case.
    "peak.png": gray_alpha(100, 20, lambda x, y: 255 if x == 43 else 0),
    "even.png": gray_alpha(50, 10, lambda x, y: 128),
    # Original CC0-1.0 test strip. Repeated faint copies expose early rounding.
    "mist.png": gray_alpha(5, 1, lambda x, y: 1),
    "full.png": gray_alpha(4, 4, lambda x, y: 255),
    # Truecolor without alpha: every pixel is opaque.
    "opaque.png": png(4, 4, 2, [[200, 40, 40] * 4] * 4),
    # Bright red at half alpha. The color is not read.
    "colored.png": png(100, 20, 6, [[230, 20, 20, 128] * 100] * 20),
    # A PNG signature and nothing a decoder can read. A chunk of length 0
    # whose type is not four letters, which also keeps the file binary.
    "broken.png": b"\x89PNG\r\n\x1a\n" + b"\x00\x00\x00\x00not an image",
    # The first half of steps.png. The file ends in the middle of a row.
    "cut.png": gray_alpha(100, 20, steps)[:2044],
}

if __name__ == "__main__":
    ASSETS.mkdir(exist_ok=True)
    for name, data in FILES.items():
        (ASSETS / name).write_bytes(data)
