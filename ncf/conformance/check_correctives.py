"""Run the corrective expectations on SVG and PNG samples emitted by ncf-preview.

The cases use the shape-key expectation format, so the shape-key runner reads them.
"""

from check_shape_keys import HERE, main


if __name__ == "__main__":
    main(HERE / "correctives", "correctives", __doc__.splitlines()[0], "03-elbow")
