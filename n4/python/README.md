# N4 Python authoring SDK

Edit `.nothing` sources and validate them with the native CLI. The SDK
requires Python 3.9 or newer and a built `n4`. Prepare a checkout from `n4/`.

```sh
just host-native
export PYTHONPATH="$PWD/python"
export N4_BIN="$PWD/target/debug/n4"
```

## Edit a shared paint

Copy Route Card, change the arrow's upper paint, and save the NCF source.
The patch addresses the solid by its zero-based XML element-child indexes.
The timeline still owns both uses and their in-points. [Route Card](../examples/route-card/README.md)

```python
from pathlib import Path
from shutil import copytree
from n4 import Project

film = Path(".local/examples/route-edit")
copytree("examples/route-card", film)
route = Project.open(film).scene("route.nothing")
route.set_attribute([0, 4, 1, 1, 0], "color", "#F5B8FF80")
route.write()
```

`Project.open` accepts a project directory, `composition.timeline`, or a
standalone `.nothing` master. `project.scenes` lists scene identifiers such
as `route.nothing` or `chapter/title.nothing`. Use an empty element path
for the `<scene>` root. `set_attribute` preserves the rest of the source.
`scene.source` holds the pending UTF-8 text and can also receive a complete
source edit. `scene.validate()` checks pending text in the project that uses
it. `scene.write()` validates and publishes atomically. If another writer
changed the file, reopen the scene before saving. [Authoring format](../format/spec/project-format.md) · [SDK tests](tests/test_authoring.py)

Run `python3 -B -m unittest discover -s python/tests` with the environment
above. To use `n4` from another directory, install it in a virtual
environment with `python3 -m pip install ./python` from `n4/`. Put the CLI on
PATH, set `N4_BIN`, or pass `n4=` to `Project.open`.

## Internal experiment

[Rebind two painted points](experiments/attachment/README.md) compares an
ordinary shared group with an explicit repair after independent drawing edits.
The prototype uses this project's validated save path. The authoring API
is private. Ordinary Level 1 readers play the saved result.
