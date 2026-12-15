"""Check Level 1 performances on SVG and PNG samples emitted by ncf-preview."""

from check_shape_keys import HERE, main


if __name__ == "__main__":
    main(HERE / "performances", "performances", __doc__, "01-actions")
