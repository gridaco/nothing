import assert from 'node:assert/strict';
import test from 'node:test';
import { RenderRequestError } from '@nothing/host-kit/viewer';
import { shaderRefusal } from '../src/lib/shader-words.ts';
import { failureMessage } from '../src/renderer/failure-message.ts';

const failed = (code: string, ...files: string[]) => new RenderRequestError('The engine says why.',
  files.map(file => ({ code, phase: 'render', message: 'The engine says why.', source: { file } })));

test('a shader that may not run names the menu that lets it', () => {
  const words = 'paint.wgsl may not run. If you trust this project, choose File > Run This Project’s Shaders.';
  const refused = failed('shader_refused', '/film/looks/paint.wgsl');
  assert.equal(failureMessage(refused), words);
  // A reload keeps what it says around the reason.
  const reload = new Error('Showing the last valid revision. ' + refused.message, { cause: refused });
  assert.equal(failureMessage(reload), 'Showing the last valid revision. ' + words);
});

test('every other failure says what the engine says', () => {
  assert.equal(failureMessage(failed('shader_failed', '/film/paint.wgsl')), 'The engine says why.');
  assert.equal(failureMessage(new Error('Stopped.', { cause: new Error('No power.') })), 'Stopped.');
  assert.equal(failureMessage('Stopped.'), 'Stopped.');
});

test('a refusal is one line, however many shaders a project has and whatever their names', () => {
  assert.match(shaderRefusal(['/film/a.wgsl', 'C:\\film\\b.wgsl', '/film/c.wgsl']), /^a\.wgsl and 2 more may not run\. /);
  assert.match(shaderRefusal(['C:\\film\\b.wgsl'], 'close this window and choose'),
    /^b\.wgsl may not run\. If you trust this project, close this window and choose File > /);
  assert.match(shaderRefusal(['/film/safe.\n\u202E.wgsl']), /^safe\.\uFFFD\uFFFD\.wgsl may not run\./);
  assert.ok(shaderRefusal([`/film/${'x'.repeat(300)}.wgsl`]).length < 200);
});
