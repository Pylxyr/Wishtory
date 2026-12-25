import type { GameId } from '../backend/types.gen';
import type { Tick } from '../domain/dial';

// The dial is drawn in a square of 200 with its middle at 0. It is open at the bottom, like the gauge of an instrument.
const OPEN = 54, SPAN = 360 - OPEN, START = 90 + OPEN / 2;
/** Where the ticks stand, how far the one of a certain pull reaches, and how far in the one of a 4★ begins. */
const FOOT = 74, REACH = 98, INWARD = 7;

const round = (v: number) => Math.round(v * 100) / 100;
/** A place on the dial: `far` from the middle, `aside` from the line through the middle at `angle`. */
const at = (angle: number, far: number, aside: number) =>
  `${round(far * Math.cos(angle) - aside * Math.sin(angle))} ${round(far * Math.sin(angle) + aside * Math.cos(angle))}`;

/** How long a tick is without any chance (so that it can be seen at all), and how wide in shares of the step between two. */
const HAND: Record<GameId, { least: number; width: number }> = {
  genshin: { least: 5.5, width: 0.36 }, star_rail: { least: 6, width: 0.5 }, zenless: { least: 7, width: 0.8 }
};

/**
 * The outline of one tick, for pull `index` (from 0) of `count`. All stand on a foot of the same length, and what rises above
 * it is the chance in proportion: nothing is stretched to look better. Each game has its own hand: Genshin round needles,
 * Star Rail bars with one cut corner, Zenless thick leaning blocks. A pull that gave a 4★ also reaches inward, so that it
 * can be told apart without its colour.
 */
export function tickShape(game: GameId, index: number, count: number, chance: number, four = false): string {
  const { least, width } = HAND[game];
  const angle = ((START + ((index + 0.5) / count) * SPAN) * Math.PI) / 180;
  const w = (((SPAN * Math.PI) / 180) * FOOT * width) / count / 2, end = FOOT + least + (REACH - FOOT - least) * chance;
  const foot = four ? FOOT - INWARD : FOOT;
  const p = (far: number, aside: number) => at(angle, far, aside);
  if (game === 'genshin') {
    const tip = w * 0.55, bend = (r: number) => `A${round(r)} ${round(r)} 0 0 1 `;
    return `M${p(foot + w, -w)}L${p(end - tip, -tip)}${bend(tip)}${p(end - tip, tip)}L${p(foot + w, w)}${bend(w)}${p(foot + w, -w)}Z`;
  }
  if (game === 'star_rail') return `M${p(foot, -w)}L${p(end, -w)}L${p(end - 1.3 * w, w)}L${p(foot, w)}Z`;
  const lean = w * 0.7;
  return `M${p(foot, -w)}L${p(end, lean - w)}L${p(end, lean + w)}L${p(foot, w)}Z`;
}

/** What the ticks of a dial are, in the order they are drawn, as the classes of their colours. */
export const MARKS = ['rest', 'soft', 'near', 'near soft', 'lit', 'lit soft', 'lit four'] as const;
export type Mark = (typeof MARKS)[number];
export const markOf = ({ lit, soft, four, near }: Tick): Mark =>
  (four ? 'lit four' : lit ? (soft ? 'lit soft' : 'lit') : near ? (soft ? 'near soft' : 'near') : soft ? 'soft' : 'rest');

/**
 * All ticks of a dial, one shape for each colour. As elements of their own the ticks of the dials would be a third of what the
 * page has to build when the game changes, in the one frame there is for it.
 */
export function dialMarks(game: GameId, ticks: readonly Tick[]): Record<Mark, string> {
  const marks: Record<Mark, string> = { rest: '', soft: '', near: '', 'near soft': '', lit: '', 'lit soft': '', 'lit four': '' };
  ticks.forEach((tick, i) => {
    const key = `${game}|${i}|${ticks.length}|${tick.chance}|${tick.four}`;
    let shape = known.get(key);
    if (!shape) known.set(key, shape = tickShape(game, i, ticks.length, tick.chance, tick.four));
    marks[markOf(tick)] += shape;
  });
  return marks;
}
/** While a dial fills it is drawn again in every frame. There are as many of these as the pools of the games have pulls. */
const known = new Map<string, string>();

/** An arc of the same gauge in a square of 48, from one share of the way to another. */
export function arc(radius: number, from: number, to: number): string {
  const place = (share: number) => {
    const angle = ((START + share * SPAN) * Math.PI) / 180;
    return `${round(24 + radius * Math.cos(angle))} ${round(24 + radius * Math.sin(angle))}`;
  };
  return `M${place(from)}A${radius} ${radius} 0 ${(to - from) * SPAN > 180 ? 1 : 0} 1 ${place(to)}`;
}
