import { readFileSync, writeFileSync } from 'node:fs';
const edit = (f, pairs) => { let c = readFileSync(f, 'utf8'); for (const [a, b] of pairs) { if (!c.includes(a)) throw new Error(f + ': ' + a); c = c.replace(a, () => b); } writeFileSync(f, c); };
const O = 'src/features/overview/';
edit('src/lib/domain/dial.ts', [
["  /** From here on the chance is higher than at the start of a run. */\n  soft: boolean;\n", "  /** From here on the chance is higher than at the start of a run. */\n  soft: boolean;\n  /** Not spent, but the saved pulls reach it. */\n  near: boolean;\n"],
["/** One tick for every pull of a pool. `pity` is null when nobody can say how many are spent. */\nexport function dialTicks(rates: readonly number[], pity: number | null, fours: readonly number[] = []): Tick[] {",
 "/** One tick for every pull of a pool. `pity` is null when nobody can say how many are spent; then nobody can say how far `saved` ones reach. */\nexport function dialTicks(rates: readonly number[], pity: number | null, fours: readonly number[] = [], saved = 0): Tick[] {"],
["soft: rises > 0 && i + 1 >= rises\n", "soft: rises > 0 && i + 1 >= rises,\n    near: pity !== null && i >= spent && i < spent + saved\n"]]);
edit('src/lib/ui/dial-shapes.ts', [
["export const MARKS = ['rest', 'soft', 'lit',", "export const MARKS = ['rest', 'soft', 'near', 'near soft', 'lit',"],
["({ lit, soft, four }: Tick): Mark => (four ? 'lit four' : lit ? (soft ? 'lit soft' : 'lit') : soft ? 'soft' : 'rest');", "({ lit, soft, four, near }: Tick): Mark =>\n  (four ? 'lit four' : lit ? (soft ? 'lit soft' : 'lit') : near ? (soft ? 'near soft' : 'near') : soft ? 'soft' : 'rest');"],
["{ rest: '', soft: '', lit: '',", "{ rest: '', soft: '', near: '', 'near soft': '', lit: '',"]]);
edit('src/lib/ui/Dial.svelte', [
["    /** Only for a pool of another game", "    /** Pulls that could be made now: how far they reach is lit faintly. */\n    saved?: number;\n    /** Only for a pool of another game"],
["fours = [], game", "fours = [], saved = 0, game"],
["  const spent = $derived(Math.round(fill.current));\n", "  const spent = $derived(Math.round(fill.current));\n  const reach = new Tween(untrack(() => (motionOn() ? 0 : saved)), { easing: cubicOut });\n  $effect(() => { void reach.set(Math.min(saved, rates.length), { duration: motionOn() ? 300 : 0 }); });\n"],
["dialTicks(rates, spent, fours)", "dialTicks(rates, pity === null ? null : spent, fours, Math.round(reach.current))"],
["  .lit { fill: var(--accent); }\n", "  .near { fill: color-mix(in srgb, var(--accent) 50%, transparent); }\n  .near.soft { fill: color-mix(in srgb, var(--gold) 75%, transparent); }\n  .lit { fill: var(--accent); }\n"]]);
edit(O + 'words.ts', [
["import { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';\n", "import { FOUR_STAR_PITY, inSoftPity } from '../../lib/domain/pity';\nimport { duration, momentLabel } from '../../lib/domain/time';\n"],
["export const timeLeft = (ms: number): string => `${roughly(ms)} left`;\n", `export const timeLeft = (ms: number): string => \`\${roughly(ms)} left\`;

/** The stage has room for more: "13 d 11 h left", "5 h 24 m left". Minutes only count on the last day. */
export const stageTime = (ms: number): string => \`\${ms < DAY ? duration(ms) : duration(ms).replace(/( 0 h)? \\d+ m$/, '')} left\`;

/** Until when that is on the clock of this PC: "until 18:59 today", "until Fri, Jan 9, 18:59". */
export function untilWords(end: number, now: number): string {
  const label = momentLabel(end), clock = label.split(', ')[1], day = new Date(now);
  for (const word of ['today', 'tomorrow']) {
    if (new Date(end).toDateString() === day.toDateString()) return \`until \${clock} \${word}\`;
    day.setDate(day.getDate() + 1);
  }
  return \`until \${new Date(end).toLocaleString('en-US', { weekday: 'short' })}, \${label}\`;
}
`]]);
writeFileSync(O + 'words.ts', readFileSync(O + 'words.ts', 'utf8').trimEnd() + `

/** How many pulls make it certain, from what is saved. The worst is counted, so it is never more than this. */
export function sureWords(plan: PullPlan, saved: number | null): string {
  const most = plan.cdf.length - 1, more = most - (saved ?? 0);
  if (saved === null) return \`\${plural(most, 'pull makes', 'pulls make')} it certain\`;
  if (more > 0) return \`\${more} more \${more === 1 ? 'makes' : 'make'} it certain\`;
  return more ? \`At least \${groupDigits(-more)} to spare\` : 'Just enough to be certain';
}
`);
edit(O + 'words.ts', [["import { percent } from '../../lib/domain/format';", "import { groupDigits, percent, plural } from '../../lib/domain/format';"]]);
edit(O + 'Numbers.svelte', [
["import { chanceWords, fourWords, missingWords, softPityWords } from './words';", "import { chanceWords, fourWords, missingWords, softPityWords, sureWords } from './words';"],
["fours={pool.current_fours} />", "fours={pool.current_fours} saved={title ? 0 : saved ?? 0} />"],
["        <p class=\"chance\" aria-live=\"polite\">\n", "        <div aria-live=\"polite\"><p class=\"chance\">\n"],
["{:else}&nbsp;{/if}\n        </p>\n", "{:else}&nbsp;{/if}\n        </p><p class=\"sure muted small\">{plan ? sureWords(plan, saved) : '\\u00a0'}</p></div>\n"],
["  @container stage (height < 48rem) { .fours { display: none; } }\n", "  @container stage (height < 48rem) { .fours { display: none; } }\n  @container stage (height < 40rem) { .sure { display: none; } }\n"]]);
edit(O + 'Figures.svelte', [
["  import { duration } from '../../lib/domain/time';\n", ""],
["import { nextWords } from './words';", "import { nextWords, stageTime, untilWords } from './words';"],
["</script>\n\n<div class={['figures'", "</script>\n\n{#snippet time(end: number)}<b class=\"time\">{stageTime(end - clock.now)}</b> <span class=\"until\">{untilWords(end, clock.now)}</span>{/snippet}\n\n<div class={['figures'"],
["{#if !stage.sameEnd}<b class=\"time\">{duration(banner.end - clock.now)} left</b>{/if}", "{#if !stage.sameEnd}{@render time(banner.end)}{/if}"],
["{#if stage.sameEnd}<b class=\"time\">{duration(stage.ends - clock.now)} left</b>{/if}", "{#if stage.sameEnd}<span class=\"end\">{@render time(stage.ends)}</span>{/if}"],
["  .next { color: var(--muted); font-size: var(--size-small); }\n", "  .next, .until { color: var(--muted); font-size: var(--size-small); }\n  .end { display: flex; flex-wrap: wrap; justify-content: center; align-items: baseline; column-gap: var(--space-2); }\n"]]);
