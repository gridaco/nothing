from pathlib import Path

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot

scene = Scene(240, 120, fps=24)
station = scene.group()
station.rect(at=(120, 60), width=240, height=120, fill="#1C244BFF")
station.circle(at=(184, 32), r=16, fill="#FFDEA5FF")
station.rect(at=(120, 84), width=240, height=2, fill="#818AB3FF")
car = scene.group(at=(26, 68))
car.rect(at=(0, 0), width=48, height=22, radius=8, fill="#FF684DFF")
for x in (-14, 14):
    car.circle(at=(x, 11), r=4, fill="#ADB7DAFF")
    car.rect(at=(x, -3), width=10, height=8, radius=2, fill="#FFF5D8FF")
car.x.linear([(0, 26), (47, 214)], fill="freeze")

train = Shot("train", scene.freeze(), frames=48)
film = Composition(240, 120, fps=24)
arrival = film.place(train, start=0, duration=24, source_start=12)
returning = film.place(train, start=32, duration=8)

arrival.crop(start=6)
assert arrival.source_time(6) == seconds(3, 4)
assert arrival.source_time(seconds(13, 48)) == seconds(37, 48)
arrival.move(start=9)
arrival.slip(source_start=24)
short = film.files()

try:
    arrival.replace_window(start=2, duration=26, source_start=24)
except ValueError:
    assert film.files() == short
else:
    raise AssertionError("This would need 50 source frames")

arrival.replace_window(start=2, duration=26, source_start=6)
assert returning.source_time(32) == seconds(0)
Path("first.nothing").write_bytes(short["main.nothing"])
for name, data in film.files().items():
    Path(name).write_bytes(data)
