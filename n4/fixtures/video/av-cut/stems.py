"""Encode fixture PCM without changing the stereo 16-bit samples."""
from pathlib import Path
import subprocess
import tempfile

RATE = 48000


def write_flac(path, samples):
    pcm = (samples * 32767).clip(-32768, 32767).astype('<i2')
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        output = Path(tmp) / path.name
        subprocess.run([
            'ffmpeg', '-y', '-nostdin', '-v', 'error', '-f', 's16le', '-ar', str(RATE),
            '-ac', '2', '-i', 'pipe:0', '-c:a', 'flac', '-compression_level', '12',
            '-fflags', '+bitexact', '-flags:a', '+bitexact', '-metadata_header_padding', '0',
            str(output)], input=pcm.tobytes(), check=True)
        output.replace(path)
