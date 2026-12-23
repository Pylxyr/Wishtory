import { GOLD, atLuminance, brightnessLimit, lights, mix } from './color';
import { HEART, PLANET } from './shaders/star_rail';
import type { Look, RGB } from './types';

const css = (c: RGB, a = 1) => `rgb(${c.map((v) => Math.round(v * 255)).join(' ')} / ${a})`;

/**
 * The same three places as plain CSS, for a computer without WebGL2 and for the moment before the first picture. Only gradients in
 * colours that respect the brightness limit; laid over each other they can never pass it.
 */
export function stillPicture({ game, day, bg, accent, hues, heat, dim, ink }: Look): string {
  const limit = brightnessLimit(ink, bg, day), { a, b } = lights(hues, bg, accent, day), k = 1 - 0.6 * dim, none = 'transparent';
  const safe = (c: RGB, share: number) => atLuminance(c, day ? Math.min(0.96, Math.max(limit * 1.08, 1 - (1 - limit) * share)) : limit * share);
  const light = (c: RGB, share: number, alpha: number) => css(safe(c, share), alpha * k);
  const gold = GOLD[day ? 'day' : 'night'], base = css(bg), pale: RGB = [1, 1, 1], black: RGB = [0, 0, 0];
  if (game === 'genshin') {
    // Two lights over a dawn, and three hills, each a very wide ellipse with a sharp edge.
    const hill = (x: string, w: string, h: string, depth: number) => {
      const top = css(day ? mix(safe(a, 0.6), pale, depth) : mix(bg, black, 0.55 - depth)), foot = css(day ? mix(bg, pale, 0.4) : bg);
      return `radial-gradient(${w} ${h} at ${x} 112%, ${foot} 40%, ${top} 99.4%, ${none} 100%)`;
    };
    return `background: ${hill('18%', '94%', '40%', 0.05)}, ${hill('92%', '84%', '47%', 0.18)}, ${hill('52%', '130%', '57%', 0.36)}, ` +
      `radial-gradient(90% 34% at 58% 62%, ${light(mix(b, gold, 0.55 + 0.45 * heat), day ? 0.45 : 0.75, 0.4 + 0.45 * heat)}, ${none}), ` +
      `radial-gradient(64% 46% at 26% 30%, ${light(a, 0.9, 0.85)}, ${none}), radial-gradient(54% 44% at 80% 26%, ${light(b, 0.85, 0.8)}, ${none}), ` +
      `linear-gradient(${css(day ? mix(bg, pale, 0.35) : mix(bg, black, 0.35))}, ${base} 70%)`;
  }
  if (game === 'star_rail') {
    // The heart, the glow around it and the planet's edge. The heart covers the glow instead of tinting it, which would give grey.
    const at = `${HEART.x * 100}% ${(1 - HEART.y) * 100}%`, planet = `circle ${PLANET.r * 100}vh at ${PLANET.x * 100}% ${(1 - PLANET.y) * 100}vh`;
    const body = css(day ? mix(bg, pale, 0.75) : mix(bg, black, 0.55)), rim = css(safe(mix(accent, a, 0.35), 0.95)), glow = css(safe(mix(accent, a, 0.35), 0.8), 0.45 * k);
    const heart = heat > 0.5 ? gold : mix(a, accent, 0.35), space = css(day ? mix(bg, pale, 0.45) : mix(bg, black, 0.4));
    return `background: radial-gradient(${planet}, ${body} 99.4%, ${rim} 99.7%, ${glow} 100.1%, ${none} 112%), ` +
      `radial-gradient(15% 13% at ${at}, ${light(heart, 0.95, 1)}, ${light(heart, 0.7, 0.5)} 45%, ${none}), ` +
      `radial-gradient(38% 24% at ${at}, ${light(a, 0.85, 0.9)}, ${light(a, 0.6, 0.45)} 45%, ${none}), ` +
      `radial-gradient(62% 52% at 84% 24%, ${light(b, 0.7, 0.7)}, ${none}), radial-gradient(60% 40% at 22% 88%, ${light(b, 0.55, 0.55)}, ${none}), ` +
      `linear-gradient(200deg, ${space}, ${base})`;
  }
  // Ink ramps with one hard edge, seen through a sheet of paper with holes: a halftone without a single picture.
  const ramp = (c: RGB, from: number, to: number, share: number) => `linear-gradient(113deg, ${none} ${from}%, ${light(c, share, 1)} ${to}%, ${none} ${to + 0.15}%)`;
  const paper = css(day ? mix(bg, pale, 0.3) : bg);
  return `background: radial-gradient(circle, ${none} 2.1px, ${paper} 2.9px) 0 0 / 8px 8px, radial-gradient(58% 60% at 42% 48%, ${css(bg, 0.75)}, ${none}), ` +
    `${ramp(accent, 4, 47, 0.95)}, ${ramp(b, 47, 78, 0.95)}, ${ramp(a, 60, 112, 0.95)}, ` +
    `radial-gradient(80% 40% at 50% 110%, ${light(gold, 0.95, heat)}, ${none}), ${paper}`;
}
