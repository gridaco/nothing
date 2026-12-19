from pathlib import Path

from controls import save_lossy_reference


if __name__ == "__main__":
    output = Path(__file__).with_name("alpha-lossy.generated.png")
    save_lossy_reference(output, opaque=False)
