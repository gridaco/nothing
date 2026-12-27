import { field } from './batches.js';
import type { Ratio } from './time.js';
import { type Channel, channel } from './tracks.js';
import { color, link, type Part, scalar, tag } from './xml.js';

type Value = number | string;
/** One use of a shader. Each control is a property under its own name and takes keys of its own kind. */
export type Shader<C extends Readonly<Record<string, number | string>>> = {
  readonly [K in keyof C]: Channel<C[K] extends number ? number : C[K] extends string ? string : number | string>;
};
/** Everything that takes a filter: a group, a linked drawing and a camera. */
export type Filtered = {
  /**
   * Repaint the result so far with your own function in a WGSL file (provisional).
   * Give the path relative to the .nothing file and a value for each control of the
   * function by name, a number or a #RRGGBBAA color. Keep the returned handle to key
   * them. This call leaves the file closed. A missing or misspelled control shows when
   * the drawing is checked or painted.
   */
  shader<C extends Readonly<Record<string, number | string>> = {}>(href: string, controls?: C): Shader<C>;
};

// The keywords and reserved words of WGSL. The readers of NCF refuse the same ones.
const reserved = new Set(`
  alias break case const const_assert continue continuing default diagnostic discard else enable
  false fn for if let loop override requires return struct switch true var while NULL Self abstract
  active alignas alignof as asm asm_fragment async attribute auto await become cast catch class
  co_await co_return co_yield coherent column_major common compile compile_fragment concept
  const_cast consteval constexpr constinit crate debugger decltype delete demote demote_to_helper do
  dynamic_cast enum explicit export extends extern external fallthrough filter final finally friend
  from fxgroup get goto groupshared highp impl implements import inline instanceof interface layout
  lowp macro macro_rules match mediump meta mod module move mut mutable namespace new nil noexcept
  noinline nointerpolation non_coherent noncoherent noperspective null nullptr of operator package
  packoffset partition pass patch pixelfragment precise precision premerge priv protected pub public
  readonly ref regardless register reinterpret_cast require resource restrict self set shared sizeof
  smooth snorm static static_assert static_cast std subroutine super target template this thread_local
  throw trait try type typedef typeid typename typeof union unless unorm unsafe unsized use using
  varying virtual volatile wgsl where with writeonly yield
`.trim().split(/\s+/));

// A control is an input of a WGSL function, so its name has to be one there.
function named(name: string) {
  const refusal = JSON.stringify(name) + ' cannot name a control';
  if (name === '_' || !/^[\p{XID_Start}_]\p{XID_Continue}*$/u.test(name)) {
    throw new TypeError(refusal + '. Begin with a letter and go on with letters, digits and underscores');
  }
  if (name.startsWith('__') || reserved.has(name)) throw new TypeError(refusal + ', because WGSL reserves it');
  if (name.startsWith('nothing_')) {
    throw new TypeError(refusal + ". Names that begin with nothing_ are the engine's");
  }
  if (['p', 'color', 'source', 'bounds'].includes(name)) {
    throw new TypeError(
      refusal + '. A shader finds the point, the color there, the picture and its box ' +
        'under p, color, source and bounds',
    );
  }
  return name;
}

function checked(value: Value) {
  if (typeof value === 'number') return scalar(value);
  if (typeof value === 'string') return color(value);
  throw new TypeError('Expected a number or a #RRGGBBAA color');
}

function control(name: string, value: Value, fps: Ratio) {
  const attrs = { name: named(name), value: field(name, () => checked(value)) };
  const tracks: Part[] = [];
  // Every key gives the kind of value that the control started with.
  const { property } = channel('value', fps, tracks, (key: Value) => {
    if (typeof key !== typeof value) {
      const kind = typeof value === 'number' ? 'a number' : 'a color';
      throw new TypeError(`${name} holds ${kind}, so each key needs one too`);
    }
    return checked(key);
  }, name);
  return { property, draw: () => tag('param', attrs, tracks.map((draw) => draw())) };
}

/** The operations of one owner stand in a single filter, in the order of the calls. */
export function filtered(parts: Part[], fps: Ratio): Filtered {
  const steps: Part[] = [];
  return {
    shader<C extends Readonly<Record<string, Value>>>(href: string, controls?: C) {
      const attrs = { href: link(href, '.wgsl') };
      if (controls === null || (controls !== undefined && typeof controls !== 'object') || Array.isArray(controls)) {
        throw new TypeError('Expected an object with a value for each control');
      }
      const given = Object.entries(controls ?? {}).map(([name, value]) => [name, control(name, value, fps)] as const);
      if (!steps.length) parts.push(() => tag('filter', {}, steps.map((draw) => draw())));
      steps.push(() => tag('shader', attrs, given.map(([, { draw }]) => draw())));
      return Object.freeze(Object.fromEntries(given.map(([name, { property }]) => [name, property]))) as Shader<C>;
    },
  };
}
