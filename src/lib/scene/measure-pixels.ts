import type { RGB } from './types';
import { fromLab, toLab } from './color';

export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export interface Art {
  /** The two main colours, the stronger one first. */
  hues: [RGB, RGB];
  /** The opaque part, as shares of the picture's width and height. */
  box: Box;
  /** A painting carries its own scenery and fades out at its edges; a cutout is a figure or a thing with a clean outline. */
  kind: 'painting' | 'cutout';
}

/** Pictures are measured at this size on their longer side. */
export const MEASURE_SIZE = 256;

const INK = 0.2;
const BINS = 36;

/** Opaque box: the outermost rows and columns that carry more than a stray pixel, and a tip that gets thinner from there on. */
export function opaqueBox(alpha: Float32Array, w: number, h: number): Box | null {
  const rows = new Uint32Array(h),
    cols = new Uint32Array(w);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++)
      if (alpha[y * w + x] > INK) {
        rows[y]++;
        cols[x]++;
      }
  const span = (n: Uint32Array, least: number): [number, number] | null => {
    let a = 0,
      b = n.length - 1;
    while (a <= b && n[a] < least) a++;
    while (b >= a && n[b] < least) b--;
    if (a > b) return null;
    while (n[a - 1]) a--;
    while (n[b + 1]) b++;
    return [a, b + 1];
  };
  const find = (least: number) => {
    const x = span(cols, least),
      y = span(rows, least);
    return x && y ? { x0: x[0] / w, y0: y[0] / h, x1: x[1] / w, y1: y[1] / h } : null;
  };
  return find(2) ?? find(1);
}

/** Share of the ink that lies in a wide soft edge: glow, smoke, a painted fade. An ordinary outline has none. */
function softness(alpha: Float32Array, w: number, h: number): number {
  let ink = 0,
    deep = 0;
  const half = (i: number) => alpha[i] > 0.08 && alpha[i] < 0.92;
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = y * w + x;
      if (alpha[i] > 0.08) ink++;
      if (x === 0 || y === 0 || x === w - 1 || y === h - 1 || !half(i)) continue;
      if (
        half(i - 1) &&
        half(i + 1) &&
        half(i - w) &&
        half(i + w) &&
        half(i - w - 1) &&
        half(i - w + 1) &&
        half(i + w - 1) &&
        half(i + w + 1)
      )
        deep++;
    }
  return ink ? deep / ink : 0;
}

/** `sourceWidth` is the width of the picture before it was scaled down for measuring. */
export function measurePixels(data: Uint8ClampedArray, w: number, h: number, sourceWidth = w): Art | null {
  const n = w * h,
    alpha = new Float32Array(n);
  for (let i = 0; i < n; i++) alpha[i] = data[i * 4 + 3] / 255;
  const box = opaqueBox(alpha, w, h);
  if (!box) return null;

  let ink = 0;
  const weight = new Float64Array(BINS),
    sum = Array.from({ length: BINS }, () => [0, 0, 0]);
  const all = [0, 0, 0];
  for (let i = 0; i < n; i++) {
    if (alpha[i] < 0.6) {
      if (alpha[i] > INK) ink++;
      continue;
    }
    ink++;
    const [L, a, b] = toLab([data[i * 4] / 255, data[i * 4 + 1] / 255, data[i * 4 + 2] / 255]);
    all[0] += L;
    all[1] += a;
    all[2] += b;
    const C = Math.hypot(a, b);
    if (C < 0.03) continue;
    const deg = ((Math.atan2(b, a) * 180) / Math.PI + 360) % 360;
    // Skin is on every figure and says nothing about this one.
    const skin = L > 0.66 && C < 0.1 && deg > 25 && deg < 82 ? 0.12 : 1;
    // Very dark pixels have a hue on paper only.
    const v = C * C * skin * Math.min(1, Math.max(0.05, (L - 0.12) * 4));
    const bin = Math.floor((deg / 360) * BINS) % BINS;
    weight[bin] += v;
    const s = sum[bin];
    s[0] += L * v;
    s[1] += a * v;
    s[2] += b * v;
  }
  const count = Math.max(1, ink);
  const mean = all.map((v) => v / count) as [number, number, number];

  // Colours sit across neighbouring bins, so peaks are looked for in a window of three.
  const near = (i: number) => [(i + BINS - 1) % BINS, i, (i + 1) % BINS];
  const smooth = Array.from(weight, (_, i) => near(i).reduce((t, k) => t + weight[k], 0));
  const colour = (i: number): RGB => {
    const t = [0, 0, 0];
    for (const k of near(i)) for (let c = 0; c < 3; c++) t[c] += sum[k][c];
    return fromLab([t[0] / smooth[i], t[1] / smooth[i], t[2] / smooth[i]]);
  };
  const total = weight.reduce((a, b) => a + b, 0);
  const first = smooth.indexOf(Math.max(...smooth));
  let hues: [RGB, RGB];
  if (total / count < 2e-5) hues = [fromLab(mean), fromLab(mean)];
  else {
    let second = -1,
      best = total * 0.03;
    smooth.forEach((v, i) => {
      const apart = Math.min(Math.abs(i - first), BINS - Math.abs(i - first));
      if (apart >= 4 && v > best) {
        best = v;
        second = i;
      }
    });
    hues = [colour(first), second < 0 ? fromLab(mean) : colour(second)];
  }

  const bw = box.x1 - box.x0,
    bh = box.y1 - box.y0;
  const fill = ink / (bw * w * bh * h),
    aspect = (bw * w) / (bh * h);
  const painting =
    fill > 0.85 || (fill > 0.3 && softness(alpha, w, h) > 0.0015) || (fill > 0.4 && aspect > 0.85 && bw * sourceWidth > 1000);
  return { hues, box, kind: painting ? 'painting' : 'cutout' };
}
