from pathlib import Path

import nothing as n

scene = n.Scene(160, 90, fps=24)
light = scene.group(at=(24, 45))
light.circle(at=(0, 0), r=6, fill="#FF8054FF")
travel = light.x.linear([(0, 24), (12, 136)], fill="freeze")
first = scene.freeze()
travel.set_key(frame=12, value=96)
revised = scene.freeze()

Path("first.nothing").write_bytes(first.ncf())
Path("revised.nothing").write_bytes(revised.ncf())
