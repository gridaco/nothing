from pathlib import Path

from controls import decal, linear_rgb_profile


if __name__ == "__main__":
    output = Path(__file__).with_name("linear-rgb.generated.webp")
    decal().save(output, lossless=True, exact=True, icc_profile=linear_rgb_profile())
