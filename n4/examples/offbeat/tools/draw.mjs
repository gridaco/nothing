// Offbeat. Write the NCF elements shared by the four scenes.
import { writeFileSync } from "node:fs";
export const {
    abs,
    sqrt,
    sin,
    cos,
    PI,
    min,
    max,
    hypot,
    exp,
    round,
    floor,
    ceil,
    pow,
  } = Math,
  tau = PI * 2;
export const F = (x) => typeof x === "number" ? +x.toFixed(5) : x,
  mix = (a, b, t) => a + (b - a) * t,
  sat = (t) => min(1, max(0, t));
export const T = (t, a, b) => sat((t - a) / (b - a)),
  smooth = (v) => v * v * (3 - 2 * v),
  E = (t, a, b) => smooth(T(t, a, b)),
  out = (t, a, b) => 1 - (1 - T(t, a, b)) ** 3,
  into = (t, a, b) => T(t, a, b) ** 3;
export const K = (...v) => (t) => {
  if (t <= v[0]) return v[1];
  for (let i = 2; i < v.length; i += 2) {
    if (t <= v[i]) return mix(v[i - 1], v[i + 1], T(t, v[i - 2], v[i]));
  }
  return v.at(-1);
};
export function rng(n) {
  return (a = 0, b = 1) =>
    mix(a, b, (n = Math.imul(n, 1664525) + 1013904223 >>> 0) / 4294967296);
}
export const P = "FFF3D9",
  B = "181519",
  R = "FF3B17",
  C = "2339E6",
  Y = "FFCA0A",
  H = "FFA5C9",
  L = "D1F956";
export const val = (v, t) => typeof v === "function" ? v(t) : v;
function keys(name, f) {
  let list = [], hold = name === "points" || name === "d" || name === "color";
  for (let t = 0; t <= 48; t++) {
    let v = F(f(t));
    if (v === undefined || String(v).includes("NaN")) {
      throw new Error(name + " at " + t);
    }
    list.push([t, v]);
  }
  if (list.every((i) => i[1] === list[0][1])) return "";
  list = list.filter((k, i, l) =>
    !i || i === 48 || !(k[1] === l[i - 1][1] && k[1] === l[i + 1][1])
  );
  return '<animate attributeName="' + name + '" fill="freeze">' +
    list.map(([t, v], i) =>
      '<key frame="' + t + '" value="' + v + '"' + (i < list.length - 1
        ? ' ease="' + (hold ? "hold" : "linear") + '"'
        : "") +
      "/>"
    ).join("") + "</animate>";
}
const attrs = (o) =>
  Object.entries(o).map(([k, v]) => " " + k + '="' + F(val(v, 0)) + '"').join(
    "",
  );
const anim = (o) =>
  Object.entries(o).map(([k, v]) => typeof v === "function" ? keys(k, v) : "")
    .join("");
function el(n, a, b = "") {
  let items = anim(a) + b;
  return "<" + n + attrs(a) + (items ? ">" + items + "</" + n + ">" : "/>");
}
export const tr = (x = 0, y = 0, r = 0, s = 1, h = s) => ({
  "translate-x": x,
  "translate-y": y,
  rotate: r,
  "scale-x": s,
  "scale-y": h,
});
export const G = (a, b) => el("group", a, "\n" + b) + "\n",
  at = (x, y, b, r = 0, s = 1, h = s) => G(tr(x, y, r, s, h), b);
export const mask = (w, h, b) =>
  G(
    {},
    '<mask type="geometry"><shape><rect width="' + w + '" height="' + h +
      '"/></shape></mask>' + b,
  );
const color = (c) => "#" + c + (c.length === 6 ? "FF" : "");
export const paint = (c) =>
  "<paint>" + el("solid", {
    color: typeof c === "function" ? (t) => color(c(t)) : color(c),
  }) + "</paint>";
export const fill = (c) => "<fill>" + paint(c) + "</fill>";
export const S = (d, b) => el("shape", {}, el("path", { d }) + "\n" + b) + "\n";
export const shape = (d, c) => S(d, fill(c));
export const box = (x, y, w, h, c) =>
  el(
    "shape",
    {},
    el("rect", { "offset-x": x, "offset-y": y, width: w, height: h }) + fill(c),
  ) + "\n";
