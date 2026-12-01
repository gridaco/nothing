from pathlib import Path

from controls import save_linear_reference


if __name__ == "__main__":
    output = Path(__file__).with_name("linear-rgb.generated.png")
    save_linear_reference(output)
