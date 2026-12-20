"""Encode lossless frame IDs for the exposure fixture."""
from make_media import generate, cut_markers


if __name__ == "__main__":
    generate(__file__, cut_markers)
