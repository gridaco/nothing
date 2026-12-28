"""Draw the lossless 330-frame oscilloscope plate for the A/V cut."""
import math
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent
SIZE = (640, 360)
FONT = ROOT.parents[1] / 'fonts' / 'NothingGridSans.generated.ttf'
FLASH_IDS = (36, 180, 297)


def image(i, font):
    second = i >= 180
    ink = '#ffb354' if second else '#7be0d8'
    image = Image.new('RGB', SIZE, '#152932' if second else '#182132')
    draw = ImageDraw.Draw(image)
    draw.text((28, 22), 'NOTHING   /   MOTION STUDY', font=font, fill='#e8e7df')
    draw.text((510, 22), f'SOURCE  {i:03d}', font=font, fill='#e8e7df')
    draw.line((28, 49, 612, 49), fill='#53616c', width=1)
    for x in range(29, 612, 32):
        draw.line((x, 177, x, 263), fill='#354453')
    last = None
    phase = i * 0.055
    for x in range(29, 612, 2):
        amp = 15 + 21 * (0.5 + 0.5 * math.cos(x / 79 - phase))
        y = round(220 + amp * math.sin(x / 58 + phase))
        if last:
            draw.line((last, (x, y)), fill=ink, width=3)
        last = (x, y)
    x = 32 + i * 3 % 575
    draw.line((x, 177, x, 264), fill='#e8e7df', width=2)
    draw.text((28, 275), '02   /   AFTER THE CUT' if second else '01   /   BEFORE THE CUT',
              font=font, fill=ink)
    # End-to-end oracles lie outside the native title and have ample chroma margins.
    for bit in range(9):
        on = i & (1 << bit)
        draw.rectangle((28 + bit*13, 320, 37 + bit*13, 329), fill='white' if on else 'black')
    draw.rectangle((160, 318, 178, 332), fill='#808080')
    flash = i in FLASH_IDS
    draw.ellipse((586, 300, 612, 326), fill='#ffffff' if flash else '#121212')
    return image


def encode(output, font):
    with subprocess.Popen([
        'ffmpeg', '-y', '-nostdin', '-v', 'error', '-f', 'rawvideo', '-pixel_format', 'rgb24',
        '-video_size', '640x360', '-framerate', '30', '-i', 'pipe:0',
        '-c:v', 'zmbv', '-compression_level', '9', '-threads:v', '1', '-pix_fmt', 'bgr0',
        '-color_primaries', 'bt709', '-color_trc', 'iec61966-2-1', '-colorspace', 'rgb',
        '-color_range', 'pc', '-flags:v', '+bitexact', '-fflags', '+bitexact',
        str(output)], stdin=subprocess.PIPE) as process:
        with process.stdin as stream:
            for i in range(330):
                stream.write(image(i, font).tobytes())
        if process.wait():
            raise RuntimeError('source plate encoding failed')


if __name__ == '__main__':
    if not FONT.is_file():
        subprocess.run([sys.executable, FONT.with_name('NothingGridSans.ttf.py')], check=True)
    font = ImageFont.truetype(str(FONT), 13)
    target = ROOT / 'scope.generated.mkv'
    with tempfile.TemporaryDirectory(dir=ROOT) as temp:
        output = Path(temp) / target.name
        encode(output, font)
        output.replace(target)
