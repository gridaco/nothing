"""Synthesize take A with hum removal at frame 48."""
from make_media import generate, take_stem


if __name__ == "__main__":
    generate(__file__, take_stem, 48)
