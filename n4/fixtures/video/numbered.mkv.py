"""Create the 90-frame lossless numbered control."""
from pathlib import Path

from numbered_source import generate


if __name__ == '__main__':
    generate(Path(__file__).with_name('numbered.generated.mkv'))
