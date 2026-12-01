from pathlib import Path

from controls import opaque_patch_animation


if __name__ == "__main__":
    output = Path(__file__).with_name("patches.generated.webp")
    output.write_bytes(opaque_patch_animation())
