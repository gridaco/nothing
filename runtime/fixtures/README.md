# Shared test fixtures

Keep test inputs small and stable. Reuse one sample for each behavior. Record what it tests, where it came from, and its license. The original media and authored inputs here carry the [CC0 dedication](../LICENSES/CC0-1.0.txt).

## Prepare fixtures

Install Python 3.12 or later and FFmpeg with libx264 and ffprobe. Set up the Python dependencies once from `runtime/`.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r fixtures/requirements.txt
just fixtures
```

`just fixtures` rebuilds all generated media. It uses the root `.venv` when present and accepts `NOTHING_FIXTURE_PYTHON` to select another interpreter. `just editor-test` prepares missing fixtures before it runs.

## Add a fixture

- For recorded media or authored data, check in the original under its normal name. Keep the input and any required sidecars together. Record tracked media in the [asset inventory](../docs/media.sha256).
- For reproducible media, check in one adjacent Python recipe per output. Name it `<name>.<ext>.py` and have it write `<name>.generated.<ext>` next to itself when run with no arguments. For example, [`restore.gif.py`](images/gif/restore.gif.py) writes `restore.generated.gif`. Commit the recipe and its source inputs. Git ignores the output.
- Keep recipes alongside their files in the existing fixture directories. Share Python code through an adjacent module with a single `.py` suffix. To rebuild only one output, run its recipe with the fixture Python environment.
- Use compact encodings such as lossless WebP for reference stills where the test permits. Use the [example films](../examples/README.md) directly or via a relative symlink when a test needs an example. Each example carries its own runtime assets. The [format crate](../format/README.md) owns parser and compatibility inputs.

## Samples

| Input | What it exercises |
| --- | --- |
| [GIF recipe](images/gif/restore.gif.py) and [WebP controls](images/webp/README.md) | Alpha, timing, frame disposal, ICC conversion and decoded pixel references |
| [Numbered video](video/numbered.md) and [browser recording](video/screen-capture/README.md) | Exact seeking, variable frame timing and draft proxies |
| [A/V cut](video/av-cut/README.md) | Sample-accurate cut and sync checks with synthetic audio and video |
| [Nothing Grid Sans](fonts/README.md) | Text metrics, shaping and bidirectional selection |
| [USD sources](usd/README.md) | Hierarchy, materials, UV seams and packaging |
| [Creator projects](projects/creator/README.md) | Mixed-media projects in the JSON form from before NCF, kept as records |
