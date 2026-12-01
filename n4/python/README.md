# N4 Python authoring SDK

The SDK edits saved artwork and uses the Rust CLI to validate it and measure text. It requires Python 3.9 or newer and a built `n4`. From the repository root, prepare a local checkout with

```sh
just host-native
export PYTHONPATH="$PWD/python"
export N4_BIN="$PWD/target/debug/n4"
```

## Edit a shared title

Copy Signal Atlas to a fresh destination, change the survey title, and measure the pending text with the same layout engine used for rendering.

```python
from pathlib import Path
from shutil import copytree
from n4 import Project

film = Path(".local/examples/atlas-edit")
copytree("examples/signal-atlas", film)
survey = Project.open(film).sequence("survey")
survey.layer("Film title")["content"]["text"] = "SIGNAL\nFIELD"
for line in survey.metrics("Film title")["lines"]:
    print(line["left"], line["right"], line["baseline"])
survey.write()
```

Both survey placements now use the edited title. Their separate timings remain in `composition.timeline`. [Example artwork](../examples/signal-atlas/survey.xml) · [Authoring format](../format/spec/project-format.md)

## API and checks

- `Project.open` accepts a composition directory or its `composition.timeline`. `project.details` lists placed leaf definitions such as `survey` or `act/title`. Asset paths in each detail are relative to that detail’s directory.
- `sequence.layer(*names)` follows named children. Use `sequence.add(graphic, *parent)` to insert a graphic, `label(...)` to build a text layer, or `encode_sequence(document)` to emit XML.
- `sequence.validate()` checks pending changes at every placement. `write()` checks the candidate, preserves no-op bytes and writes the detail atomically. If a cooperating writer changed the file or an edit would lose ambiguous XML markup, reopen the detail and resolve the conflict. [SDK tests](tests/test_xml_authoring.py)

Run `python3 -B -m unittest discover -s python/tests` with the environment above. To use the package from another directory, install it in a virtual environment with `python3 -m pip install ./python` from the repository root. Put `n4` on PATH, set `N4_BIN`, or pass `n4=` to `Project.open`.
