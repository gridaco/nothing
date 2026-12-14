"""Rebuild the original CC0 still-image controls. No dependencies during testing."""

from pathlib import Path
from struct import pack
from subprocess import run
from zlib import compress, crc32

HERE = Path(__file__).resolve().parent
PALETTE = ("FFFFFF", "A2DAF7", "FFB637", "1C3950", "008E9E", "FFFFFF", "1C3950", "000000")

# This 64 x 48 postcard has transparent margins and two transparent corner steps.
# A half-transparent ripple is transparent in GIF and flattened on white in JPEG.
RECTS = [
    (8, 4, 48, 24, 1), (4, 8, 56, 20, 1),
    (36, 8, 16, 16, 2), (12, 12, 16, 4, 5), (16, 8, 8, 4, 5),
    (4, 16, 8, 12, 3), (12, 20, 8, 8, 3), (20, 24, 8, 4, 3),
    (4, 28, 56, 8, 4), (4, 36, 8, 4, 4), (28, 36, 32, 4, 4), (8, 40, 48, 4, 4),
    (36, 32, 16, 4, 2), (12, 36, 16, 4, 6),
]


def postcard():
    indices = [bytearray(64) for _ in range(48)]
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="10 5 64 48">',
             '  <defs><rect id="sun" width="16" height="16" fill="#FFB637"/></defs>',
             '  <g transform="translate(10 5)">']
    for x, y, w, h, index in RECTS:
        for row in indices[y:y+h]:
            row[x:x+w] = bytes([index]) * w
        if index == 2 and h == 16:
            parts.append(f'    <use x="{x}" y="{y}" xlink:href="#sun"/>')
        else:
            alpha = ' fill-opacity=".5"' if index == 6 else ''
            parts.append(f'    <rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#{PALETTE[index]}"{alpha}/>')
    (HERE / "card.svg").write_text("\n".join(parts + ['  </g>', '</svg>', '']))
    return indices


def gif(indices):
    # A local palette, no global palette. Give the one interlaced image a (4,4)
    # offset and include a loop extension. The number of images decides timing.
    header = b"GIF89a" + pack("<HHBBB", 64, 48, 0x70, 0, 0)
    loop = b"!\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
    frame = b"!\xf9\x04\x01\0\0\0\0," + pack("<HHHHB", 4, 4, 56, 40, 0xc2)
    frame += bytes.fromhex("".join(PALETTE))
    # Four-bit LZW codes. Issue a clear code (8) before each literal.
    rows = [y for start, step in [(0, 8), (4, 8), (2, 4), (1, 2)] for y in range(start, 40, step)]
    data = bytes(8 | ((0 if i == 6 else i) << 4) for y in rows for i in indices[y+4][4:60]) + b"\x09"
    frame += b"\x03"
    for i in range(0, len(data), 255):
        block = data[i:i+255]
        frame += bytes([len(block)]) + block
    frame += b"\0"
    (HERE / "card.gif").write_bytes(header + loop + frame + b";")
    (HERE / "animated.gif").write_bytes(header + frame + frame + b";")


def jpeg(indices):
    # Flatten on white. Rotate the stored progressive image counterclockwise.
    colors = [bytes.fromhex(c) for c in PALETTE]
    colors[6] = bytes((c + 255) // 2 for c in colors[6])

    def encode(rows, *flags):
        body = b"".join(colors[i] for row in rows for i in row)
        ppm = f"P6\n{len(rows[0])} {len(rows)}\n255\n".encode() + body
        return run(["cjpeg", "-quality", "100", "-sample", "1x1", *flags],
                   input=ppm, capture_output=True, check=True).stdout

    baseline = encode(indices)
    (HERE / "card.jpg").write_bytes(baseline)
    (HERE / "truncated.jpg").write_bytes(baseline[:-2])
    encoded = encode(list(zip(*indices))[::-1], "-progressive")
    # One little-endian TIFF directory with a single SHORT orientation tag.
    exif = b"Exif\0\0II" + pack("<HIHHHIHHI", 42, 8, 1, 274, 3, 1, 6, 0, 0)
    (HERE / "oriented.jpeg").write_bytes(encoded[:2] + b"\xff\xe1" + pack(">H", len(exif)+2) + exif + encoded[2:])


def png(indices):
    def chunk(tag, data):
        return pack(">I", len(data)) + tag + data + pack(">I", crc32(tag + data))

    alpha = [0, 255, 255, 255, 255, 255, 128, 255]
    colors = [bytes.fromhex(c) + bytes([a]) for c, a in zip(PALETTE, alpha)]
    pixels = compress(b"".join(b"\0" + b"".join(colors[i] for i in row) for row in indices))
    header = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", pack(">IIBBBBB", 64, 48, 8, 6, 0, 0, 0))
    body = chunk(b"IDAT", pixels) + chunk(b"IEND", b"")
    (HERE / "card.png").write_bytes(header + body)
    (HERE / "linear.png").write_bytes(header + chunk(b"gAMA", pack(">I", 100000)) + body)
    # An otherwise valid, narrow strip, one pixel beyond the per-axis limit.
    strip = chunk(b"IHDR", pack(">IIBBBBB", 8193, 1, 8, 0, 0, 0, 0))
    (HERE / "wide.png").write_bytes(header[:8] + strip + chunk(b"IDAT", compress(bytes(8194))) + chunk(b"IEND", b""))
    # Even one APNG frame must not sneak through as a still.
    animation = chunk(b"acTL", pack(">II", 1, 0))
    animation += chunk(b"fcTL", pack(">IIIIIHHBB", 0, 64, 48, 0, 0, 1, 10, 0, 0))
    (HERE / "animated.png").write_bytes(header + animation + body)


def webp():
    run(["cwebp", "-quiet", "-lossless", "card.png", "-o", "card.webp"], cwd=HERE, check=True)
    payload = (HERE / "card.webp").read_bytes()
    (HERE / "wrong.png").write_bytes(payload)
    # Wrap that same lossless payload in a one-frame animation.
    canvas = b"VP8X" + pack("<II", 10, 0x12) + bytes([63, 0, 0, 47, 0, 0])
    control = b"ANIM" + pack("<I", 6) + bytes(6)
    frame = bytes(6) + bytes([63, 0, 0, 47, 0, 0, 100, 0, 0, 0]) + payload[12:]
    body = b"WEBP" + canvas + control + b"ANMF" + pack("<I", len(frame)) + frame
    (HERE / "animated.webp").write_bytes(b"RIFF" + pack("<I", len(body)) + body)


if __name__ == "__main__":
    art = postcard()
    png(art)
    webp()
    gif(art)
    jpeg(art)
