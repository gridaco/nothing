import assert from "node:assert/strict"
import { Composition, Scene, Shot, ratio, seconds } from "libnothing"

const text = bytes => new TextDecoder().decode(bytes)

function birds() {
  const page = new Scene(416, 216, { fps: 24 })
  page.sequence("bird-hop.nothing", { start: 0, duration: 48 })
  const right = page.sequence("bird-hop.nothing", { start: 0, duration: 48, at: [208, 0] })
  const original = page.freeze().ncf()
  right.delay("hop", { frames: 6 })
  const scale = 10n ** 30n
  right.parameter("blink", [[12, 0], [seconds(scale / 2n + 1n, scale), 1]])
  const revised = page.freeze().ncf()
  assert.throws(() => right.parameter("blink", [[8, 1], [8, 0]]), /increase/)
  assert.deepEqual(page.freeze().ncf(), revised)
  right.parameter("blink", null)
  const delayed = page.freeze().ncf()
  right.delay("hop", { frames: 0 })
  assert.deepEqual(page.freeze().ncf(), original)
  return [original, revised, delayed].map(text)
}

function twoHops() {
  const page = new Scene(160, 90, { fps: ratio(48000, 2002) })
  const lamp = page.group({ at: [24, 45] })
  lamp.circle({ at: [0, 0], r: 6, fill: "#FF8054FF" })
  const hop = page.action("hop", { duration: 12 })
  const keys = [[0, 24], [6, 120], [12, 24]]
  const bounce = hop.linear(lamp.x, keys)
  assert.throws(() => page.freeze(), /play/)
  assert.equal(lamp.fps.numerator, 24000n)
  assert.equal(lamp.fps.denominator, 1001n)
  hop.play({ start: 24 })
  const again = hop.play({ start: 48 })
  const first = page.freeze()
  const before = first.ncf()
  keys[2][0] = 5
  assert.throws(() => lamp.x.linear(keys), /keys\[2\].*24000\/1001 fps/)
  assert.deepEqual(page.freeze().ncf(), before)
  keys[2][0] = 12
  assert.throws(() => lamp.x.setKey({ frame: 6, value: 72 }), /hop/)
  assert.throws(() => hop.linear(bounce, keys), TypeError)
  assert.throws(() => bounce.hold(keys), TypeError)
  assert.deepEqual(page.freeze().ncf(), before)
  bounce.setKey({ frame: 6, value: 72 })
  const corrected = page.freeze().ncf()
  again.retime({ start: 54 })
  assert.deepEqual(first.ncf(), before)
  return [before, corrected, page.freeze().ncf()].map(text)
}

function station(checked) {
  const page = new Scene(64, 32, { fps: 24 })
  const film = new Composition(64, 32, { fps: 24 })
  const shot = new Shot("train", page.freeze(), { frames: 48 })
  const place = options => checked ? film.place(shot, options) : page.sequence("train.nothing", options)
  const capture = () => text(checked ? film.files().get("main.nothing") : page.freeze().ncf())
  const head = frame => checked ? frame : seconds(frame, 24)
  const first = place({ start: 0, duration: 24, sourceStart: head(12) })
  const again = place({ start: 32, duration: 8 })
  first.crop({ start: 6 })
  assert.deepEqual(first.sourceTime(6), seconds(18, 24))
  assert.throws(() => first.sourceTime(24), RangeError)
  const crop = capture()
  first.move({ start: 9 })
  const moved = capture()
  first.slip({ sourceStart: head(24) })
  const slipped = capture()
  assert.throws(() => first.replaceWindow({ start: 2, duration: 26, sourceStart: 24 }),
    checked ? RangeError : TypeError)
  assert.equal(capture(), slipped)
  first.replaceWindow({ start: 2, duration: 26, sourceStart: head(6) })
  assert.deepEqual(again.sourceTime(32), seconds(0))
  const states = [crop, moved, slipped, capture()]
  if (!checked) {
    first.replaceWindow({ start: seconds(1, 48), duration: 24, sourceStart: seconds(0) })
    first.crop({ start: 6 })
    assert.throws(() => first.sourceTime(seconds(49, 48)), RangeError)
    states.push(capture())
  }
  return states
}

function parade() {
  const scene = new Scene(40, 40, { fps: 24 })
  const paw = scene.group()
  paw.circle({ at: [20, 20], r: 8, fill: "#FF8054FF" })
  const wave = scene.action("wave", { duration: 12 })
  wave.linear(paw.y, [[0, 0], [12, -8]])
  const play = wave.play({ start: 0, rate: ratio(3, 2), repeat: 2, fadeIn: 6 })
  const original = scene.freeze().ncf()
  assert.throws(() => play.retime({ start: 8, fadeOut: 11 }), /fades/)
  assert.deepEqual(scene.freeze().ncf(), original)
  play.retime({ start: 8, fadeOut: seconds(5, 12) })

  const shot = new Shot("paw", scene.freeze(), { frames: 48 })
  const film = new Composition(600, 40, { fps: 24 })
  const cast = []
  for (let seat = 0; seat < 15; seat++) {
    for (const start of [0, 48, 96]) {
      const copy = film.place(shot, { start, duration: 48 })
      const x = seat * 40
      const track = copy.x.linear([[0, x], [12, x]], { fill: "freeze" })
      cast.push({ copy, track, x })
    }
  }
  const before = film.files()
  assert.deepEqual([...before.keys()].sort(), ["main.nothing", "paw.nothing"])
  assert.throws(() => cast[0].track.setKey({ at: seconds(1, 2), value: 5 }), /frame: 12/)
  assert.deepEqual(film.files(), before)
  const edits = cast.map(({ copy, track, x }) => {
    copy.delay("wave", { frames: 3 })
    track.setKey({ frame: 12, value: x + 5 })
    const changed = film.files()
    assert.equal(changed.size, 2)
    assert.deepEqual(changed.get("paw.nothing"), before.get("paw.nothing"))
    copy.delay("wave", { frames: 0 })
    track.setKey({ frame: 12, value: x })
    assert.deepEqual(film.files(), before)
    return text(changed.get("main.nothing"))
  })
  return { shot: text(before.get("paw.nothing")), main: text(before.get("main.nothing")), edits }
}

process.stdout.write(JSON.stringify({
  birds: birds(), hops: twoHops(), parade: parade(), link: station(false), shot: station(true),
}))
