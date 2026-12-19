// Requires the native sidecar, a Metal device and the contributor FFmpeg build.
// All media is generated locally. Assertions compare work and results, not elapsed time.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

const executable = resolve(process.env.NOTHING_HOST_BIN ?? process.env.N4_HOST_BIN ?? 'target/debug/nothing-host');
const root = mkdtempSync(join(tmpdir(), 'nothing-movie-validation-'));
const tools = join(root, 'bin');
const log = join(root, 'frames.jsonl');
const realProbe = execFileSync('/bin/sh', ['-c', 'command -v ffprobe'], { encoding: 'utf8' }).trim();
const filterOption = '-skip_loop_filter:v:0';
const target = { pictureTarget: { kind: 'fit', width: 32, height: 18 }, pictureTargetGeneration: 1 };

function encode(input, output, filters = []) {
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', input, ...filters,
    '-c:v', 'libx264', '-threads:v', '1', '-pix_fmt', 'yuv420p', '-g', '8', '-keyint_min', '8',
    '-bf', '3', '-sc_threshold', '0', '-color_range', 'tv',
    '-x264-params', 'colorprim=bt709:transfer=bt709:colormatrix=bt709', output], { stdio: 'inherit' });
}

function damageLateSlice(file) {
  const { packets } = JSON.parse(execFileSync(realProbe, ['-v', 'error', '-select_streams', 'v:0',
    '-show_packets', '-show_entries', 'packet=pts,dts,pos,size', '-of', 'json', file]));
  assert.equal(packets.length, 24);
  assert.ok(packets.slice(1).some((packet, index) => packets[index].pts > packet.pts),
    'The fixture must exercise B-frame reorder');
  const packet = packets[12];
  const bytes = readFileSync(file);
  const avcc = bytes.indexOf('avcC');
  assert.ok(avcc >= 0);
  assert.equal(bytes[avcc + 8] & 3, 3, 'Expected four-byte AVCC lengths');
  const end = Number(packet.pos) + Number(packet.size);
  let offset = Number(packet.pos);
  while (offset + 4 < end) {
    const length = bytes.readUInt32BE(offset);
    assert.ok(length > 0 && offset + 4 + length <= end);
    const type = bytes[offset + 4] & 31;
    if (type === 1 || type === 5) {
      // Keep the slice header but remove its coded body. Use filler for the
      // rest of the sample so the container offsets and timestamps stay valid.
      const retained = 8;
      const filler = length - retained - 4;
      assert.ok(filler >= 2);
      const next = offset + 4 + retained;
      const limit = offset + 4 + length;
      bytes.writeUInt32BE(retained, offset);
      bytes.writeUInt32BE(filler, next);
      bytes[next + 4] = 12;
      bytes.fill(0xff, next + 5, limit - 1);
      bytes[limit - 1] = 0x80;
      writeFileSync(file, bytes);
      return;
    }
    offset += 4 + length;
  }
  assert.fail('Expected a late video slice in the fixture');
}

function fixture() {
  const sample = join(root, 'sample.mp4');
  const damaged = join(root, 'damaged.mp4');
  encode('color=red:size=320x180:rate=24:duration=1', sample, ['-vf',
    "drawbox=x=0:y=0:w=iw:h=ih:color=blue:t=fill:enable='eq(n,1)',select='not(mod(n,4))+eq(mod(n,4),1)'",
    '-fps_mode', 'vfr']);
  encode('testsrc2=size=320x180:rate=24:duration=1', damaged);
  damageLateSlice(damaged);

  writeFileSync(join(root, 'composition.timeline'),
    'composition fps 24/1 size 320x180\n[0,8) V1 nested.nothing\n[8,32) V1 damaged.nothing\n');
  writeFileSync(join(root, 'nested.nothing'), '<scene width="320" height="180" frame-rate="24">' +
    '<sequence href="sample.nothing" begin="0f" dur="8f" source-start="1/24s"/></scene>');
  writeFileSync(join(root, 'sample.nothing'), '<scene width="320" height="180" frame-rate="24">' +
    '<sequence href="sample.mp4" begin="0f" dur="9f" source-start="1/24s"/></scene>');
  writeFileSync(join(root, 'damaged.nothing'), damagedScene(24));
}

