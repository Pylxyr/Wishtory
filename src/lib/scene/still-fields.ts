import { NOISE_SIZE, RIDGE_SIZE, chance } from './chance';
import type { Frame } from './director';
import { HEART } from './shaders/star_rail';
import type { RGB, SceneGame } from './types';

/**
 * The soft layer of the three scenes, worked out by the processor for one small still picture. Line for line the shaders in
 * `shaders/`, without what only shows in motion (pulse, burst, star pictures). When one changes, change the other;
 * `demo/lab.ts` can lay both side by side.
 */
type Field = (u: number, v: number, out: Float64Array) => void;
type Vec = Float64Array | RGB;

const { abs, atan2, cos, exp, floor, log, max, min, sin, sqrt } = Math;
/** `Math.hypot` guards against overflow and is many times slower. */
const hypot = (x: number, y: number) => sqrt(x * x + y * y);
const fract = (x: number) => x - floor(x);
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const smooth = (a: number, b: number, x: number) => {
  const t = clamp((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};
/** Moves `c` towards `to`, whose brightness may be scaled. */
const toward = (c: Vec, to: Vec, t: number, by = 1) => {
  for (let i = 0; i < 3; i++) c[i] += (to[i] * by - c[i]) * t;
};
const add = (c: Vec, more: Vec, by: number) => {
  for (let i = 0; i < 3; i++) c[i] += more[i] * by;
};
const blend = (out: Vec, a: Vec, b: Vec, t: number) => {
  for (let i = 0; i < 3; i++) out[i] = a[i] + (b[i] - a[i]) * t;
  return out;
};
const vec = () => new Float64Array(4);
const WHITE: RGB = [1, 1, 1];

let noise: Uint8Array;
/** Four smooth values from the table of random bytes. */
function n4(x: number, y: number, out: Float64Array) {
  const ix = floor(x),
    iy = floor(y);
  let fx = x - ix,
    fy = y - iy;
  fx *= fx * (3 - 2 * fx);
  fy *= fy * (3 - 2 * fy);
  const m = NOISE_SIZE - 1,
    top = (iy & m) * NOISE_SIZE,
    low = ((iy + 1) & m) * NOISE_SIZE,
    l = ix & m,
    r = (ix + 1) & m;
  for (let i = 0; i < 4; i++) {
    const a = noise[(top + l) * 4 + i],
      b = noise[(top + r) * 4 + i],
      c = noise[(low + l) * 4 + i],
      d = noise[(low + r) * 4 + i],
      upper = a + (b - a) * fx;
    out[i] = (upper + (c + (d - c) * fx - upper) * fy) / 255;
  }
}
const OCTAVES = [0.6, 0.28, 0.12],
  part = vec();
function fbm(x: number, y: number, out: Float64Array) {
  out.fill(0);
  for (let o = 0; o < 3; o++) {
    n4(x, y, part);
    for (let i = 0; i < 4; i++) out[i] += part[i] * OCTAVES[o];
    const by = o ? 2.01 : 2.03,
      shift = o ? 31.7 : 17.1,
      tx = (0.8 * x - 0.6 * y) * by + shift;
    y = (0.6 * x + 0.8 * y) * by + shift;
    x = tx;
  }
}
const cell = (x: number, y: number) => {
  const a = x * (x + 66.66),
    d = 2 * x * y + a + y * 33.33;
  return fract((x + y + 2 * d) * (x + d));
};
/** One smooth value from the number of the cell. */
function vn(x: number, y: number) {
  const ix = floor(x),
    iy = floor(y);
  let fx = x - ix,
    fy = y - iy;
  fx *= fx * (3 - 2 * fx);
  fy *= fy * (3 - 2 * fy);
  const x0 = fract(ix * 0.1031),
    x1 = fract((ix + 1) * 0.1031),
    y0 = fract(iy * 0.1031),
    y1 = fract((iy + 1) * 0.1031);
  return lerp(lerp(cell(x0, y0), cell(x0, y1), fy), lerp(cell(x1, y0), cell(x1, y1), fy), fx);
}
/** The height of a mountain line, 0 to 1. */
export function ridge(line: 0 | 1, x: number) {
  const at = fract(x) * RIDGE_SIZE - 0.5,
    i = floor(at),
    m = RIDGE_SIZE - 1,
    { ridge: r } = chance();
  return lerp(r[(i & m) * 4 + line], r[((i + 1) & m) * 4 + line], at - i);
}

/** The brightness limit, see `CAP` in the shaders. */
function capped(limit: number, day: boolean) {
  const light = (c: number) => c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878),
    sum = (c: Vec) => 0.2126 * light(c[0]) + 0.7152 * light(c[1]) + 0.0722 * light(c[2]),
    saturation = day ? 1.08 : 1.22,
    k = limit + (1 - limit) * 0.5;
  return (c: Vec) => {
    const grey = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    for (let i = 0; i < 3; i++) c[i] = max(0, lerp(grey, c[i], saturation));
    if (day) {
      for (let i = 0; i < 3; i++) c[i] = min(1, c[i]);
      const y = sum(c);
      if (y < k) toward(c, WHITE, min(1, ((limit + (k - limit) * exp(-(k - y) / (k - limit)) - y) / (1 - y)) * 1.35));
    } else {
      const y = sum(c) + 1e-5,
        by = sqrt((limit * (1 - exp(-y / limit))) / y);
      for (let i = 0; i < 3; i++) c[i] *= by;
    }
  };
}

function genshin(f: Frame, aspect: number, height: number): Field {
  const { a: A, b: B, bg, gold, rose, heat, dim, shade, kind } = f,
    { day } = kind,
    t = f.time * 0.016,
    cap = capped(f.limit, day),
    w = vec(),
    n = vec(),
    hue = vec(),
    tmp = vec(),
    warm = vec(),
    zenith = blend(vec(), bg, A, 0.72),
    horizon = blend(vec(), bg, [1, 0.985, 0.955], 0.85),
    sunny: RGB = [1, 0.985, 0.94],
    crest = blend(vec(), gold, [1, 0.97, 0.88], 0.35);
  const warmed = (from: Vec, s: number) => (s < 0.5 ? blend(warm, from, rose, s * 2) : blend(warm, rose, gold, s * 2 - 1));
  return (u, y, c) => {
    const qx = u * aspect;
    fbm(qx * 1.35 + t * 0.7, y * 1.35 - t * 0.4, w);
    const x = qx + (w[0] - 0.5) * 0.9,
      open = smooth(0.34, 0.66, w[3]),
      side = smooth(0, 1, u + (w[2] - 0.5) * 0.8),
      [w0, w1] = w;
    if (day) {
      blend(c, horizon, zenith, smooth(0.18, 1.1, y + (w1 - 0.5) * 0.16));
      toward(c, B, 0.42 * open * smooth(0.35, 0.9, y));
      toward(c, sunny, exp(-1.7 * hypot((u - 0.88) * aspect * 0.8, y - 1)) * 0.85);
      if (y > 0.34) {
        const px = qx * 0.9 - t * 1.6,
          py = y * 4.2 + w0 * 1.6,
          high = vn(px, py) * 0.56 + vn(px * 2.3 + 9, py * 1.9 + 9) * 0.29 + vn(px * 5.1 + 23, py * 3.7 + 23) * 0.15;
        toward(c, WHITE, smooth(0.48, 0.8, high) * 0.72 * smooth(0.36, 0.6, y));
      }
    } else {
      for (let i = 0; i < 3; i++) c[i] = bg[i] * lerp(1.1, 0.5, smooth(0.25, 1.05, y));
      add(c, blend(hue, A, B, side), 0.13 * exp(-(((y - 0.36) * 3.2) ** 2)));
      if (y > 0.34) {
        n4(qx * 0.62 - t * 2, t, n);
        const first = smooth(0.34, 0.66, n[2]);
        for (let i = 0; i < 2; i++) {
          const up = y - (0.52 + i * 0.16 + 0.085 * sin(x * (1.45 + i * 0.7) + t * (3 - i) + i * 2.4) + 0.04 * sin(x * 3.9 - t * 5 + i)),
            body = smooth(-0.05, 0.035, up);
          if (body <= 0) continue;
          const rays = vn(x * (6 + i * 3) + i * 40 + w1 * 2, t * 5 + i * 9) * 0.55 + vn(x * 19 - i * 21, t * 8 + up * 1.5) * 0.45,
            glow = body * exp(-max(up, 0) * lerp(8.5, 2.6, rays)) * (i ? open : first);
          add(c, blend(hue, A, B, clamp(up * 2.6 + i * 0.5 + (side - 0.5) * 0.6)), glow * (0.22 + 1.05 * rays * rays) * (0.72 - i * 0.16));
        }
      }
    }
    const east = (u - 0.66) * aspect,
      dawn = min(1, heat * 1.25) * exp(-max(y - 0.33, 0) * lerp(11, 5.6, heat)) * (0.3 + 0.7 * exp(-east * east * lerp(1.5, 0.62, heat)));
    if (day) toward(c, warmed(c, min(1, dawn * 1.3)), min(0.9, dawn * 1.7));
    else toward(c, warmed(c, dawn), min(0.96, dawn * 2.1), 0.2 + 0.95 * dawn * dawn);
    if (y < 0.52)
      for (let i = 0; i < 3; i++) {
        const px = qx * (1.7 - 0.3 * i) - t * (1.2 + 1.1 * i) + i * 17,
          py = y * (5.2 - 1.1 * i) + i * 5 + t * 0.3,
          detail = vn(px * 1.1 + py * 0.5 + 17, py * 2.3 - px * 0.8 + 17);
        n4(px, py, n);
        const e = (n[0] * 0.56 + detail * 0.29 + vn(px * 5.1 + 31, py * 5.1 + 31) * 0.15) * 2 - 1,
          puff = 1 - ((e * e) / (abs(e) + 0.14)) * 1.5,
          top = 0.3 - 0.115 * i + (puff - 0.5) * (0.2 + 0.02 * i) + 0.03 * sin(qx * 1.7 + t * 3) * (1 - i),
          inside = top - y,
          d = smooth(0, 0.035 + 0.02 * i, inside);
        if (d <= 0) continue;
        const rim = d * exp(-max(inside, 0) * (15 - 3.5 * i)),
          glint = 0.25 + 1.1 * smooth(0.3, 0.72, detail * 0.5 + w1 * 0.5);
        if (day) {
          toward(blend(hue, bg, A, 0.7), B, clamp(side * 0.9 + i * 0.1 - 0.1) * 0.8);
          toward(hue, horizon, 0.2 + 0.16 * i);
          toward(hue, blend(tmp, WHITE, crest, dawn * (1 - 0.3 * i)), clamp(rim * glint * 1.35));
          toward(c, hue, d * (0.7 + 0.08 * i));
        } else {
          const lit = warmed(blend(hue, A, B, clamp(side + (w1 - 0.5) * 0.7)), dawn * (0.84 - 0.34 * i));
          for (let k = 0; k < 3; k++) tmp[k] = lerp(bg[k] * (0.8 - 0.15 * i), lit[k], 0.13 - 0.03 * i);
          toward(c, tmp, d * (0.84 + 0.05 * i));
          add(c, lit, rim * glint * (0.44 - 0.08 * i));
        }
      }
    toward(c, bg, dim * 0.62);
    cap(c);
    if (y < 0.5) {
      const far = 0.31 + ridge(0, u * aspect * 0.13 + 0.11) * 0.145 - y,
        fall = max(0, 1 - far / 0.19);
      toward(c, shade, clamp(far * height * 0.8) * fall * fall * 0.6 * (1 - 0.5 * dim), day ? 1 : 1.5);
    }
  };
}

function starRail(f: Frame, aspect: number): Field {
  const { a: A, b: B, bg, gold, rose, heat, dim, kind } = f,
    { day } = kind,
    t = f.time * 0.02,
    cap = capped(f.limit, day),
    va = vec(),
    vb = vec(),
    tint = vec(),
    tmp = vec(),
    warm = vec(),
    tx = cos(HEART.tilt),
    ty = sin(HEART.tilt),
    pearl = blend(vec(), bg, WHITE, 0.62),
    honey = blend(vec(), gold, [1, 0.96, 0.85], 0.45),
    end = max(1.35, aspect * 0.78);
  const warmed = (from: Vec, s: number) => (s < 0.5 ? blend(warm, from, rose, s * 2) : blend(warm, rose, gold, s * 2 - 1));
  const top = max(A[0], A[1], A[2]),
    pale = Float64Array.from(
      warmed([lerp(A[0] / top, 1, 0.28), lerp(A[1] / top, 0.92, 0.28), lerp(A[2] / top, 0.84, 0.28)], smooth(0.55, 0.92, heat))
    );
  toward(pale, [1, 0.64, 0.16], smooth(0.8, 1, heat));
  return (u, v, c) => {
    const qx = (u - HEART.x) * aspect,
      qy = v - HEART.y,
      px = tx * qx + ty * qy,
      py = (-ty * qx + tx * qy) * HEART.flat * 0.62,
      r = hypot(px, py),
      turn = atan2(py, px) + 1.9 * log(r + 0.16) - t * 1.7,
      sx = cos(turn),
      sy = sin(turn),
      g = r - 0.62 * max(0, r - 0.75) * smooth(0.75, 1.5, r);
    let k = (g * 1.5 + 0.45) * 1.4;
    fbm(sx * k + t * 0.5, sy * k + 3, va);
    k = (g * 1.7 + 0.3) * 2.6;
    n4(sx * k + 11 - t * 0.4, sy * k + 11 - t * 0.4, vb);
    k = (g * 1.7 + 0.3) * 5.3;
    const kx = sx * k + 28 - t * 0.4,
      ky = sy * k + 28 - t * 0.4,
      grit = vb[0] * 0.5 + vn(kx, ky) * 0.32 + vn(kx * 2.1 + 7, ky * 2.1 + 7) * 0.18,
      wave = 0.5 + 0.5 * cos(2 * turn + (va[0] - 0.5) * 4.2),
      wide = smooth(0.9, 1.7, r),
      arm =
        wave *
        wave *
        (0.35 + 1.3 * smooth(0.28, 0.75, va[1])) *
        smooth(end, 0.1, r) *
        smooth(0, 0.26, r) *
        (1 - 0.45 * wide) *
        (0.3 + 0.95 * smooth(0.34, 0.66, grit) - 0.3 * wide),
      halo = exp(-r * 5.2),
      outer = smooth(0.16, 0.74, r + (va[3] - 0.5) * 0.5),
      golden = min(1, heat * 1.15) * smooth(0.08 + 0.78 * heat, 0.34 * heat - 0.06, r + (va[0] - 0.5) * 0.25);
    blend(tint, A, B, outer * (1 - wide * smooth(0.62, 0.4, va[2])));
    tint.set(warmed(tint, day ? golden : golden * lerp(0.8, 0.97, exp(-r * 6))) as Float64Array);
    if (day) {
      const core = exp(-r * r * 70);
      blend(c, bg, pearl, smooth(0, 0.95, v * 0.55 + (1 - u) * 0.55));
      toward(c, tint, min(0.82, max(0, arm * 1.15 + halo * 0.12)));
      toward(c, WHITE, clamp(halo * 0.3));
      toward(c, honey, min(0.85, heat * halo * 0.95));
      toward(c, [1, 1 - 0.015 * heat, 1 - 0.1 * heat], core * 0.9);
    } else {
      for (let i = 0; i < 3; i++) c[i] = bg[i] * lerp(1.15, 0.62, smooth(0, 1, v * 0.6 + u * 0.4));
      add(c, blend(tmp, A, B, smooth(0.35, 0.65, va[3])), 0.1 * smooth(0.42, 0.75, vb[2]) * smooth(0.2, 0.9, r));
      toward(tint, bg, 0.16, 3);
      const threads = lerp(1, 0.16 + 1.15 * smooth(0.4, 0.68, grit), golden);
      add(c, tint, arm * threads * lerp(0.26, 0.56, smooth(0.08, 0.66, u)));
      add(c, warmed(A, golden * 0.84), halo * (0.1 + 0.34 * wave * va[1]) * (1 - 0.2 * golden));
      const heart = exp(-r * 12.5);
      toward(c, pale, clamp(heart * 1.7), 0.24 + 0.36 * heart);
    }
    toward(c, bg, dim * 0.62);
    cap(c);
  };
}

/** Ink colour, and in the fourth place the radius of the dots. */
function zenless(f: Frame, aspect: number): Field {
  const { prints, heat, dim, kind, time } = f,
    { day } = kind,
    t = time * 0.05,
    w = vec(),
    v2 = vec(),
    sx = aspect * (1.02 + 0.06 * sin(t * 0.7)),
    sy = -0.16 + 0.08 * cos(t * 0.9),
    far = lerp(0.95, 1.9, heat);
  const ramp = (x: number, width: number) => {
    const k = x / width;
    return k > 0 && k < 1 ? (day ? k ** 4 : k * k) * (1 - smooth(0.985, 1, k)) : 0;
  };
  return (u, v, out) => {
    const qx = u * aspect,
      slant = qx + v * 0.42;
    n4(qx * 1.1 + t * 0.5, v * 1.1 - t * 0.35, w);
    n4(qx * 2.3 - t * 0.4 + 9, v * 2.3 + t * 0.6 + 9, v2);
    const edge = 0.3 + 0.7 * smooth(0.25, 1, hypot((u - 0.44) * 1.55, (v - 0.52) * 1.75)),
      first = ramp(fract(slant * 0.46 - t * 0.3), 0.74) * (0.26 + 0.74 * smooth(0.3, 0.66, w[0] * 0.7 + v2[0] * 0.3)) * edge,
      second =
        ramp(fract(-slant * 0.31 - v * 0.1 - t * 0.17 + 0.35), 0.62) * (0.26 + 0.74 * smooth(0.32, 0.68, w[1] * 0.7 + v2[1] * 0.3)) * edge,
      r = hypot(qx - sx, v - sy),
      n = sqrt(r) * 3.9 - time * 0.05,
      wave = fract(n),
      loud = smooth(0.12, -0.12, ((n - wave + time * 0.05) / 3.9) ** 2 - heat * 1.55),
      sound =
        wave *
        wave *
        (1 - smooth(0.985, 1, wave)) *
        smooth(far, 0.1, r) *
        abs(loud * 2 - 1) *
        (0.55 + 0.45 * w[2]) *
        (1 - smooth(0.2, 0.46, first + second)),
      golden = loud > 0.5 ? sound * 1.7 : 0,
      ring = loud > 0.5 ? 0 : sound,
      room = 1 - min(1, golden * 1.8),
      one = first * room,
      two = second * room,
      sum = one + two * 0.9 + ring + golden;
    for (let i = 0; i < 3; i++)
      out[i] = sqrt(
        (prints[0][i] ** 2 * (one + 0.001) +
          prints[1][i] ** 2 * (two * 0.9 + 0.001) +
          prints[2][i] ** 2 * ring +
          prints[3][i] ** 2 * golden) /
          (sum + 0.002)
      );
    out[3] = sqrt(min(1, max(0, sum - (day ? 0.07 : 0.045)) * 1.2) * 0.56 * (1 - dim * 0.62));
  };
}

const FIELDS: Record<SceneGame, (f: Frame, aspect: number, height: number) => Field> = { genshin, star_rail: starRail, zenless };

/** The field of a frame as `w` by `h` points of four numbers, the bottom row first. */
export function softPicture(f: Frame, w: number, h: number): Float32Array {
  ({ noise } = chance());
  const at = FIELDS[f.kind.game](f, w / h, h),
    out = new Float32Array(w * h * 4),
    c = vec();
  for (let y = 0, i = 0; y < h; y++)
    for (let x = 0; x < w; x++, i += 4) {
      at((x + 0.5) / w, (y + 0.5) / h, c);
      out.set(c, i);
    }
  return out;
}
