"""Build the synthetic video plates and lossless stems for the creator projects."""
import math
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
W, H, FPS, SR = 960, 540, 30, 48_000
FONT = HERE.parents[1] / "fonts/N4GridSans.generated.ttf"
PRODUCT_FRAMES, CHART_FRAMES = 180, 225


def generate(source, encoder, *args):
    """Encode one output beside its entry script and publish it when complete."""
    source = Path(source).resolve()
    stem, extension = source.stem.rsplit(".", 1)
    name = f"{stem}.generated.{extension}"
    with tempfile.TemporaryDirectory(dir=source.parent) as folder:
        staged = Path(folder) / name
        encoder(staged, *args)
        staged.replace(source.with_name(name))


def encode(path, images):
    # Convert display-referred sRGB artwork into tagged, limited-range 709 footage.
    cmd = ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "rawvideo",
           "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
           "-vf", "scale=in_range=full:out_color_matrix=bt709:out_range=full,format=yuv444p12,colorspace=iall=bt709:itrc=srgb:irange=pc:all=bt709:range=tv:format=yuv420p",
           "-c:v", "libx264", "-threads", "2", "-preset", "fast", "-crf", "15", "-g", "60",
           "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
           "-movflags", "+faststart", str(path)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as proc:
        for image in images:
            proc.stdin.write(image.convert("RGB").tobytes())
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError(f"encode failed for {path.name}")


def audio(path, samples):
    pcm = (samples * 32767).astype("<i2")
    subprocess.run(
        ["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "s16le", "-ar", str(SR),
         "-ac", "1", "-i", "-", "-c:a", "flac", "-compression_level", "8",
         "-map_metadata", "-1", str(path)],
        input=pcm.tobytes(), check=True,
    )


def chart_plate(path):
    from PIL import Image

    plate = Image.new("RGB", (W, H), (34, 40, 32))
    encode(path, (plate for _ in range(CHART_FRAMES)))


def chart_bed(path):
    import numpy as np

    t = np.arange(CHART_FRAMES * SR // FPS) / SR
    notes = np.zeros_like(t)
    for when, freq in ((0, 196), (2.0, 246.94), (4.0, 293.66), (6, 329.63)):
        u = np.maximum(0, t - when)
        notes += .1 * (1 - np.exp(-u * 17)) * np.exp(-u * 1.2) * np.sin(2 * np.pi * freq * u)
    audio(path, notes)


def chart_lead(path):
    import numpy as np

    u = np.arange(6 * SR) / SR
    audio(path, 0.12 * np.sin(2*np.pi*147*u + 2*np.sin(2*np.pi*1.5*u))
                 * np.square(np.sin(np.pi * u / 6)))


def product_plate(click):
    import numpy as np
    from PIL import Image, ImageDraw, ImageFont

    rng = np.random.default_rng(42)
    noise = rng.normal(0, 1.5, (H, W)) + 2 * np.sin(np.arange(W) / 210)
    colour = np.asarray((40, 44, 67)) + noise[:, :, None]
    base = Image.fromarray(np.uint8(np.clip(colour, 0, 255)))

    def font(px):
        return ImageFont.truetype(str(FONT), px)

    d = ImageDraw.Draw(base)
    # Sample application surface. Native editor elements stay in the authored project.
    d.rounded_rectangle((380, 59, 916, 476), radius=27, fill="#dbe0f3")
    d.text((411, 83), "SIDEBAND", font=font(18), fill="#333852", stroke_width=1)
    d.line((410, 121, 887, 121), fill="#a8aec8", width=1)
    d.text((411, 140), "Studio take", font=font(36), fill="#22263b", stroke_width=1)
    d.text((413, 190), "room-16.wav   /   48 kHz", font=font(15), fill="#4b5067")
    d.rounded_rectangle((411, 229, 885, 354), radius=13, fill="#2b304a")
    d.line((411, 374, 885, 374), fill="#a8aec8", width=1)
    d.text((412, 399), "Remove hum", font=font(22), fill="#272c43")
    d.text((412, 435), "60 Hz + harmonics", font=font(14), fill="#595e75")
    for frame in range(PRODUCT_FRAMES):
        image = base.copy()
        draw = ImageDraw.Draw(image)
        clean = frame >= click
        for i in range(149):
            wave_x = i / 148
            envelope = 0.1 + abs(math.sin(wave_x * 14 + .2) * math.cos(wave_x * 26)) ** .7
            height = round(3 + 43 * envelope * (.56 + .44 * abs(math.sin(i * 2.1))))
            if not clean: height += int(6 + 5 * math.cos(i * 2.3))
            draw.line((426 + i * 3, 291 - height, 426 + i * 3, 291 + height),
                      fill="#b8b9ff" if not clean else "#b1e7c5", width=2)
        play_x = round(425 + (frame / (PRODUCT_FRAMES - 1)) * 445)
        draw.line((play_x, 234, play_x, 349), fill="#ffffff", width=1)
        draw.rounded_rectangle((805, 398, 880, 436), radius=20, fill="#345c50" if clean else "#9b9fb4")
        button_x = 860 if clean else 825
        draw.ellipse((button_x-14, 403, button_x+14, 431), fill="#f5f5fc")
        u = min(1, max(0, (frame - click + 22) / 22))
        eased = 1 - (1-u) ** 3
        x, y = 744 + 101 * eased, 337 + 80 * eased
        draw.polygon([(x,y),(x+4,y+22),(x+9,y+16),(x+17,y+24),(x+20,y+21),(x+13,y+13),(x+21,y+11)],
                     fill="#fafaff", outline="#33354e", width=2)
        if 0 <= frame - click < 10:
            radius = 12 + (frame - click) * 2
            draw.ellipse((x-radius,y-radius,x+radius,y+radius), outline="#7c79ba", width=2)
        yield image


def take_plate(path, click):
    if not FONT.is_file():
        subprocess.run([sys.executable, "-B", FONT.with_name("N4GridSans.ttf.py")], check=True)
    encode(path, product_plate(click))


def take_stem(path, click):
    import numpy as np

    t = np.arange(PRODUCT_FRAMES * SR // FPS) / SR
    hum = .15 * np.sin(2*np.pi*60*t) + .10 * np.sin(2*np.pi*180*t)
    hum *= np.clip((click / FPS + .01 - t) * 100, 0, 1)
    signal = np.zeros_like(t)
    for when, freq in [(0, 392), (.75, 329.63), (1.5, 440), (2.25, 392), (3, 329.63), (3.75, 440), (4.5, 523.25), (5.25, 392)]:
        w = np.maximum(0, t-when)
        signal += .24 * np.sin(2*np.pi*freq*w) * (1 - np.exp(-w*180)) * np.exp(-w*4)
    audio(path, hum + signal)


def cut_markers(path):
    from PIL import Image, ImageDraw

    command = ["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", "384x180", "-r", "30", "-i", "-", "-c:v", "ffv1", "-pix_fmt", "bgr0",
               "-color_trc", "iec61966-2-1", "-color_primaries", "bt709", "-colorspace", "rgb",
               "-color_range", "pc", "-g", "1", "-threads", "1", str(path)]
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for frame in range(24):
            plate = Image.new("RGB", (384,180), "black" if frame < 12 else (28, 58, 44))
            draw = ImageDraw.Draw(plate)
            for bit in range(5):
                if frame & (1 << bit):
                    draw.rectangle((16+12*bit,157,25+12*bit,166), fill="white")
            encoder.stdin.write(plate.tobytes())
        encoder.stdin.close()
        if encoder.wait(): raise RuntimeError("plate encode failed")
