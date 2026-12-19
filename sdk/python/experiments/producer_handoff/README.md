# Two cuts of a Blender take

The sail changes from red to blue. Keep both cuts, including the return's
in-point, and keep the original available after delivery. The supplier
can close Blender before anyone opens the film.

**Private experiment · dev20.** [Findings](../../../../runtime/wg/sdk-harness/producer-handoff.md)
· [Two-cut brief](../../../../runtime/wg/sdk-harness/jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
· [Late and cancelled work](../replacement/README.md)

## Receive the take

[The cut](edit.py) names `shot.nothing` twice at 24 fps. Replace that
drawing in a new delivery. This keeps the original index bytes. A
`Timeline.replace_source` edit would change both references in the index.

```python
from pathlib import Path

from nothing.delivery import deliver
from edit import check_windows, movie_shot, two_cuts
from shoot import check_movie

def receive(movie: Path, destination: Path):
    check_movie(movie)
    film, second = two_cuts()
    second.slip(source_start=1)  # Omit for the original return.
    check_windows(film)
    return deliver(destination, film.files(drawings={"shot.nothing": movie_shot()}),
                   assets={"take.mp4": movie})
```

The imports from `edit` and `shoot` are local to this experiment. The
supplier checks the complete take before sending either form. The
movie drawing is one timed reference on a 30 fps clock. The numbered
version uses [ten one-frame sequences](edit.py), each with an image
paint. `1001.png` starts at zero. [Both deliveries](replay.py) use
the same two six-frame windows. A third frame of trim needs more
footage than the supplier promised. The [replacement replay](replay.py)
also checks that both cuts still use the same definition and that A's
record rejects B in each format after moving the folders.

## Reproduce

From `runtime/` use Python 3.11+ with [libnothing from this checkout](../../README.md)
and Pillow, Blender 5.3, FFmpeg with libx264 and colorspace,
ffprobe, lsof and an Apple Silicon Mac with Metal. Use a compatible Nothing
CLI with the editor and native decoder. The [supplier](island.py)
runs Cycles on the CPU using Blender's factory startup. The artist
needs no SDK. Keep Python assertions enabled.

```sh
cargo build --locked --release --bin nothing --no-default-features --features skia-gpu,host-audio,native-decode
export PATH="$PWD/target/release:$PATH"
export NOTHING_BIN="$PWD/target/release/nothing"
export BLENDER=/Applications/Blender.app/Contents/MacOS/Blender
trial=../sdk/python/experiments/producer_handoff
mkdir -p .local
work=$(mktemp -d .local/takes-XXXXXX)
python -IB -m unittest discover -s "$trial" -v
python -B "$trial/replay.py" "$work/handoff"
python -IB "$trial/cold_seek.py" "$work/editor"
PYTHONPATH="$PWD/../sdk/python/examples" python -B -m unittest discover -s ../sdk/python/experiments/replacement
PYTHONPATH="$PWD/../sdk/python/examples" SDL_AUDIODRIVER=dummy python -B ../sdk/python/experiments/replacement/replay.py "$work/late"
```

Open `handoff/recipient/A/png` or `handoff/recipient/B/movie` below the
work folder as ordinary projects. The same cuts play at the original
speed in `handoff/A-png.mp4` and `handoff/B-movie.mp4`. Each is only
half a second long. Compare picture 1003 at film frames 2 and 6. The
move and slip copies sit beside the deliveries.

- [Producer](shoot.py) snapshots the recipe and color input, validates
  all ten PNGs and encodes a tagged silent movie. Each completed take has
  a manifest and a Blender log. Only the producer knows the input set.
- [Replay](replay.py) writes `handoff/results.json` with launch counts,
  callback order, refusals, sizes and export digests. It deliberately
  keeps the overrun projects outside the successful deliveries. The
  `offline-producer` folder holds the original work after the move.
- [Cold seek](cold_seek.py) runs in separate scratch sessions. It
  reproduces a known failure after overwriting an accepted video. A
  future host fix should turn that failure assertion into a comparison
  with the retained pixels. See `editor/result.json` for both results.
- [Replacement](../replacement/README.md#watch-the-change) tests actual
  late completion, cooperative cancellation and a live label edit.

For one outside proof, pass a number after the output folder. Compare
the decoded picture with a full delivery of the same color.

```sh
printf '%s\n' '{"sail":"#1263A4"}' > "$work/sail.json"
"$BLENDER" -b --factory-startup --python-exit-code 1 --python "$trial/island.py" -- "$work/sail.json" "$work/proof" 1006
```

All artwork and synthetic footage for this trial are original and
dedicated under [CC0](../../../../runtime/LICENSES/CC0-1.0.txt). No recordings
or third-party assets are required. The harness assumes a single
trusted operator and a fixed tool installation. It does not install
a watcher, run scripts on playback or provide multi-writer acceptance.
