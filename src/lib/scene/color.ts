import type { RGB } from './types';

type Lab = [number, number, number];

const toLinear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const toSrgb = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Relative luminance as WCAG defines it. */
export const luminance = ([r, g, b]: RGB) => 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);

export function contrast(a: RGB, b: RGB) {
  const x = luminance(a),
    y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

export function toLab(c: RGB): Lab {
  const [r, g, b] = c.map(toLinear);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s
  ];
}

function labToLinear([L, a, b]: Lab): RGB {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s
  ];
}

export const fromLab = (lab: Lab): RGB => labToLinear(lab).map((v) => toSrgb(clamp01(v))) as RGB;

/** Lightness, colourfulness and hue angle in radians. */
export function toLch(c: RGB): [number, number, number] {
  const [L, a, b] = toLab(c);
  return [L, Math.hypot(a, b), Math.atan2(b, a)];
}

/** The colour with this lightness and hue, as colourful as asked if the screen can show it, otherwise as colourful as it can. */
export function fromLch(L: number, C: number, h: number): RGB {
  let lo = 0,
    hi = C;
  const at = (c: number) => labToLinear([L, c * Math.cos(h), c * Math.sin(h)]);
  const fits = (c: number) => at(c).every((v) => v >= -0.0005 && v <= 1.0005);
  if (!fits(C))
    for (let i = 0; i < 12; i++) {
      const mid = (lo + hi) / 2;
      if (fits(mid)) lo = mid;
      else hi = mid;
    }
  else lo = C;
  return at(lo).map((v) => toSrgb(clamp01(v))) as RGB;
}

/** The same colour scaled or washed out until it has exactly this luminance. */
export function atLuminance(c: RGB, target: number): RGB {
  const L = luminance(c);
  const lin = c.map(toLinear);
  if (L >= target) return lin.map((v) => toSrgb((v * target) / L)) as RGB;
  // Brighter: scale until a channel is full, then mix in white for the rest.
  const top = Math.max(...lin, 1e-4),
    k = Math.min(1 / top, target / Math.max(L, 1e-4));
  const up = lin.map((v) => v * k),
    L2 = L * k,
    w = L2 >= target ? 0 : (target - L2) / (1 - L2);
  return up.map((v) => toSrgb(clamp01(v + (1 - v) * w))) as RGB;
}

export const mix = (a: RGB, b: RGB, t: number): RGB => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** 4.5 asked for by WCAG AA, and a little more for rounding, dither and the browser's own scaling. */
const CONTRAST = 4.5 * 1.045;

/**
 * How bright (dark mode) or how dark (light mode) the scene may get so that every one of the text colours still reads at 4.5:1 on
 * any pixel of it: the faintest decides. A base colour that is already past that limit moves the limit, since the scene cannot be
 * blamed for the theme.
 */
export function brightnessLimit(inks: readonly RGB[], bg: RGB, day: boolean): number {
  const all = inks.map(luminance),
    y = day ? Math.max(...all) : Math.min(...all),
    base = luminance(bg);
  return day ? Math.min(0.92, Math.max((y + 0.05) * CONTRAST - 0.05, 0.3), base) : Math.max((y + 0.05) / CONTRAST - 0.05, 0.012, base);
}

/** What lies between any colour and gold, as in a sunset. Straight from blue to gold the way leads through grey. */
export const ROSE: Record<'night' | 'day', RGB> = { night: [0.8, 0.2, 0.33], day: [1, 0.885, 0.86] };

/** The gold of a five-star. As dark as the night has to be, true gold turns olive; amber still reads as gold there. */
export const GOLD: Record<'night' | 'day', RGB> = { night: [1, 0.52, 0.09], day: [1, 0.85, 0.5] };

/** `#rgb` or `#rrggbb`; null for anything else. */
export function hex(s: string): RGB | null {
  const m = /^#([\da-f]{3}|[\da-f]{6})$/i.exec(s.trim());
  if (!m) return null;
  const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join('') : m[1];
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as RGB;
}

const RAD = Math.PI / 180;

/** One art colour turned into light (night) or a wash (day): its own hue, at a strength the scene can carry. */
function lightOf(c: RGB, day: boolean): RGB {
  const [, C, h0] = toLch(c);
  let h = h0;
  // Dark yellow is olive and looks dirty. A painter shades yellow towards amber, so do that.
  const deg = (((h / RAD) % 360) + 360) % 360;
  if (!day && deg > 78 && deg < 128) h = (78 - (deg - 78) * 0.12) * RAD;
  return day ? fromLch(0.84, Math.min(C * 0.9, 0.115), h) : fromLch(0.58, Math.min(C * 1.35, 0.23), h);
}

export interface Lights {
  a: RGB;
  b: RGB;
}

/** The two lights of the scene: from the art, or, without art, from the theme's own colours. */
export function lights(hues: RGB[] | null, bg: RGB, accent: RGB, day: boolean): Lights {
  const turned = (c: RGB, deg: number): RGB => {
    const [L, C, h] = toLch(c);
    return fromLch(L, C, h + deg * RAD);
  };
  const usable = (hues ?? []).filter((h) => h?.length === 3 && h.every(Number.isFinite)).map((h) => h.map(clamp01) as RGB);
  if (usable.length > 1) return { a: lightOf(usable[0], day), b: lightOf(usable[1], day) };
  if (usable.length === 1) return { a: lightOf(usable[0], day), b: lightOf(turned(usable[0], 38), day) };
  const [, bgC, bgH] = toLch(bg);
  const base = bgC > 0.012 ? fromLch(0.6, 0.14, bgH) : accent;
  return { a: lightOf(base, day), b: lightOf(bgC > 0.012 ? turned(base, 34) : turned(accent, 48), day) };
}

/**
 * A colour as strong as the brightness limit allows: exactly at the limit at night, and by day a clear pastel that stays above it.
 * For flat inks and small lights, which have no gradient to lose.
 */
export function inkOf(c: RGB, limit: number, day: boolean, strength = 1): RGB {
  const [, C, h] = toLch(c);
  if (!day) return atLuminance(c, limit * 0.97 * strength);
  const L = Math.cbrt(limit * 1.03 + (1 - limit) * (1 - strength));
  const pastel = fromLch(Math.min(0.97, L), Math.min(C * 1.1, 0.16), h);
  return luminance(pastel) < limit * 1.03 ? atLuminance(pastel, limit * 1.03) : pastel;
}
