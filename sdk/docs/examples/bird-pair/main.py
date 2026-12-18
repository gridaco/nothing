from pathlib import Path

from nothing import Scene
from nothing.edit import controls

source = Path("bird-hop.nothing")
info = controls(source)
eye = info.parameters.get("blink")
if eye is None or info.fps != 24 or "hop" not in info.actions:
    raise ValueError("This cut needs a bird with blink and hop at 24 fps")

scene = Scene(416, 216, fps=24)
scene.sequence(source.name, start=0, duration=48)
right = scene.sequence(source.name, start=0, duration=48, at=(208, 0))
first = scene.freeze()

right.delay("hop", frames=6)
right.parameter("blink", [(10, eye.base), (14, eye.max), (18, eye.base)])
Path("first.nothing").write_bytes(first.ncf())
Path("revised.nothing").write_bytes(scene.freeze().ncf())
