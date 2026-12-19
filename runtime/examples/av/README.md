# AV

A 14-second landscape reel places six external fixture movies in a 3×2 grid with narrow white gutters on a 1920×1080 canvas. Each cell fills its bounds with a center crop. The clips appear one frame apart at 30 fps. All six are visible by 167 ms and stay on screen through the end. A WAV tap plays at the start. [Timeline](composition.timeline)

Initialize the pinned fixtures submodule from the repository root with `git submodule update --init --checkout third_party/externals/fixtures`, then run `just editor examples/av` from `runtime/`. The assets are relative symlinks. Use `cp -RL` to make a self-contained copy.

Step through frames 0–5 to see the six reveals. In a copy, move the start of `V6` from frame 5 to frame 8 and keep its end at frame 420. Compare frame 6 with the original edit. To reposition the raft cell, adjust the group translation in [raft.nothing](raft.nothing).

- **Moon Turntable** — NASA's Scientific Visualization Studio, visualization by Ernie Wright. U.S. public domain as recorded in the [fixture source record](https://github.com/gridaco/fixtures/blob/main/video/moon-turntable-1920x1080.mp4.txt).
- **Grand Canyon Temples Aerial** — National Park Service, Richard Burton. U.S. public domain as recorded in the [fixture source record](https://github.com/gridaco/fixtures/blob/main/video/grand-canyon-temples-aerial-1920x1080.mp4.txt).
- **Blue Raft in Rapid** — National Park Service, Blum, Wang, and Well. U.S. public domain as recorded in the [fixture source record](https://github.com/gridaco/fixtures/blob/main/video/blue-raft-in-rapid-1920x1080.mp4.txt).
- **Rolling Mist Clouds** — Free Nature Stock, [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). [Fixture source record](https://github.com/gridaco/fixtures/blob/main/video/rolling-mist-clouds-4096x2304.mp4.txt)
- **Saturn V Liftoff** — NASA / James Bilbrey, Marshall Space Flight Center. [Fixture source record](https://github.com/gridaco/fixtures/blob/main/video/saturn-v-liftoff-1920x1080.mp4.txt)
- **Artemis II Liftoff** — NASA / Jamie Peer, Kennedy Space Center. The source is 8K at 60 fps. [Fixture source record](https://github.com/gridaco/fixtures/blob/main/video/artemis-ii-liftoff-7680x4320.mp4.txt)
- **Tap** — Synthesized for the [starter film](../../docs/assets.md) and dedicated under [CC0 1.0](../../LICENSES/CC0-1.0.txt).
