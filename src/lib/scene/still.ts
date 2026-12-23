import { atLuminance, brightnessLimit, lights, mix } from './color';
import { HEART, PLANET } from './shaders/star_rail';
import type { Look, RGB } from './types';

const css = (c: RGB, a = 1) => `rgb(${c.map((v) => Math.round(v * 255)).join(' ')} / ${a})`;

/**
 * The same three places as plain CSS, for a computer without WebGL2 and for the moment before the first picture. Only gradients in
 * colours that respect the brightness limit; laid over each other they can never pass it.
 */
export function stillPicture({ game, day, bg, accent, hues, heat, dim, ink }: Look): string {
  const limit = brightnessLimit(ink, bg, day), { a, b } = lights(hues, bg, accent, day), k = 1 - 0.6 * dim;
  const safe = (c: RGB, share: number) => atLuminance(c, day ? Math.min(0.96, Math.max(limit * 1.05, 1 - (1 - limit) * share)) : limit * share);
  const one = css(safe(a, 0.8), 0.75 * k), two = css(safe(b, 0.75), 0.7 * k), none = 'transparent';
  const gold: RGB = day ? [0.98, 0.83, 0.47] : [0.95, 0.74, 0.29];
  const low = css(safe(mix(mix(accent, a, 0.5), gold, heat), 0.7), (0.5 + 0.3 * heat) * k), deep = css(day ? mix(bg, [1, 1, 1], 0.5) : mix(bg, [0, 0, 0], 0.35));
  const base = css(bg);
  if (game === 'genshin') {
    return `background: radial-gradient(70% 46% at 30% 34%, ${one}, ${none}), radial-gradient(60% 40% at 78% 44%, ${two}, ${none}), ` +
      `radial-gradient(120% 34% at 55% 104%, ${low}, ${none}), linear-gradient(${day ? base : deep}, ${base} 60%, ${day ? deep : base})`;
  }
  if (game === 'star_rail') {
    const at = `${HEART.x * 100}% ${(1 - HEART.y) * 100}%`, planet = `circle ${PLANET.r * 100}vh at ${PLANET.x * 100}% ${(1 - PLANET.y) * 100}vh`;
    const body = css(day ? mix(bg, [1, 1, 1], 0.7) : mix(bg, [0, 0, 0], 0.5)), rim = css(safe(mix(accent, a, 0.35), 0.95));
    return `background: radial-gradient(${planet}, ${body} 98%, ${rim} 99.6%, ${none} 100.2%), radial-gradient(26% 22% at ${at}, ${low}, ${none}), ` +
      `radial-gradient(60% 34% at ${at}, ${one}, ${none}), radial-gradient(90% 60% at ${at}, ${two}, ${none}), linear-gradient(${deep}, ${base})`;
  }
  const dot = (c: string, x: string, y: string) => `radial-gradient(circle at center, ${c} 24%, ${none} 30%) 0 0 / 9px 9px, radial-gradient(60% 70% at ${x} ${y}, ${c}, ${none} 70%)`;
  return `background: linear-gradient(105deg, ${css(bg, 0.96)} 30%, ${css(bg, 0.35)} 62%, ${css(bg, 0.9)}), ${dot(css(safe(accent, 0.75), 0.6 * k), '82%', '20%')}, ` +
    `radial-gradient(50% 60% at 20% 95%, ${one}, ${none}), ${base}`;
}
