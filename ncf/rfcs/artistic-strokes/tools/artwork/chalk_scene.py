#!/usr/bin/env python3
"""Writes ncf/examples/brush-strokes/chalk.nothing.

    python3 ncf/rfcs/artistic-strokes/tools/artwork/chalk_scene.py > ncf/examples/brush-strokes/chalk.nothing

A chalk light bulb that boils. DRAWING holds the doodle once, one entry for
each chalk stroke. The scene carries it retraced four times, the way a hand
draws the same thing again: every stroke lands a little off and a little
turned, every point wanders by a pixel or two, and the chalk touches down
and lifts a little early or late. Each retracing is one held key of the
path's `d`, and the four repeat on threes.

Standard library only. The seed is fixed, so the output is the committed
scene byte for byte.
"""
import math
import random
import sys

SEED = 2
POSES, HOLD, LOOPS = 4, 3, 8    # four drawings, three frames each, for 96 frames
SHIFT, TURN, WANDER, REACH = 1.2, 0.01, 1.2, 2.5    # pixels, radians, pixels, pixels

# The canvas points of each stroke, in the order the chalk meets them. Three
# points are a start, a control and an end (M Q). A longer stroke is a smooth
# chain: a start, two controls and a point, then one control and a point for
# each further curve (M C S S ...).
DRAWING = [
    # The glass: two halves, each from the top down its side into the neck.
    [(666, 236), (619, 225), (571, 246), (545, 287), (526, 381), (559, 418), (590, 474), (592, 489)],
    [(620, 240), (664, 227), (712, 247), (736, 289), (753, 384), (720, 419), (691, 473), (690, 490)],
    # The filament.
    [(568, 390), (575, 379), (584, 348), (593, 348), (608, 387), (617, 387),
     (631, 347), (640, 347), (654, 387), (663, 387), (678, 348), (687, 348), (705, 379), (712, 390)],
    # The screw base: three threads and the tip.
    [(583, 507), (640, 509), (697, 520)],
    [(587, 533), (642, 536), (693, 546)],
    [(594, 560), (640, 563), (686, 572)],
    [(613, 586), (640, 607), (668, 588)],
    # The rays, each drawn outward.
    [(488, 341), (454, 339), (420, 340)],
    [(504, 272), (472, 257), (442, 239)],
    [(567, 212), (552, 180), (533, 151)],
    [(643, 191), (642, 156), (644, 121)],
    [(711, 210), (729, 181), (743, 150)],
    [(776, 269), (805, 250), (836, 235)],
    [(791, 339), (826, 339), (861, 336)],
]


def retrace(rnd, stroke):
    """The stroke as a hand draws it again, on whole pixels."""
    def about():        # roughly normal: mostly within one either way, never past three
        return 2 * (rnd.random() + rnd.random() + rnd.random()) - 3

    cx, cy = sum(x for x, _ in stroke) / len(stroke), sum(y for _, y in stroke) / len(stroke)
    dx, dy, turn = SHIFT * about(), SHIFT * about(), TURN * about()
    points = []
    for x, y in stroke:
        x, y = x - cx, y - cy
        points.append([cx + x - y * turn + dx + WANDER * about(), cy + y + x * turn + dy + WANDER * about()])
    for end, inner in ((0, 1), (-1, -2)):
        ux, uy = points[end][0] - points[inner][0], points[end][1] - points[inner][1]
        reach = REACH * about() / math.sqrt(ux * ux + uy * uy)
        points[end][0] += ux * reach
        points[end][1] += uy * reach
    return [(math.floor(x + 0.5), math.floor(y + 0.5)) for x, y in points]


def subpath(stroke):
    def numbers(points):
        return ' '.join('%d %d' % p for p in points)

    if len(stroke) == 3:
        return 'M%s Q%s' % (numbers(stroke[:1]), numbers(stroke[1:]))
    d = 'M%s C%s' % (numbers(stroke[:1]), numbers(stroke[1:4]))
    for k in range(4, len(stroke), 2):
        d += ' S' + numbers(stroke[k:k + 2])
    return d


def main():
    rnd = random.Random(SEED)
    poses = [' '.join(subpath(retrace(rnd, stroke)) for stroke in DRAWING) for _ in range(POSES)]
    keys = ['        <key frame="%d" value="%s" ease="hold"/>' % (k * HOLD, d) for k, d in enumerate(poses)]
    keys.append('        <key frame="%d" value="%s"/>' % (POSES * HOLD, poses[0]))
    sys.stdout.write('\n'.join([
        '<scene width="1280" height="720" frame-rate="24" background="#1F2B2AFF">',
        '  <shape>',
        '    <path d="%s">' % poses[0],
        '      <animate attributeName="d" repeatCount="%d">' % LOOPS,
        *keys,
        '      </animate>',
        '    </path>',
        '    <stroke stroke-width="16">',
        '      <brush type="stretch" href="./assets/chalk.svg"/>',
        '      <paint><solid color="#F1EEE6FF"/></paint>',
        '    </stroke>',
        '  </shape>',
        '</scene>',
    ]) + '\n')


if __name__ == '__main__':
    main()
