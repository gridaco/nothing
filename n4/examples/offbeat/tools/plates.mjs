// Offbeat. Generate the original CC0 masks, paper and marks in plates/.
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
const put = (n, b) => writeFileSync("plates/" + n, b);
let state = 10731033;
const rand = () =>
  (state = Math.imul(1664525, state) + 1013904223 >>> 0) / 4294967296;
const { abs, sqrt, sin, cos, min, max, floor, pow, round, exp } = Math;
const sat = (x) => min(1, max(0, x)),
  mix = (a, b, t) => a + (b - a) * t,
  smooth = (x) => sat(x) ** 2 * (3 - 2 * sat(x));
function field(w, h, u, v) {
  const stride = Math.ceil(w / u) + 3,
    n = (Math.ceil(h / v) + 3) * stride,
    z = Float32Array.from({ length: n }, () => rand() * 2 - 1);
  return (x, y) => {
    let a = x / u,
      b = y / v,
      i = floor(a) + floor(b) * stride,
      dx = smooth(a % 1),
      dy = smooth(b % 1);
    return mix(
      mix(z[i], z[i + 1], dx),
      mix(z[i + stride], z[i + stride + 1], dx),
      dy,
    );
  };
}
function png(name, w, h, px) {
  const int = (n) => {
    let b = Buffer.alloc(4);
    b.writeUInt32BE(n);
    return b;
  };
  const chunk = (tag, data) => {
    let buf = Buffer.concat([Buffer.from(tag), data]);
    return Buffer.concat([int(data.length), buf, int(crc32(buf))]);
  };
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0, i = 0; y < h; y++) {
    i++;
    for (let x = 0; x < w; x++) {
      const a = px(x, y);
      if (Array.isArray(a)) {
        for (const c of a) raw[i++] = max(0, min(255, round(c)));
      } else {
        raw[i++] = 255;
        raw[i++] = 255;
        raw[i++] = 255;
        raw[i++] = round(255 * sat(a));
      }
    }
  }
  put(
    name + ".png",
    Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk(
        "IHDR",
        Buffer.concat([int(w), int(h), Buffer.from([8, 6, 0, 0, 0])]),
      ),
      chunk("IDAT", deflateSync(raw)),
      chunk("IEND", Buffer.alloc(0)),
    ]),
  );
}

const paper = (w, h) => {
  let l = field(w, h, 4, 4),
    g = field(w, h, 1.5, 1.3),
    m = field(w, h, 38, 35),
    n = field(w, h, 160, 160);
  png("tooth", w, h, (x, y) => {
    let s = 12 * l(x, y) + 11 * g(x, y) + 4 * m(x, y) + 2 * n(x, y) +
      (rand() - .5) * 22;
    if (rand() < .004) s += 45 * (rand() - .48);
    return s < 0 ? [20, 7, 4, -s * 1.08] : [255, 244, 218, s * 1.18];
  });
};
paper(1920, 1080);
function paint(name, w, h, dry) {
  const n = (u, v) => field(w, h + 32, u, v),
    kink = n(83, 26),
    k2 = n(9, 8),
    t = n(380, 3.6),
    lift = n(110, 1.7),
    wisp = n(27, 1.1),
    grit = n(2.1, 1.25),
    ts = n(180, 14),
    split = n(50, 5);
  const comb = Array.from({ length: h }, () => rand() * 2 - 1);
  png(name, w, h, (x, y) => {
    let f = x / w,
      b = (y / h - .5) * 2,
      yy = y +
        h * .012 *
          (kink(x, y) + .4 * k2(x, y) + 1.6 * sin(x * .016 + b) +
            1.8 * sin(8 * f + 2 * b)) +
        13;
    let a = abs((yy - 13) / h * 2 - 1),
      br = comb[y],
      hairs = t(x, yy) * .39 + lift(x, yy) * .24 + wisp(x, yy) * .18 +
        grit(x, y) * .14 + br * .12;
    let dip = ts(x, yy),
      edge = sat(
        (.84 - a + .05 * sin(13 * f) + .08 * dip + .061 * hairs) * 14 +
          .17 * br + 1.08 * hairs,
      );
    let pressure = dry ? .94 - .38 * f : 1.84 - .22 * f;
    let load = sat(
      pressure + hairs * 1.28 + .33 * dip - .23 * a + .08 * br -
        .2 * smooth(5 * (f - .74)),
    );
    let r = .95 * b * b + .52 * split(0, y) + .15 * br;
    let head = h * (.14 + .15 * r - .03 * b);
    let tail = h *
      (.24 + .27 * b + .26 * b * b + .2 * split(w - 1, y) + .13 * ts(w - 1, y) +
        br * .06);
    if (abs(w - x - h * (1.03 - .09 * br + .10 * split(w - 1, y))) < .66) {
      return 1;
    }
    if (x < head || x > w - 1 - max(1, tail)) return 0;
    let skip = sat(
      2.24 + hairs * 1.3 - (dry ? 1.45 : 1.02) * smooth((f - .6) / .33) -
        a * .41,
    );
    if (rand() < (dry ? .021 : .006)) return 0;
    return edge * load * skip;
  });
}
paint("ink", 1440, 156, false);
paint("bristle", 1050, 172, true);
function svg(n, w, h, d) {
  put(
    n + ".svg",
    '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h +
      '"><path d="' + d + '"/></svg>',
  );
}
svg("pip", 48, 48, "M4 12L12 6L26 3L37 9L41 18L40 34L30 42L18 44L6 36L2 25Z");
svg(
  "skip",
  68,
  44,
  "M1 28L7 20L28 15L58 12L48 15L66 15L64 22L24 28L15 27L8 32ZM26 33L41 29L23 36ZM1 11L20 8L11 12Z",
);
svg(
  "spray",
  86,
  121,
  "M5 36L18 32L25 41L9 45ZM63 78L81 79L82 83L70 86L63 81ZM15 8L19 6L25 9L18 11ZM25 115L22 110L34 108L39 112ZM53 22L57 21L58 25L54 25ZM61 43L65 46L61 48ZM37 57L45 51L50 54L43 61ZM10 100L14 102L13 105Z",
);
svg(
  "slash",
  56,
  152,
  "M6 13L23 6L50 4L36 111L22 147L23 125L13 142L5 138L2 113Z",
);
