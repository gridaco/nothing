"""Check still-image paints and textures with the shared NCF expectation runner."""

from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from check_shape_keys import HERE, main

if __name__ == "__main__":
    main(HERE / "still-images", "still images", __doc__, "01-postcards")
