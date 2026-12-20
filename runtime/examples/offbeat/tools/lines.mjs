import {
  at,
  B,
  C,
  cos,
  dots,
  E,
  H,
  I,
  ink,
  into,
  P,
  R,
  sin,
  Y,
} from "./draw.mjs";

// One air column separates into a fan. Its outside strands lag the central wave.
const colors = [C, C, C, C, C, H, H, H, P, P, P, P, Y, Y, Y, R, R, R, R];
const widths = [
  22,
  30,
  38,
  46,
  64,
  46,
  35,
  23,
  16,
  19,
  27,
  44,
  42,
  27,
  16,
  21,
  34,
  48,
  27,
];
function reed(j, t) {
  const r = (j - 9) / 9;
  const amp = E(t, 0, 19) * (1 - E(t, 35, 47)), progress = t / 48;
  const velocity = progress * 8 + 3.6 * into(t, 27, 48);
  const tilt = E(t, 6, 30) * (1 - E(t, 31, 44));
  function point(u) {
    const a = u * 5.7 - velocity + 1.35,
      twist = amp * (1.41 * sin(a * .68 + .15) + 1.96 * tilt);
    const x = 960 + (u - .5) * 2460 +
      amp * (108 * r * sin(a) + 38 * sin(a * 2 + .65));
    const wide = (380 + 104 * amp * sin(a * 1.14 + .5)) *
      (1 - .995 * E(t, 34, 46));
    const y = 540 +
      amp *
        (290 * sin(a + .13) + 103 * cos(a * 1.85 + .25) +
          340 * (u - .5) * cos(velocity * .89)) +
      r * wide * cos(twist) + amp * r * 72 * sin(a * 2.26 + r * 1.54) +
      8 * sin(u * 6.28 + j * 14) * (.3 + amp);
    return [x, y];
  }
  const n = 13, pts = [];
  for (let i = 0; i <= n; i++) {
    const u = i / n, p = point(u), m = point(u - .001), q = point(u + .001);
    pts.push([p, p.map((x, k) => (q[k] - m[k]) / (.006 * n))]);
  }
  const coord = (A) => A.map((x) => +x.toFixed(1)).join(" ");
  let d = "M" + coord(pts[0][0]);
  for (let i = 1; i <= n; i++) {
    const [l, v] = pts[i - 1], [r, w] = pts[i];
    d += "C" + coord(l.map((x, k) => x + v[k])) + " " + coord(r.map((x, k) =>
      x - w[k]
    )) + " " + coord(r);
  }
  return d;
}
export function lines(live) {
  let b = "";
  const start = (t) => live ? .5 * into(t, 33, 48) : 0,
    end = (t) => live ? 1 - .5 * into(t, 33, 48) : 1;
  const r = (t) => live ? 1 - .82 * E(t, 37, 48) : 1;
  for (let j = 0; j < 19; j++) {
    let path = live ? (t) => reed(j, t) : reed(j, 0);
    const w = (t) =>
      widths[j] * r(t) *
      (1 + (live ? .37 * sin(t * .25 + j) * E(t, 0, 12) : 0));
    b += I(
      path,
      colors[j],
      w,
      end,
      start,
      "1.03 1 .85 .99 1 .93 1.1 .84 1",
      j % 4 === 0 ? "bristle" : "ink",
      "stretch",
    );
    if (j === 0 || j === 18 || j === 6) {
      b += dots(
        path,
        j === 6 ? B : colors[j],
        (t) => r(t) * (j === 6 ? 28 : 120),
        35,
        end,
        start,
        j === 6 ? "skip" : "spray",
        923 + j,
        .77,
        18,
        live ? (t) => t * 34 : 0,
      );
    }
  }
  return at(
    960,
    540,
    at(-960, -540, b),
    live
      ? (t) => -7 - 15 * E(t, 1, 24) + 26 * E(t, 24, 38) - 42 * E(t, 38, 48)
      : -7,
  );
}
