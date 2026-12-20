# Render one frozen drawing

Use a trusted Nothing CLI with Metal on macOS. Put `nothing`
on your `PATH` or pass `executable="/path/to/nothing"` to `render`. The optional
[text measurement](README.md#move-the-letters-experimental) also runs
the CLI and accepts the same `executable` argument.

Install the fonts used by the drawing on that host. Rendering a single
drawing in a temporary directory does not load another project's
`ncf-fonts.json`. Use the CLI on the project itself to review its bindings.

```python
import nothing as n

page = n.Scene(320, 200, fps=24)
box = page.rect(at=(40, 100), anchor=(0, 0.5), width=80, height=40, fill="white")
box.width.linear([(8, 80), (20, 140)], fill="freeze")
picture = page.freeze()
middle, start, again = n.render(picture, frames=[14, 8, 14])
```

`frames` is a nonempty ordered sequence of unsigned 32-bit Python integers.
Use the drawing's own frame grid. A still made by a Python function at
1½ seconds has just frame zero. Nothing checks coverage on the standalone
scene, including the last key for these tracks.

Standalone rendering needs both scene dimensions. Nothing rounds each axis
up to whole output pixels. The saved drawing keeps its fractional sizes.
Place a drawing with inherited dimensions in a sized parent to preview it.

Native rendering limits each canvas axis to 8192 pixels and the scene
rate to 240 fps. The last key can be at frame `2**32 - 2` at most.
Nothing counts from frame zero, so the last key's index plus one must fit an
unsigned 32-bit frame count. Python can still build and save drawings
that exceed these native limits.

One call writes `picture.ncf()` to a private temporary directory and runs
one batch with `nothing render --strict`. It checks
the ordered receipt, the raster painter, indexed filenames, and each PNG's
RGBA header, dimensions, data marker and end marker. Nothing owns pixel evaluation
and encoding. The adapter does not decode pixels or check chunk CRCs.
The returned tuple holds one independent PNG byte string per request,
including repeats. The temporary files are removed before return.

Bad arguments raise `TypeError` or `ValueError`. Launch failures raise
`OSError`, including `FileNotFoundError` for a missing executable. The frame
list must fit the platform's command line. A native refusal or an inconsistent
delivery raises `RuntimeError` for the whole batch. Successful command
diagnostics on standard error surface as `RuntimeWarning`.
