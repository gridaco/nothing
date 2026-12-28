# libnothing internal alpha

**M4 · 0.1.0a1 · 16 December 2026 · Private distribution**

This M4A record refers to the original trial archives. For the current
build, use the [M4B compatibility decision](compatibility.md) and
[version checks](../../RELEASING.md#libnothing-and-the-runtime-version).

Install the local wheel with Python 3.11 or newer in a fresh environment.
The [package guide](../../../sdk/python/README.md) is also available in the
installed metadata. To make the first film in a blank folder, run

```sh
python -m pip install --no-index --no-deps ./libnothing-0.1.0a1-py3-none-any.whl
python -m nothing > short.py
python short.py
```

Open `on-my-way/composition.timeline` in Nothing. Move `cut` in the script to
36, choose a new output directory and build again. The two drawings
stay byte-identical. The punchline lands half a second earlier.

## What an author gets

| Task | Entry point | Dependency and limit |
| --- | --- | --- |
| Make and revise a drawing | `nothing.Scene` and `nothing.Drawing` | Python alone. Freeze a revision, then save its NCF bytes. |
| Request a computed sample | `nothing.Source` | Exact local seconds. The author supplies the function, outside tools, state, caching and replay. |
| Preview a drawing | `nothing.render` | A separate Nothing CLI, Metal and the required host fonts. Returns an ordered batch of PNG bytes. |
| Assemble and deliver a film | [Printed example](../../../sdk/python/src/nothing/_example.py) | The script writes two timeline rows. Nothing reads the film and exports with FFmpeg. |
| Try visibility and timed words | [`nothing.recipes`](../../../sdk/python/src/nothing/recipes.py) | Experimental. `during`, `Word`, `pages` and `cue` emit ordinary groups and spans or partition Python data. |
| Edit an existing project | [`from nothing.editor import Project`](../../../sdk/python/README.md) | Native CLI and POSIX locking. The editor stays independent of drawing construction. |

The [M3 reader](runtime.md) remains a private experiment outside the
wheel. No native code loads on `import nothing`. The timing helpers share
the package's validation of timed handles and colors so a failed call
cannot leave an extra group or word. Their names remain provisional.

## Independent use

One fresh coding agent received the distribution name, a private wheel
installation, a native executable and a five-second café brief. The
author began with `pip show libnothing`. Its summary led to the import
and the runnable example. The author assembled two shots, checked the
fonts and exported the film without the checkout or contributor skills.

**House Special.** A café offers free coffee. “Tomorrow.” fades in.
The second card remembers seeing the same promise yesterday. After the
first cut, the author had to hide the qualification at frame 56, bring it
back at 68 and leave the original fade, steam and cut at 78 untouched.

```python
# The author put the blink on a parent and kept the existing entrance.
visible = scene.group()
visible.opacity.hold([(0, 1), (56, 0), (68, 1)], fill="freeze")
fine = visible.group(at=(640, 541), opacity=0)
fine.opacity.linear([(39, 0), (45, 1)], fill="freeze")
```

Only frames 56–67 changed across two sets of 120 strict renders, within
the fine print. The second drawing and the timeline stayed byte-identical.
The author chose direct tracks. A single `during` interval would not
express the interruption. Keep it optional. A separate
[native test](../../../sdk/python/examples/test_native.py) combined a
finite window with a child's fade and a timed word in scrambled order.

The author had access to the same machine and model as the earlier
[discovery trials](discovery.md), with isolation by instruction.
This is one additional production and one revision.

## Upgrade and rollback

The [earlier distribution](https://pypi.org/project/libnothing/0.0.1a1/)
already owns the earlier editor import. The original alpha built both modules into
one wheel through a relative link to the checkout editor. Both archives
contained ordinary files, including the earlier wheel's identical editor.
The [current SDK](../../../sdk/README.md) uses `nothing.editor` instead.
Keep each historical wheel and its matching callers in a separate environment.

On macOS, Python 3.11.14 and 3.13.11 passed upgrades from 0.0.1a1 and
the development trial, a downgrade back to 0.0.1a1 and clean removal.
The six earlier editor tests passed at each applicable step. The old
editor reopened an alpha drawing after rollback. Python 3.9.6 refused
the alpha and retained the working earlier install. Python 3.10 was
untested and falls below the new minimum.

## Build and verify

From `runtime/`, use uv 0.9.26 and a fresh destination. Build the source
archive first and let uv build the wheel from it in the same invocation.

```sh
out="$(mktemp -d)"
uv build --out-dir "$out" ../sdk/python
twine check --strict "$out"/*.whl "$out"/*.tar.gz
tar -xzf "$out"/*.tar.gz -C "$out"
cd "$out"
python3.13 -m venv env
py="$out/env/bin/python"
"$py" -IB -m pip install --no-index --no-deps ./*.whl
src=libnothing-0.1.0a1
"$py" -IB -m unittest discover -s "$src/tests"
"$py" -IB -m unittest discover -s "$src/examples" -p test_distribution.py
"$py" -IB -m unittest discover -s "$src/examples" -p test_recipes.py
```

For the native cases use an editor-enabled Nothing CLI on Apple Silicon with
Metal, Arial and FFmpeg. Set `NOTHING_BIN` to its absolute path.

```sh
SDL_AUDIODRIVER=dummy "$py" -IB -m unittest discover -s "$src/examples" -p test_native.py
```

The 32 package, two installed-distribution and two example tests passed
outside the checkout on Python 3.11.14, 3.12.12, 3.13.11 and 3.15.2.
The three native tests passed on 3.13.11 with Apple silicon.
Strict exports of the starter, recut, gauge and wave succeeded. All 12
[discovery projects](discovery.md) and the [shop signs](runtime.md)
rebuilt byte for byte. A deliberately absent font appeared in
`missingFamilies` on a successful check and failed strict rendering.
Missing executables and out-of-range source batches also failed explicitly.

Twine's strict checks passed. A separate build from the extracted release
materials and a direct PEP 517 build produced the same wheel. The
checked files have these SHA-256 digests.

| File | SHA-256 |
| --- | --- |
| `libnothing-0.1.0a1-py3-none-any.whl` | `c77e8f95fb5210f91f60800da666ce4ec16338c8bacbd919ea2ce8ac5230af8e` |
| `libnothing-0.1.0a1.tar.gz` | `629fde467925c321e1cc636ee446f5bbd40e63cdc9eab05c4ee87ea05d9de54d` |

**Release decision.** Keep this build private. No publication, tag or
release workflow change. Decide the Python support floor, versioning,
experimental API policy and public migration with
[issue 199](https://github.com/gridaco/nothing/issues/199). The checks
above used one Mac. Other platforms and the hosted CI run are unverified.