function damagedScene(duration) {
  return '<scene width="320" height="180" frame-rate="24">' +
    `<sequence href="damaged.mp4" begin="0f" dur="${duration}f" source-start="0s"/></scene>`;
}

function installProbe() {
  mkdirSync(tools);
  // The engine parses the real probe output. The wrapper can present older
  // capability metadata or emulate an option rejected before any frame records.
  writeFileSync(join(tools, 'ffprobe'), `#!/usr/bin/env node
const { spawnSync } = require('node:child_process');
const { appendFileSync } = require('node:fs');
const { basename } = require('node:path');
const args = process.argv.slice(2);
const scan = args.includes('-show_frames');
const source = basename(args.at(-1));
const option = ${JSON.stringify(filterOption)};
const skip = args.includes(option);
const mode = process.env.N4_TEST_MOVIE_PROBE_MODE;
if (scan && mode === 'missing-option' && source === 'sample.mp4' && skip) {
  appendFileSync(${JSON.stringify(log)}, JSON.stringify({source, skip, incompatible: true}) + '\\n');
  console.error("Unrecognized option 'skip_loop_filter:v:0'.\\nError splitting the argument list: Option not found");
  process.exit(1);
}
const run = spawnSync(${JSON.stringify(realProbe)}, args, { encoding: 'utf8' });
if (run.error) throw run.error;
let output = run.stdout;
if (scan) {
  const data = run.status === 0 ? JSON.parse(output) : null;
  appendFileSync(${JSON.stringify(log)}, JSON.stringify({source, skip, status: run.status, data, stderr: run.stderr}) + '\\n');
} else if (mode === 'full' && run.status === 0 && output) {
  const data = JSON.parse(output);
  if (data.program_version) data.program_version.version = '8.0';
  output = JSON.stringify(data);
}
process.stdout.write(output);
process.stderr.write(run.stderr);
process.exitCode = run.status ?? 1;
`, { mode: 0o755 });
}

async function open(mode, staged = false, reject = false) {
  rmSync(log, { force: true });
  const host = spawn(executable, ['--editor', ...(staged ? ['--opening-picture'] : []), root], {
    stdio: ['pipe', 'pipe', 'inherit', 'pipe'],
    env: { ...process.env, PATH: tools + delimiter + process.env.PATH,
      SDL_AUDIODRIVER: 'dummy', N4_TEST_MOVIE_PROBE_MODE: mode },
    timeout: 30_000, killSignal: 'SIGKILL',
  });
  host.stdin.on('error', () => {});
  const closed = once(host, 'close');
  const output = createInterface({ input: host.stdout });
  const lines = output[Symbol.asyncIterator]();
  const pixels = host.stdio[3][Symbol.asyncIterator]();
  let remainder = Buffer.alloc(0);
  let id = 0;

  function send(op, fields = {}) {
    const request = { id: ++id, op, ...fields };
    host.stdin.write(JSON.stringify(request) + '\n');
    return request.id;
  }

  async function receive(expected) {
    while (true) {
      const line = await lines.next();
      assert.equal(line.done, false, `Missing response ${expected} in ${mode} mode`);
      const reply = JSON.parse(line.value);
      if (reply.event) continue;
      assert.equal(reply.id, expected, JSON.stringify(reply));
      if (!reply.bytes) return { reply };
      const pieces = [];
      let remaining = reply.bytes;
      while (remaining) {
        if (!remainder.length) {
          const chunk = await pixels.next();
          assert.equal(chunk.done, false, 'Missing picture bytes');
          remainder = chunk.value;
        }
        const take = Math.min(remaining, remainder.length);
        pieces.push(remainder.subarray(0, take));
        remainder = remainder.subarray(take);
        remaining -= take;
      }
      return { reply, rgba: Buffer.concat(pieces) };
    }
  }

  let result;
  try {
    const pictureId = staged ? send('openingpicture', { ...target, frame: 0, generation: 1 }) : undefined;
    const inspectId = send('inspect');
    const picture = staged ? await receive(pictureId) : undefined;
    const { reply: inspect } = await receive(inspectId);
    assert.equal(inspect.ok, !reject, JSON.stringify(inspect));
    if (reject) {
      assert.equal(inspect.revision, undefined);
      result = { inspect };
    } else {
      assert.ok(Number.isInteger(inspect.revision));
      const accepted = [];
      for (const [generation, frame] of [0, 7, 8, 31].entries()) {
        const response = await receive(send('seek', { ...target, frame, generation: generation + 2, revision: inspect.revision }));
        assert.equal(response.reply.ok, true, JSON.stringify(response.reply));
        assert.equal(response.reply.frame, frame);
        assert.equal(response.reply.revision, inspect.revision);
        accepted.push(response);
      }
      assert.equal((await receive(send('close'))).reply.ok, true);
      result = { inspect, picture, accepted };
    }
    assert.deepEqual(await closed, [0, null]);
  } finally {
    output.close();
    if (host.exitCode === null) host.kill('SIGKILL');
    await closed;
  }
  const scans = readFileSync(log, 'utf8').trim().split('\n').map(line => JSON.parse(line));
  return { ...result, scans };
}

