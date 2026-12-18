// A reusable array can still be its own partly consumed iterator.
export function batch<T>(name: string, input: readonly T[], form: string): T[] {
  if (!Array.isArray(input) || ('next' in input && typeof input.next === 'function')) {
    throw new TypeError(name + ' requires a reusable array of ' + form);
  }
  const count = input.length;
  const items: T[] = [];
  for (const item of input) {
    items.push(item);
    if (items.length > count) break;
  }
  if (items.length !== count) {
    throw new RangeError(name + ' must yield exactly its declared length of ' + count);
  }
  return items;
}

export function pair<A, B>(name: string, row: readonly [A, B], form: string): [A, B] {
  const fields = batch(name, row, form);
  if (fields.length !== 2) throw new TypeError(name + ' must be a ' + form + ' pair');
  return fields as [A, B];
}

export function field<T>(path: string, read: () => T): T {
  try {
    return read();
  } catch (error) {
    if (error instanceof TypeError) throw new TypeError(path + ': ' + error.message, { cause: error });
    if (error instanceof RangeError) throw new RangeError(path + ': ' + error.message, { cause: error });
    throw error;
  }
}
