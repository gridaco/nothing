from fractions import Fraction
from pathlib import Path

from nothing import Scene
from nothing.animation import seconds

scene = Scene(160, 90, fps=24, background="#191636FF")
ground = scene.group()
ground.rect(at=(80, 78), width=36, height=4, radius=2, fill="#564F7EFF")
ball = scene.group(at=(80, 68))
ball.circle(at=(0, 0), r=8, fill="#FF8054FF")
ball.circle(at=(-3, -3), r=2, fill="#FFF1BDFF")

hop = scene.action("hop", duration=12)
hop.linear(ball.y, [(0, 68), (6, 20), (12, 68)])
hop.play(start=0)
again = hop.play(start=seconds(1, 2))
first = scene.freeze()

again.retime(start=16, rate=Fraction(3, 2))
Path("first.nothing").write_bytes(first.ncf())
Path("revised.nothing").write_bytes(scene.freeze().ncf())
