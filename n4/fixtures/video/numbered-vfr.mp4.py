"""Encode the numbered source with reordered B frames and known irregular onsets."""

from pathlib import Path
import subprocess
import tempfile

from numbered_source import generate as make_numbered

ROOT = Path(__file__).resolve().parent


def generate():
    target = ROOT / 'numbered-vfr.generated.mp4'
    with tempfile.TemporaryDirectory(dir=ROOT) as temp:
        numbered = Path(temp) / 'source.mkv'
        make_numbered(numbered)
        output = Path(temp) / target.name
        # Preserve independently predictable presentation times with reordered B frames.
        subprocess.run([
            'ffmpeg', '-nostdin', '-v', 'error', '-i', str(numbered), '-an',
            '-vf', 'crop=640:360,settb=1/30,setpts=N+floor(N/7),'
                   'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,'
                   'setparams=range=limited:color_primaries=bt709:color_trc=bt709:colorspace=bt709',
            '-fps_mode', 'passthrough', '-enc_time_base', '1/30', '-c:v', 'libx264',
            '-g', '24', '-bf', '3', '-x264-params', 'scenecut=0:b-adapt=0:open-gop=0',
            '-threads', '1', '-color_range', 'tv', '-color_trc', 'bt709', '-colorspace', 'bt709',
            '-color_primaries', 'bt709', '-output_ts_offset', '0.7', '-video_track_timescale', '30000',
            str(output),
        ], check=True)
        output.replace(target)


if __name__ == '__main__':
    generate()
