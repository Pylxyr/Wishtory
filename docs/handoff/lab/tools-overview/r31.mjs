import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
edit('src/lib/ui/dial-shapes.ts', [
["import type { GameId } from '../backend/types.gen';\n", "import type { GameId } from '../backend/types.gen';\nimport type { Tick } from '../domain/dial';\n"],
["/** An arc of the same gauge", `/** What the ticks of a dial are, in the order they are drawn, as the classes of their colours. */
export const MARKS = ['rest', 'soft', 'lit', 'lit soft', 'lit four'] as const;
export type Mark = (typeof MARKS)[number];
export const markOf = ({ lit, soft, four }: Tick): Mark => (four ? 'lit four' : lit ? (soft ? 'lit soft' : 'lit') : soft ? 'soft' : 'rest');

/**
 * All ticks of a dial, one shape for each colour. As elements of their own the ticks of the dials would be a third of what the
 * page has to build when the game changes, in the one frame there is for it.
 */
export function dialMarks(game: GameId, ticks: readonly Tick[]): Record<Mark, string> {
  const marks: Record<Mark, string> = { rest: '', soft: '', lit: '', 'lit soft': '', 'lit four': '' };
  ticks.forEach((tick, i) => { marks[markOf(tick)] += tickShape(game, i, ticks.length, tick.chance, tick.four); });
  return marks;
}

/** An arc of the same gauge`]]);
edit('src/lib/ui/Dial.svelte', [
["  import { tickShape } from './dial-shapes';", "  import { dialMarks, MARKS } from './dial-shapes';"],
["  // Worked out once per pool; while the dial fills only the classes change, and the few that reach inward.\n  const shapes = $derived(rates.map((chance, i) => tickShape(game, i, rates.length, chance)));\n  const ticks = $derived(dialTicks(rates, spent, fours));\n", "  const marks = $derived(dialMarks(game, dialTicks(rates, spent, fours)));\n"],
["    {#each ticks as { chance, lit, soft, four }, i (i)}\n      <path d={four ? tickShape(game, i, rates.length, chance, true) : shapes[i]} class={{ lit, soft, four }} />\n    {/each}\n", "    {#each MARKS as mark (mark)}<path class={mark} d={marks[mark]} />{/each}\n"]]);
edit('src/lib/ui/ArtEmblem.svelte', [
["  /** Dots in offset rows, like the print on the backdrop, that grow toward the middle. */\n  const dots = Array.from({ length: 169 }, (_, i) => {\n    const row = Math.floor(i / 13), x = ((i % 13) - 6) * 14 + (row % 2 ? 7 : 0), y = (row - 6) * 13;\n    return { x, y, r: round(6.4 * (1 - Math.hypot(x, y) / 96)) };\n  }).filter((dot) => dot.r > 0.6);",
 "  /** Dots in offset rows, like the print on the backdrop, that grow toward the middle. One shape: they would be half the page as elements. */\n  const dots = () => Array.from({ length: 169 }, (_, i) => {\n    const row = Math.floor(i / 13), x = ((i % 13) - 6) * 14 + (row % 2 ? 7 : 0), y = (row - 6) * 13;\n    const r = round(6.4 * (1 - Math.hypot(x, y) / 96)), half = `a${r} ${r} 0 0 1 `;\n    return r > 0.6 ? `M${x - r} ${y}${half}${2 * r} 0${half}${-2 * r} 0` : '';\n  }).join('');"],
["    {#each dots as dot, i (i)}<circle class=\"faint\" cx={dot.x} cy={dot.y} r={dot.r} />{/each}", "    <path class=\"faint\" d={dots()} />"]]);
