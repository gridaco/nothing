import {
  abs,
  at,
  B,
  blob,
  box,
  C,
  dots,
  E,
  H,
  I,
  ink,
  mask,
  mix,
  out,
  oval,
  P,
  PI,
  R,
  sin,
  stroke,
  sun,
  T,
  Y,
} from "./draw.mjs";

const meander =
  "M-148 92C-109 92 -120 -100 -73 -93C-31 -88 -55 117 -1 110C42 104 13 -115 70 -118C116 -118 67 103 145 35";
const swish =
  "M-67 -89C-61 -136 105 -143 117 -52C135 82 -30 163 -110 74C-188 -17 -34 -132 29 -66C80 -11 0 68 -34 41C-59 18 -22 -18 9 8";
const zag = "M-142 -5L-48 -101L-58 71L54 -70L49 94L145 -22";
function pattern(n, delay) {
  const ease = (t) => out(t, delay, 10 + delay);
  const reb = (t) => 1 + .32 * sin(PI * T(t, delay, delay + 8)),
    turn = (t) => .1 * t + 90 * E(t, delay, delay + 8);
  let b = "";
  switch (n) {
    case 0:
      return at(
        0,
        0,
        I(meander, C, 48, 1, 0, ".21 .64 .95 1 .88 1 .64 .3", "ink") +
          blob(132, -93, 24, R),
        (t) => mix(-7, 11, ease(t)),
        reb,
      );
    case 1:
      return at(0, 0, sun(Y, 8, 44, .56), turn, (t) => 1.41 * reb(t));
    case 2:
      for (let j = 0; j < 4; j++) {
        b += at(
          -115 + j * 77,
          0,
          oval(0, 0, 33, 124, R, 65 + j, .026),
          (t) => mix(-3, 47, E(t, j + delay, j + delay + 9)),
          (t) => 1 + .28 * sin(PI * T(t, j + delay, j + delay + 9)),
        );
      }
      return b;
    case 3:
      for (let j = 0; j < 3; j++) {
        b += at(
          0,
          -92 + j * 94,
          dots(
            "M-93 0L120 0",
            P,
            (t) => 65 + 22 * sin(PI * T(t, j + delay, delay + j + 8)),
            93,
            1,
            0,
            "pip",
            j,
            .19,
            60,
          ),
          (t) => 11 * sin(PI * T(t, j + delay, delay + j + 9)),
        );
      }
      return at(0, 0, b, (t) => 90 * E(t, delay, 10 + delay));
    case 4:
      return at(
        0,
        0,
        stroke(zag, B, 33) + I(zag, B, 50, 1, 0, "1 .81 1 .86 1", "bristle"),
        (t) => -12 + 24 * ease(t),
        (t) => 1 - .36 * sin(PI * T(t, delay, delay + 6)),
      );
    case 5:
      for (let j = 0; j < 4; j++) {
        b += at(
          -113,
          112,
          stroke(
            "M0 -" + (48 + j * 59) + "Q" + (48 + j * 59) + " -" +
              (48 + j * 59) + " " + (48 + j * 59) + " 0",
            P,
            29,
          ),
        );
      }
      return at(0, 0, b, (t) => 90 * ease(t));
    case 6:
      return at(
        0,
        0,
        I(swish, H, 46, 1, 0, ".8 1 1 .95 .69 .57 .14"),
        (t) => -35 - 245 * E(t, delay, delay + 15),
        reb,
      );
    case 7:
      return at(
        0,
        0,
        sun(B, 13, 14, .47) + oval(0, 0, 32, 31, Y),
        turn,
        (t) => 1.44 * reb(t),
      );
    case 8:
      for (let j = 0; j < 3; j++) {
        b += at(
          0,
          j * 85 - 85,
          oval(0, 0, 141, 33, j === 2 ? P : Y),
          (t) => -6 + 12 * E(t, j * 2 + delay, delay + 8 + j),
        );
      }
      return at(0, 0, b, turn);
    case 9:
      return at(
        0,
        0,
        sun(R, 5, 23, .75),
        (t) => -25 + 133 * ease(t),
        (t) => 1.42 * reb(t),
      );
    case 10:
      return at(
        0,
        0,
        I(
          "M-142 -23C-95 148 130 166 107 -15C87 -162 -120 -165 -108 24C-101 131 132 88 140 -41",
          P,
          55,
          1,
          0,
          ".18 .5 1 1 .9 .5 .92 .69 .4",
          "bristle",
        ),
        turn,
        reb,
      );
    case 11:
      return at(
        0,
        0,
        oval(0, 0, 142, 135, H) + oval(-19, 5, 89, 88, R) +
          oval(23, -18, 51, 50, B),
        turn,
        reb,
      );
    case 12:
      for (let j = 0; j < 3; j++) {
        b += at(
          -82 + j * 82,
          0,
          I("M0 -144L3 157", C, 79, 1, 0, "1 .93 1", "bristle"),
          (t) => 23 - 41 * E(t, delay + j * 2, delay + j * 2 + 7),
        );
      }
      return b;
    case 13:
      return at(0, 0, I(meander, R, 47, 1, 0, ".3 .91 1 .85 1 .87 .1"), turn);
  }
  throw Error(n);
}
const layout = [
  [[H, 13], [P, 0], [B, 1], [H, 2], [C, 3], [Y, 4], [P, 9]],
  [[Y, 3], [R, 5], [C, 6], [P, -1], [B, -2], [H, 7], [P, 4]],
  [[P, 3], [B, 8], [Y, 9], [C, 10], [R, 11], [P, 12], [R, 5]],
];
export function grid(center, phase, strings) {
  const g = (t) => phase ? t : t - 48;
  // The two adjacent cells carry the opening drawing and the start of the wave.
  let blocks = "", contents = "";
  for (let j = 0; j < 3; j++) {
    let ground = "", tiles = "";
    for (let i = 0; i < 7; i++) {
      let [c, id] = layout[j][i];
      const x = (i - 3) * 384;
      if (!phase && abs(i - 3) > 2) continue;
      const delay = (i * 3 + j * 4) % 21 + 2;
      let b;
      if (id === -1) {
        b = mask(384, 360, at(0, 0, at(-960, -540, center), 0, .2));
      } else if (id === -2) {
        b = mask(
          384,
          360,
          at(
            0,
            0,
            at(-960, -540, strings),
            0,
            (t) => 1 / 3 - 2 / 15 * E(g(t), 27, 46),
          ),
        );
      } else {b = mask(
          384,
          360,
          at(
            0,
            0,
            pattern(id, phase ? delay : delay + 48),
            0,
            id === 2 ? .8 : .9,
          ),
        );}
      ground += box(x, 0, 385, 361, c);
      tiles += at(x, 0, b);
    }
    const dx = (t) =>
      j === 0
        ? 384 * E(g(t), 5, 15)
        : j === 1
        ? -384 * E(g(t), 12, 22)
        : -384 * E(g(t), 2, 11);
    blocks += at(dx, (j - 1) * 360, ground);
    contents += at(dx, (j - 1) * 360, tiles);
  }
  const zoom = (t) =>
    phase
      ? 1 + .18 * (1 - out(t, 0, 5)) + .07 * E(t, 20, 28) + 3.93 * E(t, 28, 48)
      : 1.18 + (5 - 1.18) * (1 - E(t, 37, 48));
  return at(960, 540, blocks + contents, 0, zoom);
}
