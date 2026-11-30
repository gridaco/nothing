// What a field of the properties pane shows and what a drag or a typed text
// means, apart from the page. A field is chosen by the type of its property
// alone: this knows no kind of layer and no file format.
import type { KeyEasing, LayerProperties, LayerProperty, PropertyKey } from '../client/types.ts';

/** How far one pixel of a drag, or one press of an arrow key, takes a number. */
export function stepOf(property: Pick<LayerProperty, 'unit'>) {
  // A pixel and a degree are counted in ones. A factor is counted in hundredths.
  return property.unit ? 1 : 0.01;
}

function tidy(value: number) {
  // No more decimals than a file keeps, and no negative zero.
  return Math.round(value * 10000) / 10000 + 0;
}

function within(value: number, range?: [number, number]) {
  return range ? Math.min(range[1], Math.max(range[0], value)) : value;
}

/**
 * The number a drag of `travel` pixels gives from `start`. Shift goes ten
 * times as far and Option a tenth as far, as in Premiere, Resolve and Figma.
 */
export function scrubbed(
  start: number, travel: number, property: Pick<LayerProperty, 'unit' | 'range'>,
  keys: { coarse?: boolean; fine?: boolean } = {},
) {
  const reach = keys.coarse ? 10 : keys.fine ? 0.1 : 1;
  return tidy(within(start + travel * stepOf(property) * reach, property.range));
}

/** The number a text states, or nothing where it states none. */
export function typedNumber(text: string) {
  const trimmed = text.trim();
  if (trimmed === '') return undefined;
  const value = Number(trimmed);
  return Number.isFinite(value) ? tidy(value) : undefined;
}

export function shownNumber(value: number) {
  return String(tidy(value));
}

/** The `#rrggbb` a colour well takes: a colour without its alpha. */
export function rgbOf(colour: string) {
  return /^#[0-9a-f]{6}/i.test(colour) ? colour.slice(0, 7).toLowerCase() : '#000000';
}

/** `rgb` from a colour well, with the alpha `current` has. */
export function withRgb(current: string, rgb: string) {
  const alpha = /^#[0-9a-f]{8}$/i.test(current) ? current.slice(7).toLowerCase() : '';
  return rgb.toLowerCase() + alpha;
}

/** `position` as a pane names it: `Position`. */
export function labelOf(name: string) {
  return name.charAt(0).toUpperCase() + name.slice(1).replaceAll('-', ' ');
}

/**
 * A property that has a value at the frame shown and can be given another. A
 * keyed one takes it as a key at that frame.
 */
export function settable(property: Pick<LayerProperty, 'state' | 'value'>) {
  return property.state !== 'held' && property.value !== undefined;
}

/** The key of a property that stands at `frame` of the film. */
export function keyAt(property: Pick<LayerProperty, 'keys'>, frame: number): PropertyKey | undefined {
  return property.keys?.find(key => key.frame === frame);
}

/**
 * The key a value is leaving at `frame`: the last one at or before it that
 * has a key after it. Its easing is how the value goes from there. Before
 * the first key and from the last one on, the value stays and leaves none.
 */
export function keyLeft(property: Pick<LayerProperty, 'keys'>, frame: number): PropertyKey | undefined {
  const keys = property.keys ?? [];
  const at = keys.findLastIndex(key => key.frame <= frame);
  return at >= 0 && at < keys.length - 1 ? keys[at] : undefined;
}

/** What a list of easings shows for one: its name, or `custom` for a curve of one's own. */
export function easingName(easing: KeyEasing) {
  return typeof easing === 'string' ? easing : 'custom';
}

/** One number of a pair replaced. */
export function withAxis(pair: [number, number], axis: 0 | 1, value: number): [number, number] {
  return axis === 0 ? [value, pair[1]] : [pair[0], value];
}

/**
 * What the pane is built from. While this is the same, a new list changes
 * the values of the fields that are there and builds none.
 */
export function layoutKey(listed: LayerProperties[], canvasTextEditing = false) {
  return JSON.stringify(listed.map(({ layer, kind, properties }) => [
    layer.occurrence, layer.layers, kind,
    // A value the file states and one it leaves out take the same field.
    properties.filter(property => !canvasTextEditing || !property.canvasEditable)
      .map(property => [property.name, property.type, settable(property) || property.state, property.reason ?? '']),
  ]));
}
