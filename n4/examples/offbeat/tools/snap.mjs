import {
  at,
  B,
  C,
  dots,
  E,
  F,
  fill,
  H,
  I,
  ink,
  into,
  K,
  mark,
  out,
  oval,
  P,
  pop,
  R,
  rng,
  S,
  Y,
} from "./draw.mjs";

// The first downbeat is the small red print at the end of the fourth bar.
function aster(c, n, seed) {
  const rand = rng(seed);
  let b = "";
  for (let i = 0; i < n; i++) {
    let w = rand(26, 40), l = rand(90, 122);
    b += at(
      0,
      0,
      I(
        "M-7 0L" + F(l) + " " + F(rand(-7, 7)),
        c,
        w,
        1,
        0,
        ".74 .78 .95 1",
        "ink",
      ),
      i * 360 / n + rand(-4, 4),
    );
  }
  return b;
}
let a = "";
const curl =
  "M-210 890C152 923 289 387 568 395C873 404 482 991 804 916C1043 860 1470 201 1190 160C948 125 830 735 1388 764C1683 780 1736 580 2120 504";
const lay = K(
  0,
  .026,
  2,
  .154,
  5,
  .32,
  9,
  .48,
  12,
  .59,
  14,
  .65,
  17,
  .68,
  19,
  .708,
  21,
  .745,
  25,
  .943,
  29,
  1,
);
const turn = (t) => -4 + 5 * E(t, 0, 27) - 4 * E(t, 28, 42);
let back = "";
// Slab, dry runs and a tilted block of short raked lines.
const slash = "M-236 326Q295 236 818 54";
back += I(
  slash,
  C,
  362,
  (t) => out(t, 16, 27),
  0,
  "1 .94 .82 .72 .83 .62",
  "bristle",
);
back += I(
  "M-274 352Q199 271 635 132",
  C,
  199,
  (t) => out(t, 16, 24),
  0,
  "1 .97 .88 .93 .42",
);
back += I(
  "M-40 476Q292 378 516 297",
  C,
  30,
  (t) => out(t, 19, 28),
  0,
  ".62 1 .06",
  "bristle",
);
back += dots(
  "M94 502Q290 420 531 326",
  C,
  103,
  42,
  (t) => out(t, 20, 29),
  0,
  "spray",
  55,
  .5,
  31,
);
back += at(
  437,
  840,
  oval(0, 0, 319, 278, Y),
  (t) => -23 + 14 * E(t, 8, 18),
  (t) => pop(t, 6, 9),
);
back += at(1811, 1040, oval(0, 0, 444, 356, H), -16, (t) => pop(t, 22, 10));
back += at(
  1480,
  403,
  aster(R, 10, 563),
  (t) => -12 + 37 * out(t, 10, 23) + 12 * E(t, 23, 39),
  (t) => 3.27 * pop(t, 10, 9),
);
a += back;
// Central swash, scraped down to single bristles where it crosses itself.
a += S(
  curl,
  ink(
    B,
    180,
    lay,
    0,
    "1.1 1.2 1.32 .9 .51 .26 .47 .98 1.17 .9 .48 .28 .22 .54 .94 1.19 1.11 .68 .27 .07",
  ) +
    ink(
      B,
      194,
      lay,
      0,
      "1.1 1.2 1.32 .9 .51 .26 .47 .98 1.17 .9 .48 .28 .22 .54 .94 1.19 1.11 .68 .27 .07",
      "bristle",
    ),
);
a += dots(
  "M-87 1020C270 1072 277 322 552 398",
  B,
  118,
  41,
  (t) => E(t, 0, 6),
  0,
  "spray",
  105,
  .85,
  78,
);
a += dots(
  "M905 910Q1191 690 1278 410",
  B,
  79,
  18,
  (t) => E(t, 8, 16),
  0,
  "spray",
  880,
  .77,
  80,
);
a += mark(840, 353, oval(0, 0, 71, 70, R), -1, 12, 1.25, 6);
a += mark(300, 522, oval(0, 0, 56, 55, R), 11);
a += mark(398, 579, oval(0, 0, 21, 24, R), 13);
a += at(
  1316,
  984,
  dots(
    "M-135 0L239 -37",
    C,
    177,
    57,
    (t) => out(t, 23, 32),
    0,
    "slash",
    91,
    .15,
    5,
  ),
  -12,
);
a += dots(
  "M612 174Q731 53 944 55",
  B,
  38,
  51,
  (t) => E(t, 13, 22),
  0,
  "pip",
  9,
  .61,
  15,
);
// The last gesture is a fine cut back across the heavy ink.
a += I(
  "M-92 170Q24 308 137 253C267 185 51 27 68 259C81 436 431 461 509 45",
  P,
  24,
  (t) => E(t, 21, 32),
  0,
  "1 .87 .64 1 .81 .92 1 .24",
);
a += I(
  "M1610 1218C1421 960 1533 757 1633 891C1753 1051 1443 995 1549 862C1641 745 1776 811 2010 708",
  B,
  25,
  (t) => out(t, 26, 37),
  0,
  "1 .94 .53 .87 1 .92 1 .16",
);
a += mark(1485, 401, oval(0, 0, 60, 59, P), 15);
// Draw the main composition in a window that pulls back to become the middle cell.
const s = (t) =>
  1 + .084 * E(t, 1, 11) - .115 * E(t, 13, 21) + .08 * E(t, 23, 36) +
  .24 * into(t, 34, 39);
const art = at(960, 540, at(-960, -540, a), turn, s);
export const snap = art;
export function still(art) {
  return art.replace(
    /<animate attributeName="(.*?)" fill="freeze">(.*?)<\/animate>/g,
    (_, n, k) => {
      const v = Array.from(k.matchAll(/value="([^"]+)"/g)).at(-1)[1];
      return '<animate attributeName="' + n +
        '" fill="freeze"><key frame="0" value="' + v +
        '" ease="hold"/><key frame="48" value="' + v + '"/></animate>';
    },
  );
}
