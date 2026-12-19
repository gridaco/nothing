from pathlib import Path

from controls import save_lossy


if __name__ == "__main__":
    output = Path(__file__).with_name("opaque-lossy.generated.webp")
    save_lossy(output, opaque=True)
