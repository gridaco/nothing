---
title: Give the second bounce a pause
description: Keep one hop, play it twice and squeeze the second play into eight frames.
calls: Scene.action, Action.linear, Action.play, Play.retime
---

A bouncing ball needs a moment on the ground before its second jump.
The animation still has to finish at frame 24. Leave the first hop alone.

## Play the same action twice

[Set up a folder](first-cut.md#set-up-a-folder) and run `python main.py`
or `node main.ts`. Use a fresh folder for each language. Both programs
write `first.nothing` and `revised.nothing`, replacing any existing files.

The action takes 12 frames at 24 fps. The first play starts at frame 0.
The second starts at half a second, exactly frame 12. Each plays once
at normal speed when you omit the rate and repeat count.

Keep the handle from the second `play`. Move it to frame 16 and speed
it up by a factor of 3/2. The four frames spent waiting plus eight
frames in the air still fit the original 12 frames.

[Retime the second hop](../examples/two-hops/)

## Check the landing

Smaller y values put the ball higher on screen. At frame 6 both takes
reach the same height. At frame 14 the revised ball is still resting.
At frame 20 it reaches the top of the second bounce. Both takes land
at frame 24.

To make **both** hops shallower, change the middle key from 20 to 36
on the action track. To move just one hop in time, keep using its play.
