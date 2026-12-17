# libnothing

Edit `.nothing` scenes from Python and validate them with the native N4 CLI.

## Install

Use Python 3.9 or newer on a system with POSIX file locking. Install the
[native N4 CLI](https://github.com/gridaco/nothing/blob/main/n4/README.md)
and make `n4` available on `PATH` or set `N4_BIN` to its executable path.

```sh
python3 -m pip install libnothing
```

## Edit a scene

This example creates a temporary drawing, widens its rectangle, and saves the
validated scene. The path `[0, 0]` selects the first shape and its first child.

```python
from pathlib import Path
from tempfile import TemporaryDirectory

from n4 import Project

with TemporaryDirectory() as directory:
    drawing = Path(directory) / "rectangle.nothing"
    drawing.write_text(
        '<scene width="64" height="64"><shape><rect width="12" height="24"/>'
        '<fill><paint><solid color="#8FC2D6FF"/></paint></fill></shape></scene>',
        encoding="utf-8",
    )
    scene = Project.open(drawing).scene(drawing.name)
    scene.set_attribute([0, 0], "width", 32)
    scene.write()
    print(drawing.read_text(encoding="utf-8"))
```

Open a film directory or `composition.timeline` to edit a scene within a film.
See the [Python authoring guide](https://github.com/gridaco/nothing/blob/main/sdk/python/README.md)
for a complete film example.