export const blob = (x, y, r, c, ry = r) =>
  el(
    "shape",
    {},
    el("ellipse", { "offset-x": x, "offset-y": y, rx: r, ry }) + fill(c),
  ) + "\n";
export const trim = (e, b) => el("trim", { start: b, end: e });
export function ink(
  c,
  w,
  e = 1,
  b = 0,
  p = "",
  art = "ink",
  kind = "stretch-progressive",
) {
  const pr = p ? { "stroke-profile-widths": p } : {};
  const file = "./plates/" + art + ".png";
  const slice = art === "ink" ? "0 201" : "0 224";
  return el(
    "stroke",
    { "stroke-width": w, ...pr },
    trim(e, b) + el("brush", { type: kind, href: file, slice }) + paint(c),
  ) + "\n";
}
export function scatter(
  c,
  w,
  s,
  e,
  b = 0,
  art = "pip",
  seed = 0,
  v = .52,
  a = 26,
  phase = 0,
) {
  return el(
    "stroke",
    { "stroke-width": w },
    trim(e, b) +
      el("brush", {
        type: "scatter",
        href: "./plates/" + art + ".svg",
        spacing: s,
        phase,
        orient: "auto",
        seed,
        "size-variation": v,
        "angle-variation": a,
      }) + paint(c),
  ) + "\n";
}
export const I = (d, ...a) => S(d, ink(...a)),
  dots = (d, ...a) => S(d, scatter(...a));
export const stroke = (d, c, w, e = 1, b = 0) =>
  S(
    d,
    el("stroke", {
      "stroke-width": w,
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
    }, trim(e, b) + paint(c)),
  );
export const Pts = (points, closed = true) =>
  "M" + points.map((a) => a.map((x) => +x.toFixed(2)).join(" ")).join("L") +
  (closed ? "Z" : "");
export function oval(x, y, w, h, c, seed = 13, k = .016) {
  const rand = rng(seed);
  let p = Array.from({ length: 90 }, (_, i) => {
    let a = i * tau / 90,
      r = 1 +
        k *
          (rand(-.38, .38) + sin(3 * a) + .68 * cos(2 * a) + .6 * sin(5 * a) +
            .39 * cos(9 * a));
    return [x + w * r * cos(a), y + h * r * sin(a)];
  });
  return shape(Pts(p), c);
}
export function sun(c, n, seed = 33, thick = .38) {
  const rand = rng(seed);
  let d = "";
  for (let i = 0; i < n; i++) {
    let a = (i + rand(-.09, .09)) * tau / n,
      R = rand(82, 110),
      w = rand(.73, 1.23) * thick * PI / n;
    const q = (r, g) => [r * cos(a + g * w), r * sin(a + g * w)];
    d += Pts([
      [0, 0],
      q(R * .5, -1.12),
      q(R, -.96),
      q(R * 1.03, .33),
      q(R * .93, 1.1),
      q(R * .56, 1.25),
    ]);
  }
  return shape(d, c);
}
export const pop = (t, a, d = 6) =>
  t < a
    ? 0.0001
    : t < a + d
    ? max(.0001, 1 - (1 - T(t, a, a + d)) ** 2 * (1 - 4.8 * T(t, a, a + d)))
    : 1;
export const mark = (x, y, art, a, r = 0, k = 1, d = 6) =>
  at(
    x,
    y,
    art,
    (t) => r - 19 * (1 - out(t, a, a + d)),
    (t) => pop(t, a, d) * k,
  );
export const stock =
  '<shape><rect width="1920" height="1080" anchor-u="0" anchor-v="0"/><fill><paint><image href="./plates/tooth.png"/></paint></fill></shape>\n';
export const scene = (name, c, b) =>
  writeFileSync(
    name + ".nothing",
    '<scene width="1920" height="1080" frame-rate="24" background="' +
      color(c) + '">\n' + b + stock + "</scene>\n",
  );
