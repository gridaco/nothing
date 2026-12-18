// Preserve the address unit for emission. Compare instants only on a known clock.
type Integer = number | bigint;

function integer(n: Integer): bigint {
  if (typeof n === 'bigint') return n;
  if (!Number.isSafeInteger(n)) throw new TypeError('Expected a safe integer or bigint');
  return BigInt(n);
}

export function frames(n: number, min = 0, field?: string): number {
  const scope = field ? field + ' requires' : 'Expected';
  if (!Number.isInteger(n)) throw new TypeError(scope + ' an integer frame count');
  if (n < min || n > 0xffff_ffff) {
    throw new RangeError(`${scope} an integer frame count in [${min}, 4294967295]`);
  }
  return n;
}

class Fraction {
  readonly numerator: bigint;
  readonly denominator: bigint;
  constructor(n: bigint, d: bigint) {
    if (n < 0n || d <= 0n) throw new RangeError('Use a nonnegative numerator and positive denominator');
    let a = n, b = d;
    while (b) [a, b] = [b, a % b];
    this.numerator = n / a;
    this.denominator = d / a;
    Object.freeze(this);
  }
  toString() {
    return this.denominator === 1n ? String(this.numerator) : `${this.numerator}/${this.denominator}`;
  }
  plus(other: Fraction) {
    return new Fraction(
      this.numerator * other.denominator + other.numerator * this.denominator,
      this.denominator * other.denominator,
    );
  }
  scaled(n: bigint, d: bigint) {
    return new Fraction(this.numerator * n, this.denominator * d);
  }
  compare(other: Fraction) {
    return this.numerator * other.denominator - other.numerator * this.denominator;
  }
}

export type Ratio = Fraction;
export type Rate = number | Ratio;

/** A positive exact rate, for example ratio(30000, 1001) frames per second. */
export function ratio(n: Integer, d: Integer): Ratio {
  const value = new Fraction(integer(n), integer(d));
  if (!value.numerator) throw new RangeError('A rate must be positive');
  return value;
}

export function rate(value: Rate): Ratio {
  if (value instanceof Fraction && value.numerator > 0n) return value;
  if (typeof value === 'number') return ratio(value, 1);
  throw new TypeError('Use a positive integer or ratio for the rate');
}

export class Seconds {
  readonly value: Fraction;
  constructor(n: Integer, d: Integer) {
    this.value = new Fraction(integer(n), integer(d));
    Object.freeze(this);
  }
  toString() {
    return this.value + 's';
  }
}

export type Address = number | Seconds;

/** An exact time in seconds. Plain numeric addresses are always frames. */
export function seconds(n: Integer, d: Integer = 1): Seconds {
  return new Seconds(n, d);
}

export function time(at: Address, fps?: Ratio): Ratio {
  if (at instanceof Seconds) return at.value;
  const value = BigInt(frames(at));
  return fps ? new Fraction(value * fps.denominator, fps.numerator) : new Fraction(value, 1n);
}

export function difference(end: Ratio, start: Ratio): Ratio {
  return new Fraction(end.compare(start), end.denominator * start.denominator);
}

export function span(at: Address): string {
  return at instanceof Seconds ? String(at) : frames(at) + 'f';
}
