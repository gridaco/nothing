import { SaxesParser } from 'saxes';
import { type Ratio, ratio } from './time.js';

type Parameter = Readonly<{
  /** Local name accepted by a placement's parameter method. */
  name: string;
  /** Lower bound declared by the source drawing. */
  min: number;
  /** Upper bound declared by the source drawing. */
  max: number;
  /** Rest weight before animation or overrides. */
  base: number;
  /** True if the source already animates the weight. Clear a placement override to restore it. */
  keyed: boolean;
}>;
type Info = Readonly<{
  /** Declared frame rate or null for a scene without a clock. A Shot needs a clock. */
  fps: Ratio | null;
  /** Map bounded morph names to their limits, base weights and keyed state. Excludes spring outputs. */
  parameters: ReadonlyMap<string, Parameter>;
  /** Local action names in declaration order. Pass one to delay() on the chosen use. */
  actions: readonly string[];
}>;

export function identifier(name: string, what = 'a control name'): string {
  if (typeof name !== 'string' || !/^[\w-]+$/.test(name)) {
    throw new TypeError('Use letters, digits, hyphens or underscores in ' + what);
  }
  return name;
}

function scalar(source: string): number {
  if (!/^[+\-0-9.eE]+$/.test(source) || !Number.isFinite(Number(source))) {
    throw new TypeError('Expected a finite control value');
  }
  return Number(source);
}

/** Inspect the declared clock, actions and controllable morphs of one drawing without following links. */
export function controls(source: Uint8Array | { ncf(): Uint8Array }): Info {
  const bytes = source instanceof Uint8Array ? source : source.ncf();
  const parser = new SaxesParser();
  const stack: string[] = [];
  const actions = new Set<string>(), outputs = new Set<string>(), names = new Set<string>();
  const parameters = new Map<string, Parameter>();
  let fps: Ratio | null = null;
  let morph: string | undefined;
  parser.on('doctype', () => {
    throw new Error('NCF forbids a document type');
  });
  parser.on('processinginstruction', () => {
    throw new Error('NCF forbids processing instructions');
  });
  parser.on('opentag', ({ name, attributes: a }) => {
    const parent = stack.at(-1);
    if (!parent) {
      if (name !== 'scene') throw new Error('Expected an NCF scene');
      const raw = a['frame-rate'];
      if (raw !== undefined) {
        if (!/^\+?\d+(?:\/\+?\d+)?$/.test(raw)) throw new Error('Invalid frame-rate');
        const [n, d = '1'] = raw.split('/');
        fps = ratio(BigInt(n), BigInt(d));
      }
    } else if (stack.length === 1 && name === 'action') {
      const id = identifier(a.id);
      if (!fps || actions.has(id)) throw new Error('Actions need a frame-rate and unique names');
      actions.add(id);
    } else if (name === 'spring') {
      for (const id of (a.morphs ?? '').split(/\s+/)) outputs.add(id);
    } else if (name === 'morph' && parent === 'group') {
      morph = identifier(a.id);
      if (names.has(morph)) throw new Error('Duplicate morph ' + morph);
      names.add(morph);
      if (a.min !== undefined || a.max !== undefined) {
        const min = scalar(a.min), max = scalar(a.max);
        const base = a.weight === undefined ? Math.min(max, Math.max(min, 0)) : scalar(a.weight);
        if (min >= max || base < min || base > max) throw new Error('Invalid range for ' + morph);
        parameters.set(morph, { name: morph, min, max, base, keyed: false });
      }
    } else if (parent === 'morph' && morph && parameters.has(morph)) {
      if (name === 'animate') parameters.set(morph, { ...parameters.get(morph)!, keyed: true });
      if (name === 'drive' || name === 'combine') throw new Error('Driven morph cannot declare bounds');
    }
    stack.push(name);
  });
  parser.on('closetag', () => {
    if (stack.pop() === 'morph') morph = undefined;
  });
  parser.write(new TextDecoder('utf-8', { fatal: true }).decode(bytes)).close();
  for (const id of outputs) parameters.delete(id);
  for (const p of parameters.values()) Object.freeze(p);
  return Object.freeze({
    fps,
    actions: Object.freeze([...actions]),
    get parameters() {
      return new Map(parameters);
    },
  });
}
