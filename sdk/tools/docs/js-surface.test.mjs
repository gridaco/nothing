import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

test('survey the installed package independently of the manual and of example usage', t => {
  const consumer = mkdtempSync(join(tmpdir(), 'libnothing-ts-api-'));
  t.after(() => rmSync(consumer, { recursive: true, force: true }));
  const root = join(consumer, 'node_modules/libnothing');
  mkdirSync(root, { recursive: true });
  const write = (file, body) => writeFileSync(join(root, file), body);
  write('package.json', JSON.stringify({
    name: 'libnothing', type: 'module',
    exports: {
      '.': { types: './index.d.ts', default: './index.js' },
      './runtime': { types: './runtime.d.ts', import: './runtime.js' },
      './package.json': './package.json',
    },
  }));
  write('index.js', 'export class Scene { constructor() { throw Error("do not instantiate") } }');
  const exports = 'export { Scene, type Placement, type Seconds } from "./author.js";';
  write('index.d.ts', exports);
  write('runtime.d.ts', 'export declare function resolveRuntime(): Readonly<{ executable: string }>;');
  write('runtime.js', 'export function resolveRuntime() { throw Error("do not call") }');
  const author = `
    export declare class Seconds { readonly value: string }
    type Timing<T> = {
      /** Shift the source. */
      slip(options: { sourceStart: T }): void;
    };
    type Play = { rate?: number };
    export type Placement = Timing<number> & { readonly label: string };
    export declare class Scene {
      #private;
      private hidden(): void;
      protected field: number;
      static create(): Scene;
      preview(config: { onPlay: Play; label: "Play" }): void;
      paint<C extends Record<string, number>>(controls: C): Partial<C>;
      sequence(): Timing<Seconds> & { delay(): void };
      action(): { play(): { retime(change: Partial<Play>): void } };
    }`;
  write('author.d.ts', author);

  function survey() {
    const args = [join(import.meta.dirname, 'js-api.mjs'), consumer, '--surface'];
    const rows = JSON.parse(execFileSync(process.execPath, args, { stdio: 'pipe', encoding: 'utf8' }));
    const byId = new Map(rows.map(row => [row.id, row]));
    assert.equal(rows.length, byId.size);
    return byId;
  }

  const before = survey();
  assert.equal(before.get('libnothing.Seconds').kind, 'type');
  assert.equal(before.get('libnothing/runtime.resolveRuntime().executable').exported, false);
  assert.equal(before.get('libnothing/runtime.resolveRuntime().executable').signature, 'readonly executable: string');
  assert.equal(before.get('libnothing/runtime.resolveRuntime').source, 'sdk/js/runtime.d.ts');
  assert.match(before.get('libnothing.Scene.preview').signature, /onPlay: \{ rate\?: number; \}; label: "Play"/);
  assert.equal(before.get('libnothing.Scene.paint').signature,
    'paint<C extends Record<string, number>>(controls: C): Partial<C>');
  assert.equal(before.get('libnothing.Scene.create').kind, 'static method');
  for (const name of ['#private', 'hidden', 'field', 'prototype']) {
    assert(!before.has('libnothing.Scene.' + name));
  }
  const placed = before.get('libnothing.Placement.slip');
  const linked = before.get('libnothing.Scene.sequence().slip');
  assert.equal(placed.reference, 'Placement.slip');
  assert.equal(linked.reference, 'Sequence.slip');
  assert.equal(linked.help, 'Shift the source.');
  assert.match(placed.signature, /sourceStart: number/);
  assert.match(linked.signature, /sourceStart: Seconds/);
  assert.match(before.get('libnothing.Scene.sequence').signature, /slip\(options: \{ sourceStart: Seconds;/);
  assert.doesNotMatch(before.get('libnothing.Placement').signature, /Timing/);

  write('index.d.ts', exports + '\nexport type Unused = "a" | "b";');
  write('author.d.ts', author.replace('rate?: number', 'rate?: string')
    .replace('Shift the source.', 'Revised help.'));
  const after = survey();
  const nested = 'libnothing.Scene.action().play().retime';
  assert.match(before.get(nested).signature, /rate\?: number/);
  assert.match(after.get(nested).signature, /rate\?: string/);
  assert.equal(after.get(linked.id).help, 'Revised help.');
  assert.equal(after.get('libnothing.Unused').exported, true);
  assert.equal(after.get('libnothing.Unused').kind, 'type');

  write('runtime.js', 'export const extra = 0;');
  assert.throws(survey, /libnothing\/runtime: runtime exports differ.*Missing \[resolveRuntime\], extra \[extra\]/);
});
