import assert from 'node:assert/strict';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { findProjectCover, SceneRenderClient } from '@nothing/host-kit/client';

const engine = process.env.NOTHING_HOST_BIN ?? fileURLToPath(new URL('../../../target/debug/nothing-host', import.meta.url));
const root = await mkdtemp(join(tmpdir(), 'nothing-standalone-scenes-'));
const renderer = new SceneRenderClient(engine);
const red = [255, 0, 0, 255];
const blue = [0, 0, 255, 255];
const green = [0, 255, 0, 255];
const white = [255, 255, 255, 255];

const scene = color => '<scene width="64" height="36" background="' + color + '"/>';
const firstPath = join(root, 'arbitrary-background.nothing');
const secondPath = join(root, 'animation for a tip.nothing');
const bounds = [48, 48];

async function paint(sample, frame, expected) {
  const result = await sample.renderFrame(frame, bounds);
  assert.deepEqual([result.width, result.height, result.rgba.length], [48, 27, 48 * 27 * 4]);
  assert.deepEqual(Array.from(result.rgba.slice(0, 4)), expected);
  return result;
}

try {
  await writeFile(firstPath, scene('#FF0000FF'));
  await writeFile(join(root, 'keyframe A.nothing'), scene('#0000FFFF'));
  await writeFile(join(root, 'keyframe B.nothing'), scene('#FFFFFFFF'));
  await writeFile(secondPath, '<scene width="64" height="36" frame-rate="24">' +
    '<sequence href="keyframe A.nothing" begin="0f" dur="1f" source-start="0s"/>' +
    '<sequence href="keyframe B.nothing" begin="1f" dur="1f" source-start="0s"/></scene>');

  assert.equal(await findProjectCover(firstPath), null);
  const [first, second] = await Promise.all([renderer.openScene(firstPath), renderer.openScene(secondPath)]);
  assert.equal(first.frameCount, 1);
  assert.equal(second.frameCount, 2);
  assert.deepEqual(second.frameRate, [24, 1]);
  const [retained] = await Promise.all([paint(first, 0, red), paint(second, 0, blue)]);
  await assert.rejects(renderer.openScene(join(root, 'missing.nothing')));

  const controller = new AbortController();
  const cancelled = second.renderFrame(0, [1600, 900], { signal: controller.signal });
  controller.abort();
  await assert.rejects(cancelled, { name: 'AbortError' });
  await assert.rejects(second.renderFrame(1, bounds, { signal: controller.signal }), { name: 'AbortError' });
  await assert.rejects(second.renderFrame(2, bounds), RangeError);

  await writeFile(firstPath, scene('#00FF00FF'));
  await paint(first, 0, red);
  await first.close();
  await first.close();
  await assert.rejects(first.renderFrame(0, bounds), /closed/);
  const reopened = await renderer.openScene(firstPath);
  await Promise.all([paint(reopened, 0, green), paint(second, 1, white)]);
  assert.deepEqual(Array.from(retained.rgba.slice(0, 4)), red);

  const shaded = join(root, 'shaded.nothing');
  await writeFile(join(root, 'green.wgsl'), 'fn effect(p: vec2f, color: vec4f) -> vec4f { return vec4f(0.0, 1.0, 0.0, 1.0); }');
  await writeFile(shaded, '<scene width="64" height="36"><shape><rect width="200" height="200"/><fill><paint>' +
    '<solid color="#FF0000FF"/></paint></fill><filter><shader href="green.wgsl"/></filter></shape></scene>');
  const [unasked, allowed] = await Promise.all([renderer.openScene(shaded), renderer.openScene(shaded, { allowShaders: true })]);
  for (let i = 0; i < 2; i++) {
    await assert.rejects(unasked.renderFrame(0, bounds), ({ diagnostics }) => diagnostics[0].code === 'shader_refused');
    await paint(allowed, 0, green);
  }

  const film = join(root, 'film');
  await mkdir(film);
  const index = join(film, 'composition.timeline');
  const cover = join(film, 'thumbnail.nothing');
  await writeFile(index, 'composition fps 24/1 size 64x36\n[0,24) V1 offline.nothing\n');
  assert.equal(await findProjectCover(film), null);
  await writeFile(cover, scene('#0000FFFF'));
  assert.equal(await findProjectCover(film), cover);
  assert.equal(await findProjectCover(index), cover);
  await paint(await renderer.openScene(cover), 0, blue);

  await renderer.close();
  await assert.rejects(second.renderFrame(0, bounds), /closed/);
  console.log('Standalone SDK rendered explicit scenes, cancelled work, ran shaders only with consent, and retired one snapshot independently.');
} finally {
  await renderer.close();
  await rm(root, { recursive: true, force: true });
}
