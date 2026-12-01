from pathlib import Path

from controls import decal


if __name__ == "__main__":
    output = Path(__file__).with_name("decal.generated.webp")
    decal().save(output, lossless=True, exact=True)
