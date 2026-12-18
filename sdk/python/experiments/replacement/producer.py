"""Tiny external plate producer. No knowledge of NCF, SDK, cuts or approvals."""

import hashlib
import json
import os
import sys
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = (640, 360)
NAVY, TEAL, MINT, GOLD = "#102335", "#226276", "#83E7CC", "#FFBB55"


def texture(pattern):
    """The artist overwrites a single PNG at the same path for each request."""
    wall = Image.new("RGB", (576, 208), TEAL)
    draw = ImageDraw.Draw(wall)
    for x in range(0, wall.width, 32):
        for y in range(0, wall.height, 32):
            if pattern == "dots":
                draw.ellipse((x + 7, y + 7, x + 24, y + 24), fill=MINT)
            elif pattern == "stripes":
                draw.rectangle((x, y, x + 15, y + 31), fill=MINT)
            elif pattern == "checks":
                for dx, dy in ((0, 0), (16, 16)):
                    draw.rectangle(
                        (x + dx, y + dy, x + dx + 15, y + dy + 15), fill=MINT
                    )
            else:
                raise ValueError(pattern)
    return wall


def paint(wall, number):
    plate = Image.new("RGB", SIZE, NAVY)
    plate.paste(wall, (32, 48))
    draw = ImageDraw.Draw(plate)
    # A moving window on the platform. The return label occupies the left.
    x = 276 + 24 * (number - 1001)
    draw.rounded_rectangle((x, 88, x + 108, 216), 16, fill=NAVY, outline=GOLD, width=6)
    draw.text((x + 54, 152), str(number), font_size=32, fill=GOLD, anchor="mm")
    draw.line((32, 280, 607, 280), fill=MINT, width=4)
    draw.ellipse((x + 44, 270, x + 64, 290), fill=GOLD)
    # Ten cells, low bit on the left. Decode them independently after export.
    for bit in range(10):
        left = 32 + 20 * bit
        draw.rectangle(
            (left, 310, left + 15, 325),
            fill="white" if number & (1 << bit) else "black",
        )
    return plate


def main(folder):
    def log(event, **data):
        row = dict(request=folder.name, pid=os.getpid(), event=event, **data)
        with (folder.parent / "producer.jsonl").open("a", encoding="utf-8") as out:
            print(json.dumps(row), file=out)

    png = folder / "texture.png"
    log("launch", texture_sha256=hashlib.sha256(png.read_bytes()).hexdigest())
    with Image.open(png) as wall:
        for number in range(1001, 1011):
            # Deterministic handshake. The operator can finish another take
            # or actually cancel this one before the remaining work starts.
            if number == 1006:
                print("halfway", flush=True)
                if sys.stdin.readline().strip() != "continue":
                    log("cancelled")
                    return
            paint(wall, number).save(folder / f"{number}.png")
            log("paint", number=number)
    log("complete")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
