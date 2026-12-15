"""Run the spring expectations on SVG and PNG samples emitted by ncf-preview.

The cases use the shape-key expectation format with its angle lines, so the shape-key
runner reads them.
"""

from check_shape_keys import HERE, main


if __name__ == "__main__":
    main(HERE / "springs", "springs", __doc__.splitlines()[0], "01-step")
