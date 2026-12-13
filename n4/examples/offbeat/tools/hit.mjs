import {
  at,
  B,
  C,
  dots,
  E,
  F,
  H,
  hypot,
  I,
  ink,
  into,
  K,
  L,
  mark,
  max,
  min,
  out,
  oval,
  P,
  PI,
  pop,
  R,
  rng,
  round,
  sin,
  T,
  Y,
} from "./draw.mjs";

// The last slash opens into a burst. The red core stays on the paper.
const rand = rng(1994);
let b = at(
  960,
  540,
  oval(0, 0, 1250, 1260, P),
  0,
  (t) => .124 + .876 * out(t, 0, 6),
);
let sprays = "", darts = "", petals = "", inside = "";
for (let j = 0; j < 27; j++) {
  const a = (j + rand(-.3, .3)) * 360 / 27;
  const d = "M94 0Q644 " + F(rand(-300, 100)) + " 1390 20";
  const u = rand(-1, 2), w = rand(100, 212), c = [B, R, C, B][j % 4];
  const front = (t) => out(t, -.1 + u, 14 + u);
  const back = (t) => min(front(t), E(t, 7 + u, 28 + u));
  sprays += at(
    0,
    0,
    dots(d, c, w, rand(63, 92), front, back, "spray", j * 15, .88, 131),
    a,
  );
}
for (let j = 0; j < 18; j++) {
  const a = j * 20 + rand(-4, 4), y = rand(-131, -16), l = rand(850, 1350);
  const d = "M85 0Q" + F(.48 * l) + " " + F(y) + " " + F(l) + " " +
    F(rand(20, 160));
  const u = rand(-1.5, 1.6);
  const front = (t) => out(t, u, 11 + u),
    back = (t) => min(front(t), E(t, 7 + u, 24 + u));
  const c = [B, H, C, B, Y, R][j % 6];
  const ink = j % 3 === 0
    ? dots(d, c, rand(65, 90), 84, front, back, "pip", j * 33, .55, 40)
    : I(
      d,
      c,
      rand(39, 130),
      front,
      back,
      ".02 .19 .5 .82 1 .6 .06",
      j % 2 ? "bristle" : "ink",
      "stretch",
    );
  darts += at(0, 0, ink, a);
}
for (let j = 0; j < 11; j++) {
  const l = rand(406, 615), a = 360 * j / 11 + rand(-6, 6);
  const d = "M-33 0C123 -12 313 " + F(rand(59, 202)) + " " + F(l) + " " +
    F(rand(35, 110));
  const u = rand(-1, 1), w = rand(102, 193);
  const e = (t) => out(t, u, 7 + u);
  petals += at(
    0,
    0,
    I(d, R, w, e, 0, ".44 .7 .96 1 .93", "ink") +
      I(d, R, w * 1.14, e, 0, ".48 .78 .99 1 .93", "bristle"),
    a,
  );
}
for (let j = 0; j < 8; j++) {
  const a = 360 * j / 8 + rand(-4, 4);
  const d = "M-4 0Q193 -56 359 -60";
  inside += at(0, 0, I(d, C, rand(85, 119), 1, 0, "1 .91 1 .91", "ink"), a);
}
const twist = (t) =>
  -29 + 31 * out(t, 0, 11) + 7 * E(t, 11, 18) - 41 * E(t, 18, 30);
const snap = (t) =>
  max(.00001, (1 + .22 * sin(PI * T(t, 9, 16))) * (1 - into(t, 12, 26)));
b += at(960, 540, sprays + darts, twist);
b += at(960, 540, petals, twist, snap);
const center = (t) => max(.00001, pop(t, 3, 10) * (1 - E(t, 14, 23)));
b += at(960, 540, inside, (t) => 41 - 55 * out(t, 3, 20), center);
b += at(
  960,
  540,
  oval(0, 0, 179, 175, Y),
  (t) => -21 * t,
  (t) => max(.00001, pop(t, 5, 8) * (1 - E(t, 16, 26))),
);
// A short trail of dots follows the red mark.
const r = K(
  0,
  19,
  3,
  101,
  7,
  69,
  12,
  62,
  14,
  101,
  17,
  77,
  19,
  72,
  24,
  68,
  29,
  39,
  30,
  69,
  33,
  51,
  36,
  48,
  38,
  81,
  41,
  50,
  42,
  45,
  45,
  65,
  48,
  76.4236,
);
const x = (t) =>
  960 - 263 * E(t, 11, 17) + 550 * E(t, 17, 30) - 526 * E(t, 30, 38) +
  106.25 * E(t, 38, 48);
const y = (t) =>
  540 - 175 * sin(PI * T(t, 11, 17)) + 165 * E(t, 11, 17) -
  378 * sin(PI * T(t, 17, 30)) - 261 * E(t, 17, 30) +
  232 * sin(PI * T(t, 30, 38)) - 82.174 * E(t, 30, 48);
let loop = "M" +
  Array.from({ length: 37 }, (_, i) => F(x(i + 11)) + " " + F(y(i + 11))).join(
    "L",
  );
const distances = [0];
for (let i = 12; i <= 47; i++) {
  distances.push(distances.at(-1) + hypot(x(i) - x(i - 1), y(i) - y(i - 1)));
}
const arc = (t) => distances[max(0, min(36, t - 11))] / distances.at(-1);
const dotsIn = (t) => arc(t),
  dotsOut = (t) => arc(max(t - 10, t - 10 + round(10 * E(t, 38, 47))));
b += dots(loop, B, 28, 59, dotsIn, dotsOut, "pip", 75, .68, 44);
b += at(
  x,
  y,
  oval(0, 0, 71, 70, P),
  (t) => -4 + 72 * sin(PI * T(t, 11, 44)),
  (t) => max(.00001, r(t) / 71 * 1.22 * E(t, 10, 14) * (1 - E(t, 18, 22))),
);
b += at(
  x,
  y,
  oval(0, 0, 71, 70, R),
  (t) => -4 + 72 * sin(PI * T(t, 11, 44)),
  (t) => r(t) / 71,
);
export const hit = b;
