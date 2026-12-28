// Requires the native sidecar, a Metal device, FFmpeg and Unix pipes.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';

const bin = resolve(process.env.NOTHING_HOST_BIN ?? 'target/debug/nothing-host');
const temp = mkdtempSync(join(tmpdir(), 'nothing-opening-contract-'));
const project = join(temp, 'film');
const wrapperBin = join(temp, 'bin');
const blocked = join(temp, 'blocked');
const gate = join(temp, 'gate');
const scanLog = join(temp, 'scan.log');

const clean = (message) => message.replace(/0x[\da-f]+/gi, '<ffprobe address>');
const fit = { kind: 'fit', width: 16, height: 16 };
const picture = { frame: 0, generation: 1, pictureTarget: fit, pictureTargetGeneration: 1 };

function call(program, args) {
  return execFileSync(program, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
}

async function waitFor(check, what) {
  const deadline = Date.now() + 5000;
  do {
    if (check()) return;
    await delay(10);
  } while (Date.now() < deadline);
  throw new Error('Timed out waiting for ' + what);
}

function probePid() {
  return existsSync(blocked) && Number(readFileSync(blocked, 'utf8').trim());
}

function running(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (err) {
    if (err.code === 'ESRCH') return false;
    throw err;
  }
}

async function releaseGate() {
  const writer = spawn('/bin/sh', ['-c', 'printf "release\\n" > "$1"', 'release-gate', gate], {
    stdio: 'ignore', timeout: 5000, killSignal: 'SIGKILL',
  });
  assert.deepEqual(await once(writer, 'exit'), [0, null]);
}

async function withHost(staged, check, replay) {
  rmSync(blocked, { force: true });
  rmSync(scanLog, { force: true });
  const host = spawn(bin, ['--editor', ...(staged ? ['--opening-picture'] : []), project], {
    stdio: ['pipe', 'pipe', 'inherit', 'pipe'],
    env: {
      ...process.env,
      PATH: wrapperBin + delimiter + process.env.PATH,
      SDL_AUDIODRIVER: 'dummy',
      NOTHING_OPENING_PROBE_GATE: gate,
      NOTHING_OPENING_PROBE_BLOCKED: blocked,
      NOTHING_OPENING_REAL_FFPROBE: realFfprobe,
      NOTHING_OPENING_SCAN_LOG: scanLog,
      NOTHING_OPENING_SCAN_CAPTURE: replay?.capture ?? '',
      NOTHING_OPENING_SCAN_PREFIX: replay?.prefix ?? '',
      NOTHING_OPENING_SCAN_TAIL: replay?.tail ?? '',
      NOTHING_OPENING_SCAN_GATED: replay?.gated ? 'yes' : '',
    },
    timeout: 20_000,
    killSignal: 'SIGKILL',
  });
  const closed = once(host, 'close');
  const lines = createInterface({ input: host.stdout });
  const controls = lines[Symbol.asyncIterator]();
  const pixels = host.stdio[3][Symbol.asyncIterator]();
  let remainder = Buffer.alloc(0);

  function send(...requests) {
    host.stdin.write(requests.map(request => JSON.stringify(request)).join('\n') + '\n');
  }

  async function receive(id) {
    while (true) {
      const line = await controls.next();
      assert.equal(line.done, false, 'Sidecar closed with request ' + id + ' unanswered');
      const reply = JSON.parse(line.value);
      if (reply.event) continue;
      assert.equal(reply.id, id, JSON.stringify(reply));
      if (!reply.bytes) return { reply };
      while (remainder.length < reply.bytes) {
        const part = await pixels.next();
        assert.equal(part.done, false, 'Sidecar closed before delivering RGBA');
        remainder = Buffer.concat([remainder, part.value]);
      }
      const rgba = remainder.subarray(0, reply.bytes);
      remainder = remainder.subarray(reply.bytes);
      return { reply, rgba };
    }
  }

  try {
    await check(send, receive, closed, () => host.stdin.end());
  } finally {
    const pid = probePid();
    lines.close();
    if (host.exitCode === null) host.kill('SIGKILL');
    if (pid && running(pid)) process.kill(pid, 'SIGKILL');
    await closed;
  }
}

async function begin(send, receive, requested = picture) {
  send({ id: 1, op: 'openingpicture', ...requested }, { id: 2, op: 'inspect' });
  const opening = await receive(1);
  const { reply, rgba } = opening;
  assert.deepEqual(
    [reply.ok, reply.openingId, reply.revision, reply.frame, reply.generation, reply.pictureTargetGeneration],
    [true, 1, undefined, requested.frame, requested.generation, requested.pictureTargetGeneration],
  );
  const { width, height } = requested.pictureTarget;
  assert.deepEqual([reply.width, reply.height, rgba?.length], [width, height, width * height * 4]);
  return opening;
}

async function checkSampledMovie() {
  const capture = join(temp, 'active-probe.json');
  const requested = { ...picture, pictureTarget: { kind: 'fit', width: 32, height: 18 } };
  const requestSeek = (send, id, revision) => send({
    id, op: 'seek', ...requested, generation: 2, revision,
  });
  let reference;
  await withHost(false, async (send, receive) => {
    send({ id: 1, op: 'inspect' });
    const { reply: inspected } = await receive(1);
    assert.equal(inspected.ok, true);
    requestSeek(send, 2, inspected.revision);
    reference = await receive(2);
    assert.equal(reference.reply.ok, true);
    const offset = (9 * 32 + 16) * 4;
    const [r, g, b, a] = reference.rgba.subarray(offset, offset + 4);
    assert.ok(r < 64 && g < 64 && b > 180 && a === 255,
      `Expected blue held source sample at the center, got RGBA [${[r, g, b, a]}]`);
    assert.ok(reference.reply.diagnostics.some(diagnostic => diagnostic.code === 'source_color_assumed'));
    send({ id: 3, op: 'close' });
    assert.equal((await receive(3)).reply.ok, true);
  }, { capture });

  const probe = JSON.parse(readFileSync(capture, 'utf8'));
  const { frames, streams } = probe;
  const fields = Object.keys(probe);
  assert.ok(fields.indexOf('frames') < fields.indexOf('streams'), 'Expected frame records before the stream record');
  assert.equal(streams.length, 1);
  const [stream] = streams;
  assert.deepEqual([stream.codec_name, stream.width, stream.height, stream.pix_fmt],
    ['h264', 1280, 720, 'yuv420p']);
  for (const record of [stream, ...frames]) {
    for (const field of ['color_space', 'color_transfer', 'color_primaries', 'color_range']) {
      assert.equal(record[field], undefined, `Generated media unexpectedly signals ${field}`);
    }
  }
  // The selected authored frames have PTS 0, 1, 4, 5, ... at 24 fps.
  // At source time 2/24s the movie must still show the blue frame from 1/24s.
  const [ticksNumerator, ticksDenominator] = stream.time_base.split('/').map(Number);
  assert.deepEqual(frames.slice(0, 3).map(frame =>
    (frame.pts - frames[0].pts) * ticksNumerator * 24 / ticksDenominator), [0, 1, 4]);
  assert.ok(frames.length > 3);

  // Preserve the order actually emitted by ffprobe. The stream record at EOF
  // must stay gated; the editor can still request real early stream metadata.
  const prefix = join(temp, 'active-prefix.json');
  const tail = join(temp, 'active-tail.json');
  const badTail = join(temp, 'active-bad-tail.json');
  const records = rows => rows.map(row => JSON.stringify(row)).join(',\n');
  writeFileSync(prefix, '{"frames":[\n' + records(frames.slice(0, 3)) + ',\n');
  const writeTail = (path, rows) => writeFileSync(path,
    records(rows) + '\n],"streams":' + JSON.stringify(streams) + '}\n');
  writeTail(tail, frames.slice(3));
  writeTail(badTail, [
    ...frames.slice(3, -1), { ...frames.at(-1), color_space: 'bt470bg' },
  ]);

  const scanEvents = () => readFileSync(scanLog, 'utf8').trim().split('\n');
  async function takeOpening(send, receive) {
    const { reply, rgba } = await begin(send, receive, requested);
    await waitFor(probePid, 'sampled source scan to deliver the prefix and hold its tail');
    const pid = probePid();
    assert.deepEqual(scanEvents(), [`start ${pid}`], 'The active scan is still before EOF');
    assert.ok(running(pid));
    assert.deepEqual(rgba, reference.rgba);
    assert.deepEqual(reply.diagnostics, reference.reply.diagnostics);
    assert.deepEqual(reply.render, reference.reply.render);
    return pid;
  }

  await withHost(true, async (send, receive, closed, endInput) => {
    const pid = await takeOpening(send, receive);
    endInput();
    await assert.rejects(receive(2), /request 2 unanswered/);
    assert.deepEqual(await closed, [0, null]);
    await waitFor(() => !running(pid), 'active scan to exit when the client disconnects');
    assert.deepEqual(scanEvents(), [`start ${pid}`]);
  }, { prefix, tail, gated: true });

  await withHost(true, async (send, receive) => {
    const pid = await takeOpening(send, receive);
    requestSeek(send, 3, 0);
    const { reply: pending } = await receive(3);
    assert.equal(pending.ok, false);
    assert.match(pending.error, /editor is still opening/);
    await releaseGate();
    const { reply: inspected } = await receive(2);
    assert.equal(inspected.ok, true);
    assert.equal(inspected.supportsAddressedHover, true);
    assert.ok(Number.isInteger(inspected.revision));
    requestSeek(send, 4, inspected.revision);
    const accepted = await receive(4);
    assert.deepEqual([accepted.reply.ok, accepted.reply.revision], [true, inspected.revision]);
    assert.deepEqual(accepted.rgba, reference.rgba);
    assert.deepEqual(accepted.reply.diagnostics, reference.reply.diagnostics);
    assert.deepEqual(accepted.reply.render, reference.reply.render);
    assert.deepEqual(scanEvents(), [`start ${pid}`, `end ${pid}`]);
    send({ id: 5, op: 'close' });
    assert.equal((await receive(5)).reply.ok, true);
  }, { prefix, tail, gated: true });

  await withHost(true, async (send, receive) => {
    send({ id: 1, op: 'openingpicture', ...requested, frame: 1000 }, { id: 2, op: 'inspect' });
    const { reply, rgba } = await receive(1);
    assert.deepEqual(
      [reply.ok, reply.openingId, reply.frame, reply.empty, reply.revision, rgba],
      [true, 1, 1000, true, undefined, undefined],
    );
    const { reply: inspected } = await receive(2);
    assert.equal(inspected.ok, true);
    assert.ok(Number.isInteger(inspected.revision));
    send({ id: 3, op: 'close' });
    assert.equal((await receive(3)).reply.ok, true);
  });

  let legacyFailure;
  await withHost(false, async (send, receive) => {
    send({ id: 1, op: 'inspect' });
    legacyFailure = (await receive(1)).reply;
    assert.equal(legacyFailure.ok, false);
    assert.ok(legacyFailure.diagnostics.some(diagnostic => diagnostic.code === 'inconsistent_source_color'));
    assert.match(legacyFailure.error, /active\.nothing.*active\.mp4/);
  }, { prefix, tail: badTail });
  await withHost(true, async (send, receive) => {
    const pid = await takeOpening(send, receive);
    await releaseGate();
    const { reply: failure } = await receive(2);
    assert.equal(failure.ok, false);
    assert.equal(failure.revision, undefined);
    assert.deepEqual(failure.diagnostics, legacyFailure.diagnostics);
    assert.equal(failure.error, legacyFailure.error);
    assert.deepEqual(scanEvents(), [`start ${pid}`, `end ${pid}`]);
  }, { prefix, tail: badTail, gated: true });

  await withHost(true, async (send, receive, closed) => {
    const pid = await takeOpening(send, receive);
    send({ id: 3, op: 'close' });
    assert.equal((await receive(3)).reply.ok, true);
    assert.deepEqual(await closed, [0, null]);
    await waitFor(() => !running(pid), 'cancelled active scan to exit without releasing its gate');
    assert.deepEqual(scanEvents(), [`start ${pid}`]);
  }, { prefix, tail, gated: true });

  await withHost(true, async (send, receive) => {
    const pid = await takeOpening(send, receive);
    const movie = join(project, 'active.mp4');
    const replacement = join(temp, 'replacement.mp4');
    copyFileSync(movie, replacement);
    renameSync(replacement, movie);
    const { reply: failure } = await receive(2);
    assert.equal(failure.ok, false);
    assert.equal(failure.revision, undefined);
    assert.match(failure.error, /active\.mp4/);
    assert.match(failure.error, /changed/);
    await waitFor(() => !running(pid), 'replaced source scan to exit without releasing its gate');
    assert.deepEqual(scanEvents(), [`start ${pid}`]);
  }, { prefix, tail, gated: true });
}

const realFfprobe = call('/bin/sh', ['-c', 'command -v ffprobe']).trim();
try {
  assert.equal(JSON.parse(call(bin, ['--capabilities'])).openingPicture, true);
  mkdirSync(project);
  mkdirSync(wrapperBin);
  call('mkfifo', [gate]);
  // Gate the real inactive scan before it starts, or replay the sampled scan
  // with its tail gated. No other process inherits the held scanner's pipes.
  writeFileSync(join(wrapperBin, 'ffprobe'), `#!/bin/sh
for arg do
  if [ "$arg" = "-show_frames" ]; then scan=yes; fi
  last=$arg
done
emit() {
  while IFS= read -r line || [ -n "$line" ]; do
    printf '%s\n' "$line"
  done < "$1"
}
if [ -n "$NOTHING_OPENING_SCAN_CAPTURE" ] && [ "$scan" = "yes" ] && [ "${"$"}{last##*/}" = "active.mp4" ]; then
  "$NOTHING_OPENING_REAL_FFPROBE" "$@" > "$NOTHING_OPENING_SCAN_CAPTURE" || exit $?
  emit "$NOTHING_OPENING_SCAN_CAPTURE"
  exit 0
fi
if [ -n "$NOTHING_OPENING_SCAN_PREFIX" ] && [ "$scan" = "yes" ] && [ "${"$"}{last##*/}" = "active.mp4" ]; then
  printf 'start %s\n' "$$" >> "$NOTHING_OPENING_SCAN_LOG"
  emit "$NOTHING_OPENING_SCAN_PREFIX"
  if [ "$NOTHING_OPENING_SCAN_GATED" = "yes" ]; then
    printf '%s\n' "$$" > "$NOTHING_OPENING_PROBE_BLOCKED"
    read -r release < "$NOTHING_OPENING_PROBE_GATE"
  fi
  emit "$NOTHING_OPENING_SCAN_TAIL"
  printf 'end %s\n' "$$" >> "$NOTHING_OPENING_SCAN_LOG"
  exit 0
fi
if [ -p "$NOTHING_OPENING_PROBE_GATE" ] && [ "$scan" = "yes" ] && [ "${"$"}{last##*/}" = "late.mp4" ]; then
  printf '%s\n' "$$" > "$NOTHING_OPENING_PROBE_BLOCKED"
  read -r release < "$NOTHING_OPENING_PROBE_GATE"
fi
exec "$NOTHING_OPENING_REAL_FFPROBE" "$@"
`, { mode: 0o755 });

  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 32x32\n[0,24) V1 early.nothing\n[24,48) V1 late.nothing\n');
  for (const [name, color] of [['early', 'red'], ['late', 'blue']]) {
    writeFileSync(join(project, name + '.nothing'),
      '<scene width="32" height="32" frame-rate="24"><sequence href="' + name + '.mp4" begin="0f" dur="24f" source-start="0s" gain="0"/></scene>');
    call('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `color=${color}:s=32x32:r=24:d=1`,
      '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-color_range', 'tv',
      '-x264-params', 'colorprim=bt709:transfer=bt709:colormatrix=bt709', join(project, name + '.mp4')]);
  }

  await withHost(true, async (send, receive) => {
    const { rgba: opening } = await begin(send, receive);
    await waitFor(probePid, 'inactive source probe to reach its gate');
    await releaseGate();
    const { reply: inspected } = await receive(2);
    assert.equal(inspected.ok, true);
    assert.ok(Number.isInteger(inspected.revision));
    send({ id: 3, op: 'seek', ...picture, generation: 2, revision: inspected.revision });
    const { reply: accepted, rgba } = await receive(3);
    assert.deepEqual([accepted.ok, accepted.revision], [true, inspected.revision]);
    assert.deepEqual(rgba, opening);
    send({ id: 4, op: 'close' });
    assert.equal((await receive(4)).reply.ok, true);
  });

  await withHost(true, async (send, receive, closed) => {
    await begin(send, receive);
    await waitFor(probePid, 'inactive source probe to reach its gate');
    const pid = probePid();
    send({ id: 3, op: 'close' });
    assert.equal((await receive(3)).reply.ok, true);
    assert.deepEqual(await closed, [0, null]);
    await waitFor(() => !running(pid), 'cancelled FFmpeg probe to exit');
  });

  // Keep the opening frame valid while breaking a source absent from that frame.
  rmSync(gate);
  const late = join(project, 'late.mp4');
  writeFileSync(late, 'invalid movie');
  let legacyFailure;
  await withHost(false, async (send, receive) => {
    send({ id: 1, op: 'inspect' });
    legacyFailure = (await receive(1)).reply;
    assert.equal(legacyFailure.ok, false);
  });
  await withHost(true, async (send, receive) => {
    await begin(send, receive);
    const { reply: failure } = await receive(2);
    assert.equal(failure.ok, false);
    assert.equal(failure.revision, undefined);
    assert.deepEqual(
      failure.diagnostics.map(diagnostic => ({ ...diagnostic, message: clean(diagnostic.message) })),
      legacyFailure.diagnostics.map(diagnostic => ({ ...diagnostic, message: clean(diagnostic.message) })),
    );
    assert.equal(clean(failure.error), clean(legacyFailure.error));
    assert.match(failure.error, /late\.mp4/);
  });
  console.log('Checked opening RGBA before inactive scanning, accepted pixels, cancellation, and late failure');

  call('mkfifo', [join(project, 'blocked.gif')]);
  writeFileSync(join(project, 'late.nothing'),
    '<scene width="32" height="32" frame-rate="24"><sequence href="blocked.gif" begin="0f" dur="24f" source-start="0s"/></scene>');
  await withHost(true, async (send, receive, closed) => {
    send({ id: 1, op: 'openingpicture', ...picture, frame: 48 }, { id: 2, op: 'inspect' });
    const { reply: opening } = await receive(1);
    assert.equal(opening.empty, true);
    const { reply: failure } = await receive(2);
    assert.equal(failure.ok, false);
    assert.equal(failure.revision, undefined);
    assert.match(failure.error, /late\.nothing.*blocked\.gif is not a regular file/);
    assert.deepEqual(await closed, [0, null]);
  });

  call('mkfifo', [gate]);
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 1280x720\n[0,4) V1 active.nothing\n');
  writeFileSync(join(project, 'active.nothing'), '<scene width="1280" height="720" frame-rate="24">' +
    '<sequence href="sample.nothing" begin="0f" dur="4f" source-start="1/24s"/></scene>');
  writeFileSync(join(project, 'sample.nothing'), '<scene width="1280" height="720" frame-rate="24">' +
    '<sequence href="active.mp4" begin="0f" dur="6f" source-start="1/24s" gain="0"/></scene>');
  call('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'color=red:size=1280x720:rate=24:duration=0.5',
    '-vf', "drawbox=x=0:y=0:w=iw:h=ih:color=blue:t=fill:enable='eq(n,1)',select='not(mod(n,4))+eq(mod(n,4),1)'",
    '-fps_mode', 'vfr', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', join(project, 'active.mp4')]);
  await checkSampledMovie();
  console.log('Checked fitted VFR opening before active scan EOF, accepted pixels, empty candidates, disconnect, cancellation, source replacement, and late color validation');
} finally {
  rmSync(temp, { recursive: true, force: true });
}
