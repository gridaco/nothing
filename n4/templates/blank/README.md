# Hello

Follow the blue bead for 4.5 seconds. The camera pulls back from its rail to reveal nine little machines. The bead grows, becomes a period beside a letter, and drops into place after “Hello”.

- **Edit a mechanism.** Open [studies.nothing](scenes/studies.nothing) at frame 24. The named groups hold the eight outer studies. In Transit, the moon follows the front arc for 12 frames and the back arc for 12. The planet hides it as it passes behind. In Transfer, the strings form a three-point polyline. Both top points stay on the beam. The ball attaches to the middle point with `vertex="1"`.
- **Pull focus inside one tile.** In [center.nothing](scenes/center.nothing), change the frame-30 `focus-distance` from `371` to `255`. At frame 30 the grid camera is stationary. Compare the two ends of the rail.
- **Change the word.** Edit [main.nothing](scenes/main.nothing). Project frame 72 shows the full word. The preceding [close-up](scenes/macro.nothing) uses the same artwork and shifts focus from the period to the letter between project frames 50 and 65.
- **Change the bounce.** In [period.nothing](scenes/period.nothing), lower the frame-23 `translate-y` key for a higher rebound. In the [timeline](composition.timeline), switch V2 off to hide the bouncing period in the wide shot, or A1 on to hear the landing at frame 88.

```sh
review=$(mktemp -d)
n4 render . --frames 0,24,47,65,72,88,107 --out "$review/frames"
```

[N4 authoring guide](https://nothing.graphics/docs/n4)
