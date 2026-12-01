from pathlib import Path

from controls import save_animated


if __name__ == "__main__":
    output = Path(__file__).with_name("animated.generated.webp")
    save_animated(output)