function comparablePicture({ reply, rgba }) {
  return { frame: reply.frame, width: reply.width, height: reply.height,
    diagnostics: reply.diagnostics, render: reply.render, rgba };
}

function compareScans(reference, actual, skip) {
  assert.deepEqual(actual.map(row => [row.source, row.skip]),
    [['sample.mp4', skip[0]], ['damaged.mp4', skip[1]]]);
  for (const [index, row] of actual.entries()) {
    assert.equal(row.status, reference[index].status);
    assert.deepEqual(row.data, reference[index].data, row.source);
  }
  assert.match(actual[1].stderr, /error while decoding MB/,
    'The late damaged slice must reach the decoder even when deblocking is skipped');
}

try {
  fixture();
  installProbe();

  const full = await open('full');
  compareScans(full.scans, full.scans, [false, false]);
  const frames = full.scans[0].data.frames;
  const intervals = new Set(frames.slice(1).map((frame, index) => frame.pts - frames[index].pts));
  assert.ok(intervals.size > 1, 'Expected variable frame intervals');
  const first = comparablePicture(full.accepted[0]);
  assert.deepEqual([first.width, first.height], [32, 18]);
  const offset = (9 * first.width + 16) * 4;
  const [r, g, b, a] = first.rgba.subarray(offset, offset + 4);
  assert.ok(r < 64 && g < 64 && b > 180 && a === 255,
    `Expected blue frame held at the nested VFR in-point, got RGBA [${[r, g, b, a]}]`);

  const ordinary = await open('qualified');
  compareScans(full.scans, ordinary.scans, [true, true]);
  assert.deepEqual(ordinary.inspect.snapshot, full.inspect.snapshot);
  assert.deepEqual(ordinary.accepted.map(comparablePicture), full.accepted.map(comparablePicture));

  const staged = await open('qualified', true);
  compareScans(full.scans, staged.scans, [true, true]);
  assert.deepEqual(staged.inspect.snapshot, full.inspect.snapshot);
  assert.equal(staged.picture.reply.openingId, 1);
  assert.equal(staged.picture.reply.revision, undefined);
  assert.deepEqual(comparablePicture(staged.picture), first);
  assert.deepEqual(staged.accepted.map(comparablePicture), full.accepted.map(comparablePicture));

  for (const streaming of [false, true]) {
    const incompatible = await open('missing-option', streaming);
    const [unsupported, ...retried] = incompatible.scans;
    assert.deepEqual(unsupported, { source: 'sample.mp4', skip: true, incompatible: true });
    compareScans(full.scans, retried, [false, true]);
    assert.deepEqual(incompatible.inspect.snapshot, full.inspect.snapshot);
    if (streaming) assert.deepEqual(comparablePicture(incompatible.picture), first);
    assert.deepEqual(incompatible.accepted.map(comparablePicture), full.accepted.map(comparablePicture));
  }

  writeFileSync(join(root, 'damaged.nothing'), damagedScene(25));
  const slowRejection = await open('full', true, true);
  const fastRejection = await open('qualified', true, true);
  assert.match(fastRejection.inspect.error, /source interval.*exceeds.*damaged\.mp4/);
  assert.deepEqual(fastRejection.inspect, slowRejection.inspect);
  compareScans(slowRejection.scans, fastRejection.scans, [true, true]);

  console.log('Checked movie frame-probe and accepted RGBA parity, late slice errors, and FFprobe fallback');
} finally {
  rmSync(root, { recursive: true, force: true });
}
