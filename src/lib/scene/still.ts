import { GOLD, atLuminance, brightnessLimit, lights, mix } from './color';
import { HEART, ORBITS, PLANET } from './shaders/star_rail';
import type { Look, RGB } from './types';

const css = (c: RGB, a = 1) => `rgb(${c.map((v) => Math.round(v * 255)).join(' ')} / ${a})`;

/** Half the side of the galaxy's picture, in window heights. */
const REACH = 1.6;

/**
 * The galaxy, drawn with the same formula as the live one: two arms that widen as they unwind, tilted orbits, stars. CSS gradients
 * alone cannot wind, and round patches of colour are not a galaxy. `scale` 1000 units are one window height.
 */
function galaxy(a: string, b: string, heart: string, line: string, k: number): string {
  const c = Math.cos(HEART.tilt),
    s = Math.sin(HEART.tilt),
    squash = HEART.flat * 0.62;
  const at = (r: number, turn: number, off: number) => {
    const angle = turn - 1.9 * Math.log(r + 0.16) + off,
      x = r * Math.cos(angle),
      y = (r * Math.sin(angle)) / squash;
    return `${Math.round((c * x - s * y) * 1000)} ${Math.round(-(s * x + c * y) * 1000)}`;
  };
  const steps = Array.from({ length: 30 }, (_, i) => 0.03 + 1.45 * (i / 29) ** 1.35);
  const arm = (turn: number, wide: number, alpha: number) =>
    `<path fill="url(#g)" fill-opacity="${(alpha * k).toFixed(3)}" d="M${steps.map((r) => at(r, turn, wide)).join('L')}L${[...steps]
      .reverse()
      .map((r) => at(r, turn, -wide * 0.8))
      .join('L')}Z"/>`;
  // Each arm is a broad haze, a denser strand in it and a loose one beside it. The blur works on screen colours: in linear light 8 bits
  // are too few for colours this dark.
  const arms = [0, Math.PI].map((turn) => arm(turn, 0.5, 0.4) + arm(turn, 0.2, 0.65) + arm(turn + 0.62, 0.09, 0.4)).join('');
  const orbits = ORBITS.map((o) => `<ellipse rx="${o.r * 1000}" ry="${Math.round((o.r * 1000) / HEART.flat)}"/>`).join('');
  let n = 5;
  const next = () => (n = (n * 16807) % 2147483647) / 2147483647;
  const stars = Array.from({ length: 150 }, () => {
    const x = Math.round((next() * 2 - 1) * REACH * 1000),
      y = Math.round((next() * 2 - 1) * 750),
      size = 0.9 + 1.5 * next() ** 3;
    return `<circle cx="${x}" cy="${y}" r="${size.toFixed(1)}"/>`;
  }).join('');
  const side = REACH * 1000,
    tilted = `transform="rotate(${((-HEART.tilt * 180) / Math.PI).toFixed(1)})"`;
  const stop = (at: number, colour: string, alpha = 1) => `<stop offset="${at}" stop-color="${colour}" stop-opacity="${alpha}"/>`;
  const all = `x="${-side}" y="${-side}" width="${2 * side}" height="${2 * side}"`;
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-side} ${-side} ${2 * side} ${2 * side}"><defs>` +
    `<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="${side * 0.94}">` +
    `${stop(0.08, a)}${stop(0.42, b)}${stop(1, b, 0)}</radialGradient>` +
    `<radialGradient id="h">${stop(0, heart)}${stop(0.4, heart, 0.5)}${stop(1, heart, 0)}</radialGradient>` +
    `<filter id="s" color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse" ${all}>` +
    `<feGaussianBlur stdDeviation="21"/></filter></defs>` +
    `<g filter="url(#s)">${arms}</g><ellipse rx="190" ry="125" fill="url(#h)" ${tilted}/>` +
    `<g fill="none" stroke="${line}" stroke-opacity="${(0.35 * k).toFixed(2)}" stroke-width="1.2" ${tilted}>${orbits}</g>` +
    `<g fill="${line}" fill-opacity="${(0.9 * k).toFixed(2)}">${stars}</g></svg>`;
  const left = `calc(${HEART.x * 100}vw - ${REACH * 100}vh)`,
    top = `${((1 - HEART.y - REACH) * 100).toFixed(2)}vh`,
    size = `${REACH * 200}vh`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${left} ${top} / ${size} ${size} no-repeat`;
}

/**
 * The same three places as plain CSS, for a computer without WebGL2 and for the moment before the first picture. Only
 * colours that respect the brightness limit; laid over each other they can never pass it.
 */
export function stillPicture({ game, day, bg, accent, hues, heat, dim, ink }: Look): string {
  const limit = brightnessLimit(ink, bg, day),
    { a, b } = lights(hues, bg, accent, day),
    k = 1 - 0.6 * dim,
    none = 'transparent';
  const safe = (c: RGB, share: number) =>
    atLuminance(c, day ? Math.min(0.96, Math.max(limit * 1.08, 1 - (1 - limit) * share)) : limit * share);
  const light = (c: RGB, share: number, alpha: number) => css(safe(c, share), alpha * k);
  const gold = GOLD[day ? 'day' : 'night'],
    base = css(bg),
    pale: RGB = [1, 1, 1],
    black: RGB = [0, 0, 0];
  if (game === 'genshin') {
    // Two lights over a dawn, and three hills, each a very wide ellipse with a sharp edge.
    const hill = (x: string, w: string, h: string, depth: number) => {
      const top = css(day ? mix(safe(a, 0.6), pale, depth) : mix(bg, black, 0.55 - depth)),
        foot = css(day ? mix(bg, pale, 0.4) : bg);
      return `radial-gradient(${w} ${h} at ${x} 112%, ${foot} 40%, ${top} 99.4%, ${none} 100%)`;
    };
    return (
      `background: ${hill('18%', '94%', '40%', 0.05)}, ${hill('92%', '84%', '47%', 0.18)}, ${hill('52%', '130%', '57%', 0.36)}, ` +
      `radial-gradient(90% 34% at 58% 62%, ${light(mix(b, gold, 0.55 + 0.45 * heat), day ? 0.45 : 0.75, 0.4 + 0.45 * heat)}, ${none}), ` +
      `radial-gradient(64% 46% at 26% 30%, ${light(a, 0.9, 0.85)}, ${none}), ` +
      `radial-gradient(54% 44% at 80% 26%, ${light(b, 0.85, 0.8)}, ${none}), ` +
      `linear-gradient(${css(day ? mix(bg, pale, 0.35) : mix(bg, black, 0.35))}, ${base} 70%)`
    );
  }
  if (game === 'star_rail') {
    const planet = `circle ${PLANET.r * 100}vh at ${PLANET.x * 100}% ${(1 - PLANET.y) * 100}vh`,
      rim = safe(mix(accent, a, 0.35), 0.95);
    const body = css(day ? mix(bg, pale, 0.75) : mix(bg, black, 0.55)),
      glow = css(safe(mix(accent, a, 0.35), 0.8), 0.45 * k),
      space = css(day ? mix(bg, pale, 0.45) : mix(bg, black, 0.4));
    const heart = safe(heat > 0.6 ? gold : mix(a, pale, 0.3), day ? 0.5 : 0.95);
    return (
      `background: radial-gradient(${planet}, ${body} 99.6%, ${css(rim)} 99.8%, ${glow} 100.1%, ${none} 112%), ` +
      `${galaxy(css(safe(a, 0.95)), css(safe(b, 0.85)), css(heart), css(rim), k)}, linear-gradient(200deg, ${space}, ${base})`
    );
  }
  // Ink ramps with one hard edge, seen through a sheet of paper with holes: a halftone without a single picture.
  const ramp = (c: RGB, from: number, to: number, share: number) =>
    `linear-gradient(113deg, ${none} ${from}%, ${light(c, share, 1)} ${to}%, ${none} ${to + 0.15}%)`;
  const paper = css(day ? mix(bg, pale, 0.3) : bg);
  return (
    `background: radial-gradient(circle, ${none} 2.1px, ${paper} 2.9px) 0 0 / 8px 8px, ` +
    `radial-gradient(58% 60% at 42% 48%, ${css(bg, 0.75)}, ${none}), ` +
    `${ramp(accent, 4, 47, 0.95)}, ${ramp(b, 47, 78, 0.95)}, ${ramp(a, 60, 112, 0.95)}, ` +
    `radial-gradient(80% 40% at 50% 110%, ${light(gold, 0.95, heat)}, ${none}), ${paper}`
  );
}
